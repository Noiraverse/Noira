//! Finds mistakes before the game runs: unknown names, wrong types, wrong
//! numbers of values, and loops that couldn't be replayed exactly.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::engine::SHORT;
use crate::parse::KEYWORDS;
use crate::rules::{self, Checked};
use crate::{Error, Pos, SceneEntity, fail};

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq)]
enum Type {
    Number,
    Bool,
    Text,
    Color,
    Thing(Kind),
    /// A target, which may be empty or destroyed until a rule checks it.
    Maybe(Kind),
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

/// Built-in functions: name, values taken, value given back.
/// `n` number, `b` true/false, `t` text, `e` thing, `l` list of things, `i` an item of the first value, `-` nothing.
pub const BUILTINS: [(&str, &str, char); 25] = [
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
    /// Whether it can destroy things or set targets, which undoes what a rule has checked.
    unsettles: bool,
}

struct Checker<'a> {
    engine: &'a [Component],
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
    /// Targets known to be there, as written: `enemy.target`.
    checked: Vec<String>,
    /// Whether the expression checked last was one of them.
    was_target: bool,
    /// How many times something has undone that.
    unsettled: usize,
    /// Every call in the program.
    calls: Vec<(Pos, &'a str)>,
    out: Checked,
    lists: Vec<(Pos, Type)>,
    /// Conditions whose type wasn't known yet, such as a function's own parameter.
    conditions: Vec<(Pos, Type)>,
    gives: Type,
    errors: Vec<Error>,
}

/// Gives back what each `thing.field` means, or every mistake.
pub fn check(
    program: &Program,
    engine: &[Component],
    scene: &[SceneEntity],
    others: &[SceneEntity],
) -> std::result::Result<Checked, Vec<Error>> {
    let mut c = Checker {
        engine,
        components: HashMap::new(),
        scene,
        shapes: scene.iter().chain(others).map(|e| e.components.iter().map(|c| c.name.as_str()).collect()).collect(),
        functions: HashMap::new(),
        vars: vec![],
        locals: vec![],
        loops: 0,
        near: vec![],
        moves: vec![],
        checked: vec![],
        was_target: false,
        unsettled: 0,
        calls: program.calls.iter().map(|(pos, name)| (*pos, name.as_str())).collect(),
        out: Checked::default(),
        lists: vec![],
        conditions: vec![],
        gives: Nothing,
        errors: vec![],
    };
    c.declare_components(engine);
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
        c.small(f.pos, "function", &f.name);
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
        c.functions.insert(&f.name, Signature { params, gives, moves: vec![], unsettles: false });
    }
    // A function is checked after the ones it calls, so that their types and moves are known.
    let mut order = vec![];
    let mut seen = HashMap::new();
    for f in program.functions.iter().filter(|f| by_name.contains_key(f.name.as_str())) {
        if let Err(e) = callees_first(f, &program.calls, &by_name, &mut seen, &mut order, 0) {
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
        let unsettled = c.unsettled;
        c.body(&f.body);
        if c.gives != Nothing && !never_goes_on(&f.body, false) {
            c.error(f.pos, format!("`{}` returns a value on some paths but can also end without one.", f.name));
        }
        c.locals.clear();
        c.checked.clear();
        let moves = std::mem::take(&mut c.moves);
        if let Some(signature) = c.functions.get_mut(f.name.as_str()) {
            signature.moves = moves;
            signature.unsettles = c.unsettled > unsettled;
        }
    }
    c.gives = Nothing;
    for h in &program.handlers {
        c.body(&h.body);
        c.checked.clear();
    }
    for (pos, t) in std::mem::take(&mut c.conditions) {
        if !matches!(c.known(&t), Thing(_) | Maybe(_) | Var(_)) {
            let result = c.expect(pos, &Bool, &t);
            c.note(result);
        }
    }
    c.errors.sort_by_key(|e| e.pos);
    if !c.errors.is_empty() {
        return Err(c.errors);
    }
    let mut out = std::mem::take(&mut c.out);
    out.lists = c.lists.iter().map(|(pos, item)| (*pos, c.kind(item))).collect();
    let kinds = |s: &Signature| (s.params.iter().map(|p| c.kind(p)).collect(), c.kind(&s.gives));
    out.functions = c.functions.iter().map(|(name, s)| (name.to_string(), kinds(s))).collect();
    Ok(out)
}

/// Adds `f` to `order` after everything it calls. In `seen`, false means "still being visited".
fn callees_first<'a>(
    f: &'a Function,
    calls: &'a [(Pos, String)],
    by_name: &HashMap<&'a str, &'a Function>,
    seen: &mut HashMap<&'a str, bool>,
    order: &mut Vec<&'a Function>,
    depth: usize,
) -> Result<()> {
    if seen.contains_key(f.name.as_str()) {
        return Ok(());
    }
    // The runner nests as deeply as the calls do, so this keeps its stack small.
    if depth == 64 {
        return fail(f.pos, "too many functions call each other in a row here.");
    }
    seen.insert(&f.name, false);
    let mut result = Ok(());
    for (pos, name) in &calls[f.calls.clone()] {
        let Some(callee) = by_name.get(name.as_str()) else { continue };
        let visited = if seen.get(name.as_str()) == Some(&false) {
            fail(*pos, format!("`{name}` ends up calling itself here. Noira has no recursion; use a `for` loop."))
        } else {
            callees_first(callee, calls, by_name, seen, order, depth + 1)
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

/// Whether every path through a block returns, or with `leaves` also ends in `break` or `continue`.
fn never_goes_on(body: &[Stmt], leaves: bool) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::Break | StmtKind::Continue => leaves,
        StmtKind::If(arms, Some(otherwise)) => {
            arms.iter().all(|a| never_goes_on(&a.1, leaves)) && never_goes_on(otherwise, leaves)
        }
        _ => false,
    })
}

