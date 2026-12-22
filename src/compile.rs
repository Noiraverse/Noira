//! Turns rules into a Rust program that plays the same game, to the last bit.
//!
//! Each field of each component is a column with a row for every entity. Rules become plain Rust loops over them.

use std::collections::HashMap;
use std::fmt::Write;

use crate::ast::{Default, Op};
use crate::engine::{CLAMP, MOVE};
use crate::fast::fast;
use crate::game::{Parts, scene_parts};
use crate::module::Home;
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

# A slower build for a faster game.
[profile.release]
lto = true
codegen-units = 1
panic = \"abort\"

# This game is a workspace of its own, also when its folder is inside another one.
[workspace]
"
    );
    let main = format!(
        "#![allow(warnings)]
mod game;
#[cfg(target_arch = \"x86_64\")]
mod game8;
mod lanes;
#[cfg(target_arch = \"x86_64\")]
mod lanes8;
mod shared;

fn main() -> std::process::ExitCode {{
    // Two versions of the same game. This one takes eight entities at a time, where the processor can.
    #[cfg(target_arch = \"x86_64\")]
    if std::arch::is_x86_feature_detected!(\"avx2\") && std::arch::is_x86_feature_detected!(\"popcnt\") {{
        return unsafe {{ game8::main_of_game({source:?}) }}.into();
    }}
    game::main_of_game({source:?}).into()
}}
"
    );
    let parts = scene_parts(rules, scene)?;
    let mut c = Compile::new(rules, None);
    c.out = format!(
        "// Made by `noira build` from a Noira file. Change that file and build again; changes here are lost.
//
{}{}
// The game itself.
",
        include_str!("compiled.rs"),
        include_str!("alone.rs")
    );
    c.world(scene, &parts);
    c.rules();
    let game = c.out;
    Ok(vec![
        ("Cargo.toml", manifest),
        ("src/main.rs", main),
        ("src/shared.rs", include_str!("shared.rs").into()),
        ("src/lanes.rs", include_str!("lanes.rs").into()),
        ("src/lanes8.rs", lanes8()),
        ("src/game8.rs", with_avx2(&game)),
        ("src/game.rs", game),
    ])
}

/// `lanes.rs` with other instructions.
pub fn lanes8() -> String {
    let shared = include_str!("lanes.rs").split("// The instructions.").next().unwrap_or_default();
    shared.to_string() + include_str!("lanes8.rs")
}

/// The same code, for processors with AVX2. Rust wants to be told so at every function.
pub fn with_avx2(game: &str) -> String {
    let mut out = String::new();
    // A trait's functions can't have it, nor what they call. They are small and get it from where they are used.
    let (mut in_trait, mut inside) = (false, false);
    for line in game.lines() {
        let code = line.trim_start();
        if !line.starts_with(' ') {
            in_trait = line.starts_with("trait ")
                || line.starts_with("impl Thing ")
                || line.starts_with("impl") && line.contains(" for ");
        }
        // Nor can those that always end up inside another one, and those that hardly ever run don't need it.
        if code == "#[inline(always)]" || code == "#[cold]" {
            inside = true;
        } else if code.starts_with("fn ") || code.starts_with("pub fn ") {
            if !in_trait && !inside {
                out += "#[target_feature(enable = \"avx2,popcnt\")]\n";
            }
            inside = false;
        }
        out += line;
        out.push('\n');
    }
    out.replace("super::lanes::", "super::lanes8::")
}

