//! Finds mistakes in a program, and works out the type of every expression.

use std::collections::HashMap;

use super::Type::*;
use super::*;
use crate::check::did_you_mean;

/// Built-in functions: name, types taken, type given back.
/// `i` int, `n` number, `b` bool, `t` text, `I` list of ints, `T` list of texts, `-` nothing. The others depend on
/// what they get: `l` any list, `s` text or a list, `e` an item of the first value, `=` the type of the first value,
/// `v` int, number or bool, `c` int or number.
pub const BUILTINS: [(&str, &str, char); 32] = [
    ("args", "", 'T'),
    ("bit_and", "ii", 'i'),
    ("bit_or", "ii", 'i'),
    ("can_read", "t", 'b'),
    ("changed_at", "t", 'i'),
    ("clock", "", 'i'),
    ("embed", "t", 't'),
    ("exists", "t", 'b'),
    ("exit", "i", '-'),
    ("exit_code", "i", 'i'),
    ("finished", "i", 'b'),
    ("from_bytes", "I", 't'),
    ("int", "c", 'i'),
    ("join", "Tt", 't'),
    ("kill", "i", '-'),
    ("length", "s", 'i'),
    ("number", "c", 'n'),
    ("own_path", "", 't'),
    ("pop", "l", 'e'),
    ("print", "t", '-'),
    ("print_error", "t", '-'),
    ("push", "le", '-'),
    ("read_file", "t", 't'),
    ("run", "tT", 'i'),
    ("shift_left", "ii", 'i'),
    ("shift_right", "ii", 'i'),
    ("sleep", "i", '-'),
    ("slice", "sii", '='),
    ("start", "tTtt", 'i'),
    ("text", "v", 't'),
    ("write_bytes", "tI", '-'),
    ("write_file", "tt", '-'),
];

struct Signature {
    params: Vec<Type>,
    gives: Type,
}

struct Checker {
    folder: PathBuf,
    records: HashMap<String, Vec<(String, Type)>>,
    functions: HashMap<String, Signature>,
    locals: Vec<(String, Type)>,
    loops: usize,
    /// Records known to be there, as written: `node.left`.
    checked: Vec<String>,
    /// How many calls could have undone that.
    unsettled: usize,
    gives: Type,
    mistakes: Vec<Mistake>,
}

/// Every mistake in the program, in the order they are written.
pub fn check(program: &mut Program) -> std::result::Result<(), Vec<Mistake>> {
    let mut c = Checker {
        folder: program.folder.clone(),
        records: HashMap::new(),
        functions: HashMap::new(),
        locals: vec![],
        loops: 0,
        checked: vec![],
        unsettled: 0,
        gives: Nothing,
        mistakes: vec![],
    };
    for r in &program.records {
        if !r.name.starts_with(|c: char| c.is_ascii_uppercase()) {
            c.mistake(r.at, format!("record names start with a capital letter, and `{}` doesn't.", r.name));
        }
        let mut fields: Vec<(String, Type)> = vec![];
        for f in &r.fields {
            c.small(f.at, "field", &f.name);
            if fields.iter().any(|(name, _)| *name == f.name) {
                c.mistake(f.at, format!("`{}` already has a field `{}`.", r.name, f.name));
            }
            fields.push((f.name.clone(), f.ty.clone()));
        }
        if c.records.insert(r.name.clone(), fields).is_some() {
            c.mistake(r.at, format!("there is already a record `{}`.", r.name));
        }
    }
    for r in &mut program.records {
        for f in &mut r.fields {
            c.known_type(f.at, &f.ty);
            if let Some(default) = &mut f.default {
                let result = c.value(default, None);
                c.note(result);
            }
        }
    }
    for f in &program.functions {
        c.small(f.at, "function", &f.name);
        if BUILTINS.iter().any(|b| b.0 == f.name) {
            c.mistake(f.at, format!("`{}` is a built-in function; pick another name.", f.name));
        }
        f.params.iter().for_each(|(at, _, ty)| c.known_type(*at, ty));
        c.known_type(f.at, &f.gives);
        if f.name == "main" && (!f.params.is_empty() || f.gives != Nothing) {
            c.mistake(f.at, "`main` takes nothing and gives nothing back. Use `args()` and `exit(1)`.".into());
        }
        let signature = Signature { params: f.params.iter().map(|p| p.2.clone()).collect(), gives: f.gives.clone() };
        if c.functions.insert(f.name.clone(), signature).is_some() {
            c.mistake(f.at, format!("there is already a function `{}`.", f.name));
        }
    }
    if !c.functions.contains_key("main") {
        c.mistake(At { file: 0, line: 1, col: 1 }, "a program starts at `fn main()`, and this one has none.".into());
    }
    for f in &mut program.functions {
        c.gives = f.gives.clone();
        for (at, name, ty) in &f.params {
            c.local(*at, name, ty.clone());
        }
        c.body(&mut f.body);
        if c.gives != Nothing && !never_goes_on(&f.body, false) {
            c.mistake(f.at, format!("`{}` has to return a value, and can end without one.", f.name));
        }
        c.locals.clear();
        c.checked.clear();
    }
    c.mistakes.sort_by_key(|m| m.at);
    if c.mistakes.is_empty() { Ok(()) } else { Err(c.mistakes) }
}

