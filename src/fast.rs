//! Finds the loops that can run for four entities at a time, and writes them that way.
//!
//! Such a loop changes only fields of the entity it is at, and doesn't read those fields from any other entity.
//! So its rounds can't affect each other. Both sides of an `if` are worked out, and each entity keeps its own.
//! Nothing is stored until a group of four is done. When one of the four would stop the game with a mistake,
//! the group is left as it was and the plain loop does it again, which then reports the mistake.
//!
//! The plain loop also takes over when one of the four gets to a line inside an `if` that can't run this way,
//! such as `destroy(shot)`. Everything the fast loop knows is read again after that.

use std::collections::HashMap;
use std::fmt::Write;

use crate::ast::{Default, Op};
use crate::compile::{Compile, literal, only_counts};
use crate::rules::*;

/// The parts of a fast loop.
pub struct Fast {
    /// Values that are the same for every entity, worked out once before the loop.
    pub before: Vec<String>,
    /// How many things are near each entity, found once before the loop.
    pub counts: Vec<String>,
    /// The columns it uses.
    pub slices: String,
    /// For the four entities that start at `row`. Leaves the block `'fast` with `false` to give up on them.
    pub body: String,
    /// Whether it changes where things are.
    pub moves: bool,
    /// Another way through the whole loop, when it can go in any order.
    pub squares: Option<Squares>,
}

/// A loop that goes through a grid from square to square. A search for each thing then needs what the last one did.
pub struct Squares {
    /// Code that gives the grid, or `None` when the loop has to go through the rows.
    pub grid: String,
    /// How far the search in it goes.
    pub within: String,
    /// For the entities from `at` on in the grid.
    pub body: String,
}

/// An entity that a rule in the loop can mean.
#[derive(Clone)]
enum Who {
    /// The one the loop is at.
    Own,
    /// The one this target of it refers to.
    Target(FieldAt),
    /// The same one for the whole loop, as Rust code.
    Outer(String),
}

struct Lanes<'a> {
    compile: &'a Compile<'a>,
    /// The names made in the loop, and what they are.
    things: HashMap<usize, Who>,
    values: HashMap<usize, Kind>,
    /// The fields of its own entity that it uses, and those it changes.
    fields: Vec<FieldAt>,
    written: Vec<FieldAt>,
    targets: Vec<FieldAt>,
    /// The fields it reads from targets, and which components of which targets those are in.
    gathered: Vec<FieldAt>,
    reached: Vec<(FieldAt, usize)>,
    before: Vec<String>,
    counts: Vec<(usize, String)>,
    /// What the loop goes over, and whether everything stays where it is on the way.
    component: usize,
    still: bool,
    /// How many `if`s the line at hand is inside.
    ifs: usize,
    masks: usize,
    out: String,
}

