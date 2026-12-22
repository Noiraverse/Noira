//! Turns rules into a Rust module for a game that NoirEngine builds.
//!
//! The loops are the ones that `compile.rs` writes for a program of its own. Only the way to the fields is another:
//! they are in the engine's memory, and the rules work on them there.

use crate::ast::{Default, Op};
use crate::compile::{Compile, blank, column_type, lanes8, shared_fields, spawned, with_avx2};
use crate::rules::*;
use crate::{Error, Pos, fail};

/// The components of NoirEngine that are Rust types with these very fields, and the modules they are in. The rules
/// reach any other one by its name, which is much slower.
const PLAIN: [(&str, &[&str]); 7] = [
    (
        "noir_core::components",
        &[
            "Position",
            "Velocity",
            "Sprite",
            "Text",
            "Angle",
            "Layer",
            "Anchor",
            "Camera2d",
            "Lighting2d",
            "Image",
            "Animation",
        ],
    ),
    ("noir_core::ui", &["Button", "Slider", "List"]),
    ("noir_core::space", &["Transform", "Scale", "Camera3d", "Sun", "Post", "Skeleton", "Lod", "Orbit", "FirstPerson"]),
    ("noir_core::touch", &["TouchButton", "TouchPad"]),
    ("noir_core::attach", &["Parent"]),
    ("noir_core::levels", &["Keep"]),
    ("noir_physics::arcade", &["Bouncer", "Paddle", "Scorer", "Counter", "Again", "Clamp", "Seek"]),
];

/// Where a component's values are.
#[derive(Clone, PartialEq)]
pub enum Home {
    /// In a column for each field, which the game itself has.
    Columns,
    /// The same, but the engine lends them. Whole numbers are `u32`.
    Lent,
    /// In a column of the engine's, of this Rust type.
    Type(String),
    /// In the engine, by name.
    Engine,
}

/// The rules as a Rust module for a game that NoirEngine builds: `start`, `tick` and `late`, which each take the
/// engine's `World` and run every rule of that event. An error is a mistake in the rules, with its file and place.
/// What the rules changed until then stays changed.
///
/// `file` is what mistakes call the Noira file, such as `main.na`. `rules` must come from [`check_with`](crate::check_with) with NoirEngine's components. The module uses
/// `noir_core` and `noir_physics`.
pub fn compile_module(rules: &Rules, file: &str) -> Result<String, Error> {
    if known(&rules.known).iter().any(|at| at.component.max(at.field) == usize::MAX) {
        let needed = "Position, Velocity, Sprite, Text, Counter and Again";
        return fail(Pos { line: 1, col: 1 }, format!("rules for NoirEngine need its components {needed}."));
    }
    let home = |(i, name): (usize, &str)| match PLAIN.iter().find(|(_, names)| names.contains(&name)) {
        _ if i >= rules.engine => Home::Lent,
        Some((module, _)) => Home::Type(format!("{module}::{name}")),
        None => Home::Engine,
    };
    let homes = rules.components.iter().map(|c| c.name.as_str()).enumerate().map(home).collect();
    let mut c = Compile::new(rules, Some(homes));
    c.out = format!("{}{}\n// The rules.\n", include_str!("compiled.rs"), include_str!("inside.rs"));
    c.lent_world();
    c.rules();
    c.line(0, &format!("const FILE: &str = {file:?};"));
    let mut events = String::new();
    for (name, handlers) in [("start", &rules.start), ("tick", &rules.tick), ("late", &rules.late)] {
        if handlers.is_empty() {
            events += &format!("pub fn {name}(_: &mut noir_core::World) -> Result<(), String> {{\n    Ok(())\n}}\n");
            continue;
        }
        events += &format!(
            "pub fn {name}(engine: &mut noir_core::World) -> Result<(), String> {{
    #[cfg(target_arch = \"x86_64\")]
    if std::arch::is_x86_feature_detected!(\"avx2\") && std::arch::is_x86_feature_detected!(\"popcnt\") {{
        return unsafe {{ game8::{name}(engine) }};
    }}
    game::{name}(engine)
}}
"
        );
        let run = format!(
            "
pub fn {name}(engine: &mut Engine) -> Result<(), String> {{
    let mut w = World::begin(engine);
    let result = on_{name}(&mut w);
    w.end(engine, result)
}}"
        );
        c.line(0, &run);
    }
    let (shared, lanes, lanes8, game) = (include_str!("shared.rs"), include_str!("lanes.rs"), lanes8(), c.out);
    let game8 = with_avx2(&game);
    Ok(format!(
        "// Made by Noira from `{file}`. Change that file and build again; changes here are lost.
// `game8` is the same game as `game`, for processors that can take eight entities at a time.

{events}
mod shared {{
{shared}
use noir_core::libm;
}}
mod lanes {{
{lanes}
}}
#[cfg(target_arch = \"x86_64\")]
mod lanes8 {{
{lanes8}
}}
mod game {{
{game}
}}
#[cfg(target_arch = \"x86_64\")]
mod game8 {{
{game8}
}}
"
    ))
}

