//! Finds mistakes before the game runs: unknown names, wrong types, wrong
//! numbers of values, and loops that couldn't be replayed exactly.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::{Error, Pos, SceneEntity, fail};

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq)]
enum Type {
    Number,
    Bool,
    Text,
    Color,
    Thing(Kind),
    List(Box<Type>),
    /// What a function without a `return value` gives back.
    Nothing,
    /// Not known yet; an index into `Checker::vars`.
    Var(usize),
}
use Type::*;

/// What is known about a thing, which is an entity in the game.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Any,
    /// It has this component.
    Has(String),
    /// It is the entity with this scene id.
    Id(String),
}

/// Components of NoirEngine that Noira can use, and their fields.
// shortcut: only what the first examples need, add the rest when Noira runs inside the engine.
const ENGINE: [(&str, &[(&str, Type)]); 3] = [
    ("Position", &[("x", Number), ("y", Number)]),
    ("Velocity", &[("x", Number), ("y", Number)]),
    ("Sprite", &[("w", Number), ("h", Number), ("color", Color)]),
];

/// Short names for engine fields: `thing.vx` is `thing.Velocity.x`.
const SHORT: [(&str, &str, &str); 6] = [
    ("x", "Position", "x"),
    ("y", "Position", "y"),
    ("vx", "Velocity", "x"),
    ("vy", "Velocity", "y"),
    ("w", "Sprite", "w"),
    ("h", "Sprite", "h"),
];

/// Built-in functions: name, values taken, value given back.
/// `n` number, `b` true/false, `t` text, `e` thing, `l` list of things, `i` an item of the first value, `-` nothing.
const BUILTINS: [(&str, &str, char); 25] = [
    ("abs", "n", 'n'),
    ("add", "en", 'n'),
    ("clear", "l", '-'),
    ("cos", "n", 'n'),
    ("count", "l", 'n'),
    ("destroy", "e", '-'),
    ("every", "n", 'b'),
    ("floor", "n", 'n'),
    ("frame", "", 'n'),
    ("held", "t", 'b'),
    ("hypot", "nn", 'n'),
    ("max", "nn", 'n'),
    ("min", "nn", 'n'),
    ("overlap", "ee", 'b'),
    ("pick", "l", 'i'),
    ("play", "tn", '-'),
    ("play_again", "", 'b'),
    ("pressed", "t", 'b'),
    ("random", "nn", 'n'),
    ("set", "en", 'n'),
    ("show", "et", '-'),
    ("sign", "n", 'n'),
    ("sin", "n", 'n'),
    ("sqrt", "n", 'n'),
    ("stop", "et", '-'),
];

struct Signature {
    params: Vec<Type>,
    gives: Type,
    /// Things whose position it changes, itself or through the functions it calls.
    moves: Vec<Kind>,
}

struct Checker<'a> {
    components: HashMap<&'a str, Vec<(&'a str, Type)>>,
    scene: &'a [SceneEntity],
    /// Component lists of everything the scene or a `spawn` makes.
    shapes: Vec<Vec<&'a str>>,
    functions: HashMap<&'a str, Signature>,
    vars: Vec<Option<Type>>,
    locals: Vec<(&'a str, Type)>,
    loops: usize,
    /// What the `near` loops around the current line search.
    near: Vec<Kind>,
    moves: Vec<Kind>,
    gives: Type,
    errors: Vec<Error>,
}