/// `None` when the loop has to go one by one.
pub fn fast(compile: &Compile, own: usize, component: usize, body: &[Stmt]) -> Option<Fast> {
    let position = compile.position();
    let mut written = vec![];
    writes(body, &mut written);
    let mut l = Lanes {
        compile,
        things: HashMap::from([(own, Who::Own)]),
        values: HashMap::new(),
        fields: vec![],
        written,
        targets: vec![],
        gathered: vec![],
        reached: vec![],
        before: vec![],
        counts: vec![],
        component,
        still: !compile.can(body, &|s| disturbs(s, position)),
        ifs: 0,
        masks: 0,
        out: String::new(),
    };
    l.body(body, "on")?;

    // The columns as plain slices, so that Rust sees they don't overlap.
    let mut slices = String::new();
    let mut start = format!("let these = lane_bits(has{component}, row);\nif these == 0 {{ break 'fast true; }}\n");
    let mut needed: Vec<usize> = l.fields.iter().chain(&l.targets).map(|f| f.component).collect();
    needed.sort_unstable();
    needed.dedup();
    for c in needed.iter().filter(|c| **c != component) {
        _ = writeln!(start, "if these & !lane_bits(has{c}, row) != 0 {{ break 'fast false; }}");
    }
    start += "let on = M::of(these);\n";
    needed.push(component);
    needed.extend(l.reached.iter().map(|r| r.1));
    needed.sort_unstable();
    needed.dedup();
    for c in needed {
        _ = writeln!(slices, "let has{c} = &w.has[{c}][..];");
    }
    if continues(body) {
        start += "let mut go = on;\n";
    }
    let squares = squares(&l, body);
    let (mut end, mut changed) = (String::new(), vec![]);
    for f in &l.fields {
        let (name, vec) = (compile.column(*f), compile.vec(*f));
        _ = writeln!(start, "let mut {name} = {};", compile.lanes(*f, &format!("all_{vec}")));
        if l.written.contains(f) {
            _ = writeln!(end, "{}", compile.store(*f, &format!("all_{vec}"), &name));
            changed.push(vec);
        }
    }
    let mut read = l.gathered.clone();
    l.fields.iter().filter(|f| !l.written.contains(f)).chain(&l.targets).for_each(|f| add(&mut read, *f));
    // Several fields can be in one of these.
    let mut read: Vec<String> = read.iter().map(|f| compile.vec(*f)).chain(changed.iter().cloned()).collect();
    read.sort_unstable();
    read.dedup();
    for vec in read {
        let of = if changed.contains(&vec) { "&mut " } else { "&" };
        _ = writeln!(slices, "let all_{vec} = {of}w.{vec}[..rows];");
    }
    for f in &l.targets {
        let name = compile.column(*f);
        _ = writeln!(start, "let ({name}, {name}_here) = targets(ids, all_{name}, row);");
    }
    for (target, component) in &l.reached {
        let name = compile.column(*target);
        _ = writeln!(
            start,
            "let {name}_{component} = if covered{component} {{ {name}_here }} else {{ {name}_here.and(bits_of(has{component}, {name})) }};"
        );
    }
    if !l.targets.is_empty() {
        slices += "let ids = &w.ids[..rows];\n";
        let mut reached: Vec<usize> = l.reached.iter().map(|r| r.1).collect();
        reached.sort_unstable();
        reached.dedup();
        for c in reached {
            _ = writeln!(slices, "let covered{c} = covered(has{c}, rows, w.free.len());");
        }
    }
    for i in 0..l.counts.len() {
        _ = writeln!(start, "let near{i} = F::load(&counts{i}, row);");
    }
    let count = |(component, within): &(usize, String)| format!("w.count_all({}, {component}, {within})", l.component);
    let counts = l.counts.iter().map(count).collect();
    let moves = l.written.iter().any(|f| f.component == position);
    Some(Fast { before: l.before, counts, slices, body: start + &l.out + &end + "true\n", moves, squares })
}

