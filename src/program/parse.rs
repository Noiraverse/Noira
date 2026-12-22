//! Turns the lines of a program's file into its records and functions.

use super::*;
use crate::lex::Line;
use crate::parse::{LEVELS, MAX_CHAIN, MAX_DEPTH};

/// Words that can't be names. Some belong to games, or don't do anything yet.
pub const KEYWORDS: [&str; 28] = [
    "all",
    "and",
    "break",
    "component",
    "continue",
    "else",
    "expect",
    "false",
    "fn",
    "for",
    "if",
    "in",
    "let",
    "match",
    "noira",
    "none",
    "not",
    "on",
    "or",
    "record",
    "return",
    "spawn",
    "test",
    "true",
    "use",
    "wait",
    "while",
    "within",
];

/// Adds what is in a file to the program.
pub fn parse(lines: &[Line], file: usize, program: &mut Program) -> Result<()> {
    let start = At { file, line: 1, col: 1 };
    let Some(first) = lines.first() else {
        return fail(start, "this file is empty. Its first line must be `noira 1`.");
    };
    let header: Vec<&Token> = first.tokens.iter().map(|t| &t.1).collect();
    if !matches!(header[..], [Token::Word(w), Token::Int(1)] if w == "noira") {
        return fail(At { line: first.end.line, ..start }, "the first line must be `noira 1`.");
    }
    let mut p = Parser { lines, file, line: 1, at: 0, depth: 0 };
    while p.line < lines.len() {
        let at = p.place();
        if lines[p.line].indent > 0 {
            return fail(at, "this line is indented, but nothing above it takes a block.");
        }
        if p.eat("use") {
            let (at, name) = p.name()?;
            program.uses.push((at, name));
            p.next_line()?;
        } else if p.eat("record") {
            program.records.push(p.record(at)?);
        } else if p.eat("fn") {
            let name = p.name()?.1;
            p.need("(")?;
            let params = p.items(")", |p| {
                let (at, name) = p.name()?;
                p.need(":")?;
                Ok((at, name, p.type_name()?))
            })?;
            let gives = if p.eat("->") { p.type_name()? } else { Type::Nothing };
            program.functions.push(Function { at, name, params, gives, body: p.block(1)? });
        } else if p.is("on") || p.is("component") {
            return fail(at, "only games have this, and a file with `fn main()` is a program.");
        } else {
            return fail(at, format!("a line here starts with `use`, `record` or `fn`{}.", p.found()));
        }
    }
    Ok(())
}

