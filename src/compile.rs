//! Turns rules into a Rust program that plays the same game, to the last bit.
//!
//! Each field of each component is a column with a row for every entity. Rules become plain Rust loops over them.

use std::fmt::Write;

use crate::ast::Default;
use crate::engine::POSITION;
use crate::game::{Parts, scene_parts};
use crate::rules::*;
use crate::{Error, Pos, SceneEntity};

/// The files of a Cargo project for a game: their paths and what is in them. Errors are mistakes in the scene.
/// `source` is what to call the Noira file in errors.
pub fn compile(
    rules: &Rules,
    scene: &[SceneEntity],
    name: &str,
    source: &str,
) -> Result<Vec<(&'static str, String)>, Vec<Error>> {
    let manifest = format!(
        "[package]
name = \"{name}\"
version = \"0.0.0\"
edition = \"2024\"
publish = false

[dependencies]
libm = \"=0.2.16\"

# This game is a workspace of its own, also when its folder is inside another one.
[workspace]
"
    );
    let main = format!(
        "#![allow(warnings)]
mod game;
mod shared;

fn main() -> std::process::ExitCode {{
    std::process::ExitCode::from(game::main_of_game({source:?}))
}}
"
    );
    Ok(vec![
        ("Cargo.toml", manifest),
        ("src/main.rs", main),
        ("src/shared.rs", include_str!("shared.rs").into()),
        ("src/game.rs", game(rules, scene)?),
    ])
}

fn game(rules: &Rules, scene: &[SceneEntity]) -> Result<String, Vec<Error>> {
    let parts = scene_parts(rules, scene)?;
    let mut c = Compile { rules, out: String::from(include_str!("compiled.rs")), wanted: vec![] };
    c.world(scene, &parts);
    for (name, handlers) in [("on_start", &rules.start), ("on_tick", &rules.tick), ("on_late", &rules.late)] {
        // The braces keep each handler's names apart, but a `return` must end only its own handler.
        for (i, h) in handlers.iter().enumerate() {
            c.function(&format!("{name}{i}"), h);
        }
        let calls: String = (0..handlers.len()).map(|i| format!("    {name}{i}(w)?;\n")).collect();
        c.line(0, &format!("fn {name}(w: &mut World) -> Result<(), Error> {{\n{calls}    Ok(())\n}}"));
    }
    // Only what is called: a function nobody calls may have parameters whose type nothing tells.
    let mut next = 0;
    while let Some(&f) = c.wanted.get(next) {
        c.function(&format!("f{f}"), &rules.functions[f]);
        next += 1;
    }
    Ok(c.out)
}

struct Compile<'a> {
    rules: &'a Rules,
    out: String,
    /// The functions called so far.
    wanted: Vec<usize>,
}

fn rust_type(kind: &Kind) -> String {
    match kind {
        Kind::Nothing => "()".into(),
        Kind::Number => "f32".into(),
        Kind::Bool => "bool".into(),
        Kind::Text => "Text".into(),
        Kind::Color => "Color".into(),
        Kind::Thing => "Thing".into(),
        Kind::List(item) => format!("List<{}>", rust_type(item)),
    }
}
fn column_type(default: &Default) -> &'static str {
    match default {
        Default::Number(_) | Default::Whole(_) => "f32",
        Default::Bool(_) => "bool",
        Default::Text(_) => "Text",
        Default::Color(_) => "Color",
        Default::Target(_) => "u32",
    }
}
/// A value as it is written in a column.
fn literal(value: &Value) -> String {
    match value {
        Value::Number(n) if !n.is_finite() => format!("f32::from_bits({})", n.to_bits()),
        Value::Number(n) => format!("({n:?}f32)"),
        Value::Bool(b) => format!("{b}"),
        Value::Text(t) => format!("Text::from({:?})", &**t),
        Value::Color(c) => format!("{c:?}"),
        Value::Thing(id) => format!("{id}u32"),
        Value::Nothing | Value::List(_) => unreachable!("fields and literals don't hold these"),
    }
}
fn at(pos: Pos) -> String {
    format!("pos({}, {})", pos.line, pos.col)
}

