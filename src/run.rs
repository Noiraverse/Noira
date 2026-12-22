//! Runs rules line by line.
//!
//! The compiler has to give the same results to the last bit. So the order things are worked out in is
//! part of the language: left to right, and in `a.b += c` first `a`, then `c`, then the old value of `a.b`.

use std::rc::Rc;

use crate::ast::Event;
use crate::ast::{Default, Op};
use crate::nearby::{Nearby, is_close};
use crate::rules::*;
use crate::shared;
use crate::{Error, Pos, fail};

type Result<T> = std::result::Result<T, Error>;

const CHECKED: &str = "the checker makes sure of the type";

impl Value {
    pub fn number(&self) -> f32 {
        if let Value::Number(n) = self { *n } else { unreachable!("{CHECKED}") }
    }
    pub fn text(&self) -> &str {
        if let Value::Text(t) = self { t } else { unreachable!("{CHECKED}") }
    }
    fn thing(&self) -> u64 {
        if let Value::Thing(id) = self { *id } else { unreachable!("{CHECKED}") }
    }
    fn list(&self) -> &Rc<Vec<Value>> {
        if let Value::List(l) = self { l } else { unreachable!("{CHECKED}") }
    }
}

/// Where to go after a line.
enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

/// What keeps a game's state while its rules run: Noira's own [`Game`](crate::Game), or NoirEngine.
///
/// Components and fields are counted as in [`Rules::components`]. An entity is any number but 0. The rules see a
/// change at once: a new entity is in `all`, and a destroyed one is nowhere.
pub trait Host {
    /// `None` when the entity is gone or lacks the component.
    fn get(&self, thing: u64, component: usize, field: usize) -> Option<Value>;
    /// Only for what `get` finds. An error says what is wrong with the value, and stops the rules there.
    fn set(&mut self, thing: u64, component: usize, field: usize, value: Value) -> std::result::Result<(), String>;
    /// `get` for a counter's `value` and `end_at`, which may hold whole numbers that an `f32` can't.
    fn get_amount(&self, thing: u64, component: usize, field: usize) -> Option<f64> {
        self.get(thing, component, field).map(|value| value.number().into())
    }
    /// `set` for the same two.
    fn set_amount(
        &mut self,
        thing: u64,
        component: usize,
        field: usize,
        value: f64,
    ) -> std::result::Result<(), String> {
        self.set(thing, component, field, Value::Number(value as f32))
    }
    fn alive(&self, thing: u64) -> bool;
    /// Every entity with the component, in the order that loops visit them.
    fn all(&self, component: usize) -> Vec<u64>;
    /// Makes an entity of components and all their values. Errors are as for `set`.
    fn spawn(&mut self, parts: Vec<(usize, Vec<Value>)>) -> std::result::Result<(), String>;
    fn destroy(&mut self, thing: u64);
    /// The entity with this id in the scene.
    fn named(&self, id: &str) -> u64;
    fn held(&self, action: &str) -> bool;
    /// Whether the action went down in this frame.
    fn pressed(&self, action: &str) -> bool;
    fn frame(&self) -> u32;
    /// From `low` up to but not including `high`.
    fn random(&mut self, low: f32, high: f32) -> f32;
    /// Any whole number below `count`, which is never 0.
    fn pick(&mut self, count: usize) -> usize;
    fn play(&mut self, sound: &str, volume: f32);
}

impl Rules {
    /// Runs everything under `on start`, `on tick` or `on late`. The host moves things and counts frames itself.
    ///
    /// The deepest rules need about 200 MB of stack; ordinary ones fit in any thread.
    pub fn run(&self, event: Event, host: &mut impl Host) -> Result<()> {
        let things = self.ids.iter().map(|id| host.named(id)).collect();
        let nearby = self.components.iter().map(|_| Search::default()).collect();
        let mut run = Run { rules: self, host, things, depth: 0, nearby };
        let handlers = match event {
            Event::Start => &self.start,
            Event::Tick => &self.tick,
            Event::Late => &self.late,
        };
        handlers.iter().try_for_each(|f| run.call(f, vec![]).map(drop))
    }
}