pub struct Compile<'a> {
    pub rules: &'a Rules,
    pub out: String,
    /// The functions called so far.
    wanted: Vec<usize>,
    /// What each name of the function at hand holds.
    pub kinds: Vec<Kind>,
    /// What `break` leaves in each loop around the line at hand. A fast loop is two loops in Rust.
    breaks: Vec<String>,
    /// The `near` loops that start from a batch: where each is in the file, which also names its batch, because loops
    /// after each other can have the same name for what they find. And the name of what it searches around.
    batched: HashMap<Pos, usize>,
    /// The names of things that are in the game for certain at the line at hand, with components they have. The row of
    /// name 3 is called `r3`.
    sure: HashMap<usize, Vec<usize>>,
    /// Where each component is, for rules that run inside NoirEngine.
    pub homes: Option<Vec<Home>>,
    /// The scene's entities that those rules mean by their ids.
    pub named: Vec<usize>,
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
pub fn column_type(default: &Default) -> &'static str {
    match default {
        Default::Number(_) | Default::Whole(_) => "f32",
        Default::Bool(_) => "bool",
        Default::Text(_) => "Text",
        Default::Color(_) => "Color",
        Default::Target(_) => "u64",
    }
}
/// Something to fill new rows of a column with.
pub fn blank(default: &Default) -> &'static str {
    match default {
        Default::Number(_) | Default::Whole(_) => "0.0",
        Default::Bool(_) => "false",
        Default::Text(_) => "blank.clone()",
        Default::Color(_) => "[0; 4]",
        Default::Target(_) => "0",
    }
}
/// A value as it is written in a column.
pub fn literal(value: &Value) -> String {
    match value {
        Value::Number(n) if !n.is_finite() => format!("f32::from_bits({})", n.to_bits()),
        Value::Number(n) => format!("({n:?}f32)"),
        Value::Bool(b) => format!("{b}"),
        Value::Text(t) => format!("Text::from({:?})", &**t),
        Value::Color(c) => format!("{c:?}"),
        Value::Thing(id) => format!("{id}u64"),
        Value::Nothing | Value::List(_) => unreachable!("fields and literals don't hold these"),
    }
}
/// When a loop does nothing but add the same whole number to a name each time: the name's slot and that number.
pub fn only_counts(body: &[Stmt]) -> Option<(usize, f32)> {
    match body {
        [Stmt::SetSlot(slot, Some(Op::Add), Expr::Value(Value::Number(step)))] if step.fract() == 0.0 => {
            Some((*slot, *step))
        }
        _ => None,
    }
}
/// Marks the components that something in here spawns, and those it looks for nearby.
pub fn spawned(body: &[Stmt], used: &mut [bool], searched: &mut [bool]) {
    for s in body {
        match s {
            Stmt::Spawn(_, inits) => inits.iter().for_each(|init| used[init.component] = true),
            Stmt::If(arms, otherwise) => {
                arms.iter().for_each(|(_, body)| spawned(body, used, searched));
                spawned(otherwise, used, searched);
            }
            Stmt::ForEach { list, near, body, .. } => {
                if let (Expr::All(component), Some(_)) = (list, near) {
                    searched[*component] = true;
                }
                spawned(body, used, searched);
            }
            Stmt::ForRange { body, .. } => spawned(body, used, searched),
            _ => {}
        }
    }
}
/// The fields that every compiled game's `World` has, and what they start as.
pub fn shared_fields(count: usize) -> (String, String) {
    let fields = format!(
        "    /// The entity in each row. Of a free row, the low half is 0 and the high half how often it was used.
    ids: Vec<u64>,
    /// The free rows. The next entity takes the last one.
    free: Vec<u32>,
    /// An empty text, to share.
    blank: Text,
    /// How many entities were ever added, and what that was when each row got the one it has.
    spawned: u64,
    born: Vec<u64>,
    /// Goes up whenever many things move. The grids from before that are no use any more.
    moves: u64,
    /// Goes up whenever a grid stops having everything where it is.
    stirs: u64,
    /// The rows that moved or were added since, if a search could find them, and whether each row is one of them.
    changed: Vec<u32>,
    /// Lists for `count_all` that are free to use again.
    counts: Vec<Vec<f32>>,
    /// How many times searches went through one of those.
    checked: usize,
    away: Vec<bool>,
    /// For each component, where the things with it are, when that was found out, and the rows to take out of it.
    grids: [Rc<Grid>; {count}],
    uses: [Use; {count}],
    forgotten: [Vec<u32>; {count}],
    /// Lists for `near` that are free to use again.
    spare: Vec<Vec<u32>>,
    /// For each component, a bit for each row, which says whether that has it.
    has: [Vec<u64>; {count}],
    /// For each component that rules search for, how often a thing with it moved.
    shifts: [u64; {count}],
    /// Whether anything moved, came or went.
    touched: bool,
"
    );
    let empty = format!(
        "            ids: vec![],
            free: vec![],
            blank: Text::from(\"\"),
            spawned: 0,
            born: vec![],
            moves: 1,
            stirs: 1,
            changed: vec![],
            counts: vec![],
            checked: 0,
            away: vec![],
            grids: std::array::from_fn(|_| Rc::default()),
            uses: [Use::default(); {count}],
            forgotten: [const {{ Vec::new() }}; {count}],
            spare: vec![],
            has: [const {{ Vec::new() }}; {count}],
            shifts: [0; {count}],
            touched: false,
"
    );
    (fields, empty)
}
fn destroys(s: &Stmt) -> bool {
    matches!(s, Stmt::Call(Expr::Builtin(_, name, _)) if name == "destroy" || name == "clear")
}
/// Whether a line in here gives this name another value.
fn sets(body: &[Stmt], slot: usize) -> bool {
    body.iter().any(|s| match s {
        Stmt::SetSlot(other, ..) => *other == slot,
        Stmt::If(arms, otherwise) => arms.iter().any(|(_, body)| sets(body, slot)) || sets(otherwise, slot),
        Stmt::ForEach { body, .. } | Stmt::ForRange { body, .. } => sets(body, slot),
        _ => false,
    })
}
/// The name of the batch for the `near` loop here.
fn batch(pos: Pos) -> String {
    format!("batch{}_{}", pos.line, pos.col)
}

fn at(pos: Pos) -> String {
    format!("pos({}, {})", pos.line, pos.col)
}

impl<'a> Compile<'a> {
    pub fn new(rules: &'a Rules, homes: Option<Vec<Home>>) -> Compile<'a> {
        Compile {
            rules,
            out: String::new(),
            wanted: vec![],
            kinds: vec![],
            breaks: vec![],
            batched: HashMap::new(),
            sure: HashMap::new(),
            homes,
            named: vec![],
        }
    }
    /// Every rule, and the functions they use.
    pub fn rules(&mut self) {
        let rules = self.rules;
        for (name, handlers) in [("on_start", &rules.start), ("on_tick", &rules.tick), ("on_late", &rules.late)] {
            // The braces keep each handler's names apart, but a `return` must end only its own handler.
            for (i, h) in handlers.iter().enumerate() {
                self.function(&format!("{name}{i}"), h);
            }
            let calls: String = (0..handlers.len()).map(|i| format!("    {name}{i}(w)?;\n")).collect();
            self.line(0, &format!("fn {name}(w: &mut World) -> Result<(), Error> {{\n{calls}    Ok(())\n}}"));
        }
        // Only what is called: a function nobody calls may have parameters whose type nothing tells.
        let mut next = 0;
        while let Some(&f) = self.wanted.get(next) {
            self.function(&format!("f{f}"), &rules.functions[f]);
            next += 1;
        }
    }
    /// The component `Position`.
    pub fn position(&self) -> usize {
        self.rules.known.position[0].component
    }

    pub fn line(&mut self, indent: usize, text: &str) {
        _ = writeln!(self.out, "{}{text}", "    ".repeat(indent));
    }
    pub fn column(&self, at: FieldAt) -> String {
        format!("c{}_{}", at.component, self.rules.components[at.component].fields[at.field].name)
    }
    pub fn default(&self, at: FieldAt) -> &Default {
        &self.rules.components[at.component].fields[at.field].default
    }
    /// What the field starts as.
    fn start(&self, at: FieldAt) -> String {
        match self.default(at) {
            Default::Text(text) if text.is_empty() => "w.blank.clone()".into(),
            Default::Target(_) => "Thing(0)".into(),
            default => literal(&starting_value(default)),
        }
    }
    pub fn is_bool(&self, at: FieldAt) -> bool {
        matches!(self.default(at), Default::Bool(_))
    }
    fn kind(&self, e: &Expr) -> Kind {
        let default = |default: &Default| match default {
            Default::Number(_) | Default::Whole(_) => Kind::Number,
            Default::Bool(_) => Kind::Bool,
            Default::Text(_) => Kind::Text,
            Default::Color(_) => Kind::Color,
            Default::Target(_) => Kind::Thing,
        };
        let item = |list: Kind| if let Kind::List(item) = list { *item } else { Kind::Nothing };
        match e {
            Expr::Value(Value::Bool(_)) | Expr::Not(_) => Kind::Bool,
            Expr::Value(Value::Text(_)) => Kind::Text,
            Expr::Value(Value::Color(_)) => Kind::Color,
            Expr::Value(_) | Expr::Neg(_) => Kind::Number,
            Expr::Slot(slot) => self.kinds[*slot].clone(),
            Expr::Scene(_) => Kind::Thing,
            Expr::List(item, _) => Kind::List(Box::new(item.clone())),
            Expr::All(_) => Kind::List(Box::new(Kind::Thing)),
            Expr::Field(_, _, at) => default(self.default(*at)),
            Expr::Index(_, list, _) => item(self.kind(list)),
            Expr::Binary(op, ..) => {
                if matches!(op.sign(), "+" | "-" | "*" | "/" | "%") {
                    Kind::Number
                } else {
                    Kind::Bool
                }
            }
            Expr::Call(_, f, _) => self.rules.functions[*f].gives.clone(),
            Expr::Builtin(_, name, args) => match name.as_str() {
                "every" | "held" | "pressed" | "overlap" | "play_again" => Kind::Bool,
                "pick" => item(self.kind(&args[0])),
                "destroy" | "clear" | "show" | "stop" | "play" => Kind::Nothing,
                _ => Kind::Number,
            },
        }
    }
    /// Whether a line like this can run in here, also through what it calls.
    pub fn can(&self, body: &[Stmt], what: &dyn Fn(&Stmt) -> bool) -> bool {
        let e = |e: &Expr| self.calls(e, what);
        body.iter().any(|s| {
            what(s)
                || match s {
                    Stmt::Let(_, value) | Stmt::SetSlot(_, _, value) | Stmt::Call(value) => e(value),
                    Stmt::SetField { thing, value, .. } => e(thing) || e(value),
                    Stmt::If(arms, otherwise) => {
                        arms.iter().any(|(c, body)| e(c) || self.can(body, what)) || self.can(otherwise, what)
                    }
                    Stmt::ForEach { list, near, body, .. } => {
                        let near = near.as_ref().is_some_and(|n| e(&n.thing) || e(&n.within));
                        near || e(list) || self.can(body, what)
                    }
                    Stmt::ForRange { from, to, body, .. } => e(from) || e(to) || self.can(body, what),
                    Stmt::Spawn(_, inits) => inits.iter().any(|i| i.fields.iter().any(|f| e(&f.2))),
                    Stmt::Return(value) => value.as_ref().is_some_and(e),
                    Stmt::Break | Stmt::Continue => false,
                }
        })
    }
    fn calls(&self, e: &Expr, what: &dyn Fn(&Stmt) -> bool) -> bool {
        let inside = |e: &Expr| self.calls(e, what);
        match e {
            Expr::Value(_) | Expr::Slot(_) | Expr::Scene(_) | Expr::All(_) => false,
            Expr::Field(_, inner, _) | Expr::Neg(inner) | Expr::Not(inner) => inside(inner),
            Expr::Index(_, a, b) | Expr::Binary(_, a, b) => inside(a) || inside(b),
            Expr::List(_, args) | Expr::Builtin(_, _, args) => args.iter().any(inside),
            Expr::Call(_, f, args) => args.iter().any(inside) || self.can(&self.rules.functions[*f].body, what),
        }
    }

    /// The columns, and what goes over all of them.
    fn world(&mut self, scene: &[SceneEntity], parts: &[Parts]) {
        let rules = self.rules;
        let (count, velocity) = (rules.components.len(), rules.known.velocity[0].component);
        let columns: Vec<(FieldAt, String)> = (0..count)
            .flat_map(|component| (0..rules.components[component].fields.len()).map(move |f| (component, f)))
            .map(|(component, field)| FieldAt { component, field })
            .map(|at| (at, self.column(at)))
            .collect();
        let each = |line: &dyn Fn(&FieldAt, &str) -> String| -> String {
            columns.iter().map(|(at, name)| line(at, name)).collect()
        };
        let mut used: Vec<bool> = (0..count).map(|c| parts.iter().any(|p| p[c].is_some())).collect();
        let bodies = [&rules.start, &rules.tick, &rules.late, &rules.functions].into_iter().flatten();
        let mut searched = vec![false; count];
        bodies.for_each(|f| spawned(&f.body, &mut used, &mut searched));
        // The engine gives a velocity to whatever it steers.
        used[velocity] |= used[MOVE];
        let ids: Vec<&str> = scene.iter().map(|e| e.id.as_str()).collect();
        let fields = each(&|at, name| format!("    {name}: Vec<{}>,\n", column_type(self.default(*at))));
        let empty = each(&|_, name| format!("            {name}: vec![],\n"));
        let grow = each(&|at, name| format!("        self.{name}.resize(rows, {});\n", blank(self.default(*at))));
        let mut hash = String::new();
        for component in 0..count {
            hash += &format!("        if bit(&self.has[{component}], row) {{\n            hash.number({component});\n");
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
                spawn += &format!("        mark(&mut w.has[{component}], row);\n");
                for (field, value) in values.iter().enumerate() {
                    let name = self.column(FieldAt { component, field });
                    spawn += &format!("        w.{name}[row] = {};\n", literal(value));
                }
            }
        }
        let (consts, access) = (self.consts(&used, &searched), self.access());
        let (shared, shared_empty) = shared_fields(count);
        let world = format!(
            "{consts}const MOVE: usize = {MOVE};
const CLAMP: usize = {CLAMP};
/// The scene's entities. Their numbers count from 1.
const SCENE: &[&str] = &{ids:?};

pub struct World {{
    frame: u32,
    random: Random,
    held: HashSet<String>,
    pressed: HashSet<String>,
{shared}{fields}}}

impl World {{
    pub fn new(seed: u64) -> World {{
        let mut w = World {{
            frame: 0,
            random: Random::new(seed),
            held: HashSet::new(),
            pressed: HashSet::new(),
{shared_empty}{empty}        }};
{spawn}        w
    }}
    /// Makes room for this many rows.
    fn grow(&mut self, rows: usize) {{
        let blank = self.blank.clone();
        self.born.resize(rows, 0);
        self.away.resize(rows, false);
        self.has.iter_mut().for_each(|has| has.resize(rows / 64, 0));
{grow}    }}
    fn hash_row(&self, row: usize, hash: &mut Hash) {{
{hash}    }}
}}
{access}"
        );
        self.out += &world;
    }

    fn function(&mut self, name: &str, f: &Function) {
        let params: String =
            f.params.iter().enumerate().map(|(i, kind)| format!(", mut s{i}: {}", rust_type(kind))).collect();
        self.line(0, &format!("\nfn {name}(w: &mut World{params}) -> Result<{}, Error> {{", rust_type(&f.gives)));
        self.kinds = vec![Kind::Nothing; f.slots];
        self.sure.clear();
        self.kinds[..f.params.len()].clone_from_slice(&f.params);
        self.body(1, &f.body);
        self.line(1, if f.gives == Kind::Nothing { "Ok(())" } else { "unreachable!()" });
        self.line(0, "}");
    }
    fn body(&mut self, indent: usize, body: &[Stmt]) {
        for s in body {
            self.stmt(indent, s);
            if self.can(std::slice::from_ref(s), &destroys) {
                self.sure.clear();
            }
        }
    }
    /// Forgets what the line at hand makes certain, when it isn't in every round of a loop.
    fn enter(&mut self, body: &[Stmt]) {
        if self.can(body, &destroys) {
            self.sure.clear();
        }
        self.sure.retain(|slot, _| !sets(body, *slot));
    }
    pub fn is_sure(&self, thing: &Expr, component: usize) -> bool {
        matches!(thing, Expr::Slot(slot) if self.sure.get(slot).is_some_and(|has| has.contains(&component)))
    }
    /// Code for the row of a thing that must have a component.
    fn row(&mut self, pos: Pos, thing: &Expr, component: usize) -> String {
        match thing {
            Expr::Slot(slot) if self.is_sure(thing, component) => format!("r{slot}"),
            _ => format!("{{ let thing = {}; w.at({}, thing, {component})? }}", self.expr(thing), at(pos)),
        }
    }
    fn stmt(&mut self, indent: usize, s: &Stmt) {
        match s {
            Stmt::Let(slot, value) => {
                self.kinds[*slot] = self.kind(value);
                let value = self.expr(value);
                self.line(indent, &format!("let mut s{slot} = {value};"));
            }
            Stmt::SetSlot(slot, op, value) => {
                let value = self.expr(value);
                self.sure.remove(slot);
                self.line(
                    indent,
                    &match op {
                        Some(op) => format!("s{slot} = s{slot} {} {value};", op.sign()),
                        None => format!("s{slot} = {value};"),
                    },
                );
            }
            Stmt::SetField { pos, thing, at: field, op, value } => {
                self.line(indent, "{");
                let row = match thing {
                    Expr::Slot(_) if self.is_sure(thing, field.component) => {
                        let row = format!("let row = {};", self.row(*pos, thing, field.component));
                        let value = self.expr(value);
                        self.line(indent + 1, &format!("let value = {value};"));
                        row
                    }
                    _ => {
                        let (thing, value) = (self.expr(thing), self.expr(value));
                        self.line(indent + 1, &format!("let thing = {thing};"));
                        self.line(indent + 1, &format!("let value = {value};"));
                        format!("let row = w.at({}, thing, {})?;", at(*pos), field.component)
                    }
                };
                if let Some(op) = op {
                    self.line(indent + 1, &row);
                    self.line(indent + 1, &format!("let value = {};", self.changed(*field, *op)));
                }
                if let Default::Whole(_) = self.default(*field) {
                    self.line(indent + 1, &format!("whole({}, {:?}, value)?;", at(*pos), self.field_name(*field)));
                }
                self.line(indent + 1, &row);
                self.line(indent + 1, &self.set(&at(*pos), *field, "w", "row", "value"));
                if field.component == self.position() {
                    self.line(indent + 1, "w.moved(row);");
                }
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
                let kind = self.kind(list);
                let Kind::List(item) = kind else { unreachable!("the checker lets only lists through") };
                self.kinds[*slot] = *item;
                self.line(indent, "{");
                // What is spawned on the way may take any row, and isn't visited.
                let spawn = |s: &Stmt| matches!(s, Stmt::Spawn(..));
                let spawns = self.can(body, &spawn)
                    || near.as_ref().is_some_and(|n| self.calls(&n.thing, &spawn) || self.calls(&n.within, &spawn));
                let all = if let Expr::All(component) = list { Some(*component) } else { None };
                match all {
                    Some(_) => {
                        self.line(indent + 1, "let rows = w.ids.len();");
                        if spawns {
                            self.line(indent + 1, "let started = w.spawned;");
                        }
                    }
                    None => {
                        let list = self.expr(list);
                        self.line(indent + 1, &format!("let items = {list};"));
                    }
                }
                if let Some(near) = near {
                    let (thing, within) = (self.expr(&near.thing), self.expr(&near.within));
                    self.line(indent + 1, &format!("let thing = {thing};"));
                    self.line(indent + 1, &format!("let within = {within};"));
                    let row = match &near.thing {
                        Expr::Slot(slot) if self.is_sure(&near.thing, self.position()) => format!("r{slot}"),
                        _ => format!("w.at({}, thing, POSITION)?", at(near.pos)),
                    };
                    let place = format!("{{ let row = {row}; w.place(row) }}");
                    let place = match self.batched.get(&near.pos) {
                        // What is still here is where it was.
                        Some(own) if self.sure.contains_key(own) => {
                            let batch = batch(near.pos);
                            format!(
                                "if {batch}.stirs == w.stirs {{ ({batch}.xs[i{own}], {batch}.ys[i{own}]) }} else {place}"
                            )
                        }
                        _ => place,
                    };
                    self.line(indent + 1, &format!("let ((x, y), limit) = ({place}, within * within);"));
                }
                // The checker makes sure that none of these move on the way, so the near ones can all be found first.
                let search = near.is_some() && all.is_some();
                if let (Some(component), true, Some((sum, step))) = (all, search && !spawns, only_counts(body)) {
                    self.line(indent + 1, &format!("let n = w.count_near({component}, x, y, within) as f32;"));
                    self.line(indent + 1, &format!("s{sum} = add_times(s{sum}, {step:?}, n);"));
                    self.line(indent, "}");
                    return;
                }
                self.enter(body);
                if let (Some(component), true) = (all, search && !spawns)
                    && crate::order::any_order(self, *slot, component, body)
                {
                    let head = match near.as_ref().and_then(|near| Some((near.pos, self.batched.get(&near.pos)?))) {
                        Some((pos, own)) => format!("w.each_from(&{}, i{own}, ", batch(pos)),
                        None => "w.each_near(".into(),
                    };
                    self.line(indent + 1, &format!("{head}{component}, x, y, within, |w, r{slot}| {{"));
                    self.sure.insert(*slot, vec![component, self.position()]);
                    self.line(indent + 2, &format!("let mut s{slot} = Thing(w.ids[r{slot}]);"));
                    self.body(indent + 2, body);
                    self.sure.remove(slot);
                    self.line(indent + 1, "});");
                    self.line(indent, "}");
                    return;
                }
                // Inside the engine, things can have components together that the checker never saw. Then one that is
                // searched for may move on the way.
                let position = self.position();
                let moves = |s: &Stmt| matches!(s, Stmt::SetField { at, .. } if at.component == position);
                let shifts = search && self.homes.is_some() && self.can(body, &moves);
                let fast = all.filter(|_| near.is_none()).and_then(|all| fast(self, *slot, all, body));
                let ahead = if all.is_some() && near.is_none() && fast.is_none() && !self.can(body, &moves) {
                    self.searches(*slot, body)
                } else {
                    vec![]
                };
                match all {
                    Some(component) => {
                        if shifts {
                            for line in [
                                &format!("let mut found = w.near({component}, x, y, within);"),
                                &format!("let (mut shifts, mut next, mut last) = (w.shifts[{component}], 0, None);"),
                                "loop {",
                                &format!("    if w.shifts[{component}] != shifts {{"),
                                &format!("        shifts = w.shifts[{component}];"),
                                &format!("        found = w.near({component}, x, y, within);"),
                                "        next = found.partition_point(|row| Some(*row) <= last);",
                                "    }",
                                "    let Some(&row) = found.get(next) else { break };",
                                "    (last, next) = (Some(row), next + 1);",
                                "    let row = row as usize;",
                            ] {
                                self.line(indent + 1, line);
                            }
                        } else if search {
                            self.line(indent + 1, &format!("let found = w.near({component}, x, y, within);"));
                            self.line(indent + 1, "for row in found.iter().map(|row| *row as usize) {");
                        } else if let Some(fast) = &fast {
                            self.fast_loop(indent + 1, fast, spawns);
                        } else if !ahead.is_empty() {
                            self.line(indent + 1, &format!("let list = w.list({component});"));
                            for (inner, ..) in &ahead {
                                self.line(indent + 1, &format!("let mut {} = Batch::default();", batch(*inner)));
                                self.batched.insert(*inner, *slot);
                            }
                            self.line(indent + 1, "for i in 0..list.len() {");
                            self.line(indent + 2, &format!("let (row, i{slot}) = (list[i] as usize, i % LANES);"));
                            self.line(indent + 2, &format!("if i{slot} == 0 {{"));
                            for (inner, component, within) in &ahead {
                                let name = batch(*inner);
                                self.line(indent + 3, &format!("{name} = w.batch({component}, {within}, &list[i..]);"));
                            }
                            self.line(indent + 2, "}");
                        } else {
                            self.line(indent + 1, "let mut from = 0;");
                            self.line(indent + 1, "loop {");
                            self.line(indent + 2, &format!("let row = next(&w.has[{component}], from, rows);"));
                            self.line(indent + 2, "if row == rows { break; }");
                            self.line(indent + 2, "from = row + 1;");
                        }
                        if search || fast.is_some() || !ahead.is_empty() {
                            self.line(indent + 2, &format!("if !bit(&w.has[{component}], row) {{ continue; }}"));
                        }
                        if spawns {
                            self.line(indent + 2, "if w.born[row] > started { continue; }");
                        }
                        self.line(indent + 2, &format!("let (r{slot}, mut s{slot}) = (row, Thing(w.ids[row]));"));
                        let mut has = vec![component];
                        has.extend(search.then_some(position));
                        self.sure.insert(*slot, has);
                    }
                    None => {
                        self.line(indent + 1, "for each in items.iter() {");
                        self.line(indent + 2, "if !each.here(w) { continue; }");
                        self.line(indent + 2, &format!("let mut s{slot} = each.clone();"));
                    }
                }
                if near.is_some() && !search {
                    self.line(indent + 2, &format!("let row = s{slot}.row();"));
                    self.line(indent + 2, "if !bit(&w.has[POSITION], row) { continue; }");
                    self.line(indent + 2, "let (dx, dy) = { let at = w.place(row); (at.0 - x, at.1 - y) };");
                    self.line(indent + 2, "if !(dx * dx + dy * dy < limit) { continue; }");
                }
                let label = if fast.is_some() { format!(" 'loop{}", self.breaks.len()) } else { String::new() };
                self.breaks.push(label);
                self.body(indent + 2, body);
                self.breaks.pop();
                self.sure.remove(slot);
                self.line(indent + 1, "}");
                if let Some(fast) = &fast {
                    self.line(indent + 1, "}");
                    for i in 0..fast.counts.len() {
                        self.line(indent + 1, &format!("if counts{i}.capacity() > 0 {{ w.counts.push(counts{i}); }}"));
                    }
                }
                ahead.iter().for_each(|(inner, ..)| _ = self.batched.remove(inner));
                // Keeps its room for the next search.
                if search {
                    self.line(indent + 1, "w.spare.push(found);");
                } else if !ahead.is_empty() {
                    self.line(indent + 1, "w.spare.push(list);");
                }
                self.line(indent, "}");
            }
            Stmt::ForRange { pos, slot, from, to, body } => {
                let (from, to) = (self.expr(from), self.expr(to));
                self.enter(body);
                self.line(
                    indent,
                    &format!("for i in {{ let from = {from}; let to = {to}; range({}, from, to)? }} {{", at(*pos)),
                );
                self.kinds[*slot] = Kind::Number;
                self.line(indent + 1, &format!("let mut s{slot} = i as f32;"));
                self.breaks.push(String::new());
                self.body(indent + 1, body);
                self.breaks.pop();
                self.line(indent, "}");
            }
            Stmt::Spawn(pos, inits) => {
                self.line(indent, "{");
                let mut sets = vec![];
                for init in inits {
                    let component = init.component;
                    let fields =
                        (0..self.rules.components[component].fields.len()).map(|field| FieldAt { component, field });
                    for (pos, field, value) in &init.fields {
                        let field = FieldAt { component, field: *field };
                        let (value, name) = (self.expr(value), self.column(field));
                        self.line(indent + 1, &format!("let {name} = {value};"));
                        if let Default::Whole(_) = self.default(field) {
                            let check = format!("whole({}, {:?}, {name})?;", at(*pos), self.field_name(field));
                            self.line(indent + 1, &check);
                        }
                    }
                    sets.push(format!("mark(&mut w.has[{component}], row);"));
                    let given = |field: FieldAt| init.fields.iter().any(|f| f.1 == field.field);
                    let value = |field| if given(field) { self.column(field) } else { self.start(field) };
                    if self.home(component) == Home::Engine {
                        let value = |f| format!("({:?}, {})", self.field_name(f), self.data(f, &value(f)));
                        let values: Vec<String> = fields.map(value).collect();
                        sets.push(format!("let values = [{}];", values.join(", ")));
                        sets.push(format!("w.insert({}, {component}, row, &values)?;", at(*pos)));
                    } else {
                        sets.extend(fields.map(|f| self.set(&at(*pos), f, "w", "row", &value(f))));
                    }
                }
                self.line(indent + 1, "let row = w.push();");
                sets.iter().for_each(|set| self.line(indent + 1, set));
                self.line(indent + 1, "w.moved(row);");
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
            Stmt::Break => {
                let label = self.breaks.last().cloned().unwrap_or_default();
                self.line(indent, &format!("break{label};"));
            }
            Stmt::Continue => self.line(indent, "continue;"),
        }
    }

    /// The loops in here that do something with each thing near `own`, no matter in which order: where they are in the
    /// file, the component of what they find, and how near.
    fn searches(&self, own: usize, body: &[Stmt]) -> Vec<(Pos, usize, String)> {
        let mut found = vec![];
        for s in body {
            match s {
                Stmt::SetSlot(slot, ..) if *slot == own => return vec![],
                Stmt::If(arms, otherwise) => {
                    arms.iter().for_each(|(_, body)| found.extend(self.searches(own, body)));
                    found.extend(self.searches(own, otherwise));
                }
                // shortcut: only for distances written as a number. Others could be worked out before the loop, if
                // nothing in it changes them.
                Stmt::ForEach {
                    slot,
                    list: Expr::All(component),
                    near: Some(Near { pos, thing: Expr::Slot(of), within: Expr::Value(within), .. }),
                    body,
                } if *of == own
                    && only_counts(body).is_none()
                    && crate::order::any_order(self, *slot, *component, body) =>
                {
                    found.push((*pos, *component, literal(within)));
                }
                _ => {}
            }
        }
        found
    }

    /// Starts a loop over the rows that takes four at a time where it can. What follows is for the other rows.
    fn fast_loop(&mut self, indent: usize, fast: &crate::fast::Fast, spawns: bool) {
        self.line(indent, "let mut next = 0;");
        if let Some(squares) = &fast.squares {
            self.line(indent, &format!("if let Some(grid) = {} {{", squares.grid));
            self.ready(indent + 1, fast);
            fast.slices.lines().for_each(|line| self.line(indent + 2, line));
            self.line(indent + 2, &format!("let span = grid.span({});", squares.within));
            self.line(indent + 2, "for at in (0..grid.rows.len()).step_by(LANES) {");
            squares.body.lines().for_each(|line| self.line(indent + 3, line));
            self.line(indent + 2, "}");
            self.line(indent + 2, "next = rows;");
            self.line(indent + 1, "}");
            self.line(indent, "}");
        }
        for (i, count) in fast.counts.iter().enumerate() {
            self.line(indent, &format!("let counts{i} = if next < rows {{ {count} }} else {{ vec![] }};"));
        }
        self.line(indent, &format!("'loop{}: while next < rows {{", self.breaks.len()));
        self.ready(indent + 1, fast);
        fast.slices.lines().for_each(|line| self.line(indent + 2, line));
        let old = "(w.spawned == started || w.born[next..next + LANES].iter().all(|born| *born <= started)) && ";
        let old = if spawns { old } else { "" };
        self.line(indent + 2, &format!("while next + LANES <= rows && {old}'fast: {{"));
        self.line(indent + 3, "let row = next;");
        fast.body.lines().for_each(|line| self.line(indent + 3, line));
        self.line(indent + 2, "} { next += LANES; }");
        if fast.moves {
            self.line(indent + 2, "w.all_moved();");
        }
        self.line(indent + 1, "}");
        self.line(indent + 1, "let some = next..rows.min(next + LANES);");
        self.line(indent + 1, "next += LANES;");
        self.line(indent + 1, "for row in some {");
    }

    /// Works out what is the same for the whole loop, and starts a block for when that went well.
    fn ready(&mut self, indent: usize, fast: &crate::fast::Fast) {
        self.line(indent, "let ready = 'ready: {");
        for (i, value) in fast.before.iter().enumerate() {
            self.line(indent + 1, &format!("let u{i} = {value};"));
        }
        let names: String = (0..fast.before.len()).map(|i| format!("u{i}, ")).collect();
        self.line(indent + 1, &format!("Some(({names}))"));
        self.line(indent, "};");
        self.line(indent, &format!("if let Some(({names})) = ready {{"));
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
            Expr::Scene(i) => self.scene(*i),
            Expr::List(kind, items) => {
                let items: Vec<String> = items.iter().map(|i| self.expr(i)).collect();
                format!("new_list::<{}>(vec![{}])", rust_type(kind), items.join(", "))
            }
            Expr::All(component) => format!("w.all({component})"),
            Expr::Field(pos, thing, field) => {
                let (row, get) = (self.row(*pos, thing, field.component), self.get(*field, "w", "row"));
                format!("{{ let row = {row}; {get} }}")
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
                    "frame" => "w.frame() as f32".into(),
                    "every" => format!("every({pos}, w.frame(), a0)?"),
                    "random" => "w.between(a0, a1)".into(),
                    "pick" => {
                        format!("let items = living(w, &a0); some({pos}, &items)?; items[w.below(items.len())].clone()")
                    }
                    "count" => "a0.iter().filter(|i| i.here(w)).count() as f32".into(),
                    "destroy" => "w.destroy(a0)".into(),
                    "clear" => "a0.iter().for_each(|thing| w.destroy(*thing))".into(),
                    "held" | "pressed" => format!("w.{name}(&a0)"),
                    "overlap" | "add" | "set" | "show" | "stop" => format!("w.{name}({pos}{names})?"),
                    "play" => "w.play(&a0, a1)".into(),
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