impl Compile<'_> {
    fn line(&mut self, indent: usize, text: &str) {
        _ = writeln!(self.out, "{}{text}", "    ".repeat(indent));
    }
    fn column(&self, at: FieldAt) -> String {
        format!("c{}_{}", at.component, self.rules.components[at.component].fields[at.field].name)
    }
    fn default(&self, at: FieldAt) -> &Default {
        &self.rules.components[at.component].fields[at.field].default
    }

    /// The columns, and what goes over all of them.
    fn world(&mut self, scene: &[SceneEntity], parts: &[Parts]) {
        let rules = self.rules;
        let count = rules.components.len();
        let columns: Vec<(FieldAt, String)> = (0..count)
            .flat_map(|component| (0..rules.components[component].fields.len()).map(move |f| (component, f)))
            .map(|(component, field)| FieldAt { component, field })
            .map(|at| (at, self.column(at)))
            .collect();
        let each = |line: &dyn Fn(&FieldAt, &str) -> String| -> String {
            columns.iter().map(|(at, name)| line(at, name)).collect()
        };
        let names: Vec<&str> = rules.components.iter().map(|c| c.name.as_str()).collect();
        let ids: Vec<&str> = scene.iter().map(|e| e.id.as_str()).collect();
        let fields = each(&|at, name| format!("    {name}: Vec<{}>,\n", column_type(self.default(*at))));
        let empty = each(&|_, name| format!("            {name}: vec![],\n"));
        let push =
            each(&|at, name| format!("        self.{name}.push({});\n", literal(&starting_value(self.default(*at)))));
        let keep = each(&|_, name| format!("        keep(&mut self.{name}, &self.dead);\n"));
        let mut hash = String::new();
        for component in 0..count {
            hash += &format!("        if self.has[{component}][row] {{\n            hash.number({component});\n");
            for (_, name) in columns.iter().filter(|(at, _)| at.component == component) {
                hash += &format!("            self.{name}[row].add_to(hash);\n");
            }
            hash += "        }\n";
        }
        // shortcut: a line for every value in the scene; put them in a table if a scene of thousands builds slowly.
        let mut spawn = String::new();
        for thing in parts {
            spawn += "        let row = w.push();\n";
            for (component, values) in thing.iter().enumerate() {
                let Some(values) = values else { continue };
                spawn += &format!("        w.has[{component}][row] = true;\n");
                for (field, value) in values.iter().enumerate() {
                    let name = self.column(FieldAt { component, field });
                    spawn += &format!("        w.{name}[row] = {};\n", literal(value));
                }
            }
        }
        let world = format!(
            "const COMPONENTS: [&str; {count}] = {names:?};
/// The scene's entities. Their numbers count from 1.
const SCENE: &[&str] = &{ids:?};

pub struct World {{
    next: u32,
    frame: u32,
    random: Random,
    held: HashSet<String>,
    pressed: HashSet<String>,
    ids: Vec<u32>,
    /// Destroyed, and gone once the frame ends.
    dead: Vec<bool>,
    /// For each component, whether each row has it.
    has: [Vec<bool>; {count}],
{fields}}}

impl World {{
    pub fn new(seed: u64) -> World {{
        let mut w = World {{
            next: 1,
            frame: 0,
            random: Random::new(seed),
            held: HashSet::new(),
            pressed: HashSet::new(),
            ids: vec![],
            dead: vec![],
            has: [const {{ Vec::new() }}; {count}],
{empty}        }};
{spawn}        w
    }}
    fn push(&mut self) -> usize {{
        self.ids.push(self.next);
        self.next += 1;
        self.dead.push(false);
        self.has.iter_mut().for_each(|has| has.push(false));
{push}        self.ids.len() - 1
    }}
    fn compact(&mut self) {{
        keep(&mut self.ids, &self.dead);
        self.has.iter_mut().for_each(|has| keep(has, &self.dead));
{keep}        self.dead.clear();
        self.dead.resize(self.ids.len(), false);
    }}
    fn hash_row(&self, row: usize, hash: &mut Hash) {{
{hash}    }}
}}
"
        );
        self.out += &world;
    }

    fn function(&mut self, name: &str, f: &Function) {
        let params: String =
            f.params.iter().enumerate().map(|(i, kind)| format!(", mut s{i}: {}", rust_type(kind))).collect();
        self.line(0, &format!("\nfn {name}(w: &mut World{params}) -> Result<{}, Error> {{", rust_type(&f.gives)));
        self.body(1, &f.body);
        self.line(1, if f.gives == Kind::Nothing { "Ok(())" } else { "unreachable!()" });
        self.line(0, "}");
    }
    fn body(&mut self, indent: usize, body: &[Stmt]) {
        body.iter().for_each(|s| self.stmt(indent, s));
    }
    fn stmt(&mut self, indent: usize, s: &Stmt) {
        match s {
            Stmt::Let(slot, value) => {
                let value = self.expr(value);
                self.line(indent, &format!("let mut s{slot} = {value};"));
            }
            Stmt::SetSlot(slot, op, value) => {
                let value = self.expr(value);
                self.line(
                    indent,
                    &match op {
                        Some(op) => format!("s{slot} = s{slot} {} {value};", op.sign()),
                        None => format!("s{slot} = {value};"),
                    },
                );
            }
            Stmt::SetField { pos, thing, at: field, op, value } => {
                let (thing, value, column) = (self.expr(thing), self.expr(value), self.column(*field));
                let row = format!("let row = w.at({}, thing, {})?;", at(*pos), field.component);
                self.line(indent, "{");
                self.line(indent + 1, &format!("let thing = {thing};"));
                self.line(indent + 1, &format!("let value = {value};"));
                if let Some(op) = op {
                    self.line(indent + 1, &row);
                    self.line(indent + 1, &format!("let value = w.{column}[row] {} value;", op.sign()));
                }
                match self.default(*field) {
                    Default::Whole(_) => {
                        let name = &self.rules.components[field.component].fields[field.field].name;
                        self.line(indent + 1, &format!("whole({}, {name:?}, value)?;", at(*pos)));
                    }
                    Default::Target(_) => self.line(indent + 1, "let value = value.id;"),
                    _ => {}
                }
                self.line(indent + 1, &row);
                self.line(indent + 1, &format!("w.{column}[row] = value;"));
                self.line(indent, "}");
            }
            Stmt::If(arms, otherwise) => {
                for (i, (condition, body)) in arms.iter().enumerate() {
                    let condition = self.truth(condition);
                    self.line(indent, &format!("{}if {condition} {{", if i == 0 { "" } else { "} else " }));
                    self.body(indent + 1, body);
                }
                if !otherwise.is_empty() {
                    self.line(indent, "} else {");
                    self.body(indent + 1, otherwise);
                }
                self.line(indent, "}");
            }
            Stmt::ForEach { slot, list, near, body } => {
                self.line(indent, "{");
                match list {
                    // What is spawned on the way comes after `rows`.
                    Expr::All(_) => self.line(indent + 1, "let rows = w.ids.len();"),
                    list => {
                        let list = self.expr(list);
                        self.line(indent + 1, &format!("let items = {list};"));
                    }
                }
                if let Some(near) = near {
                    let (thing, within) = (self.expr(&near.thing), self.expr(&near.within));
                    self.line(indent + 1, &format!("let thing = {thing};"));
                    self.line(indent + 1, &format!("let within = {within};"));
                    self.line(indent + 1, &format!("let row = w.at({}, thing, {POSITION})?;", at(near.pos)));
                    self.line(indent + 1, "let (x, y, limit) = (w.c0_x[row], w.c0_y[row], within * within);");
                }
                match list {
                    Expr::All(component) => {
                        self.line(indent + 1, "for row in 0..rows {");
                        self.line(indent + 2, &format!("if !w.has[{component}][row] {{ continue; }}"));
                        self.line(indent + 2, &format!("let mut s{slot} = Thing {{ id: w.ids[row], row }};"));
                    }
                    _ => {
                        self.line(indent + 1, "for each in items.iter() {");
                        self.line(indent + 2, "if !each.here(w) { continue; }");
                        self.line(indent + 2, &format!("let mut s{slot} = each.clone();"));
                    }
                }
                if near.is_some() {
                    self.line(indent + 2, &format!("let row = s{slot}.row;"));
                    self.line(indent + 2, &format!("if !w.has[{POSITION}][row] {{ continue; }}"));
                    self.line(indent + 2, "let (dx, dy) = (w.c0_x[row] - x, w.c0_y[row] - y);");
                    self.line(indent + 2, "if !(dx * dx + dy * dy < limit) { continue; }");
                }
                self.body(indent + 2, body);
                self.line(indent + 1, "}");
                self.line(indent, "}");
            }
            Stmt::ForRange { pos, slot, from, to, body } => {
                let (from, to) = (self.expr(from), self.expr(to));
                self.line(
                    indent,
                    &format!("for i in {{ let from = {from}; let to = {to}; range({}, from, to)? }} {{", at(*pos)),
                );
                self.line(indent + 1, &format!("let mut s{slot} = i as f32;"));
                self.body(indent + 1, body);
                self.line(indent, "}");
            }
            Stmt::Spawn(inits) => {
                self.line(indent, "{");
                let mut sets = vec![];
                for init in inits {
                    sets.push(format!("w.has[{}][row] = true;", init.component));
                    for (pos, field, value) in &init.fields {
                        let field = FieldAt { component: init.component, field: *field };
                        let (value, column) = (self.expr(value), self.column(field));
                        self.line(indent + 1, &format!("let {column} = {value};"));
                        let id = if let Default::Target(_) = self.default(field) { ".id" } else { "" };
                        if let Default::Whole(_) = self.default(field) {
                            let name = &self.rules.components[field.component].fields[field.field].name;
                            self.line(indent + 1, &format!("whole({}, {name:?}, {column})?;", at(*pos)));
                        }
                        sets.push(format!("w.{column}[row] = {column}{id};"));
                    }
                }
                self.line(indent + 1, "let row = w.push();");
                sets.iter().for_each(|set| self.line(indent + 1, set));
                self.line(indent, "}");
            }
            Stmt::Call(call) => {
                let call = self.expr(call);
                self.line(indent, &format!("let _ = {call};"));
            }
            Stmt::Return(value) => {
                let value = value.as_ref().map_or("()".into(), |v| self.expr(v));
                self.line(indent, &format!("return Ok({value});"));
            }
            Stmt::Break => self.line(indent, "break;"),
            Stmt::Continue => self.line(indent, "continue;"),
        }
    }

    fn truth(&mut self, e: &Expr) -> String {
        let value = self.expr(e);
        format!("{{ let value = {value}; value.truth(w) }}")
    }
    /// Each value gets a name before it is used, so that they are worked out in the order they are written.
    fn expr(&mut self, e: &Expr) -> String {
        match e {
            Expr::Value(value) => literal(value),
            Expr::Slot(slot) => format!("s{slot}.clone()"),
            Expr::Scene(i) => format!("w.thing({})", i + 1),
            Expr::List(kind, items) => {
                let items: Vec<String> = items.iter().map(|i| self.expr(i)).collect();
                format!("new_list::<{}>(vec![{}])", rust_type(kind), items.join(", "))
            }
            Expr::All(component) => format!("w.all({component})"),
            Expr::Field(pos, thing, field) => {
                let (thing, column) = (self.expr(thing), self.column(*field));
                let row = format!("let thing = {thing}; let row = w.at({}, thing, {})?;", at(*pos), field.component);
                match self.default(*field) {
                    Default::Target(_) => format!("{{ {row} w.thing(w.{column}[row]) }}"),
                    _ => format!("{{ {row} w.{column}[row].clone() }}"),
                }
            }
            Expr::Index(pos, list, index) => {
                let (list, index) = (self.expr(list), self.expr(index));
                format!("{{ let list = {list}; let index = {index}; item({}, &list, index)? }}", at(*pos))
            }
            Expr::Neg(inner) => format!("(-{})", self.expr(inner)),
            Expr::Not(inner) => format!("(!{})", self.truth(inner)),
            Expr::Binary(op, a, b) => {
                let logic = matches!(op.sign(), "&&" | "||");
                let (a, b) = if logic { (self.truth(a), self.truth(b)) } else { (self.expr(a), self.expr(b)) };
                format!("(({a}) {} ({b}))", op.sign())
            }
            Expr::Call(_, f, args) => {
                if !self.wanted.contains(f) {
                    self.wanted.push(*f);
                }
                let (lets, names) = self.args(args);
                format!("{{ {lets}f{f}(w{names})? }}")
            }
            Expr::Builtin(pos, name, args) => {
                let (lets, names) = self.args(args);
                let pos = at(*pos);
                let call = match name.as_str() {
                    "abs" | "floor" | "sqrt" => format!("a0.{name}()"),
                    "hypot" | "min" | "max" | "sign" | "sin" | "cos" => format!("{name}({})", &names[2..]),
                    "frame" => "w.frame as f32".into(),
                    "every" => format!("every({pos}, w.frame, a0)?"),
                    "random" => "w.random.between(a0, a1)".into(),
                    "pick" => format!("let items = living(w, &a0); pick({pos}, &mut w.random, &items)?"),
                    "count" => "a0.iter().filter(|i| i.here(w)).count() as f32".into(),
                    "destroy" => "w.destroy(a0)".into(),
                    "clear" => "a0.iter().for_each(|thing| w.destroy(*thing))".into(),
                    "held" | "pressed" => format!("w.{name}.contains(&*a0)"),
                    "overlap" | "add" | "set" | "show" | "stop" => format!("w.{name}({pos}{names})?"),
                    "play" => "()".into(),
                    "play_again" => "w.play_again()".into(),
                    _ => unreachable!("the checker knows every built-in function"),
                };
                format!("{{ {lets}{call} }}")
            }
        }
    }
    /// Names for the values of a call, as `let a0 = ...; let a1 = ...; ` and `, a0, a1`.
    fn args(&mut self, args: &[Expr]) -> (String, String) {
        let lets = args.iter().enumerate().map(|(i, a)| format!("let a{i} = {}; ", self.expr(a))).collect();
        (lets, (0..args.len()).map(|i| format!(", a{i}")).collect())
    }
}