struct Run<'a, H> {
    rules: &'a Rules,
    host: &'a mut H,
    /// The entity for each of `Rules::ids`.
    things: Vec<u64>,
    /// How many expressions are being worked out inside each other, through calls too.
    depth: usize,
    /// For each component, what is known about where its things are.
    nearby: Vec<Search>,
}

/// What `near` needs for one component. All of it is only right while one event runs, because every change goes
/// through [`Run`] then.
#[derive(std::default::Default)]
struct Search {
    /// `None` when there is none yet, or when a new thing with the component is missing in it.
    index: Option<Nearby>,
    /// Whether there was a search since then. Making an index takes about as long as one search without it.
    asked: bool,
    /// How often one of its things moved. Moves of other things count too while there is no index.
    moves: u64,
}

/// Keeps the deepest game well within the stack `noira run` has. No sensible rule comes close.
const MAX_DEPTH: usize = 10_000;

impl<H: Host> Run<'_, H> {
    fn call(&mut self, f: &Function, mut slots: Vec<Value>) -> Result<Value> {
        slots.resize(f.slots, Value::Nothing);
        Ok(if let Flow::Return(value) = self.body(&f.body, &mut slots)? { value } else { Value::Nothing })
    }

    fn body(&mut self, body: &[Stmt], slots: &mut [Value]) -> Result<Flow> {
        for s in body {
            match self.stmt(s, slots)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }
    fn stmt(&mut self, s: &Stmt, slots: &mut [Value]) -> Result<Flow> {
        match s {
            Stmt::Let(slot, value) => slots[*slot] = self.eval(value, slots)?,
            Stmt::SetSlot(slot, op, value) => {
                let value = self.eval(value, slots)?;
                slots[*slot] = match op {
                    Some(op) => Value::Number(arithmetic(*op, slots[*slot].number(), value.number())),
                    None => value,
                };
            }
            Stmt::SetField { pos, thing, at, op, value } => {
                let id = self.thing(thing, slots)?;
                let value = match op {
                    Some(op) => {
                        let value = self.number(value, slots)?;
                        Value::Number(arithmetic(*op, self.field(*pos, id, *at)?.number(), value))
                    }
                    None => self.eval(value, slots)?,
                };
                self.fits(*pos, *at, &value)?;
                if op.is_none() {
                    self.field(*pos, id, *at)?;
                }
                self.set(*pos, id, *at, value)?;
            }
            Stmt::If(arms, otherwise) => {
                for (condition, body) in arms {
                    if self.truth(condition, slots)? {
                        return self.body(body, slots);
                    }
                }
                return self.body(otherwise, slots);
            }
            Stmt::ForEach { slot, list, near, body } => {
                if let (Expr::All(component), Some(near)) = (list, near)
                    && let Some(flow) = self.for_near(*slot, *component, near, body, slots)?
                {
                    return Ok(flow);
                }
                let list = self.eval(list, slots)?;
                let near = near.as_ref().map(|near| self.center(near, slots)).transpose()?;
                for item in list.list().iter() {
                    if let Value::Thing(id) = item {
                        // It may have been destroyed since the loop started.
                        if !self.host.alive(*id) {
                            continue;
                        }
                        if near.is_some_and(|near| !self.is_near(*id, near)) {
                            continue;
                        }
                    }
                    slots[*slot] = item.clone();
                    match self.body(body, slots)? {
                        Flow::Next | Flow::Continue => {}
                        Flow::Break => break,
                        done => return Ok(done),
                    }
                }
            }
            Stmt::ForRange { pos, slot, from, to, body } => {
                let (from, to) = (self.number(from, slots)?, self.number(to, slots)?);
                for i in shared::range(*pos, from, to)? {
                    slots[*slot] = Value::Number(i as f32);
                    match self.body(body, slots)? {
                        Flow::Next | Flow::Continue => {}
                        Flow::Break => break,
                        done => return Ok(done),
                    }
                }
            }
            Stmt::Spawn(pos, inits) => {
                let mut parts = vec![];
                for init in inits {
                    let fields = &self.rules.components[init.component].fields;
                    let mut values: Vec<Value> = fields.iter().map(|f| starting_value(&f.default)).collect();
                    for (pos, field, value) in &init.fields {
                        let value = self.eval(value, slots)?;
                        self.fits(*pos, FieldAt { component: init.component, field: *field }, &value)?;
                        values[*field] = value;
                    }
                    parts.push((init.component, values));
                }
                parts.iter().for_each(|(component, _)| {
                    let search = &mut self.nearby[*component];
                    (search.index, search.asked) = (None, false);
                });
                self.host.spawn(parts).or_else(|message| fail(*pos, message))?;
            }
            Stmt::Call(call) => _ = self.eval(call, slots)?,
            Stmt::Return(value) => {
                return Ok(Flow::Return(match value {
                    Some(value) => self.eval(value, slots)?,
                    None => Value::Nothing,
                }));
            }
            Stmt::Break => return Ok(Flow::Break),
            Stmt::Continue => return Ok(Flow::Continue),
        }
        Ok(Flow::Next)
    }

    /// The middle of a `near` loop, and how far it goes.
    fn center(&mut self, near: &Near, slots: &mut [Value]) -> Result<(f32, f32, f32)> {
        let id = self.thing(&near.thing, slots)?;
        let within = self.number(&near.within, slots)?;
        let [x, y] = self.rules.known.position;
        Ok((self.field(near.pos, id, x)?.number(), self.field(near.pos, id, y)?.number(), within))
    }
    fn place(&self, id: u64) -> Option<(f32, f32)> {
        let [x, y] = self.rules.known.position;
        let get = |at: FieldAt| Some(self.host.get(id, at.component, at.field)?.number());
        Some((get(x)?, get(y)?))
    }
    fn is_near(&self, id: u64, (x, y, within): (f32, f32, f32)) -> bool {
        self.place(id).is_some_and(|(at_x, at_y)| is_close(at_x - x, at_y - y, within))
    }

    /// Runs a `near` loop over everything with a component, without going through all of it. `None` when it didn't,
    /// because that isn't worth it yet.
    ///
    /// The loop visits what was there when it began, and asks how far away each thing is only when its turn comes.
    fn for_near(
        &mut self,
        slot: usize,
        component: usize,
        near: &Near,
        body: &[Stmt],
        slots: &mut [Value],
    ) -> Result<Option<Flow>> {
        let search = &mut self.nearby[component];
        if search.index.is_none() && !std::mem::replace(&mut search.asked, true) {
            return Ok(None);
        }
        if search.index.is_none() {
            let place = |id: u64| self.place(id).map(|(x, y)| (id, x, y));
            let index = Nearby::new(self.host.all(component).into_iter().filter_map(place).collect());
            self.nearby[component].index = Some(index);
        }
        let things = self.nearby[component].index.as_ref().expect("made above").things.clone();
        // This can call a function that spawns, but what it spawns isn't in the loop.
        let center = self.center(near, slots)?;
        let mut found = match &mut self.nearby[component].index {
            Some(index) if Rc::ptr_eq(&index.things, &things) => index.near(center),
            // That function did spawn something.
            _ => (0..things.all.len() as u32).filter(|i| self.is_near(things.all[*i as usize], center)).collect(),
        };
        let moves = self.nearby[component].moves;
        let (mut next, mut sure) = (0, true);
        while let Some(i) = found.get(next).copied() {
            next += 1;
            let id = things.all[i as usize];
            if !self.host.alive(id) || !sure && !self.is_near(id, center) {
                continue;
            }
            slots[slot] = Value::Thing(id);
            match self.body(body, slots)? {
                Flow::Next | Flow::Continue => {}
                Flow::Break => break,
                done => return Ok(Some(done)),
            }
            // The checker lets nothing move that is searched for. But a host can give things components that it
            // didn't tell the checker about, and then what was far away may be near now.
            if sure && self.nearby[component].moves != moves {
                (found, next, sure) = ((i + 1..things.all.len() as u32).collect(), 0, false);
            }
        }
        Ok(Some(Flow::Next))
    }

    fn missing(&self, pos: Pos, id: u64, component: usize) -> Error {
        let name = self.things.iter().position(|thing| *thing == id).map(|i| self.rules.ids[i].as_str());
        // NoirEngine always has the components that Noira's own functions need. Another host may not.
        let component = self.rules.components.get(component).map_or("such component", |c| &c.name);
        shared::missing(pos, name, self.host.alive(id), component)
    }
    fn field(&self, pos: Pos, id: u64, at: FieldAt) -> Result<Value> {
        self.host.get(id, at.component, at.field).ok_or_else(|| self.missing(pos, id, at.component))
    }
    fn set(&mut self, pos: Pos, id: u64, at: FieldAt, value: Value) -> Result<()> {
        self.host.set(id, at.component, at.field, value).or_else(|message| fail(pos, message))?;
        if at.component == self.rules.known.position[0].component
            && let Some((x, y)) = self.place(id)
        {
            for search in &mut self.nearby {
                if search.index.as_mut().is_none_or(|index| index.moved(id, x, y)) {
                    search.moves += 1;
                }
            }
        }
        Ok(())
    }
    /// A `whole` field takes only whole numbers.
    fn fits(&self, pos: Pos, at: FieldAt, value: &Value) -> Result<()> {
        let field = &self.rules.components[at.component].fields[at.field];
        match (&field.default, value) {
            (Default::Whole(_), Value::Number(n)) => shared::whole(pos, &field.name, *n),
            _ => Ok(()),
        }
    }

    /// Whether a condition holds. A thing counts as true while it is in the game.
    fn truth(&mut self, e: &Expr, slots: &mut [Value]) -> Result<bool> {
        if let Expr::Binary(op @ (Op::Lt | Op::Le | Op::Gt | Op::Ge), a, b) = e {
            self.depth += 1;
            let (a, b) = (self.number(a, slots)?, self.number(b, slots)?);
            self.depth -= 1;
            return Ok(match op {
                Op::Lt => a < b,
                Op::Le => a <= b,
                Op::Gt => a > b,
                _ => a >= b,
            });
        }
        Ok(match self.eval(e, slots)? {
            Value::Bool(b) => b,
            Value::Thing(id) => self.host.alive(id),
            _ => unreachable!("{CHECKED}"),
        })
    }
    fn thing(&mut self, e: &Expr, slots: &mut [Value]) -> Result<u64> {
        match e {
            Expr::Slot(slot) => Ok(slots[*slot].thing()),
            _ => Ok(self.eval(e, slots)?.thing()),
        }
    }
    /// The same as `eval` for what is a number. Most of what rules work out is, and this is faster.
    fn number(&mut self, e: &Expr, slots: &mut [Value]) -> Result<f32> {
        self.depth += 1;
        let n = match e {
            Expr::Value(value) => value.number(),
            Expr::Slot(slot) => slots[*slot].number(),
            Expr::Field(pos, thing, at) => {
                let id = self.thing(thing, slots)?;
                self.field(*pos, id, *at)?.number()
            }
            Expr::Neg(inner) => -self.number(inner, slots)?,
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.number(a, slots)?, self.number(b, slots)?);
                arithmetic(*op, a, b)
            }
            Expr::Builtin(_, name, args) if MATH.contains(&name.as_str()) => {
                let a = self.number(&args[0], slots)?;
                let b = if let Some(b) = args.get(1) { self.number(b, slots)? } else { 0.0 };
                math(name, a, b)
            }
            _ => {
                self.depth -= 1;
                return Ok(self.eval(e, slots)?.number());
            }
        };
        self.depth -= 1;
        Ok(n)
    }
    fn eval(&mut self, e: &Expr, slots: &mut [Value]) -> Result<Value> {
        let sum = matches!(e, Expr::Neg(_) | Expr::Binary(Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Rem, ..));
        if sum || matches!(e, Expr::Builtin(_, name, _) if MATH.contains(&name.as_str())) {
            return self.number(e, slots).map(Value::Number);
        }
        self.depth += 1;
        let value = match e {
            Expr::Value(value) => value.clone(),
            Expr::Slot(slot) => slots[*slot].clone(),
            Expr::Scene(i) => Value::Thing(self.things[*i]),
            Expr::List(_, items) => {
                Value::List(Rc::new(items.iter().map(|i| self.eval(i, slots)).collect::<Result<_>>()?))
            }
            Expr::All(component) => {
                Value::List(Rc::new(self.host.all(*component).into_iter().map(Value::Thing).collect()))
            }
            Expr::Field(pos, thing, at) => {
                let id = self.thing(thing, slots)?;
                self.field(*pos, id, *at)?
            }
            Expr::Index(pos, list, index) => {
                let list = self.eval(list, slots)?;
                let index = self.eval(index, slots)?.number();
                shared::item(*pos, list.list(), index)?
            }
            Expr::Neg(_) => unreachable!("that is a number"),
            Expr::Not(inner) => Value::Bool(!self.truth(inner, slots)?),
            Expr::Binary(Op::And, a, b) => Value::Bool(self.truth(a, slots)? && self.truth(b, slots)?),
            Expr::Binary(Op::Or, a, b) => Value::Bool(self.truth(a, slots)? || self.truth(b, slots)?),
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.eval(a, slots)?, self.eval(b, slots)?);
                match op {
                    Op::Eq => Value::Bool(a == b),
                    Op::Ne => Value::Bool(a != b),
                    Op::Lt => Value::Bool(a.number() < b.number()),
                    Op::Le => Value::Bool(a.number() <= b.number()),
                    Op::Gt => Value::Bool(a.number() > b.number()),
                    Op::Ge => Value::Bool(a.number() >= b.number()),
                    _ => unreachable!("that is a number"),
                }
            }
            Expr::Call(pos, f, args) => {
                if self.depth > MAX_DEPTH {
                    return fail(
                        *pos,
                        "too many calls are inside each other here. Split the long lines up with `let`.",
                    );
                }
                let args = args.iter().map(|a| self.eval(a, slots)).collect::<Result<_>>()?;
                let rules = self.rules;
                self.call(&rules.functions[*f], args)?
            }
            Expr::Builtin(pos, name, args) => {
                let args = args.iter().map(|a| self.eval(a, slots)).collect::<Result<Vec<_>>>()?;
                self.builtin(*pos, name, &args)?
            }
        };
        self.depth -= 1;
        Ok(value)
    }

    /// The items of a list, without the things that were destroyed since it was made.
    fn living<'l>(&self, list: &'l Value) -> Vec<&'l Value> {
        let here = |v: &&Value| if let Value::Thing(id) = v { self.host.alive(*id) } else { true };
        list.list().iter().filter(here).collect()
    }
    fn builtin(&mut self, pos: Pos, name: &str, args: &[Value]) -> Result<Value> {
        let n = |i: usize| args[i].number();
        Ok(match name {
            "frame" => Value::Number(self.host.frame() as f32),
            "every" => Value::Bool(shared::every(pos, self.host.frame(), n(0))?),
            "random" => Value::Number(self.host.random(n(0), n(1))),
            "pick" => {
                let items: Vec<Value> = self.living(&args[0]).into_iter().cloned().collect();
                shared::some(pos, &items)?;
                items[self.host.pick(items.len())].clone()
            }
            "count" => Value::Number(self.living(&args[0]).len() as f32),
            "destroy" => {
                self.host.destroy(args[0].thing());
                Value::Nothing
            }
            "clear" => {
                args[0].list().iter().for_each(|thing| self.host.destroy(thing.thing()));
                Value::Nothing
            }
            "held" => Value::Bool(self.host.held(args[0].text())),
            "pressed" => Value::Bool(self.host.pressed(args[0].text())),
            "overlap" => {
                let shape = |i: usize| -> Result<[f32; 4]> {
                    let ([x, y], [w, h]) = (self.rules.known.position, self.rules.known.size);
                    let field = |at| Ok(self.field(pos, args[i].thing(), at)?.number());
                    Ok([field(x)?, field(y)?, field(w)?, field(h)?])
                };
                Value::Bool(shared::overlap(shape(0)?, shape(1)?))
            }
            "add" => {
                let id = args[0].thing();
                let now = self.amount(pos, id, self.rules.known.counter[0])?;
                self.set_counter(pos, id, shared::count(now, n(1)))?
            }
            "set" => self.set_counter(pos, args[0].thing(), n(1).into())?,
            "show" => {
                self.show(pos, &args[0], &args[1])?;
                Value::Nothing
            }
            "stop" => {
                self.show(pos, &args[0], &args[1])?;
                for at in self.rules.known.velocity {
                    for id in self.host.all(at.component) {
                        self.set(pos, id, at, Value::Number(0.0))?;
                    }
                }
                Value::Nothing
            }
            "play" => {
                self.host.play(args[0].text(), n(1));
                Value::Nothing
            }
            "play_again" => Value::Bool(self.play_again(pos)?),
            _ => unreachable!("the checker knows every built-in function"),
        })
    }
    fn show(&mut self, pos: Pos, thing: &Value, text: &Value) -> Result<()> {
        self.field(pos, thing.thing(), self.rules.known.text)?;
        self.set(pos, thing.thing(), self.rules.known.text, text.clone())
    }
    /// Shows a text if the thing can show one.
    fn write(&mut self, pos: Pos, id: u64, text: Value) -> Result<()> {
        let at = self.rules.known.text;
        if self.host.get(id, at.component, at.field).is_some() {
            self.set(pos, id, at, text)?;
        }
        Ok(())
    }
    /// A counter that would pass its `end_at` stops there, and shows `end_text`.
    fn set_counter(&mut self, pos: Pos, id: u64, to: f64) -> Result<Value> {
        let [value, label, end_at, end_text] = self.rules.known.counter;
        let (now, end) = (self.amount(pos, id, value)?, self.amount(pos, id, end_at)?);
        let (to, ended) = shared::counter(now, to, end);
        let text = if ended {
            self.field(pos, id, end_text)?
        } else {
            format!("{}{}", self.field(pos, id, label)?.text(), shared::count_text(to)).into()
        };
        self.host.set_amount(id, value.component, value.field, to).or_else(|message| fail(pos, message))?;
        self.write(pos, id, text)?;
        Ok(Value::Number(to as f32))
    }
    /// A number of a counter.
    fn amount(&self, pos: Pos, id: u64, at: FieldAt) -> Result<f64> {
        // `field` has the error for when there is none.
        let value = self.field(pos, id, at)?;
        Ok(self.host.get_amount(id, at.component, at.field).unwrap_or(value.number().into()))
    }
    /// True on the frame the player asks for another round, through the scene's `Again`.
    fn play_again(&mut self, pos: Pos) -> Result<bool> {
        let fields = self.rules.known.again;
        let Some(id) = self.host.all(fields[0].component).first().copied() else { return Ok(false) };
        let [Some(action), Some(text), Some(wait), Some(ticks)] =
            fields.map(|at| self.host.get(id, at.component, at.field))
        else {
            return Ok(false);
        };
        let pressed = action.text().split_whitespace().any(|a| self.host.pressed(a));
        let (ticks, asked) = shared::again(ticks.number(), wait.number(), pressed);
        let text = if ticks >= wait.number() { text } else { String::new().into() };
        self.set(pos, id, fields[3], Value::Number(ticks))?;
        self.write(pos, id, text)?;
        Ok(asked)
    }
}

impl From<String> for Value {
    fn from(text: String) -> Value {
        Value::Text(text.into())
    }
}

/// The functions that only work something out from one or two numbers.
const MATH: [&str; 9] = ["abs", "floor", "sqrt", "hypot", "sin", "cos", "min", "max", "sign"];

fn math(name: &str, a: f32, b: f32) -> f32 {
    match name {
        "abs" => a.abs(),
        "floor" => a.floor(),
        "sqrt" => a.sqrt(),
        "hypot" => shared::hypot(a, b),
        "sin" => shared::sin(a),
        "cos" => shared::cos(a),
        "min" => shared::min(a, b),
        "max" => shared::max(a, b),
        _ => shared::sign(a),
    }
}
fn arithmetic(op: Op, a: f32, b: f32) -> f32 {
    match op {
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::Div => a / b,
        Op::Rem => a % b,
        _ => unreachable!("not arithmetic"),
    }
}