struct Parser<'a> {
    lines: &'a [Line],
    file: usize,
    line: usize,
    at: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.lines[self.line].tokens.get(self.at).map(|t| &t.1)
    }
    fn place(&self) -> At {
        let line = &self.lines[self.line];
        let pos = line.tokens.get(self.at).map_or(line.end, |t| t.0);
        At { file: self.file, line: pos.line, col: pos.col }
    }
    fn found(&self) -> String {
        match self.peek() {
            None => ", but the line ends here".into(),
            Some(Token::Number(_)) => ", not a number".into(),
            Some(t) => format!(", not {t}"),
        }
    }
    fn is(&self, text: &str) -> bool {
        match self.peek() {
            Some(Token::Word(w)) => w == text,
            Some(Token::Sign(s)) => *s == text,
            _ => false,
        }
    }
    fn eat(&mut self, text: &str) -> bool {
        let yes = self.is(text);
        self.at += usize::from(yes);
        yes
    }
    fn need(&mut self, text: &str) -> Result<()> {
        if self.eat(text) { Ok(()) } else { fail(self.place(), format!("expected `{text}`{}.", self.found())) }
    }
    fn name(&mut self) -> Result<(At, String)> {
        let at = self.place();
        let Some(Token::Word(w)) = self.peek().cloned() else {
            return fail(at, format!("expected a name{}.", self.found()));
        };
        if KEYWORDS.contains(&w.as_str()) {
            return fail(at, format!("`{w}` is a word Noira uses itself; pick another name."));
        }
        self.at += 1;
        Ok((at, w))
    }
    fn type_name(&mut self) -> Result<Type> {
        if self.eat("[") {
            let item = self.deeper(Self::type_name)?;
            self.need("]")?;
            return Ok(Type::List(Box::new(item)));
        }
        let name = self.name()?.1;
        Ok(match name.as_str() {
            "int" => Type::Int,
            "number" => Type::Number,
            "bool" => Type::Bool,
            "text" => Type::Text,
            _ if self.eat("?") => Type::Maybe(name),
            _ => Type::Record(name),
        })
    }
    /// Moves to the next line, once this one has nothing left on it.
    fn next_line(&mut self) -> Result<()> {
        if self.peek().is_some() {
            return fail(self.place(), format!("expected the end of the line{}.", self.found()));
        }
        self.line += 1;
        self.at = 0;
        Ok(())
    }
    fn indent(&self) -> Option<usize> {
        self.lines.get(self.line).map(|l| l.indent)
    }
    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth == MAX_DEPTH {
            return fail(self.place(), "this is nested too deeply; split it up.");
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }
    /// Reads items separated by commas, up to `close`.
    fn items<T>(&mut self, close: &str, mut item: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let mut items = vec![];
        if self.eat(close) {
            return Ok(items);
        }
        loop {
            items.push(item(self)?);
            if self.eat(close) {
                return Ok(items);
            }
            if !self.eat(",") {
                return fail(self.place(), format!("expected `,` or `{close}`{}.", self.found()));
            }
        }
    }

    fn record(&mut self, at: At) -> Result<Record> {
        let name = self.name()?.1;
        let mut fields = vec![];
        while self.peek().is_some() {
            let (at, name) = self.name()?;
            if self.eat(":") {
                let place = self.place();
                let ty = match self.type_name()? {
                    Type::Record(name) => Type::Maybe(name),
                    ty @ (Type::List(_) | Type::Maybe(_)) => ty,
                    _ => return fail(place, format!("give `{name}` a starting value instead, such as `{name}=0`.")),
                };
                fields.push(Field { at, name, ty, default: None });
                continue;
            }
            self.need("=")?;
            let default = self.unary()?;
            let value = if let ExprKind::Neg(inner) = &default.kind { inner } else { &default };
            let number = matches!(value.kind, ExprKind::Int(_) | ExprKind::Number(_));
            let ty = match value.kind {
                ExprKind::Int(_) => Type::Int,
                ExprKind::Number(_) => Type::Number,
                ExprKind::Bool(_) => Type::Bool,
                ExprKind::Text(_) => Type::Text,
                _ => return fail(default.at, "a field starts as a number, true, false or text."),
            };
            if !number && matches!(default.kind, ExprKind::Neg(_)) {
                return fail(default.at, "only a number can have a `-`.");
            }
            fields.push(Field { at, name, ty, default: Some(default) });
        }
        self.next_line()?;
        Ok(Record { at, name, fields })
    }

    /// Finishes the current line and reads the block under it.
    fn block(&mut self, indent: usize) -> Result<Vec<Stmt>> {
        let head = At { col: 1 + 2 * (indent - 1), ..self.place() };
        self.next_line()?;
        self.deeper(|p| {
            let mut body = vec![];
            while p.indent().is_some_and(|i| i >= indent) {
                if p.indent() > Some(indent) {
                    return fail(p.place(), "this line is indented further than the block it is in.");
                }
                body.push(p.stmt(indent)?);
            }
            if body.is_empty() { fail(head, "this line needs an indented block under it.") } else { Ok(body) }
        })
    }

    fn stmt(&mut self, indent: usize) -> Result<Stmt> {
        let at = self.place();
        let kind = if self.eat("if") {
            let mut arms = vec![(self.expr()?, self.block(indent + 1)?)];
            let mut otherwise = vec![];
            while otherwise.is_empty() && self.indent() == Some(indent) && self.eat("else") {
                if self.eat("if") {
                    arms.push((self.expr()?, self.block(indent + 1)?));
                } else {
                    otherwise = self.block(indent + 1)?;
                }
            }
            return Ok(Stmt { at, kind: StmtKind::If(arms, otherwise) });
        } else if self.eat("while") {
            return Ok(Stmt { at, kind: StmtKind::While(self.expr()?, self.block(indent + 1)?) });
        } else if self.eat("for") {
            let name = self.name()?.1;
            self.need("in")?;
            let from = self.expr()?;
            let kind = if self.eat("..") {
                let to = self.expr()?;
                StmtKind::ForRange(name, from, to, self.block(indent + 1)?)
            } else {
                StmtKind::ForEach(name, from, self.block(indent + 1)?)
            };
            return Ok(Stmt { at, kind });
        } else if self.eat("let") {
            let name = self.name()?.1;
            let ty = if self.eat(":") { self.type_name()? } else { Type::Nothing };
            self.need("=")?;
            StmtKind::Let(name, ty, self.expr()?)
        } else if self.eat("return") {
            StmtKind::Return(if self.peek().is_some() { Some(self.expr()?) } else { None })
        } else if self.eat("break") {
            StmtKind::Break
        } else if self.eat("continue") {
            StmtKind::Continue
        } else if self.is("else") {
            return fail(at, "this `else` has no `if` right above it at the same indent.");
        } else {
            let target = self.expr()?;
            let signs = [
                ("=", None),
                ("+=", Some(Op::Add)),
                ("-=", Some(Op::Sub)),
                ("*=", Some(Op::Mul)),
                ("/=", Some(Op::Div)),
            ];
            if let Some((_, op)) = signs.into_iter().find(|(s, _)| self.eat(s)) {
                if !matches!(target.kind, ExprKind::Name(_) | ExprKind::Field(..) | ExprKind::Index(..)) {
                    return fail(at, "only a name, a field or an item of a list can be set.");
                }
                StmtKind::Assign(target, op, self.expr()?)
            } else if self.peek().is_some() {
                return fail(self.place(), format!("expected the end of the line{}.", self.found()));
            } else if matches!(target.kind, ExprKind::Call(..)) {
                StmtKind::Call(target)
            } else {
                return fail(at, "this line works out a value and then does nothing with it.");
            }
        };
        self.next_line()?;
        Ok(Stmt { at, kind })
    }

    fn expr(&mut self) -> Result<Expr> {
        self.deeper(|p| p.binary(0))
    }
    fn binary(&mut self, level: usize) -> Result<Expr> {
        let at = self.place();
        if level == 2 && self.eat("not") {
            let inner = self.deeper(|p| p.binary(2))?;
            return Ok(new(at, ExprKind::Not(Box::new(inner))));
        }
        let Some(ops) = LEVELS.get(level) else { return self.unary() };
        let mut left = self.binary(level + 1)?;
        for _ in 0..MAX_CHAIN {
            let Some((_, op)) = ops.iter().find(|(s, _)| self.eat(s)) else { return Ok(left) };
            let right = self.binary(level + 1)?;
            left = new(at, ExprKind::Binary(*op, Box::new(left), Box::new(right)));
        }
        fail(self.place(), "this line is too long; split it up with `let`.")
    }
    fn unary(&mut self) -> Result<Expr> {
        let at = self.place();
        if self.eat("-") {
            let inner = self.deeper(Self::unary)?;
            return Ok(new(at, ExprKind::Neg(Box::new(inner))));
        }
        let mut e = self.atom()?;
        for _ in 0..MAX_CHAIN {
            if self.eat(".") {
                let (at, name) = self.name()?;
                // A field's own place is the useful one: that is where a typo is.
                e = new(at, ExprKind::Field(Box::new(e), name));
            } else if self.eat("[") {
                let index = self.expr()?;
                self.need("]")?;
                e = new(at, ExprKind::Index(Box::new(e), Box::new(index)));
            } else {
                return Ok(e);
            }
        }
        fail(self.place(), "this line is too long; split it up with `let`.")
    }
    fn atom(&mut self) -> Result<Expr> {
        let at = self.place();
        let kind = match self.peek().cloned() {
            Some(Token::Int(n)) => ExprKind::Int(n),
            Some(Token::Number(n)) => ExprKind::Number(n),
            Some(Token::Text(t)) => ExprKind::Text(t),
            Some(Token::Word(w)) if w == "true" || w == "false" => ExprKind::Bool(w == "true"),
            Some(Token::Word(w)) if w == "none" => ExprKind::None,
            Some(Token::Sign("(")) => {
                self.at += 1;
                let inner = self.expr()?;
                self.need(")")?;
                return Ok(inner);
            }
            Some(Token::Sign("[")) => {
                self.at += 1;
                return Ok(new(at, ExprKind::List(self.items("]", Self::expr)?)));
            }
            Some(Token::Word(_)) => {
                let name = self.name()?.1;
                if !self.eat("(") {
                    return Ok(new(at, ExprKind::Name(name)));
                }
                if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
                    return Ok(new(at, ExprKind::Call(name, self.items(")", Self::expr)?)));
                }
                let fields = self.items(")", |p| {
                    let (at, name) = p.name()?;
                    p.need("=")?;
                    Ok((at, name, p.expr()?))
                })?;
                return Ok(new(at, ExprKind::New(name, fields)));
            }
            _ => return fail(at, format!("expected a value{}.", self.found())),
        };
        self.at += 1;
        Ok(new(at, kind))
    }
}

fn new(at: At, kind: ExprKind) -> Expr {
    Expr { at, ty: Type::Nothing, kind }
}