/// Every field that Noira's own functions use.
fn known(known: &Known) -> Vec<FieldAt> {
    let (a, b) = ([known.position, known.velocity, known.size].concat(), [known.counter, known.again].concat());
    [a, vec![known.text], b].concat()
}
/// The name of the engine's `FieldData` and `Column` for such a field.
fn data_name(default: &Default) -> &'static str {
    match default {
        Default::Number(_) => "Number",
        Default::Whole(_) => "Whole",
        Default::Bool(_) => "Bool",
        Default::Text(_) => "Text",
        Default::Color(_) => "Color",
        Default::Target(_) => "Target",
    }
}

/// Shows every line in here to `line` and every expression to `value`, those inside others too.
fn walk(body: &[Stmt], line: &mut dyn FnMut(&Stmt), value: &mut dyn FnMut(&Expr)) {
    for s in body {
        line(s);
        match s {
            Stmt::Let(_, e) | Stmt::SetSlot(_, _, e) | Stmt::Call(e) => walk_expr(e, value),
            Stmt::SetField { thing, value: new, .. } => {
                walk_expr(thing, value);
                walk_expr(new, value);
            }
            Stmt::If(arms, otherwise) => {
                for (condition, body) in arms {
                    walk_expr(condition, value);
                    walk(body, line, value);
                }
                walk(otherwise, line, value);
            }
            Stmt::ForEach { list, near, body, .. } => {
                walk_expr(list, value);
                if let Some(near) = near {
                    walk_expr(&near.thing, value);
                    walk_expr(&near.within, value);
                }
                walk(body, line, value);
            }
            Stmt::ForRange { from, to, body, .. } => {
                walk_expr(from, value);
                walk_expr(to, value);
                walk(body, line, value);
            }
            Stmt::Spawn(_, inits) => inits.iter().flat_map(|i| &i.fields).for_each(|f| walk_expr(&f.2, value)),
            Stmt::Return(e) => e.iter().for_each(|e| walk_expr(e, value)),
            Stmt::Break | Stmt::Continue => {}
        }
    }
}
fn walk_expr(e: &Expr, value: &mut dyn FnMut(&Expr)) {
    value(e);
    match e {
        Expr::Value(_) | Expr::Slot(_) | Expr::Scene(_) | Expr::All(_) => {}
        Expr::Field(_, e, _) | Expr::Neg(e) | Expr::Not(e) => walk_expr(e, value),
        Expr::Index(_, a, b) | Expr::Binary(_, a, b) => {
            walk_expr(a, value);
            walk_expr(b, value);
        }
        Expr::List(_, args) | Expr::Builtin(_, _, args) | Expr::Call(_, _, args) => {
            args.iter().for_each(|e| walk_expr(e, value));
        }
    }
}