/// Whether every path through a block returns, or with `leaves` also ends in `break` or `continue`.
fn never_goes_on(body: &[Stmt], leaves: bool) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::Break | StmtKind::Continue => leaves,
        StmtKind::If(arms, otherwise) => {
            arms.iter().all(|a| never_goes_on(&a.1, leaves)) && never_goes_on(otherwise, leaves)
        }
        StmtKind::While(condition, body) => matches!(condition.kind, ExprKind::Bool(true)) && !breaks(body),
        _ => false,
    })
}
/// Whether a block has a `break` for the loop it is in.
fn breaks(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Break => true,
        StmtKind::If(arms, otherwise) => arms.iter().any(|a| breaks(&a.1)) || breaks(otherwise),
        _ => false,
    })
}
/// The names that a block sets.
fn sets(body: &[Stmt], names: &mut Vec<String>) {
    for s in body {
        match &s.kind {
            StmtKind::Assign(Expr { kind: ExprKind::Name(name), .. }, ..) => names.push(name.clone()),
            StmtKind::If(arms, otherwise) => {
                arms.iter().for_each(|a| sets(&a.1, names));
                sets(otherwise, names);
            }
            StmtKind::While(_, body) | StmtKind::ForEach(_, _, body) | StmtKind::ForRange(_, _, _, body) => {
                sets(body, names);
            }
            _ => {}
        }
    }
}

/// A record as it is written, such as `node.left`. Only a name and its fields can be checked for being there.
fn path(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Name(name) => Some(name.clone()),
        ExprKind::Field(inner, name) => Some(format!("{}.{name}", path(inner)?)),
        _ => None,
    }
}
/// The records that are there if `e` turns out as `outcome`.
fn found(e: &Expr, outcome: bool) -> Vec<String> {
    match &e.kind {
        ExprKind::Not(inner) => found(inner, !outcome),
        ExprKind::Binary(Op::And, a, b) if outcome => [found(a, true), found(b, true)].concat(),
        ExprKind::Binary(Op::Or, a, b) if !outcome => [found(a, false), found(b, false)].concat(),
        _ if outcome => path(e).into_iter().collect(),
        _ => vec![],
    }
}
/// Another function can change a field, but not a name of this one.
fn only_names(paths: &mut Vec<String>) {
    paths.retain(|p| !p.contains('.'));
}

fn describe(ty: &Type) -> String {
    match ty {
        Int => "an int".into(),
        Number => "a number".into(),
        Bool => "true or false".into(),
        Text => "text".into(),
        List(item) => format!("a list `[{}]`", written(item)),
        Record(name) => format!("a `{name}`"),
        Maybe(name) => format!("a `{name}` that may be empty"),
        Nothing => "nothing".into(),
        Empty => "`none`".into(),
    }
}
pub fn written(ty: &Type) -> String {
    match ty {
        Int => "int".into(),
        Number => "number".into(),
        Bool => "bool".into(),
        Text => "text".into(),
        List(item) => format!("[{}]", written(item)),
        Record(name) => name.clone(),
        Maybe(name) => format!("{name}?"),
        Nothing | Empty => "none".into(),
    }
}
fn fits(want: &Type, got: &Type) -> bool {
    match (want, got) {
        (Maybe(_), Empty) => true,
        (Maybe(a), Record(b)) => a == b,
        (a, b) => a == b,
    }
}
fn expect(at: At, want: &Type, got: &Type) -> Result<()> {
    if fits(want, got) {
        return Ok(());
    }
    let hint = match (want, got) {
        (Number, Int) => " `number(...)` turns it into one, and `1.0` is a number.",
        (Int, Number) => " `int(...)` drops the part after the dot.",
        (Text, Int | Number | Bool) => " `text(...)` turns it into text.",
        (Record(_), Maybe(_)) => " Check it first with `if`.",
        _ => "",
    };
    fail(at, format!("expected {}, but this is {}.{hint}", describe(want), describe(got)))
}