/// Code for `item` of each `i`.
pub fn gather(of: &str, item: &str) -> String {
    let zero = if of == "M" { "false" } else { "0.0" };
    format!("{{ let mut all = [{zero}; LANES]; for i in 0..LANES {{ all[i] = {item}; }} {of}::new(all) }}")
}
fn squares(l: &Lanes, body: &[Stmt]) -> Option<Squares> {
    let compile = l.compile;
    // A mistake must be the first one in the order of the rows, so nothing in here may make one.
    let ([(component, within)], []) = (&l.counts[..], &l.targets[..]) else { return None };
    if *component != l.component || l.out.contains("break 'fast") {
        return None;
    }
    let mut others: Vec<usize> = l.fields.iter().map(|f| f.component).filter(|c| c != component).collect();
    others.sort_unstable();
    others.dedup();
    let mut code = String::from(
        "let some = LANES.min(grid.rows.len() - at);
// The last ones may be fewer. Then one of them is worked out more than once.
let mut each = [0; LANES];
for i in 0..LANES { each[i] = grid.rows[at + i.min(some - 1)] as usize; }
let on = M::all(true);
",
    );
    _ = writeln!(
        code,
        "let near0 = if span == 3 {{ grid.counts::<3>(at, {within}, 3) }} else {{ grid.counts::<0>(at, {within}, span) }};"
    );
    if continues(body) {
        code += "let mut go = on;\n";
    }
    let mut end = String::new();
    for f in &l.fields {
        let (name, vec) = (compile.column(*f), format!("all_{}", compile.vec(*f)));
        let of = if compile.is_bool(*f) { "M" } else { "F" };
        let load = match compile.rules.known.position.iter().position(|at| at == f) {
            Some(0) => "F::load(&grid.xs, at)".into(),
            Some(_) => "F::load(&grid.ys, at)".into(),
            None if sets_first(body, *f) == Some(true) => {
                format!("{of}::all({})", if of == "M" { "false" } else { "0.0" })
            }
            None => gather(of, &compile.item(*f, &vec, "each[i]")),
        };
        _ = writeln!(code, "let mut {name} = {load};");
        if l.written.contains(f) {
            let set = compile.set_changed(*f, &vec, "each[i]", "new[i]");
            _ = writeln!(end, "let new = {name}.get(); for i in 0..some {{ {set} }}");
        }
    }
    Some(Squares {
        grid: format!("w.in_squares({component}, {within}, &{others:?})"),
        within: within.clone(),
        body: code + &l.out + &end,
    })
}

/// Whether this sets a field of its own entity in any case, before anything reads it. `None` when it does neither.
fn sets_first(body: &[Stmt], field: FieldAt) -> Option<bool> {
    let clean = |e: &Expr| if reads(e, field) { Some(false) } else { None };
    body.iter().find_map(|s| match s {
        Stmt::Let(_, value) | Stmt::SetSlot(_, _, value) => clean(value),
        Stmt::SetField { at, op, value, .. } if *at == field => Some(op.is_none() && !reads(value, field)),
        Stmt::SetField { value, .. } => clean(value),
        Stmt::If(arms, otherwise) => {
            if arms.iter().any(|(condition, _)| reads(condition, field)) {
                return Some(false);
            }
            let ways: Vec<_> = arms.iter().map(|arm| &arm.1).chain([otherwise]).map(|b| sets_first(b, field)).collect();
            match ways.iter().filter(|way| **way == Some(true)).count() {
                0 if !ways.contains(&Some(false)) => None,
                n => Some(n == ways.len()),
            }
        }
        Stmt::ForEach { .. } => None,
        _ => Some(false),
    })
}
fn reads(e: &Expr, field: FieldAt) -> bool {
    match e {
        Expr::Value(_) | Expr::Slot(_) | Expr::Scene(_) | Expr::All(_) => false,
        Expr::Field(_, inner, at) => *at == field || reads(inner, field),
        Expr::Neg(inner) | Expr::Not(inner) => reads(inner, field),
        Expr::Index(_, a, b) | Expr::Binary(_, a, b) => reads(a, field) || reads(b, field),
        Expr::List(_, args) | Expr::Builtin(_, _, args) | Expr::Call(_, _, args) => {
            args.iter().any(|a| reads(a, field))
        }
    }
}

/// Whether this can change what is near something.
fn disturbs(s: &Stmt, position: usize) -> bool {
    match s {
        Stmt::Spawn(..) => true,
        Stmt::SetField { at, .. } => at.component == position,
        Stmt::Call(Expr::Builtin(_, name, _)) => ["destroy", "clear", "play_again"].contains(&name.as_str()),
        _ => false,
    }
}
/// Every field that is set in here.
fn writes(body: &[Stmt], into: &mut Vec<FieldAt>) {
    for s in body {
        match s {
            Stmt::SetField { at, .. } => into.push(*at),
            Stmt::If(arms, otherwise) => {
                arms.iter().for_each(|(_, body)| writes(body, into));
                writes(otherwise, into);
            }
            _ => {}
        }
    }
}
fn continues(body: &[Stmt]) -> bool {
    body.iter().any(|s| match s {
        Stmt::Continue => true,
        Stmt::If(arms, otherwise) => arms.iter().any(|(_, body)| continues(body)) || continues(otherwise),
        _ => false,
    })
}
fn add(list: &mut Vec<FieldAt>, at: FieldAt) {
    if !list.contains(&at) {
        list.push(at);
    }
}

