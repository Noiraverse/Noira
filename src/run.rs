//! Runs rules line by line.
//!
//! The compiler has to give the same results to the last bit. So the order things are worked out in is
//! part of the language: left to right, and in `a.b += c` first `a`, then `c`, then the old value of `a.b`.

use std::rc::Rc;

use crate::ast::{Default, Op};
use crate::engine::*;
use crate::game::World;
use crate::rules::*;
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
    fn thing(&self) -> u32 {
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

pub struct Run<'a> {
    pub rules: &'a Rules,
    pub world: &'a mut World,
    /// The entity for each of `Rules::ids`.
    pub things: Vec<u32>,
    /// How many expressions are being worked out inside each other, through calls too.
    pub depth: usize,
}

/// Keeps the deepest game well within the stack `noira run` has. No sensible rule comes close.
const MAX_DEPTH: usize = 10_000;

impl Run<'_> {
    pub fn call(&mut self, f: &Function, mut slots: Vec<Value>) -> Result<Value> {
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
            Stmt::SetSlot(slot, op, value) => {
                let value = self.eval(value, slots)?;
                slots[*slot] = match op {
                    Some(op) => arithmetic(*op, slots[*slot].number(), value.number()),
                    None => value,
                };
            }
            Stmt::SetField { pos, thing, at, op, value } => {
                let id = self.eval(thing, slots)?.thing();
                let mut value = self.eval(value, slots)?;
                if let Some(op) = op {
                    value = arithmetic(*op, self.field(*pos, id, *at)?.number(), value.number());
                }
                self.fits(*pos, *at, &value)?;
                self.field(*pos, id, *at)?;
                self.world.part_mut(id, at.component).expect("read just above")[at.field] = value;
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
                let list = self.eval(list, slots)?;
                let near = match near {
                    Some(near) => {
                        let id = self.eval(&near.thing, slots)?.thing();
                        let r = self.eval(&near.within, slots)?.number();
                        let center = |field| self.field(near.pos, id, FieldAt { component: POSITION, field });
                        Some((center(0)?.number(), center(1)?.number(), r * r))
                    }
                    None => None,
                };
                for item in list.list().iter() {
                    if let Value::Thing(id) = item {
                        // It may have been destroyed since the loop started.
                        let Some(thing) = self.world.get(*id) else { continue };
                        if let Some((x, y, limit)) = near {
                            let Some(p) = &thing.parts[POSITION] else { continue };
                            let (dx, dy) = (p[0].number() - x, p[1].number() - y);
                            let close = dx * dx + dy * dy < limit;
                            if !close {
                                continue;
                            }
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
                let (from, to) = (self.eval(from, slots)?.number(), self.eval(to, slots)?.number());
                for end in [from, to] {
                    if end.fract() != 0.0 || end.abs() > MAX_WHOLE {
                        let message = "a range goes between whole numbers up to 16777216, and one of these is";
                        return fail(*pos, format!("{message} {end}. `floor` drops the part after the dot."));
                    }
                }
                for i in from as i32..to as i32 {
                    slots[*slot] = Value::Number(i as f32);
                    match self.body(body, slots)? {
                        Flow::Next | Flow::Continue => {}
                        Flow::Break => break,
                        done => return Ok(done),
                    }
                }
            }
            Stmt::Spawn(inits) => {
                let mut parts = vec![None; self.rules.components.len()];
                for init in inits {
                    let fields = &self.rules.components[init.component].fields;
                    let mut values: Vec<Value> = fields.iter().map(|f| starting_value(&f.default)).collect();
                    for (pos, field, value) in &init.fields {
                        let value = self.eval(value, slots)?;
                        self.fits(*pos, FieldAt { component: init.component, field: *field }, &value)?;
                        values[*field] = value;
                    }
                    parts[init.component] = Some(values);
                }
                self.world.spawn(parts);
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

    /// What to call a thing in an error.
    fn who(&self, id: u32) -> String {
        let name = self.world.names.iter().find(|(_, named)| **named == id);
        name.map_or("this thing".into(), |(name, _)| format!("`{name}`"))
    }
    fn part(&self, pos: Pos, id: u32, component: usize) -> Result<&Vec<Value>> {
        if let Some(part) = self.world.part(id, component) {
            return Ok(part);
        }
        let who = self.who(id);
        if self.world.get(id).is_none() {
            return fail(pos, format!("{who} was destroyed, so it can't be used here. Check it first with `if`."));
        }
        fail(pos, format!("{who} has no `{}`.", self.rules.components[component].name))
    }
    fn field(&self, pos: Pos, id: u32, at: FieldAt) -> Result<&Value> {
        Ok(&self.part(pos, id, at.component)?[at.field])
    }
    /// A `whole` field takes only whole numbers.
    fn fits(&self, pos: Pos, at: FieldAt, value: &Value) -> Result<()> {
        let field = &self.rules.components[at.component].fields[at.field];
        if let (Default::Whole(_), Value::Number(n)) = (&field.default, value)
            && !is_whole_field(*n)
        {
            return fail(pos, format!("`{}` holds a whole number from 0 to 16777216, and this is {n}.", field.name));
        }
        Ok(())
    }

    /// Whether a condition holds. A thing counts as true while it is in the game.
    fn truth(&mut self, e: &Expr, slots: &mut [Value]) -> Result<bool> {
        Ok(match self.eval(e, slots)? {
            Value::Bool(b) => b,
            Value::Thing(id) => self.world.get(id).is_some(),
            _ => unreachable!("{CHECKED}"),
        })
    }
    fn eval(&mut self, e: &Expr, slots: &mut [Value]) -> Result<Value> {
        self.depth += 1;
        let value = match e {
            Expr::Value(value) => value.clone(),
            Expr::Slot(slot) => slots[*slot].clone(),
            Expr::Scene(i) => Value::Thing(self.things[*i]),
            Expr::List(items) => {
                Value::List(Rc::new(items.iter().map(|i| self.eval(i, slots)).collect::<Result<_>>()?))
            }
            Expr::All(component) => {
                Value::List(Rc::new(self.world.all(*component).map(|t| Value::Thing(t.id)).collect()))
            }
            Expr::Field(pos, thing, at) => {
                let id = self.eval(thing, slots)?.thing();
                self.field(*pos, id, *at)?.clone()
            }
            Expr::Index(pos, list, index) => {
                let list = self.eval(list, slots)?;
                let index = self.eval(index, slots)?.number();
                let (list, whole) = (list.list(), index.fract() == 0.0 && index >= 0.0);
                match list.get(index as usize) {
                    Some(item) if whole => item.clone(),
                    _ => {
                        let (size, s) = (list.len(), if list.len() == 1 { "" } else { "s" });
                        return fail(
                            *pos,
                            format!("this list has {size} item{s}, counted from 0, and none at {index}."),
                        );
                    }
                }
            }
            Expr::Neg(inner) => Value::Number(-self.eval(inner, slots)?.number()),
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
                    op => arithmetic(*op, a.number(), b.number()),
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
        let here = |v: &&Value| if let Value::Thing(id) = v { self.world.get(*id).is_some() } else { true };
        list.list().iter().filter(here).collect()
    }
    fn destroy(&mut self, id: u32) {
        if let Some(thing) = self.world.get_mut(id) {
            thing.dead = true;
        }
    }
    fn builtin(&mut self, pos: Pos, name: &str, args: &[Value]) -> Result<Value> {
        let n = |i: usize| args[i].number();
        Ok(match name {
            "abs" => Value::Number(n(0).abs()),
            "floor" => Value::Number(n(0).floor()),
            "sqrt" => Value::Number(n(0).sqrt()),
            // Not libm's `hypotf`: compiled loops can do this one for many things at once. It overflows above 1e19.
            "hypot" => Value::Number((n(0) * n(0) + n(1) * n(1)).sqrt()),
            "sin" => Value::Number(libm::sinf(n(0))),
            "cos" => Value::Number(libm::cosf(n(0))),
            // When one is NaN, or they are 0 and -0, the second one comes out. So do x86's own instructions for this.
            "min" => Value::Number(if n(0) < n(1) { n(0) } else { n(1) }),
            "max" => Value::Number(if n(0) > n(1) { n(0) } else { n(1) }),
            "sign" => Value::Number(f32::from(i8::from(n(0) > 0.0) - i8::from(n(0) < 0.0))),
            "frame" => Value::Number(self.world.frame as f32),
            "every" => {
                if !is_whole_field(n(0)) || n(0) == 0.0 {
                    return fail(
                        pos,
                        format!("`every` takes a whole number of frames from 1 up, and this is {}.", n(0)),
                    );
                }
                Value::Bool(self.world.frame.is_multiple_of(n(0) as u32))
            }
            "random" => Value::Number(self.world.random.between(n(0), n(1))),
            "pick" => {
                let items = self.living(&args[0]);
                if items.is_empty() {
                    return fail(pos, "there is nothing to pick from. Check that `count(...)` is above 0 first.");
                }
                items[self.world.random.next() as usize % items.len()].clone()
            }
            "count" => Value::Number(self.living(&args[0]).len() as f32),
            "destroy" => {
                self.destroy(args[0].thing());
                Value::Nothing
            }
            "clear" => {
                args[0].list().iter().for_each(|thing| self.destroy(thing.thing()));
                Value::Nothing
            }
            "held" => Value::Bool(self.world.held.contains(args[0].text())),
            "pressed" => Value::Bool(self.world.pressed.contains(args[0].text())),
            "overlap" => {
                let shape = |i: usize| {
                    let (p, s) = (self.part(pos, args[i].thing(), POSITION)?, self.part(pos, args[i].thing(), SPRITE)?);
                    Ok([p[0].number(), p[1].number(), s[0].number(), s[1].number()])
                };
                let ([ax, ay, aw, ah], [bx, by, bw, bh]) = (shape(0)?, shape(1)?);
                Value::Bool((ax - bx).abs() < (aw + bw) / 2.0 && (ay - by).abs() < (ah + bh) / 2.0)
            }
            "add" => {
                let id = args[0].thing();
                let now = self.part(pos, id, COUNTER)?[0].number();
                self.set_counter(pos, id, now + n(1))?
            }
            "set" => self.set_counter(pos, args[0].thing(), n(1))?,
            "show" => {
                self.show(pos, &args[0], &args[1])?;
                Value::Nothing
            }
            "stop" => {
                self.show(pos, &args[0], &args[1])?;
                for thing in self.world.things.iter_mut() {
                    if let Some(v) = &mut thing.parts[VELOCITY] {
                        *v = vec![Value::Number(0.0), Value::Number(0.0)];
                    }
                }
                Value::Nothing
            }
            // There is no sound without a window.
            "play" => Value::Nothing,
            "play_again" => Value::Bool(self.play_again()),
            _ => unreachable!("the checker knows every built-in function"),
        })
    }
    fn show(&mut self, pos: Pos, thing: &Value, text: &Value) -> Result<()> {
        self.part(pos, thing.thing(), TEXT)?;
        self.world.show(thing.thing(), text.clone());
        Ok(())
    }
    /// A counter that would pass its `end_at` stops there, and shows `end_text`.
    fn set_counter(&mut self, pos: Pos, id: u32, to: f32) -> Result<Value> {
        let part = self.part(pos, id, COUNTER)?;
        let (now, end) = (part[0].number(), part[2].number());
        let passed = now < end && to > end || now > end && to < end;
        let to = if end >= 0.0 && passed { end } else { to };
        let text = if end >= 0.0 && to == end { part[3].clone() } else { format!("{}{to}", part[1].text()).into() };
        self.world.part_mut(id, COUNTER).expect("read just above")[0] = Value::Number(to);
        self.world.show(id, text);
        Ok(Value::Number(to))
    }
    /// True on the frame the player asks for another round, through the scene's `Again`.
    fn play_again(&mut self) -> bool {
        let Some(id) = self.world.all(AGAIN).next().map(|t| t.id) else { return false };
        let again = self.world.part(id, AGAIN).expect("just found");
        let (wait, ticks) = (again[2].number(), again[3].number());
        let mut actions = again[0].text().split_whitespace();
        let asked = ticks >= wait && actions.any(|a| self.world.pressed.contains(a));
        let ticks = if asked { 0.0 } else { (ticks + 1.0).min(wait) };
        let text = if ticks >= wait { again[1].clone() } else { String::new().into() };
        self.world.part_mut(id, AGAIN).expect("just found")[3] = Value::Number(ticks);
        self.world.show(id, text);
        asked
    }
}

impl From<String> for Value {
    fn from(text: String) -> Value {
        Value::Text(text.into())
    }
}

fn arithmetic(op: Op, a: f32, b: f32) -> Value {
    Value::Number(match op {
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::Div => a / b,
        Op::Rem => a % b,
        _ => unreachable!("not arithmetic"),
    })
}