/// The ways to a field.
impl Compile<'_> {
    pub fn home(&self, component: usize) -> Home {
        self.homes.as_ref().map_or(Home::Columns, |homes| homes[component].clone())
    }
    pub fn field_name(&self, at: FieldAt) -> &str {
        &self.rules.components[at.component].fields[at.field].name
    }
    /// The name of the `Vec` that a field is in, and the field of each item when the items are Rust structs.
    fn vec_and_field(&self, at: FieldAt) -> (String, Option<&str>) {
        match self.home(at.component) {
            Home::Type(_) => (format!("c{}", at.component), Some(self.field_name(at))),
            _ => (self.column(at), None),
        }
    }
    pub fn vec(&self, at: FieldAt) -> String {
        self.vec_and_field(at).0
    }
    fn is_angle(&self, at: FieldAt) -> bool {
        self.home(at.component) == Home::Type("noir_core::components::Angle".into())
    }
    /// Whether a loop can take this field for many entities at once.
    pub fn is_open(&self, at: FieldAt) -> bool {
        // An angle is kept in radians. Going to degrees and back would change those that no rule changes.
        self.home(at.component) != Home::Engine && !self.is_angle(at)
    }
    fn is_u32(&self, at: FieldAt) -> bool {
        matches!(self.default(at), Default::Whole(_)) && self.home(at.component) != Home::Columns
    }
    /// NoirEngine keeps a `Counter`'s numbers in a type of its own, so that they can go past 16,777,216.
    fn is_count(&self, at: FieldAt) -> bool {
        let [value, _, end_at, _] = self.rules.known.counter;
        (at == value || at == end_at) && matches!(self.home(at.component), Home::Type(_))
    }
    fn place(&self, at: FieldAt, vec: &str, row: &str) -> String {
        self.vec_and_field(at).1.map_or(format!("{vec}[{row}]"), |field| format!("{vec}[{row}].{field}"))
    }
    /// Code for what is in `row` of `vec`, as rules have it.
    pub fn item(&self, at: FieldAt, vec: &str, row: &str) -> String {
        if self.is_angle(at) {
            return format!("{vec}[{row}].0.to_degrees()");
        }
        let place = self.place(at, vec, row);
        match self.default(at) {
            Default::Whole(_) if self.is_u32(at) => format!("({place} as f32)"),
            _ if self.is_count(at) => format!("f32::from({place})"),
            Default::Target(_) => format!("Thing({place})"),
            Default::Text(_) if self.home(at.component) == Home::Lent => format!("{place}.clone()"),
            Default::Text(_) if self.homes.is_some() => format!("Text::from(&*{place})"),
            Default::Text(_) => format!("{place}.clone()"),
            _ => place,
        }
    }
    /// A line that sets it.
    fn set_item(&self, at: FieldAt, vec: &str, row: &str, value: &str) -> String {
        if self.is_angle(at) {
            return format!("{vec}[{row}].0 = f32::to_radians({value});");
        }
        let place = self.place(at, vec, row);
        match (self.default(at), self.home(at.component)) {
            (Default::Whole(_), _) if self.is_u32(at) => format!("{place} = {value} as u32;"),
            _ if self.is_count(at) => format!("{place} = f32::into({value});"),
            (Default::Target(_), _) => format!("{place} = {value}.0;"),
            (Default::Text(_), Home::Type(_)) => format!("str::clone_into(&{value}, &mut {place});"),
            _ => format!("{place} = {value};"),
        }
    }
    /// The field in `row`, in code where the game is called `world`.
    pub fn get(&self, at: FieldAt, world: &str, row: &str) -> String {
        if self.home(at.component) != Home::Engine {
            return self.item(at, &format!("{world}.{}", self.vec(at)), row);
        }
        let kind = match self.default(at) {
            Default::Number(_) | Default::Whole(_) => "number",
            Default::Bool(_) => "truth",
            Default::Text(_) => "text",
            Default::Color(_) => "color",
            Default::Target(_) => "target",
        };
        format!("{kind}({world}.field({}, {:?}, {row}))", at.component, self.field_name(at))
    }
    /// A line that sets it. `pos` is the place in the rules, as code.
    pub fn set(&self, pos: &str, at: FieldAt, world: &str, row: &str, value: &str) -> String {
        if self.home(at.component) != Home::Engine {
            return self.set_item(at, &format!("{world}.{}", self.vec(at)), row, value);
        }
        let (component, name, data) = (at.component, self.field_name(at), self.data(at, value));
        format!("{world}.set_field({pos}, {component}, {name:?}, {row}, {data})?;")
    }
    /// A value as the engine's `FieldData`.
    pub fn data(&self, at: FieldAt, value: &str) -> String {
        let value = match self.default(at) {
            Default::Whole(_) => format!("{value} as u32"),
            Default::Target(_) => format!("Entity::from_id({value}.0)"),
            _ => value.into(),
        };
        format!("FieldData::{}({value})", data_name(self.default(at)))
    }
    /// Code for the field in each of the rows that start at `row`.
    pub fn lanes(&self, at: FieldAt, vec: &str) -> String {
        let of = if self.is_bool(at) { "M" } else { "F" };
        if self.vec_and_field(at).1.is_none() && !self.is_u32(at) {
            return format!("{of}::load(&{vec}, row)");
        }
        crate::fast::gather(of, &self.item(at, vec, "row + i"))
    }
    /// A line that stores `name` in those rows.
    pub fn store(&self, at: FieldAt, vec: &str, name: &str) -> String {
        if self.vec_and_field(at).1.is_none() && !self.is_u32(at) {
            return format!("{name}.store({vec}, row);");
        }
        format!("let new = {name}.get(); for i in 0..LANES {{ {} }}", self.set_changed(at, vec, "row + i", "new[i]"))
    }
    /// A line that sets the field in one row, if it isn't that already.
    pub fn set_changed(&self, at: FieldAt, vec: &str, row: &str, value: &str) -> String {
        let set = self.set_item(at, vec, row, value);
        if self.is_u32(at) {
            // The engine can hold whole numbers that an `f32` can't. Those that no rule changed stay as they are.
            return format!("if {value} != {} {{ {set} }}", self.item(at, vec, row));
        }
        set
    }

    /// The components that the rules use, each marked.
    fn used(&self) -> Vec<bool> {
        let (rules, known) = (self.rules, &self.rules.known);
        let mut used = vec![false; rules.components.len()];
        for f in [&rules.start, &rules.tick, &rules.late, &rules.functions].into_iter().flatten() {
            let (mut lines, mut values) = (vec![], vec![]);
            walk(
                &f.body,
                &mut |s| match s {
                    Stmt::SetField { at, .. } => lines.push(at.component),
                    Stmt::ForEach { near: Some(_), .. } => lines.push(self.position()),
                    Stmt::Spawn(_, inits) => lines.extend(inits.iter().map(|i| i.component)),
                    _ => {}
                },
                &mut |e| match e {
                    Expr::Field(_, _, at) => values.push(at.component),
                    Expr::All(component) => values.push(*component),
                    Expr::Builtin(_, name, _) => {
                        let fields = match name.as_str() {
                            "overlap" => vec![known.position[0], known.size[0]],
                            "add" | "set" => vec![known.counter[0], known.text],
                            "show" => vec![known.text],
                            "stop" => vec![known.text, known.velocity[0]],
                            "play_again" => vec![known.again[0], known.text],
                            _ => vec![],
                        };
                        values.extend(fields.iter().map(|at| at.component));
                    }
                    _ => {}
                },
            );
            lines.into_iter().chain(values).for_each(|c| used[c] = true);
        }
        used
    }
    /// The same as `world` in `compile.rs`, for entities that the engine lends.
    // shortcut: every event takes all the components that any rule uses. Take only its own if many small events cost.
    fn lent_world(&mut self) {
        let rules = self.rules;
        let count = rules.components.len();
        let used = self.used();
        let mut searched = vec![false; count];
        for f in [&rules.start, &rules.tick, &rules.late, &rules.functions].into_iter().flatten() {
            spawned(&f.body, &mut vec![false; count], &mut searched);
            walk(&f.body, &mut |_| {}, &mut |e| match e {
                Expr::Scene(i) if !self.named.contains(i) => self.named.push(*i),
                _ => {}
            });
        }
        let known = known(&rules.known);
        // The lines of the struct, of its first value, and of what goes over all components.
        let [mut fields, mut empty, mut grow, mut look, mut take, mut put] = [const { String::new() }; 6];
        for (c, component) in rules.components.iter().enumerate() {
            let (name, home) = (&component.name, self.home(c));
            if used[c] {
                grow += &format!("        more(&mut self.has[{c}], rows / 64, || 0);\n");
            }
            match home {
                Home::Type(ty) if used[c] || known.iter().any(|at| at.component == c) => {
                    fields += &format!("    c{c}: Vec<{ty}>,\n");
                    empty += &format!("            c{c}: vec![],\n");
                    if used[c] {
                        grow +=
                            &format!("        more(&mut self.c{c}, rows, || {ty}::blank().expect(\"it has one\"));\n");
                        take += &format!(
                            "        let rows = self.engine.take_rows::<{ty}>();
        (self.has[{c}], self.c{c}) = (rows.has, rows.data);
"
                        );
                        put += &format!(
                            "        let (has, data) = (std::mem::take(&mut self.has[{c}]), std::mem::take(&mut self.c{c}));
        self.engine.put_rows(noir_core::storage::Rows {{ has, data }});
"
                        );
                    }
                }
                Home::Engine if used[c] => look += &format!("        self.look_for({c});\n"),
                Home::Lent if used[c] => {
                    take += &format!(
                        "        let i = self.engine.declared_place({name:?}).expect(\"the engine declares it\");
        let (has, columns) = self.engine.declared_mut()[i].take();
        let mut columns = columns.into_iter();
        self.has[{c}] = has;
"
                    );
                    let mut columns = String::new();
                    for field in 0..component.fields.len() {
                        let at = FieldAt { component: c, field };
                        let (column, default) = (self.column(at), self.default(at));
                        let (ty, zero) =
                            if self.is_u32(at) { ("u32", "0") } else { (column_type(default), blank(default)) };
                        fields += &format!("    {column}: Vec<{ty}>,\n");
                        empty += &format!("            {column}: vec![],\n");
                        grow += &format!("        more(&mut self.{column}, rows, || {zero});\n");
                        let data = data_name(default);
                        take += &format!(
                            "        let Some(Column::{data}(column)) = columns.next() else {{ unreachable!(\"declared like this\") }};
        self.{column} = column;
"
                        );
                        columns += &format!("Column::{data}(std::mem::take(&mut self.{column})), ");
                    }
                    put += &format!(
                        "        let i = self.engine.declared_place({name:?}).expect(\"it was there\");
        let columns = vec![{columns}];
        self.engine.declared_mut()[i].put((std::mem::take(&mut self.has[{c}]), columns));
"
                    );
                }
                _ => {}
            }
        }
        let names: Vec<&str> = self.named.iter().map(|i| rules.ids[*i].as_str()).collect();
        let n = names.len();
        let register = if look.is_empty() { "" } else { "\n        noir_physics::register(&mut registry);" };
        let (consts, access) = (self.consts(&used, &searched), self.access());
        let (shared, shared_empty) = shared_fields(count);
        self.out += &format!(
            "{consts}/// The scene's entities that the rules mean by their ids.
const NAMES: [&str; {n}] = {names:?};

pub struct World {{
    /// The engine while an event runs. Otherwise an empty one.
    engine: Engine,
    registry: Registry,
    /// Where each of `NAMES` was last, and who that is in this event.
    names: [Option<Entity>; {n}],
    things: [Thing; {n}],
    /// What was destroyed since the engine had the entities.
    destroyed: Vec<u64>,
    /// The mistake that needs a thing's name.
    lost: Cell<Option<(Pos, Thing, usize)>>,
{shared}{fields}}}

impl World {{
    fn new() -> World {{
        let mut registry = Registry::new();{register}
        World {{
            engine: Engine::new(0),
            registry,
            names: [None; {n}],
            things: [Thing(0); {n}],
            destroyed: vec![],
            lost: Cell::new(None),
{shared_empty}{empty}        }}
    }}
    /// Finds out who has the components that stay in the engine.
    fn look(&mut self) {{
{look}    }}
    fn take(&mut self) {{
{take}    }}
    fn put(&mut self) {{
{put}    }}
    /// Makes room for this many rows.
    fn grow(&mut self, rows: usize) {{
        fn more<T>(all: &mut Vec<T>, rows: usize, blank: impl FnMut() -> T) {{
            if all.len() < rows {{
                all.resize_with(rows, blank);
            }}
        }}
        let blank = self.blank.clone();
        more(&mut self.born, rows, || 0);
        more(&mut self.away, rows, || false);
{grow}    }}
}}
{access}"
        );
    }
}

