//! Finds out whether a loop gives the same in any order, so that it can start with whatever is found first.

use crate::ast::{Default, Op};
use crate::compile::Compile;
use crate::module::Home;
use crate::rules::*;

struct Loop<'a> {
    compile: &'a Compile<'a>,
    /// The name of the thing the loop is at, and the component it goes over.
    own: usize,
    component: usize,
    /// The names made in the loop. Each round has its own.
    locals: Vec<usize>,
    /// The names from outside that it sets, and how. Each of them only in one way.
    carried: Vec<(usize, &'a Option<Op>, &'a Value)>,
    /// The fields it sets.
    written: Vec<FieldAt>,
}

/// Whether the rounds of a loop can't notice each other, and none of them can stop the game. `own` is the thing
/// that each round is about. It has `component` and a `Position`.
pub fn any_order(compile: &Compile, own: usize, component: usize, body: &[Stmt]) -> bool {
    let mut l = Loop { compile, own, component, locals: vec![], carried: vec![], written: vec![] };
    l.sets(body) && l.steady(body)
}

impl<'a> Loop<'a> {
    /// Collects what is set in here.
    fn sets(&mut self, body: &'a [Stmt]) -> bool {
        body.iter().all(|s| match s {
            Stmt::Let(slot, _) => {
                self.locals.push(*slot);
                true
            }
            Stmt::SetSlot(slot, _, _) if self.locals.contains(slot) => true,
            // Adding the same number again and again gives the same whenever that happens.
            Stmt::SetSlot(slot, op @ (None | Some(Op::Add | Op::Sub)), Expr::Value(value)) => {
                let same = self.carried.iter().all(|(other, o, v)| other != slot || *o == op && *v == value);
                self.carried.push((*slot, op, value));
                same && *slot != self.own
            }
            Stmt::SetField { thing: Expr::Slot(slot), at, .. } => {
                self.written.push(*at);
                // A whole number may turn out not to be one.
                *slot == self.own
                    && at.component == self.component
                    && self.compile.home(at.component) != Home::Engine
                    && at.component != self.compile.position()
                    && !matches!(self.compile.default(*at), Default::Whole(_))
            }
            Stmt::If(arms, otherwise) => arms.iter().all(|(_, body)| self.sets(body)) && self.sets(otherwise),
            _ => false,
        })
    }
    /// Whether every value in here is the same whatever happened before.
    fn steady(&self, body: &[Stmt]) -> bool {
        body.iter().all(|s| match s {
            Stmt::Let(_, value) | Stmt::SetSlot(_, _, value) | Stmt::SetField { value, .. } => self.value(value),
            Stmt::If(arms, otherwise) => {
                arms.iter().all(|(condition, body)| self.value(condition) && self.steady(body))
                    && self.steady(otherwise)
            }
            _ => false,
        })
    }
    fn value(&self, e: &Expr) -> bool {
        match e {
            Expr::Value(_) | Expr::Scene(_) => true,
            Expr::Slot(slot) => !self.carried.iter().any(|(other, ..)| other == slot),
            Expr::Field(_, thing, at) => match &**thing {
                _ if self.compile.home(at.component) == Home::Engine => false,
                Expr::Slot(slot) if *slot == self.own => {
                    at.component == self.component || at.component == self.compile.position()
                }
                // It may be one of those that the loop changes.
                thing => self.compile.is_sure(thing, at.component) && !self.written.contains(at),
            },
            Expr::Neg(inner) | Expr::Not(inner) => self.value(inner),
            Expr::Binary(_, a, b) => self.value(a) && self.value(b),
            Expr::Builtin(_, name, args) => {
                let steady = ["abs", "floor", "sqrt", "sin", "cos", "sign", "hypot", "min", "max", "frame"];
                steady.contains(&name.as_str()) && args.iter().all(|a| self.value(a))
            }
            _ => false,
        }
    }
}
