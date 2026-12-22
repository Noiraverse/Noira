//! A checked program in the form that runs: names are replaced by where to find what they name.

use std::collections::HashMap;
use std::rc::Rc;

use crate::ast::{self, Default, Event, ExprKind, Op, StmtKind};
use crate::{Pos, SceneEntity};

/// Any value while the game runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nothing,
    Number(f32),
    Bool(bool),
    Text(Rc<str>),
    Color([u8; 4]),
    /// An entity, in the form its [`Host`] gives it. 0 is an empty target.
    Thing(u64),
    List(Rc<Vec<Value>>),
}

/// The type of a value.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Nothing,
    Number,
    Bool,
    Text,
    Color,
    Thing,
    List(Box<Kind>),
}

#[derive(Debug)]
pub struct Rules {
    /// NoirEngine's components, then the program's own.
    pub components: Vec<ast::Component>,
    /// How many of them are NoirEngine's.
    pub engine: usize,
    pub known: Known,
    /// The scene ids that `Expr::Scene` counts in.
    pub ids: Vec<String>,
    pub start: Vec<Function>,
    pub tick: Vec<Function>,
    pub late: Vec<Function>,
    pub functions: Vec<Function>,
}

/// Where the fields are that Noira's own functions use. A place past the end when there is no such component.
#[derive(Debug)]
pub struct Known {
    pub position: [FieldAt; 2],
    pub velocity: [FieldAt; 2],
    pub size: [FieldAt; 2],
    pub text: FieldAt,
    /// `value`, `label`, `end_at` and `end_text`.
    pub counter: [FieldAt; 4],
    /// `action`, `text`, `wait` and `ticks`.
    pub again: [FieldAt; 4],
}
impl Known {
    fn new(components: &[ast::Component]) -> Known {
        let at = |component: &str, field: &str| {
            let found = components.iter().position(|c| c.name == component);
            let field = found.and_then(|c| components[c].fields.iter().position(|f| f.name == field));
            FieldAt { component: found.unwrap_or(usize::MAX), field: field.unwrap_or(usize::MAX) }
        };
        Known {
            position: ["x", "y"].map(|f| at("Position", f)),
            velocity: ["x", "y"].map(|f| at("Velocity", f)),
            size: ["w", "h"].map(|f| at("Sprite", f)),
            text: at("Text", "text"),
            counter: ["value", "label", "end_at", "end_text"].map(|f| at("Counter", f)),
            again: ["action", "text", "wait", "ticks"].map(|f| at("Again", f)),
        }
    }
}

impl Rules {
    /// Every component, in the order that a [`Host`] is asked for them.
    pub fn components(&self) -> &[ast::Component] {
        &self.components
    }
    /// The ones that the program declares.
    pub fn own_components(&self) -> &[ast::Component] {
        &self.components[self.engine..]
    }
}

#[derive(Debug)]
pub struct Function {
    /// How many names it needs room for. Its parameters are the first ones.
    pub slots: usize,
    pub params: Vec<Kind>,
    pub gives: Kind,
    pub body: Vec<Stmt>,
}

/// A field of a component, both as indexes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldAt {
    pub component: usize,
    pub field: usize,
}

#[derive(Debug)]
pub enum Stmt {
    Let(usize, Expr),
    SetSlot(usize, Option<Op>, Expr),
    SetField { pos: Pos, thing: Expr, at: FieldAt, op: Option<Op>, value: Expr },
    If(Vec<(Expr, Vec<Stmt>)>, Vec<Stmt>),
    ForEach { slot: usize, list: Expr, near: Option<Near>, body: Vec<Stmt> },
    ForRange { pos: Pos, slot: usize, from: Expr, to: Expr, body: Vec<Stmt> },
    Spawn(Pos, Vec<Init>),
    Call(Expr),
    Return(Option<Expr>),
    Break,
    Continue,
}

#[derive(Debug)]
pub struct Near {
    pub pos: Pos,
    pub thing: Expr,
    pub within: Expr,
}

#[derive(Debug)]
pub struct Init {
    pub component: usize,
    pub fields: Vec<(Pos, usize, Expr)>,
}