/// What the runtime in `compiled.rs` has to know of the components.
impl Compile<'_> {
    pub fn consts(&self, used: &[bool], searched: &[bool]) -> String {
        let (known, count) = (&self.rules.known, used.len());
        let names: Vec<&str> = self.rules.components.iter().map(|c| c.name.as_str()).collect();
        let places = [
            ("POSITION", known.position[0]),
            ("VELOCITY", known.velocity[0]),
            ("SPRITE", known.size[0]),
            ("TEXT", known.text),
            ("COUNTER", known.counter[0]),
            ("AGAIN", known.again[0]),
        ];
        let places = places.map(|(name, at)| format!("const {name}: usize = {};\n", at.component)).concat();
        format!(
            "const COMPONENTS: [&str; {count}] = {names:?};
/// Whether anything can ever have each of them, as far as the rules care.
const USED: [bool; {count}] = {used:?};
/// Whether a rule looks for things nearby that have it.
const SEARCHED: [bool; {count}] = {searched:?};
{places}"
        )
    }
    /// How it reads and sets the fields that Noira's own functions use.
    pub fn access(&self) -> String {
        let known = &self.rules.known;
        let get = |at: FieldAt| self.get(at, "self", "row");
        let mut out = String::from("impl World {\n");
        let mut add = |head: &str, body: &str| out += &format!("    fn {head} {{\n        {body}\n    }}\n");
        add(
            "place(&self, row: usize) -> (f32, f32)",
            &format!("({}, {})", get(known.position[0]), get(known.position[1])),
        );
        add("size(&self, row: usize) -> (f32, f32)", &format!("({}, {})", get(known.size[0]), get(known.size[1])));
        let [x, y] = known.position.map(|at| self.lanes(at, &format!("self.{}", self.vec(at))));
        add("places(&self, row: usize) -> (F, F)", &format!("({x}, {y})"));
        let kind = |at: FieldAt| column_type(self.default(at));
        let ([value, label, end_at, end_text], [action, text, wait, ticks]) = (known.counter, known.again);
        let gets = [("value", value), ("label", label), ("end_at", end_at), ("end_text", end_text)];
        let again = [("again_action", action), ("again_text", text), ("again_wait", wait), ("again_ticks", ticks)];
        for (name, at) in gets.into_iter().chain(again) {
            // The two numbers of a counter are an `f64` here, also where they are kept as an `f32`.
            let (kind, get) = match name {
                "value" | "end_at" if self.is_count(at) => {
                    ("f64", format!("f64::from({})", self.place(at, &format!("self.{}", self.vec(at)), "row")))
                }
                "value" | "end_at" => ("f64", format!("f64::from({})", get(at))),
                _ => (kind(at), get(at)),
            };
            add(&format!("{name}(&self, row: usize) -> {kind}"), &get);
        }
        let set = if self.is_count(value) {
            format!("{} = f64::into(to);", self.place(value, &format!("self.{}", self.vec(value)), "row"))
        } else {
            self.set("", value, "self", "row", "(to as f32)")
        };
        add("set_value(&mut self, row: usize, to: f64)", &set);
        for (name, at) in [("text", known.text), ("again_ticks", ticks)] {
            let set = self.set("", at, "self", "row", "to");
            add(&format!("set_{name}(&mut self, row: usize, to: {})", kind(at)), &set);
        }
        let halt = known.velocity.map(|at| self.set("", at, "self", "row", "0.0")).concat();
        add("halt(&mut self)", &format!("for row in 0..self.ids.len() {{ {halt} }}"));
        // Loops need the first ones for every thing.
        out.replace("    fn place", "    #[inline(always)]\n    fn place") + "}\n"
    }
    /// The entity with this id in the scene.
    pub fn scene(&self, i: usize) -> String {
        let named = self.named.iter().position(|n| *n == i);
        named.map_or(format!("Thing({})", i + 1), |i| format!("w.things[{i}]"))
    }
    /// A field's old value with something done to it.
    pub fn changed(&self, at: FieldAt, op: Op) -> String {
        format!("{} {} value", self.get(at, "w", "row"), op.sign())
    }
}