pub fn check(program: &Program, scene: &[SceneEntity]) -> Vec<Error> {
    let mut c = Checker {
        components: ENGINE.iter().map(|(name, fields)| (*name, fields.to_vec())).collect(),
        scene,
        shapes: scene.iter().map(|e| e.components.iter().map(String::as_str).collect()).collect(),
        functions: HashMap::new(),
        vars: vec![],
        locals: vec![],
        loops: 0,
        near: vec![],
        moves: vec![],
        gives: Nothing,
        errors: vec![],
    };
    c.declare_components(&program.components);
    let bodies = program.handlers.iter().map(|h| &h.body).chain(program.functions.iter().map(|f| &f.body));
    for body in bodies {
        visit(body, &mut |s| {
            if let StmtKind::Spawn(inits) = &s.kind {
                c.shapes.push(inits.iter().map(|i| i.component.as_str()).collect());
            }
        });
    }
    let mut by_name = HashMap::new();
    for f in &program.functions {
        if BUILTINS.iter().any(|b| b.0 == f.name) {
            c.error(f.pos, format!("`{}` is a built-in function; pick another name.", f.name));
            continue;
        }
        if by_name.contains_key(f.name.as_str()) {
            c.error(f.pos, format!("there is already a function `{}`.", f.name));
            continue;
        }
        by_name.insert(f.name.as_str(), f);
        let mut gives = false;
        visit(&f.body, &mut |s| gives |= matches!(s.kind, StmtKind::Return(Some(_))));
        let params = f.params.iter().map(|_| c.var()).collect();
        let gives = if gives { c.var() } else { Nothing };
        c.functions.insert(&f.name, Signature { params, gives, moves: vec![] });
    }
    // A function is checked after the ones it calls, so that their types and moves are known.
    let mut order = vec![];
    let mut seen = HashMap::new();
    for f in program.functions.iter().filter(|f| by_name.contains_key(f.name.as_str())) {
        if let Err(e) = callees_first(f, &by_name, &mut seen, &mut order, 0) {
            c.errors.push(e);
        }
    }
    for f in order {
        let signature = &c.functions[f.name.as_str()];
        let params = signature.params.clone();
        c.gives = signature.gives.clone();
        for ((pos, name), t) in f.params.iter().zip(params) {
            c.local(*pos, name, t);
        }
        c.body(&f.body);
        if c.gives != Nothing && !always_returns(&f.body) {
            c.error(f.pos, format!("`{}` returns a value on some paths but can also end without one.", f.name));
        }
        c.locals.clear();
        let moves = std::mem::take(&mut c.moves);
        if let Some(signature) = c.functions.get_mut(f.name.as_str()) {
            signature.moves = moves;
        }
    }
    c.gives = Nothing;
    for h in &program.handlers {
        c.body(&h.body);
    }
    c.errors.sort_by_key(|e| e.pos);
    c.errors
}

/// Adds `f` to `order` after everything it calls. In `seen`, false means "still being visited".
fn callees_first<'a>(
    f: &'a Function,
    by_name: &HashMap<&'a str, &'a Function>,
    seen: &mut HashMap<&'a str, bool>,
    order: &mut Vec<&'a Function>,
    depth: usize,
) -> Result<()> {
    if seen.contains_key(f.name.as_str()) {
        return Ok(());
    }
    if depth == 256 {
        return fail(f.pos, "too many functions call each other in a row here.");
    }
    seen.insert(&f.name, false);
    let mut result = Ok(());
    for (pos, name) in &f.calls {
        let Some(callee) = by_name.get(name.as_str()) else { continue };
        let visited = if seen.get(name.as_str()) == Some(&false) {
            fail(*pos, format!("`{name}` ends up calling itself here. Noira has no recursion; use a `for` loop."))
        } else {
            callees_first(callee, by_name, seen, order, depth + 1)
        };
        result = result.and(visited);
    }
    seen.insert(&f.name, true);
    order.push(f);
    result
}

/// Calls `f` on every statement, including the ones inside blocks.
fn visit<'a>(body: &'a [Stmt], f: &mut dyn FnMut(&'a Stmt)) {
    for s in body {
        f(s);
        match &s.kind {
            StmtKind::If(arms, otherwise) => {
                arms.iter().for_each(|a| visit(&a.1, f));
                otherwise.iter().for_each(|b| visit(b, f));
            }
            StmtKind::ForEach(.., body) | StmtKind::ForRange(.., body) => visit(body, f),
            _ => {}
        }
    }
}

fn always_returns(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::If(arms, Some(otherwise)) => arms.iter().all(|a| always_returns(&a.1)) && always_returns(otherwise),
        _ => false,
    })
}