#[derive(Debug)]
pub enum Expr {
    Value(Value),
    Slot(usize),
    /// An index into `Rules::ids`.
    Scene(usize),
    /// The kind is that of an item.
    List(Kind, Vec<Expr>),
    /// Every entity that has the component.
    All(usize),
    Field(Pos, Box<Expr>, FieldAt),
    Index(Pos, Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    /// An index into `Rules::functions`.
    Call(Pos, usize, Vec<Expr>),
    Builtin(Pos, String, Vec<Expr>),
}

/// What the checker found out.
#[derive(std::default::Default)]
pub struct Checked {
    /// What each `thing.field` means: a component and a field in it.
    pub meanings: HashMap<Pos, (String, String)>,
    /// The kinds of each function's parameters, and of what it gives back.
    pub functions: HashMap<String, (Vec<Kind>, Kind)>,
    /// The kind of the items in each `[...]`.
    pub lists: HashMap<Pos, Kind>,
}

/// `components` has the engine's components first. The program must have passed the checker.
pub fn lower(
    program: &ast::Program,
    components: Vec<ast::Component>,
    checked: &Checked,
    scene: &[SceneEntity],
) -> Rules {
    let ids = scene.iter().map(|e| e.id.clone()).collect();
    let (engine, known) = (components.len() - program.components.len(), Known::new(&components));
    let mut rules =
        Rules { components, engine, known, ids, start: vec![], tick: vec![], late: vec![], functions: vec![] };
    let mut l = Lower { rules: &rules, program, checked, locals: vec![], slots: 0 };
    let functions = program.functions.iter();
    let functions = functions.map(|f| l.function(&f.params, checked.functions[&f.name].clone(), &f.body)).collect();
    let handlers: Vec<_> =
        program.handlers.iter().map(|h| (h.event, l.function(&[], (vec![], Kind::Nothing), &h.body))).collect();
    rules.functions = functions;
    for (event, body) in handlers {
        match event {
            Event::Start => rules.start.push(body),
            Event::Tick => rules.tick.push(body),
            Event::Late => rules.late.push(body),
        }
    }
    rules
}

struct Lower<'a> {
    rules: &'a Rules,
    program: &'a ast::Program,
    checked: &'a Checked,
    /// The names in reach. Each one's slot is its place in this list.
    locals: Vec<&'a str>,
    slots: usize,
}

const CHECKED: &str = "the checker accepts only names that exist";

impl<'a> Lower<'a> {
    fn function(&mut self, params: &'a [(Pos, String)], kinds: (Vec<Kind>, Kind), body: &'a [ast::Stmt]) -> Function {
        self.slots = 0;
        params.iter().for_each(|p| _ = self.local(&p.1));
        let body = self.body(body);
        self.locals.clear();
        Function { slots: self.slots, params: kinds.0, gives: kinds.1, body }
    }
    fn local(&mut self, name: &'a str) -> usize {
        self.locals.push(name);
        self.slots = self.slots.max(self.locals.len());
        self.locals.len() - 1
    }
    fn slot(&self, name: &str) -> Option<usize> {
        self.locals.iter().rposition(|l| *l == name)
    }
    fn component(&self, name: &str) -> usize {
        self.rules.components.iter().position(|c| c.name == name).expect(CHECKED)
    }
    fn field(&self, component: usize, name: &str) -> usize {
        self.rules.components[component].fields.iter().position(|f| f.name == name).expect(CHECKED)
    }
    /// Turns `inner.name` into the thing it reads and the field.
    fn thing_field(&mut self, pos: Pos, inner: &'a ast::Expr) -> (Expr, FieldAt) {
        let (component, field) = &self.checked.meanings[&pos];
        let component = self.component(component);
        let at = FieldAt { component, field: self.field(component, field) };
        // In `thing.Component.field`, the thing is one step further in. No field name starts with a capital.
        let thing = match &inner.kind {
            ExprKind::Field(thing, name) if name.starts_with(|c: char| c.is_ascii_uppercase()) => thing,
            _ => inner,
        };
        (self.expr(thing), at)
    }