impl Lanes<'_> {
    fn mask(&mut self, code: &str) -> String {
        self.masks += 1;
        _ = writeln!(self.out, "let m{} = {code};", self.masks);
        format!("m{}", self.masks)
    }
    /// The name of a value that is worked out before the loop. `code` may leave the block `'ready` with `None`.
    fn once(&mut self, code: String) -> String {
        let at = self.before.iter().position(|b| *b == code).unwrap_or_else(|| {
            self.before.push(code);
            self.before.len() - 1
        });
        format!("u{at}")
    }

    /// `mask` names the entities that get here.
    fn body(&mut self, body: &[Stmt], mask: &str) -> Option<()> {
        let mut mask = mask.to_string();
        for (i, s) in body.iter().enumerate() {
            let written = self.out.len();
            if self.stmt(s, &mask).is_none() {
                // shortcut: a branch that most entities take makes this slower than the plain loop alone. Count how
                // often it happens if a game shows that.
                if self.ifs == 0 {
                    return None;
                }
                self.out.truncate(written);
                _ = writeln!(self.out, "if !{mask}.none() {{ break 'fast false; }}");
                return Some(());
            }
            if i + 1 < body.len() && continues(std::slice::from_ref(s)) {
                mask = self.mask(&format!("{mask}.and(go)"));
            }
        }
        Some(())
    }
    fn stmt(&mut self, s: &Stmt, mask: &str) -> Option<()> {
        match s {
            Stmt::Let(slot, value) => {
                if let Some(who) = self.who(value) {
                    self.things.insert(*slot, who);
                    self.values.remove(slot);
                    return Some(());
                }
                let (value, kind) = self.value(value, mask)?;
                _ = writeln!(self.out, "let mut s{slot} = {value};");
                self.things.remove(slot);
                self.values.insert(*slot, kind);
            }
            Stmt::SetSlot(slot, op, value) => {
                // A name from outside the loop carries something from one round to the next.
                let kind = self.values.get(slot)?.clone();
                let (value, _) = self.value(value, mask)?;
                let name = format!("s{slot}");
                let value = op.map_or(value.clone(), |op| binary(op, &name, &value));
                _ = writeln!(self.out, "{name} = {};", choose(&kind, mask, &value, &name));
            }
            Stmt::SetField { thing, at, op, value, .. } => {
                let Some(Who::Own) = self.who(thing) else { return None };
                let kind = match self.compile.default(*at) {
                    Default::Number(_) | Default::Whole(_) => Kind::Number,
                    Default::Bool(_) => Kind::Bool,
                    _ => return None,
                };
                if !self.compile.is_open(*at) {
                    return None;
                }
                let (value, _) = self.value(value, mask)?;
                add(&mut self.fields, *at);
                let name = self.compile.column(*at);
                let value = op.map_or(value.clone(), |op| binary(op, &name, &value));
                _ = writeln!(self.out, "{name} = {};", choose(&kind, mask, &value, &name));
                if let Default::Whole(_) = self.compile.default(*at) {
                    _ = writeln!(self.out, "if !all_whole({name}, {mask}) {{ break 'fast false; }}");
                }
            }
            Stmt::If(arms, otherwise) => {
                let mut rest = mask.to_string();
                for (condition, body) in arms {
                    let condition = self.truth(condition, &rest)?;
                    self.ifs += 1;
                    let holds = self.mask(&condition);
                    let here = self.mask(&format!("{rest}.and({holds})"));
                    self.out += "{\n";
                    // Inside an `if` this always finds a way.
                    _ = self.body(body, &here);
                    self.ifs -= 1;
                    self.out += "}\n";
                    rest = self.mask(&format!("{rest}.but({holds})"));
                }
                self.out += "{\n";
                self.ifs += 1;
                _ = self.body(otherwise, &rest);
                self.ifs -= 1;
                self.out += "}\n";
            }
            Stmt::ForEach { list: Expr::All(component), near: Some(near), body, .. } => {
                // Inside an `if`, counting for everything could be a waste.
                let (slot, step) = only_counts(body)?;
                let (true, 0, Who::Own) = (self.still, self.ifs, self.who(&near.thing)?) else { return None };
                let within = match &near.within {
                    Expr::Value(value) => literal(value),
                    Expr::Slot(slot) if !self.values.contains_key(slot) => format!("s{slot}"),
                    _ => return None,
                };
                if self.values.get(&slot) != Some(&Kind::Number) {
                    return None;
                }
                // The plain loop reports a thing that is nowhere.
                add(&mut self.fields, self.compile.rules.known.position[0]);
                let times = format!("near{}", self.counts.len());
                self.counts.push((*component, within));
                _ = writeln!(self.out, "s{slot} = {mask}.pick(add_counts(s{slot}, {step:?}, {times}), s{slot});");
            }
            Stmt::Continue => _ = writeln!(self.out, "go = go.but({mask});"),
            _ => return None,
        }
        Some(())
    }

    fn who(&self, e: &Expr) -> Option<Who> {
        match e {
            Expr::Slot(slot) => match self.things.get(slot) {
                Some(who) => Some(who.clone()),
                None if self.values.contains_key(slot) => None,
                None => (self.compile.kinds[*slot] == Kind::Thing).then(|| Who::Outer(format!("s{slot}"))),
            },
            Expr::Scene(i) => Some(Who::Outer(self.compile.scene(*i))),
            Expr::Field(_, thing, at) if matches!(self.compile.default(*at), Default::Target(_)) => {
                let own = matches!(self.who(thing)?, Who::Own) && !self.written.contains(at);
                own.then_some(Who::Target(*at))
            }
            _ => None,
        }
    }
    fn truth(&mut self, e: &Expr, mask: &str) -> Option<String> {
        match self.who(e) {
            Some(Who::Own) => Some("M::all(true)".into()),
            Some(Who::Target(at)) => {
                add(&mut self.targets, at);
                Some(format!("{}_here", self.compile.column(at)))
            }
            Some(Who::Outer(code)) => Some(self.once(format!("M::all({code}.here(w))"))),
            None => self.value(e, mask).filter(|v| v.1 == Kind::Bool).map(|v| v.0),
        }
    }
    fn number(&mut self, e: &Expr, mask: &str) -> Option<String> {
        self.value(e, mask).filter(|v| v.1 == Kind::Number).map(|v| v.0)
    }
    /// Rust code for four numbers or four yes-or-nos.
    fn value(&mut self, e: &Expr, mask: &str) -> Option<(String, Kind)> {
        Some(match e {
            Expr::Value(value @ Value::Number(_)) => (format!("F::all({})", literal(value)), Kind::Number),
            Expr::Value(Value::Bool(b)) => (format!("M::all({b})"), Kind::Bool),
            Expr::Slot(slot) => match self.values.get(slot) {
                Some(kind) => (format!("s{slot}"), kind.clone()),
                None if self.things.contains_key(slot) => return None,
                None => match self.compile.kinds[*slot] {
                    Kind::Number => (self.once(format!("F::all(s{slot})")), Kind::Number),
                    Kind::Bool => (self.once(format!("M::all(s{slot})")), Kind::Bool),
                    _ => return None,
                },
            },
            Expr::Field(_, thing, at) => {
                let name = self.compile.column(*at);
                let kind = match self.compile.default(*at) {
                    Default::Number(_) | Default::Whole(_) => Kind::Number,
                    Default::Bool(_) => Kind::Bool,
                    _ => return None,
                };
                let who = self.who(thing)?;
                if !self.compile.is_open(*at) {
                    return None;
                }
                if let Who::Own = who {
                    add(&mut self.fields, *at);
                    return Some((name, kind));
                }
                // An earlier round may have changed it, or a later one may be about to.
                if self.written.contains(at) || kind == Kind::Bool {
                    return None;
                }
                let component = at.component;
                let code = match who {
                    Who::Target(target) => {
                        add(&mut self.targets, target);
                        add(&mut self.gathered, *at);
                        if !self.reached.contains(&(target, component)) {
                            self.reached.push((target, component));
                        }
                        let rows = self.compile.column(target);
                        let item = self.compile.item(*at, &format!("all_{}", self.compile.vec(*at)), &format!("{rows}[i]"));
                        format!(
                            "{{ if !{mask}.but({rows}_{component}).none() {{ break 'fast false; }} {} }}", gather("F", &item)
                        )
                    }
                    Who::Outer(thing) => self.once(format!(
                        "{{ let thing = {thing}; let row = thing.row(); if !thing.here(w) || !bit(&w.has[{component}], row) {{ break 'ready None; }} F::all({}) }}",
                        self.compile.get(*at, "w", "row")
                    )),
                    Who::Own => unreachable!("returned above"),
                };
                (code, kind)
            }
            Expr::Neg(inner) => (format!("(-{})", self.number(inner, mask)?), Kind::Number),
            Expr::Not(inner) => (format!("{}.not()", self.truth(inner, mask)?), Kind::Bool),
            Expr::Binary(op @ (Op::And | Op::Or), a, b) => {
                // The right side counts only for entities that the left side leaves open.
                let a = self.truth(a, mask)?;
                let a = self.mask(&a);
                let (open, join) = if *op == Op::And { ("and", "and") } else { ("but", "or") };
                let open = self.mask(&format!("{mask}.{open}({a})"));
                let b = self.truth(b, &open)?;
                (format!("{a}.{join}({b})"), Kind::Bool)
            }
            Expr::Binary(op, a, b) => {
                let ((a, kind), (b, _)) = (self.value(a, mask)?, self.value(b, mask)?);
                if kind == Kind::Bool {
                    let not = if *op == Op::Ne { ".not()" } else { "" };
                    return Some((format!("{a}.same({b}){not}"), Kind::Bool));
                }
                let math = matches!(op, Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Rem);
                (binary(*op, &a, &b), if math { Kind::Number } else { Kind::Bool })
            }
            Expr::Builtin(_, name, args) => {
                let args = args.iter().map(|a| self.number(a, mask)).collect::<Option<Vec<_>>>()?;
                let code = match name.as_str() {
                    "abs" | "floor" | "sqrt" | "sin" | "cos" | "sign" => format!("{}.{name}()", args[0]),
                    "hypot" | "min" | "max" => format!("{}.{name}({})", args[0], args[1]),
                    "frame" => self.once("F::all(w.frame() as f32)".into()),
                    _ => return None,
                };
                (code, Kind::Number)
            }
            _ => return None,
        })
    }
}

fn choose(kind: &Kind, mask: &str, new: &str, old: &str) -> String {
    format!("{mask}.{}({new}, {old})", if *kind == Kind::Bool { "choose" } else { "pick" })
}
fn binary(op: Op, a: &str, b: &str) -> String {
    let name = match op {
        Op::Add | Op::Sub | Op::Mul | Op::Div => return format!("({a} {} {b})", op.sign()),
        Op::Rem => "rem",
        Op::Eq => "eq",
        Op::Ne => "ne",
        Op::Lt => "lt",
        Op::Le => "le",
        Op::Gt => "gt",
        Op::Ge => "ge",
        Op::And | Op::Or => unreachable!("these look at the right side only when they need it"),
    };
    format!("{a}.{name}({b})")
}