/// " Did you mean `x`?" for the closest option, if one is close.
fn did_you_mean<'a>(word: &str, options: impl IntoIterator<Item = &'a str>) -> String {
    let distance = |option: &str| {
        let option: Vec<char> = option.chars().collect();
        let mut row: Vec<usize> = (0..=option.len()).collect();
        for (i, a) in word.chars().enumerate() {
            let mut diagonal = row[0];
            row[0] = i + 1;
            for (j, b) in option.iter().enumerate() {
                let above = row[j + 1];
                row[j + 1] = (diagonal + usize::from(a != *b)).min(above + 1).min(row[j] + 1);
                diagonal = above;
            }
        }
        row[option.len()]
    };
    // Any two short names are a couple of edits apart, so they need a closer match.
    let limit = if word.chars().count() < 4 { 1 } else { 2 };
    let best = options.into_iter().map(|o| (distance(o), o)).filter(|(d, o)| *d <= limit && *d < o.len()).min();
    best.map_or(String::new(), |(_, o)| format!(" Did you mean `{o}`?"))
}

/// A name that starts out as one scene entity can hold another one later.
fn widen(t: Type) -> Type {
    if let Thing(Kind::Id(_)) = t { Thing(Kind::Any) } else { t }
}

impl<'a> Checker<'a> {
    fn error(&mut self, pos: Pos, message: String) {
        self.errors.push(Error { pos, message });
    }
    /// Reports a mistake but lets checking go on.
    fn note(&mut self, result: Result<()>) {
        self.errors.extend(result.err());
    }

    fn declare_components(&mut self, components: &'a [Component]) {
        let names: HashSet<&str> =
            components.iter().map(|c| c.name.as_str()).chain(self.components.keys().copied()).collect();
        for c in components {
            if !c.name.starts_with(|c: char| c.is_ascii_uppercase()) {
                self.error(c.pos, format!("component names start with a capital letter, and `{}` doesn't.", c.name));
            }
            let mut fields: Vec<(&str, Type)> = vec![];
            for f in &c.fields {
                if fields.iter().any(|(n, _)| *n == f.name) {
                    self.error(f.pos, format!("`{}` already has a field `{}`.", c.name, f.name));
                    continue;
                }
                let t = match &f.default {
                    Default::Number(_) | Default::Whole(_) => Number,
                    Default::Bool(_) => Bool,
                    Default::Text(_) => Text,
                    Default::Color(_) => Color,
                    Default::Target(name) => {
                        if !names.contains(name.as_str()) {
                            let hint = did_you_mean(name, names.iter().copied());
                            self.error(f.pos, format!("there is no component `{name}`.{hint}"));
                        }
                        Thing(Kind::Has(name.clone()))
                    }
                };
                fields.push((&f.name, t));
            }
            if self.components.contains_key(c.name.as_str()) {
                self.error(c.pos, format!("there is already a component `{}`.", c.name));
            } else {
                self.components.insert(&c.name, fields);
            }
        }
    }

    // Types.

    fn var(&mut self) -> Type {
        self.vars.push(None);
        Var(self.vars.len() - 1)
    }
    fn known(&self, t: &Type) -> Type {
        match t {
            Var(i) => self.vars[*i].as_ref().map_or(Var(*i), |t| self.known(t)),
            List(item) => List(Box::new(self.known(item))),
            t => t.clone(),
        }
    }
    fn contains(t: &Type, var: usize) -> bool {
        match t {
            Var(i) => *i == var,
            List(item) => Self::contains(item, var),
            _ => false,
        }
    }
    /// Whether `got` can go where `want` is expected. Settles types that weren't known yet.
    fn fits(&mut self, want: &Type, got: &Type) -> bool {
        match (self.known(want), self.known(got)) {
            (Var(a), Var(b)) if a == b => true,
            (Var(i), t) | (t, Var(i)) => {
                let ok = !Self::contains(&t, i);
                if ok {
                    self.vars[i] = Some(widen(t));
                }
                ok
            }
            (List(a), List(b)) => self.fits(&a, &b),
            (Thing(Kind::Has(c)), Thing(Kind::Id(id))) => self.scene_has(&id, &c),
            (Thing(Kind::Has(a)), Thing(Kind::Has(b))) => a == b,
            (Thing(_), Thing(_)) => true,
            (a, b) => a == b,
        }
    }
    fn describe(&self, t: &Type) -> String {
        match self.known(t) {
            Number => "a number".into(),
            Bool => "true or false".into(),
            Text => "text".into(),
            Color => "a color".into(),
            Thing(Kind::Any) => "a thing".into(),
            Thing(Kind::Has(c)) => format!("a thing with `{c}`"),
            Thing(Kind::Id(id)) => format!("`{id}`"),
            List(item) => match *item {
                Thing(Kind::Has(c)) => format!("a list of things with `{c}`"),
                Thing(_) => "a list of things".into(),
                Number => "a list of numbers".into(),
                _ => "a list".into(),
            },
            Nothing => "nothing".into(),
            Var(_) => "a value".into(),
        }
    }
    fn expect(&mut self, pos: Pos, want: &Type, got: &Type) -> Result<()> {
        if self.fits(want, got) {
            return Ok(());
        }
        fail(pos, format!("expected {}, but this is {}.", self.describe(want), self.describe(got)))
    }
    fn want(&mut self, e: &'a Expr, want: &Type) -> Result<()> {
        let got = self.value(e)?;
        self.expect(e.pos, want, &got)
    }