    fn body(&mut self, body: &'a [ast::Stmt]) -> Vec<Stmt> {
        let outer = self.locals.len();
        let body = body.iter().map(|s| self.stmt(s)).collect();
        self.locals.truncate(outer);
        body
    }
    fn loop_body(&mut self, name: &'a str, body: &'a [ast::Stmt]) -> (usize, Vec<Stmt>) {
        let slot = self.local(name);
        let body = self.body(body);
        self.locals.pop();
        (slot, body)
    }
    fn stmt(&mut self, s: &'a ast::Stmt) -> Stmt {
        match &s.kind {
            StmtKind::Let(name, value) => {
                let value = self.expr(value);
                Stmt::Let(self.local(name), value)
            }
            StmtKind::Assign(target, op, value) => match &target.kind {
                ExprKind::Field(inner, _) => {
                    let (thing, at) = self.thing_field(target.pos, inner);
                    Stmt::SetField { pos: target.pos, thing, at, op: *op, value: self.expr(value) }
                }
                ExprKind::Name(name) => Stmt::SetSlot(self.slot(name).expect(CHECKED), *op, self.expr(value)),
                _ => unreachable!("the parser allows only names and fields here"),
            },
            StmtKind::If(arms, otherwise) => {
                let arms = arms.iter().map(|(condition, body)| (self.expr(condition), self.body(body))).collect();
                Stmt::If(arms, otherwise.as_ref().map_or(vec![], |b| self.body(b)))
            }
            StmtKind::ForEach(name, list, near, body) => {
                let list = self.expr(list);
                let near = near.as_ref().map(|n| Near {
                    pos: n.thing.pos,
                    thing: self.expr(&n.thing),
                    within: self.expr(&n.within),
                });
                let (slot, body) = self.loop_body(name, body);
                Stmt::ForEach { slot, list, near, body }
            }
            StmtKind::ForRange(name, from, to, body) => {
                let (pos, from, to) = (from.pos, self.expr(from), self.expr(to));
                let (slot, body) = self.loop_body(name, body);
                Stmt::ForRange { pos, slot, from, to, body }
            }
            StmtKind::Spawn(inits) => Stmt::Spawn(
                s.pos,
                inits
                    .iter()
                    .map(|init| {
                        let component = self.component(&init.component);
                        let field = |(pos, name, value): &'a (Pos, String, ast::Expr)| {
                            (*pos, self.field(component, name), self.expr(value))
                        };
                        Init { component, fields: init.fields.iter().map(field).collect() }
                    })
                    .collect(),
            ),
            StmtKind::Call(call) => Stmt::Call(self.expr(call)),
            StmtKind::Return(value) => Stmt::Return(value.as_ref().map(|v| self.expr(v))),
            StmtKind::Break => Stmt::Break,
            StmtKind::Continue => Stmt::Continue,
        }
    }
    fn expr(&mut self, e: &'a ast::Expr) -> Expr {
        match &e.kind {
            ExprKind::Number(n) => Expr::Value(Value::Number(*n)),
            ExprKind::Bool(b) => Expr::Value(Value::Bool(*b)),
            ExprKind::Text(t) => Expr::Value(Value::Text(t.as_str().into())),
            ExprKind::Color(c) => Expr::Value(Value::Color(*c)),
            ExprKind::Name(name) => match self.slot(name) {
                Some(slot) => Expr::Slot(slot),
                None => Expr::Scene(self.rules.ids.iter().position(|id| id == name).expect(CHECKED)),
            },
            ExprKind::List(items) => {
                Expr::List(self.checked.lists[&e.pos].clone(), items.iter().map(|i| self.expr(i)).collect())
            }
            ExprKind::All(component) => Expr::All(self.component(component)),
            ExprKind::Field(inner, _) => {
                let (thing, at) = self.thing_field(e.pos, inner);
                Expr::Field(e.pos, Box::new(thing), at)
            }
            ExprKind::Index(list, index) => {
                Expr::Index(index.pos, Box::new(self.expr(list)), Box::new(self.expr(index)))
            }
            ExprKind::Neg(inner) => Expr::Neg(Box::new(self.expr(inner))),
            ExprKind::Not(inner) => Expr::Not(Box::new(self.expr(inner))),
            ExprKind::Binary(op, a, b) => Expr::Binary(*op, Box::new(self.expr(a)), Box::new(self.expr(b))),
            ExprKind::Call(name, args) => {
                let args = args.iter().map(|a| self.expr(a)).collect();
                match self.program.functions.iter().position(|f| f.name == *name) {
                    Some(f) => Expr::Call(e.pos, f, args),
                    None => Expr::Builtin(e.pos, name.clone(), args),
                }
            }
        }
    }
}

/// What a field starts out as.
pub fn starting_value(default: &Default) -> Value {
    match default {
        Default::Number(n) => Value::Number(*n),
        Default::Whole(n) => Value::Number(*n as f32),
        Default::Bool(b) => Value::Bool(*b),
        Default::Text(t) => Value::Text(t.as_str().into()),
        Default::Color(c) => Value::Color(*c),
        Default::Target(_) => Value::Thing(0),
    }
}