impl Checker {
    fn mistake(&mut self, at: At, message: String) {
        self.mistakes.push(Mistake { at, message });
    }
    /// Reports a mistake but lets checking go on.
    fn note<T>(&mut self, result: Result<T>) {
        self.mistakes.extend(result.err());
    }
    fn small(&mut self, at: At, what: &str, name: &str) {
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            let better = name[..1].to_lowercase() + &name[1..];
            self.mistake(at, format!("{what} names start with a small letter: write `{better}`, not `{name}`."));
        }
    }
    fn known_type(&mut self, at: At, ty: &Type) {
        match ty {
            List(item) => self.known_type(at, item),
            Record(name) | Maybe(name) if !self.records.contains_key(name) => {
                let names = self.records.keys().map(String::as_str).chain(["int", "number", "bool", "text"]);
                let hint = did_you_mean(name, names);
                self.mistake(at, format!("there is no type `{name}`.{hint}"));
            }
            _ => {}
        }
    }

    // Expressions.

    /// Checks an expression that has to have a value, and gives back its type. `want` tells what `[]` is a list of.
    fn value(&mut self, e: &mut Expr, want: Option<&Type>) -> Result<Type> {
        let ty = self.expr(e, want)?;
        if ty == Nothing {
            return fail(e.at, "this function gives no value back.");
        }
        Ok(ty)
    }
    fn want(&mut self, e: &mut Expr, want: &Type) -> Result<Type> {
        let got = self.value(e, Some(want))?;
        expect(e.at, want, &got)?;
        Ok(got)
    }
    /// A condition is true or false, or a record, which counts as true when it is there.
    fn condition(&mut self, e: &mut Expr) -> Result<()> {
        match self.value(e, None)? {
            Bool | Record(_) | Maybe(_) => Ok(()),
            got => expect(e.at, &Bool, &got),
        }
    }
    /// Checks a condition. Gives back the records that are there when it holds, and when it doesn't.
    fn branch(&mut self, e: &mut Expr) -> (Vec<String>, Vec<String>) {
        let unsettled = self.unsettled;
        let result = self.condition(e);
        self.note(result);
        let (mut yes, mut no) = (found(e, true), found(e, false));
        if self.unsettled > unsettled {
            only_names(&mut yes);
            only_names(&mut no);
        }
        (yes, no)
    }
    /// Notes that something may have changed any field.
    fn unsettle(&mut self) {
        only_names(&mut self.checked);
        self.unsettled += 1;
    }

    fn expr(&mut self, e: &mut Expr, want: Option<&Type>) -> Result<Type> {
        let mut ty = self.unchecked(e, want)?;
        if let Maybe(name) = &ty
            && path(e).is_some_and(|p| self.checked.contains(&p))
        {
            ty = Record(name.clone());
        }
        e.ty = ty.clone();
        Ok(ty)
    }
    fn unchecked(&mut self, e: &mut Expr, want: Option<&Type>) -> Result<Type> {
        let at = e.at;
        Ok(match &mut e.kind {
            ExprKind::Int(_) => Int,
            ExprKind::Number(_) => Number,
            ExprKind::Bool(_) => Bool,
            ExprKind::Text(_) => Text,
            ExprKind::None => match want {
                Some(Maybe(name)) => Maybe(name.clone()),
                _ => Empty,
            },
            ExprKind::Name(name) => {
                if let Some((_, ty)) = self.locals.iter().find(|(n, _)| n == name) {
                    return Ok(ty.clone());
                }
                let hint = did_you_mean(name, self.locals.iter().map(|l| l.0.as_str()));
                return fail(at, format!("there is no `{name}` here.{hint}"));
            }
            ExprKind::List(items) => {
                let mut item = if let Some(List(item)) = want { Some((**item).clone()) } else { None };
                for i in items {
                    match &item {
                        Some(item) => _ = self.want(i, item)?,
                        None => item = Some(self.value(i, None)?),
                    }
                }
                match item {
                    Some(item) if item != Empty => List(Box::new(item)),
                    _ => return fail(at, "nothing says what is in this list. Write `let items: [int] = []`."),
                }
            }
            ExprKind::New(name, given) => {
                let Some(fields) = self.records.get(name).cloned() else {
                    let hint = did_you_mean(name, self.records.keys().map(String::as_str));
                    return fail(at, format!("there is no record `{name}`.{hint}"));
                };
                let mut seen: Vec<&str> = vec![];
                for (at, field, value) in given {
                    if seen.contains(&field.as_str()) {
                        return fail(*at, format!("`{field}` is already set here."));
                    }
                    let ty = field_type(*at, name, &fields, field)?;
                    self.want(value, &ty)?;
                    seen.push(field);
                }
                Record(name.clone())
            }
            ExprKind::Call(name, args) => return self.call(at, name, args),
            ExprKind::Field(inner, field) => match self.value(inner, None)? {
                Record(name) => match self.records.get(&name) {
                    Some(fields) => field_type(at, &name, fields, field)?,
                    // The place that says this type was already reported.
                    None => return fail(inner.at, format!("there is no record `{name}`.")),
                },
                Maybe(_) => {
                    let fix = match path(inner) {
                        Some(path) => format!("Check it first with `if {path}`."),
                        None => "Give it a name with `let` and check that with `if`.".into(),
                    };
                    return fail(inner.at, format!("this may be empty. {fix}"));
                }
                got => return fail(at, format!("only a record has fields, and this is {}.", describe(&got))),
            },
            ExprKind::Index(list, index) => {
                let got = self.value(list, None)?;
                self.want(index, &Int)?;
                match got {
                    List(item) => *item,
                    Text => Int,
                    got => return fail(at, format!("only a list or text has items, and this is {}.", describe(&got))),
                }
            }
            ExprKind::Neg(inner) => {
                let ty = self.value(inner, None)?;
                if ty != Int {
                    expect(inner.at, &Number, &ty)?;
                }
                ty
            }
            ExprKind::Not(inner) => {
                self.condition(inner)?;
                Bool
            }
            ExprKind::Binary(Op::Eq | Op::Ne, a, b) => {
                let (left, right) = (self.value(a, None)?, self.value(b, None)?);
                let record = |ty: &Type| match ty {
                    Record(name) | Maybe(name) => Some(name.clone()),
                    _ => None,
                };
                let same = match (record(&left), record(&right)) {
                    (Some(a), Some(b)) => a == b,
                    (Some(_), None) => right == Empty,
                    (None, Some(_)) => left == Empty,
                    (None, None) => left == right && matches!(left, Int | Number | Bool | Text),
                };
                if !same {
                    return fail(b.at, format!("can't compare {} with {}.", describe(&left), describe(&right)));
                }
                Bool
            }
            ExprKind::Binary(op @ (Op::And | Op::Or), a, b) => {
                let (unsettled, mut before) = (self.unsettled, self.checked.clone());
                self.condition(a)?;
                // The right side only counts when the left side didn't settle it.
                let mut more = found(a, *op == Op::And);
                if self.unsettled > unsettled {
                    only_names(&mut more);
                }
                self.checked.extend(more);
                self.condition(b)?;
                if self.unsettled > unsettled {
                    only_names(&mut before);
                }
                self.checked = before;
                Bool
            }
            ExprKind::Binary(op, a, b) => {
                let left = self.value(a, None)?;
                let takes = match (&left, &op) {
                    (Int | Number, _) => true,
                    (Text, op) => **op == Op::Add,
                    _ => false,
                };
                if !takes {
                    return fail(a.at, format!("`{}` doesn't work on {}.", op.sign(), describe(&left)));
                }
                self.want(b, &left)?;
                if matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge) { Bool } else { left }
            }
        })
    }
    fn call(&mut self, at: At, name: &str, args: &mut [Expr]) -> Result<Type> {
        let count = |takes: usize| {
            let s = if takes == 1 { "" } else { "s" };
            if takes == args.len() {
                return Ok(());
            }
            fail(at, format!("`{name}` takes {takes} value{s}, but this gives it {}.", args.len()))
        };
        if let Some((_, takes, gives)) = BUILTINS.iter().find(|b| b.0 == name) {
            count(takes.len())?;
            if name == "embed" {
                let ExprKind::Text(file) = &args[0].kind else {
                    return fail(args[0].at, "`embed` needs the name of a file, written here in quotes.");
                };
                if !self.folder.join(file).is_file() {
                    return fail(args[0].at, format!("can't read `{file}`."));
                }
            }
            let mut first = Nothing;
            let letter = |c: char, first: &Type| match (c, first) {
                ('i', _) => Int,
                ('n', _) => Number,
                ('b', _) => Bool,
                ('t', _) => Text,
                ('I', _) => List(Box::new(Int)),
                ('T', _) => List(Box::new(Text)),
                ('=', first) => first.clone(),
                ('e', List(item)) => (**item).clone(),
                _ => Nothing,
            };
            for (c, arg) in takes.chars().zip(args) {
                let what = match c {
                    'l' => "a list",
                    's' => "a list or text",
                    'v' => "an int, a number, true or false",
                    'c' => "an int or a number",
                    _ => {
                        self.want(arg, &letter(c, &first))?;
                        continue;
                    }
                };
                first = self.value(arg, None)?;
                let ok = match first {
                    List(_) => matches!(c, 'l' | 's'),
                    Text => c == 's',
                    Bool => c == 'v',
                    Int | Number => matches!(c, 'v' | 'c'),
                    _ => false,
                };
                if !ok {
                    return fail(arg.at, format!("expected {what}, but this is {}.", describe(&first)));
                }
            }
            return Ok(letter(*gives, &first));
        }
        let Some(f) = self.functions.get(name) else {
            let names = BUILTINS.iter().map(|b| b.0).chain(self.functions.keys().map(String::as_str));
            return fail(at, format!("there is no function `{name}`.{}", did_you_mean(name, names)));
        };
        count(f.params.len())?;
        let (params, gives) = (f.params.clone(), f.gives.clone());
        for (param, arg) in params.iter().zip(args) {
            self.want(arg, param)?;
        }
        self.unsettle();
        Ok(gives)
    }

    // Statements.

    fn local(&mut self, at: At, name: &str, ty: Type) {
        if self.locals.iter().any(|l| l.0 == name) {
            let fix = "Leave out `let` to change it, or pick another name.";
            self.mistake(at, format!("there is already a `{name}` here. {fix}"));
        }
        self.small(at, "variable", name);
        self.forget(name);
        self.locals.push((name.into(), ty));
    }
    /// Forgets what was checked about a name and its fields.
    fn forget(&mut self, name: &str) {
        self.checked.retain(|p| p.split('.').next() != Some(name));
    }
    fn body(&mut self, body: &mut [Stmt]) {
        let outer = self.locals.len();
        for s in body {
            let result = self.stmt(s);
            self.note(result);
        }
        self.locals.truncate(outer);
    }
    /// Forgets the checks that some round of a loop undoes, because the next round comes back to its start.
    fn enter_loop(&mut self, body: &[Stmt]) {
        only_names(&mut self.checked);
        let mut names = vec![];
        sets(body, &mut names);
        names.iter().for_each(|name| self.forget(name));
    }
    fn loop_body(&mut self, more: Vec<String>, item: Option<(At, &str, Type)>, body: &mut [Stmt]) {
        let (checked, outer) = (self.checked.clone(), self.locals.len());
        self.checked.extend(more);
        if let Some((at, name, ty)) = item {
            self.local(at, name, ty);
        }
        self.loops += 1;
        self.body(body);
        self.loops -= 1;
        self.locals.truncate(outer);
        self.checked = checked;
    }
    fn stmt(&mut self, s: &mut Stmt) -> Result<()> {
        let at = s.at;
        match &mut s.kind {
            StmtKind::Let(name, ty, value) => {
                self.known_type(at, ty);
                let result = if *ty == Nothing { self.value(value, None) } else { self.want(value, ty) };
                let got = match result {
                    Ok(Empty) => return fail(value.at, "nothing says what this is. Write `let node: Node? = none`."),
                    Ok(got) => got,
                    Err(m) if *ty == Nothing => {
                        // Later lines would report the missing name again, so they are left for the next check.
                        self.mistakes.push(m);
                        self.locals.push((name.clone(), Empty));
                        return Ok(());
                    }
                    Err(m) => {
                        self.mistakes.push(m);
                        ty.clone()
                    }
                };
                if *ty == Nothing {
                    *ty = got.clone();
                }
                self.local(at, name, ty.clone());
                if let (Maybe(_), Record(_)) = (ty, got) {
                    self.checked.push(name.clone());
                }
            }
            StmtKind::Assign(target, op, value) => {
                if let ExprKind::Name(name) = &target.kind
                    && !self.locals.iter().any(|l| l.0 == *name)
                {
                    let hint = did_you_mean(name, self.locals.iter().map(|l| l.0.as_str()));
                    let message = format!("there is no `{name}` yet. Write `let {name} = ...` to make it.{hint}");
                    return fail(at, message);
                }
                let ty = self.unchecked(target, None)?;
                target.ty = ty.clone();
                if let ExprKind::Index(list, _) = &target.kind
                    && list.ty == Text
                {
                    return fail(target.at, "text can't be changed. Make a new one with `slice` and `+`.");
                }
                if let Some(op) = op
                    && !(matches!(ty, Int | Number) || ty == Text && *op == Op::Add)
                {
                    return fail(target.at, format!("`{}=` doesn't work on {}.", op.sign(), describe(&ty)));
                }
                let got = self.want(value, &ty)?;
                match &target.kind {
                    ExprKind::Name(name) => self.forget(&name.clone()),
                    // Two names can stand for the same record, so this can change it for all of them.
                    ExprKind::Field(_, name) => {
                        self.checked.retain(|p| p.split('.').skip(1).all(|part| part != name));
                    }
                    _ => {}
                }
                if let (Maybe(_), Record(_), Some(path)) = (ty, got, path(target)) {
                    self.checked.push(path);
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
                self.body(otherwise);
                if !never_goes_on(otherwise, true) {
                    ends.push(std::mem::take(&mut self.checked));
                }
                let mut ends = ends.into_iter();
                self.checked = ends.next().unwrap_or_default();
                ends.for_each(|end| self.checked.retain(|c| end.contains(c)));
            }
            StmtKind::While(condition, body) => {
                self.enter_loop(body);
                let (yes, _) = self.branch(condition);
                self.loop_body(yes, None, body);
            }
            StmtKind::ForEach(name, list, body) => {
                let item = match self.value(list, None)? {
                    List(item) => *item,
                    got => return fail(list.at, format!("expected a list, but this is {}.", describe(&got))),
                };
                self.enter_loop(body);
                self.loop_body(vec![], Some((at, name, item)), body);
            }
            StmtKind::ForRange(name, from, to, body) => {
                self.want(from, &Int)?;
                self.want(to, &Int)?;
                self.enter_loop(body);
                self.loop_body(vec![], Some((at, name, Int)), body);
            }
            StmtKind::Call(call) => _ = self.expr(call, None)?,
            StmtKind::Return(value) => match (value, self.gives.clone()) {
                (None, Nothing) => {}
                (None, gives) => return fail(at, format!("this function has to return {}.", describe(&gives))),
                (Some(_), Nothing) => {
                    return fail(at, "this function gives nothing back. Write `-> int` or another type after its `)`.");
                }
                (Some(value), gives) => _ = self.want(value, &gives)?,
            },
            StmtKind::Break | StmtKind::Continue => {
                if self.loops == 0 {
                    return fail(at, "this only works inside a loop.");
                }
            }
        }
        Ok(())
    }
}

fn field_type(at: At, record: &str, fields: &[(String, Type)], name: &str) -> Result<Type> {
    if let Some((_, ty)) = fields.iter().find(|f| f.0 == name) {
        return Ok(ty.clone());
    }
    let names: Vec<&str> = fields.iter().map(|f| f.0.as_str()).collect();
    let hint = did_you_mean(name, names.iter().copied());
    let all = if names.is_empty() { " It has none.".into() } else { format!(" Its fields are {}.", names.join(", ")) };
    fail(at, format!("`{record}` has no field `{name}`.{hint}{all}"))
}