    // Things and their components.

    fn scene_has(&self, id: &str, component: &str) -> bool {
        self.scene.iter().any(|e| e.id == id && e.components.iter().any(|c| c == component))
    }
    /// The components a thing might have.
    fn components_of(&self, kind: &Kind) -> Vec<&'a str> {
        let mut found: Vec<&str> = match kind {
            Kind::Any => vec![],
            Kind::Has(c) => self.shapes.iter().filter(|s| s.contains(&c.as_str())).flatten().copied().collect(),
            Kind::Id(id) => {
                self.scene.iter().filter(|e| e.id == *id).flat_map(|e| &e.components).map(String::as_str).collect()
            }
        };
        // Nothing in sight makes one, so it could have anything.
        if found.is_empty() && !matches!(kind, Kind::Id(_)) {
            found = self.components.keys().copied().collect();
        }
        found.sort();
        found.dedup();
        found.retain(|c| self.components.contains_key(c));
        found
    }
    /// The fields `thing.name` can reach: short name, component, name in the component, and type.
    fn short_fields(&self, kind: &Kind) -> Vec<(&'a str, &'a str, &'a str, Type)> {
        let mut found = vec![];
        for c in self.components_of(kind) {
            if ENGINE.iter().any(|e| e.0 == c) {
                found.extend(SHORT.iter().filter(|s| s.1 == c).map(|s| (s.0, c, s.2, Number)));
            } else {
                found.extend(self.components[c].iter().map(|(name, t)| (*name, c, *name, t.clone())));
            }
        }
        found
    }
    /// The component and type of `thing.name`.
    fn short_field(&self, pos: Pos, kind: &Kind, name: &str) -> Result<(&'a str, Type)> {
        let fields = self.short_fields(kind);
        let hits: Vec<_> = fields.iter().filter(|f| f.0 == name).collect();
        match hits[..] {
            [(_, component, _, t)] => return Ok((component, t.clone())),
            [] => {}
            _ => {
                let full: Vec<String> = hits.iter().map(|(_, c, field, _)| format!("`.{c}.{field}`")).collect();
                return fail(pos, format!("`.{name}` could be {}. Write the one you mean.", full.join(" or ")));
            }
        }
        let mut names: Vec<&str> = fields.iter().map(|f| f.0).collect();
        names.sort();
        names.dedup();
        let hint = did_you_mean(name, names.iter().copied());
        let who = match kind {
            Kind::Any => return fail(pos, format!("no component has a field `{name}`.{hint}")),
            Kind::Has(c) => format!("a thing with `{c}`"),
            Kind::Id(id) => format!("`{id}`"),
        };
        fail(pos, format!("{who} has no field `{name}`.{hint}{}", list_fields(&names)))
    }
    fn component(&self, pos: Pos, name: &str) -> Result<&[(&'a str, Type)]> {
        let Some(fields) = self.components.get(name) else {
            let hint = did_you_mean(name, self.components.keys().copied());
            return fail(pos, format!("there is no component `{name}`.{hint}"));
        };
        Ok(fields)
    }
    fn component_field(&self, pos: Pos, component: &str, name: &str) -> Result<Type> {
        let fields = self.component(pos, component)?;
        if let Some(f) = fields.iter().find(|f| f.0 == name) {
            return Ok(f.1.clone());
        }
        let names: Vec<&str> = fields.iter().map(|f| f.0).collect();
        let hint = did_you_mean(name, names.iter().copied());
        fail(pos, format!("`{component}` has no field `{name}`.{hint}{}", list_fields(&names)))
    }
    fn thing(&mut self, e: &'a Expr) -> Result<Kind> {
        let t = self.value(e)?;
        self.expect(e.pos, &Thing(Kind::Any), &t)?;
        Ok(if let Thing(kind) = self.known(&t) { kind } else { Kind::Any })
    }
    /// Checks `inner.name`. Gives back what `inner` is, the component the field belongs to, and its type.
    fn field(&mut self, pos: Pos, inner: &'a Expr, name: &str) -> Result<(Kind, &'a str, Type)> {
        if let ExprKind::Field(thing, component) = &inner.kind
            && let Some((component, _)) = self.components.get_key_value(component.as_str())
        {
            let component = *component;
            let kind = self.thing(thing)?;
            let t = self.component_field(pos, component, name)?;
            if !self.components_of(&kind).contains(&component) {
                return fail(inner.pos, format!("{} never has a `{component}`.", self.describe(&Thing(kind))));
            }
            return Ok((kind, component, t));
        }
        let kind = self.thing(inner)?;
        if self.components.contains_key(name) {
            return fail(pos, format!("`{name}` is a component; add the field you want, as in `.{name}.field`."));
        }
        let (component, t) = self.short_field(pos, &kind, name)?;
        Ok((kind, component, t))
    }

    /// Notes that things of this kind move, which a `near` loop searching for them can't allow.
    fn moved(&mut self, pos: Pos, kind: Kind) -> Result<()> {
        let clash = self.near.iter().any(|searched| match (searched, &kind) {
            (Kind::Any, _) | (_, Kind::Any) => true,
            (Kind::Has(a), Kind::Has(b)) => {
                a == b || self.shapes.iter().any(|s| s.contains(&a.as_str()) && s.contains(&b.as_str()))
            }
            (Kind::Has(c), Kind::Id(id)) | (Kind::Id(id), Kind::Has(c)) => self.scene_has(id, c),
            (a, b) => a == b,
        });
        if !self.moves.contains(&kind) {
            self.moves.push(kind);
        }
        if clash {
            return fail(pos, "this could move a thing the `near` loop is searching. Move it in a loop of its own.");
        }
        Ok(())
    }

    // Expressions.

    /// The type of an expression that has to have a value.
    fn value(&mut self, e: &'a Expr) -> Result<Type> {
        match self.expr(e)? {
            Nothing => fail(e.pos, "this function gives no value back."),
            t => Ok(t),
        }
    }
    fn expr(&mut self, e: &'a Expr) -> Result<Type> {
        Ok(match &e.kind {
            ExprKind::Number(_) => Number,
            ExprKind::Bool(_) => Bool,
            ExprKind::Text(_) => Text,
            ExprKind::Color(_) => Color,
            ExprKind::Name(name) => {
                if let Some((_, t)) = self.locals.iter().rev().find(|(n, _)| n == name) {
                    return Ok(t.clone());
                }
                if self.scene.iter().any(|e| e.id == *name) {
                    return Ok(Thing(Kind::Id(name.clone())));
                }
                let names = self.locals.iter().map(|l| l.0).chain(self.scene.iter().map(|e| e.id.as_str()));
                let hint = did_you_mean(name, names);
                return fail(e.pos, format!("there is no `{name}` here or in the scene.{hint}"));
            }
            ExprKind::List(items) => {
                let item = self.var();
                for i in items {
                    self.want(i, &item)?;
                }
                List(Box::new(item))
            }
            ExprKind::All(component) => {
                self.component(e.pos, component)?;
                List(Box::new(Thing(Kind::Has(component.clone()))))
            }
            ExprKind::Call(name, args) => return self.call(e.pos, name, args),
            ExprKind::Field(inner, name) => self.field(e.pos, inner, name)?.2,
            ExprKind::Index(list, index) => {
                let item = self.var();
                self.want(list, &List(Box::new(item.clone())))?;
                self.want(index, &Number)?;
                item
            }
            ExprKind::Neg(inner) => {
                self.want(inner, &Number)?;
                Number
            }
            ExprKind::Not(inner) => {
                self.want(inner, &Bool)?;
                Bool
            }
            ExprKind::Binary(Op::Eq | Op::Ne, a, b) => {
                let (left, right) = (self.value(a)?, self.value(b)?);
                // Any two things can be compared, whatever components they have.
                let things = matches!((self.known(&left), self.known(&right)), (Thing(_), Thing(_)));
                if !things && !self.fits(&left, &right) {
                    let (left, right) = (self.describe(&left), self.describe(&right));
                    return fail(b.pos, format!("can't compare {left} with {right}."));
                }
                Bool
            }
            ExprKind::Binary(op, a, b) => {
                let logic = matches!(op, Op::And | Op::Or);
                let side = if logic { Bool } else { Number };
                self.want(a, &side)?;
                self.want(b, &side)?;
                if logic || matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge) { Bool } else { Number }
            }
        })
    }
    fn call(&mut self, pos: Pos, name: &str, args: &'a [Expr]) -> Result<Type> {
        let builtin = BUILTINS.iter().find(|b| b.0 == name);
        let letter = |c| match c {
            'n' => Number,
            'b' => Bool,
            't' => Text,
            'e' => Thing(Kind::Any),
            'l' => List(Box::new(Thing(Kind::Any))),
            _ => Nothing,
        };
        let (params, mut gives, moves) = if let Some((_, takes, gives)) = builtin {
            (takes.chars().map(letter).collect(), letter(*gives), vec![])
        } else if let Some(f) = self.functions.get(name) {
            (f.params.clone(), f.gives.clone(), f.moves.clone())
        } else {
            let names = BUILTINS.iter().map(|b| b.0).chain(self.functions.keys().copied());
            return fail(pos, format!("there is no function `{name}`.{}", did_you_mean(name, names)));
        };
        if params.len() != args.len() {
            let s = if params.len() == 1 { "" } else { "s" };
            return fail(pos, format!("`{name}` takes {} value{s}, but this gives it {}.", params.len(), args.len()));
        }
        for (param, arg) in params.iter().zip(args) {
            let got = self.value(arg)?;
            self.expect(arg.pos, param, &got)?;
            if let (Some((_, _, 'i')), List(item)) = (builtin, self.known(&got)) {
                gives = *item;
            }
        }
        for kind in moves {
            self.moved(pos, kind)?;
        }
        Ok(gives)
    }

    // Statements.

    fn local(&mut self, pos: Pos, name: &'a str, t: Type) {
        if self.locals.iter().any(|l| l.0 == name) {
            let fix = "Leave out `let` to change it, or pick another name.";
            self.error(pos, format!("there is already a `{name}` here. {fix}"));
        } else if self.scene.iter().any(|e| e.id == name) {
            self.error(pos, format!("`{name}` is the id of an entity in the scene; pick another name."));
        }
        self.locals.push((name, widen(t)));
    }
    fn body(&mut self, body: &'a [Stmt]) {
        let outer = self.locals.len();
        for s in body {
            let result = self.stmt(s);
            self.note(result);
        }
        self.locals.truncate(outer);
    }
    fn loop_body(&mut self, pos: Pos, name: &'a str, item: Type, body: &'a [Stmt]) {
        self.local(pos, name, item);
        self.loops += 1;
        self.body(body);
        self.loops -= 1;
        self.locals.pop();
    }
    fn stmt(&mut self, s: &'a Stmt) -> Result<()> {
        match &s.kind {
            StmtKind::Let(name, value) => {
                let result = self.value(value);
                // After a mistake the name still exists, so later lines don't report it again.
                let t = result.unwrap_or_else(|e| {
                    self.errors.push(e);
                    self.var()
                });
                self.local(s.pos, name, t);
            }
            StmtKind::Assign(target, op, value) => {
                let t = match &target.kind {
                    ExprKind::Field(inner, name) => {
                        let (kind, component, t) = self.field(target.pos, inner, name)?;
                        if component == "Position" {
                            self.moved(s.pos, kind)?;
                        }
                        t
                    }
                    ExprKind::Name(name) if !self.locals.iter().any(|l| l.0 == name) => {
                        if self.scene.iter().any(|e| e.id == *name) {
                            return fail(s.pos, format!("`{name}` is an entity in the scene; set one of its fields."));
                        }
                        let hint = did_you_mean(name, self.locals.iter().map(|l| l.0));
                        return fail(
                            s.pos,
                            format!("there is no `{name}` yet. Write `let {name} = ...` to make it.{hint}"),
                        );
                    }
                    _ => self.value(target)?,
                };
                if op.is_some() {
                    self.expect(target.pos, &Number, &t)?;
                }
                self.want(value, &t)?;
            }
            StmtKind::If(arms, otherwise) => {
                for (condition, body) in arms {
                    let result = self.want(condition, &Bool);
                    self.note(result);
                    self.body(body);
                }
                if let Some(body) = otherwise {
                    self.body(body);
                }
            }
            StmtKind::ForEach(name, list, near, body) => {
                let item = self.var();
                let result = self.value(list);
                let result = result.and_then(|got| {
                    self.expect(list.pos, &List(Box::new(item.clone())), &got)?;
                    Ok(got)
                });
                // The list's own type says more than `item`, which forgets scene ids.
                let item = match result.map(|got| self.known(&got)) {
                    Ok(List(item)) => *item,
                    Ok(_) => item,
                    Err(e) => {
                        self.errors.push(e);
                        item
                    }
                };
                if let Some(near) = near {
                    let result = self.near(list.pos, &item, near);
                    let searched = result.unwrap_or_else(|e| {
                        self.errors.push(e);
                        Kind::Any
                    });
                    self.near.push(searched);
                }
                self.loop_body(s.pos, name, item, body);
                if near.is_some() {
                    self.near.pop();
                }
            }
            StmtKind::ForRange(name, from, to, body) => {
                for end in [from, to] {
                    let result = self.want(end, &Number);
                    self.note(result);
                }
                self.loop_body(s.pos, name, Number, body);
            }
            StmtKind::Spawn(inits) => {
                for (i, init) in inits.iter().enumerate() {
                    if inits[..i].iter().any(|other| other.component == init.component) {
                        self.error(init.pos, format!("this `spawn` already has a `{}`.", init.component));
                    }
                    self.component(init.pos, &init.component)?;
                    for (k, (pos, name, value)) in init.fields.iter().enumerate() {
                        if init.fields[..k].iter().any(|f| f.1 == *name) {
                            self.error(*pos, format!("`{name}` is already set on this line."));
                        }
                        let t = self.component_field(*pos, &init.component, name);
                        let result = t.and_then(|t| self.want(value, &t));
                        self.note(result);
                    }
                }
            }
            StmtKind::Call(call) => {
                self.expr(call)?;
            }
            StmtKind::Return(value) => match (value, self.gives.clone()) {
                (None, Nothing) => {}
                (None, _) => return fail(s.pos, "this function returns a value elsewhere, so it needs one here too."),
                (Some(_), Nothing) => return fail(s.pos, "only a function can return a value; write `return` alone."),
                (Some(value), gives) => self.want(value, &gives)?,
            },
            StmtKind::Break | StmtKind::Continue => {
                if self.loops == 0 {
                    return fail(s.pos, "this only works inside a `for` loop.");
                }
            }
        }
        Ok(())
    }
    /// Checks `near thing within distance`, and says what the loop searches.
    fn near(&mut self, pos: Pos, item: &Type, near: &'a Near) -> Result<Kind> {
        self.want(&near.within, &Number)?;
        let thing = self.thing(&near.thing)?;
        self.short_field(near.thing.pos, &thing, "x")?;
        if !self.fits(&Thing(Kind::Any), item) {
            return fail(pos, "`near` only works on a list of things, such as `all Enemy`.");
        }
        let Thing(kind) = self.known(item) else { return Ok(Kind::Any) };
        self.short_field(pos, &kind, "x")?;
        Ok(kind)
    }
}

fn list_fields(names: &[&str]) -> String {
    if names.is_empty() { " It has none.".into() } else { format!(" Its fields are {}.", names.join(", ")) }
}