/// A thing as it is written, such as `enemy.target`. Only a name and its fields can be checked for being there.
fn path(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Name(name) => Some(name.clone()),
        ExprKind::Field(inner, name) => Some(format!("{}.{name}", path(inner)?)),
        _ => None,
    }
}

/// The things that are there if `e` turns out as `outcome`.
fn found(e: &Expr, outcome: bool) -> Vec<String> {
    match &e.kind {
        ExprKind::Not(inner) => found(inner, !outcome),
        ExprKind::Binary(Op::And, a, b) if outcome => [found(a, true), found(b, true)].concat(),
        ExprKind::Binary(Op::Or, a, b) if !outcome => [found(a, false), found(b, false)].concat(),
        _ if outcome => path(e).into_iter().collect(),
        _ => vec![],
    }
}

/// " Did you mean `x`?" for the closest option, if one is close.
pub fn did_you_mean<'a>(word: &str, options: impl IntoIterator<Item = &'a str>) -> String {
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
    fn note<T>(&mut self, result: Result<T>) {
        self.errors.extend(result.err());
    }

    /// Components start with a capital letter, and everything else with a small one, so they can't be mixed up.
    fn small(&mut self, pos: Pos, what: &str, name: &str) {
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            let better = name[..1].to_lowercase() + &name[1..];
            self.error(pos, format!("{what} names start with a small letter: write `{better}`, not `{name}`."));
        }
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
                self.small(f.pos, "field", &f.name);
                if KEYWORDS.contains(&f.name.as_str()) && !self.is_engines(&c.name) {
                    self.error(f.pos, format!("`{}` is a word Noira uses itself; pick another name.", f.name));
                }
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
                        Maybe(Kind::Has(name.clone()))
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
    /// The type in the form the rules keep. What nothing tells can be anything, since no value ever gets there.
    fn kind(&self, t: &Type) -> rules::Kind {
        match self.known(t) {
            Number | Var(_) => rules::Kind::Number,
            Bool => rules::Kind::Bool,
            Text => rules::Kind::Text,
            Color => rules::Kind::Color,
            Thing(_) | Maybe(_) => rules::Kind::Thing,
            List(item) => rules::Kind::List(Box::new(self.kind(&item))),
            Nothing => rules::Kind::Nothing,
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
            (Maybe(kind), Var(i)) => {
                self.vars[i] = Some(widen(Thing(kind)));
                true
            }
            (Var(i), t) | (t, Var(i)) => {
                let ok = !Self::contains(&t, i);
                if ok {
                    self.vars[i] = Some(widen(t));
                }
                ok
            }
            (List(a), List(b)) => self.fits(&a, &b),
            (Thing(want) | Maybe(want), Thing(got)) | (Maybe(want), Maybe(got)) => match (want, got) {
                (Kind::Has(c), Kind::Id(id)) => self.scene_has(&id, &c),
                (Kind::Has(a), Kind::Has(b)) => a == b,
                _ => true,
            },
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
            Maybe(_) => "a target that may be empty".into(),
            List(item) => match *item {
                Thing(Kind::Has(c)) => format!("a list of things with `{c}`"),
                Thing(_) => "a list of things".into(),
                Maybe(_) => "a list of targets that may be empty".into(),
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
        let want = match self.known(want) {
            Maybe(kind) => Thing(kind),
            want => want,
        };
        fail(pos, format!("expected {}, but this is {}.", self.describe(&want), self.describe(got)))
    }
    /// Reports a target that is used without checking it.
    fn there(&mut self, e: &Expr, t: &Type) -> Result<()> {
        if !matches!(self.known(t), Maybe(_)) {
            return Ok(());
        }
        let fix = match path(e) {
            Some(path) => format!("Check it first with `if {path}`."),
            None => "Give it a name with `let` and check that with `if`.".into(),
        };
        fail(e.pos, format!("this target may be empty or destroyed. {fix}"))
    }
    /// Checks that `e` fits, and gives back its own type.
    fn want(&mut self, e: &'a Expr, want: &Type) -> Result<Type> {
        let got = self.value(e)?;
        if matches!(self.known(want), Thing(_)) {
            self.there(e, &got)?;
        }
        self.expect(e.pos, want, &got)?;
        Ok(got)
    }
    /// A condition is true or false, or a thing, which counts as true while it is in the game.
    fn condition(&mut self, e: &'a Expr) -> Result<()> {
        let got = self.value(e)?;
        match self.known(&got) {
            Thing(_) | Maybe(_) => {}
            // Later lines, or the function's caller, will tell.
            Var(_) => self.conditions.push((e.pos, got)),
            _ => self.expect(e.pos, &Bool, &got)?,
        }
        Ok(())
    }

    // Targets that were checked.

    /// Forgets every check: anything may have been destroyed.
    fn unsettle(&mut self) {
        self.checked.clear();
        self.unsettled += 1;
    }
    /// Forgets the checks that setting `target` can undo.
    fn set(&mut self, target: &Expr) {
        match &target.kind {
            ExprKind::Name(name) => self.checked.retain(|c| c.split('.').next() != Some(name)),
            ExprKind::Field(_, name) => self.checked.retain(|c| c.split('.').skip(1).all(|part| part != name)),
            _ => {}
        }
    }
    /// Checks a condition. Gives back the targets it finds when it holds, and when it doesn't.
    fn branch(&mut self, e: &'a Expr) -> (Vec<String>, Vec<String>) {
        let unsettled = self.unsettled;
        let result = self.condition(e);
        self.note(result);
        if self.unsettled == unsettled { (found(e, true), found(e, false)) } else { (vec![], vec![]) }
    }
    /// Forgets the checks that some round of a loop undoes, because the next round comes back to its start.
    fn enter_loop(&mut self, start: Pos, body: &'a [Stmt]) {
        // Each statement is on lines of its own, so the lines tell which calls are inside.
        let mut last = start.line;
        let mut targets = vec![];
        visit(body, &mut |s| {
            last = last.max(s.pos.line);
            match &s.kind {
                StmtKind::Spawn(inits) => last = inits.iter().map(|i| i.pos.line).fold(last, usize::max),
                StmtKind::Assign(target, ..) => targets.push(target),
                _ => {}
            }
        });
        targets.into_iter().for_each(|t| self.set(t));
        let inside = |c: &&(Pos, &str)| (start.line + 1..=last).contains(&c.0.line);
        if self.calls.iter().filter(inside).any(|c| self.unsettles(c.1)) {
            self.checked.clear();
        }
    }
    fn unsettles(&self, function: &str) -> bool {
        matches!(function, "destroy" | "clear") || self.functions.get(function).is_some_and(|f| f.unsettles)
    }

    // Things and their components.

    fn scene_has(&self, id: &str, component: &str) -> bool {
        self.scene.iter().any(|e| e.id == id && e.components.iter().any(|c| c.name == component))
    }
    /// The components a thing might have.
    fn components_of(&self, kind: &Kind) -> Vec<&'a str> {
        let mut found: Vec<&str> = match kind {
            Kind::Any => vec![],
            Kind::Has(c) => self.shapes.iter().filter(|s| s.contains(&c.as_str())).flatten().copied().collect(),
            Kind::Id(id) => {
                let entity = self.scene.iter().filter(|e| e.id == *id);
                entity.flat_map(|e| &e.components).map(|c| c.name.as_str()).collect()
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
    fn is_engines(&self, component: &str) -> bool {
        self.engine.iter().any(|e| e.name == component)
    }
    /// Where the scene gives a thing of this kind the component, for an error message.
    fn scene_line(&self, kind: &Kind, component: &str) -> String {
        let entity = self.scene.iter().filter(|e| match kind {
            Kind::Any => false,
            Kind::Has(c) => c != component && e.components.iter().any(|other| other.name == *c),
            Kind::Id(id) => e.id == *id,
        });
        let mut found = entity.flat_map(|e| e.components.iter().map(move |c| (e, c)));
        match found.find(|(_, c)| c.name == component) {
            // NoirEngine puts scenes together from several files, and then gives no lines.
            Some((e, c)) if c.line == 0 => format!(" (`{}` in the scene)", e.id),
            Some((_, c)) => format!(" (line {} of the scene)", c.line),
            None => String::new(),
        }
    }
    /// The fields `thing.name` can reach: short name, component, name in the component, and type.
    fn short_fields(&self, kind: &Kind) -> Vec<(&'a str, &'a str, &'a str, Type)> {
        let mut found = vec![];
        for c in self.components_of(kind) {
            if self.is_engines(c) {
                found.extend(SHORT.iter().filter(|s| s.1 == c).map(|s| (s.0, c, s.2, Number)));
            } else {
                found.extend(self.components[c].iter().map(|(name, t)| (*name, c, *name, t.clone())));
            }
        }
        found
    }
    /// The engine fields without a short name of their own. An `x` that isn't a place or a speed must be written out.
    fn engine_fields(&self, kind: &Kind) -> Vec<(&'a str, &'a str, &'a str, Type)> {
        let short = |name: &str| name == "z" || SHORT.iter().any(|s| s.0 == name);
        let engines = self.components_of(kind).into_iter().filter(|c| self.is_engines(c));
        engines
            .flat_map(|c| self.components[c].iter().map(move |(name, t)| (*name, c, *name, t.clone())))
            .filter(|f| !short(f.0))
            .collect()
    }
    /// The component, field and type that `thing.name` means.
    fn short_field(&self, pos: Pos, kind: &Kind, name: &str) -> Result<(&'a str, &'a str, Type)> {
        let fields = self.short_fields(kind);
        let mut hits: Vec<_> = fields.iter().filter(|f| f.0 == name).collect();
        // The engine's other fields. When a thing could be anything, the program's own fields come first.
        let engines = self.engine_fields(kind);
        let sure = match kind {
            Kind::Any => false,
            Kind::Has(c) => self.shapes.iter().any(|s| s.contains(&c.as_str())),
            Kind::Id(_) => true,
        };
        if sure || hits.is_empty() {
            hits.extend(engines.iter().filter(|f| f.0 == name));
        }
        match hits[..] {
            [(_, component, field, t)] => return Ok((component, field, t.clone())),
            [] => {}
            _ => {
                let full = hits.iter().map(|(_, c, field, _)| format!("`.{c}.{field}`{}", self.scene_line(kind, c)));
                let full: Vec<String> = full.collect();
                return fail(pos, format!("`.{name}` could be {}. Write the one you mean.", full.join(" or ")));
            }
        }
        let mut names: Vec<&str> = fields.iter().map(|f| f.0).collect();
        names.sort();
        names.dedup();
        let hint = did_you_mean(name, names.iter().copied().chain(engines.iter().map(|f| f.0)));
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
        self.there(e, &t)?;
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
            self.out.meanings.insert(pos, (component.into(), name.into()));
            return Ok((kind, component, t));
        }
        let kind = self.thing(inner)?;
        if self.components.contains_key(name) {
            return fail(pos, format!("`{name}` is a component; add the field you want, as in `.{name}.field`."));
        }
        let (component, field, t) = self.short_field(pos, &kind, name)?;
        self.out.meanings.insert(pos, (component.into(), field.into()));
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
        let t = self.unchecked(e)?;
        // A target that was checked is a thing like any other.
        if let Maybe(kind) = self.known(&t)
            && path(e).is_some_and(|p| self.checked.contains(&p))
        {
            self.was_target = true;
            return Ok(Thing(kind));
        }
        self.was_target = false;
        Ok(t)
    }
    fn unchecked(&mut self, e: &'a Expr) -> Result<Type> {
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
                self.lists.push((e.pos, item.clone()));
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
                self.condition(inner)?;
                Bool
            }
            ExprKind::Binary(Op::Eq | Op::Ne, a, b) => {
                let (left, right) = (self.value(a)?, self.value(b)?);
                // Any two things can be compared, whatever components they have.
                let things = [&left, &right].iter().all(|t| matches!(self.known(t), Thing(_) | Maybe(_)));
                if !things && !self.fits(&left, &right) {
                    let (left, right) = (self.describe(&left), self.describe(&right));
                    return fail(b.pos, format!("can't compare {left} with {right}."));
                }
                Bool
            }
            ExprKind::Binary(op @ (Op::And | Op::Or), a, b) => {
                let (unsettled, before) = (self.unsettled, self.checked.len());
                self.condition(a)?;
                // The right side only counts when the left side didn't settle it.
                if self.unsettled == unsettled {
                    self.checked.extend(found(a, *op == Op::And));
                }
                self.condition(b)?;
                self.checked.truncate(before);
                Bool
            }
            ExprKind::Binary(op, a, b) => {
                self.want(a, &Number)?;
                self.want(b, &Number)?;
                if matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge) { Bool } else { Number }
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
            let mut got = self.value(arg)?;
            // Built-in functions and loops skip what is gone from a list.
            if let (Some(_), List(item)) = (builtin, self.known(&got))
                && let Maybe(kind) = *item
            {
                got = List(Box::new(Thing(kind)));
            }
            // Destroying a target that is already gone does nothing.
            if matches!(self.known(param), Thing(_)) && name != "destroy" {
                self.there(arg, &got)?;
            }
            if name != "destroy" || !matches!(self.known(&got), Maybe(_)) {
                self.expect(arg.pos, param, &got)?;
            }
            if let (Some((_, _, 'i')), List(item)) = (builtin, self.known(&got)) {
                gives = *item;
            }
        }
        for kind in moves {
            self.moved(pos, kind)?;
        }
        if self.unsettles(name) {
            self.unsettle();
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
        self.small(pos, "variable", name);
        self.checked.retain(|c| c.split('.').next() != Some(name));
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
        self.enter_loop(pos, body);
        let checked = self.checked.clone();
        self.loops += 1;
        self.body(body);
        self.loops -= 1;
        self.checked = checked;
        self.locals.pop();
    }
    fn stmt(&mut self, s: &'a Stmt) -> Result<()> {
        match &s.kind {
            StmtKind::Let(name, value) => {
                let result = self.value(value);
                let target = std::mem::take(&mut self.was_target);
                // After a mistake the name still exists, so later lines don't report it again.
                let t = result.unwrap_or_else(|e| {
                    self.errors.push(e);
                    self.var()
                });
                // A checked target can still be destroyed later, so its new name needs the same checks.
                match t {
                    Thing(kind) if target => {
                        self.local(s.pos, name, Maybe(kind));
                        self.checked.push(name.clone());
                    }
                    t => self.local(s.pos, name, t),
                }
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
                    _ => self.unchecked(target)?,
                };
                if op.is_some() {
                    self.expect(target.pos, &Number, &t)?;
                }
                let got = self.want(value, &t)?;
                self.set(target);
                if matches!(self.known(&t), Maybe(_)) {
                    // A function that does this undoes what its caller has checked.
                    if matches!(target.kind, ExprKind::Field(..)) {
                        self.unsettled += 1;
                    }
                    if let (Thing(_), Some(path)) = (self.known(&got), path(target)) {
                        self.checked.push(path);
                    }
                }
            }
            StmtKind::If(arms, otherwise) => {
                // What is checked at the end of each arm that goes on below the `if`.
                let mut ends = vec![];
                for (condition, body) in arms {
                    let (yes, no) = self.branch(condition);
                    let before = self.checked.clone();
                    self.checked.extend(yes);
                    self.body(body);
                    let end = std::mem::replace(&mut self.checked, before);
                    if !never_goes_on(body, true) {
                        ends.push(end);
                    }
                    self.checked.extend(no);
                }
                let otherwise = otherwise.as_deref().unwrap_or_default();
                self.body(otherwise);
                if !never_goes_on(otherwise, true) {
                    ends.push(std::mem::take(&mut self.checked));
                }
                let mut ends = ends.into_iter();
                self.checked = ends.next().unwrap_or_default();
                ends.for_each(|end| self.checked.retain(|c| end.contains(c)));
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
                    Ok(List(item)) => match *item {
                        // The loop skips what is gone.
                        Maybe(kind) => Thing(kind),
                        item => item,
                    },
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
                (Some(value), gives) => _ = self.want(value, &gives)?,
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
