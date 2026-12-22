//! Turns lines of tokens into an [`ast::Program`](crate::ast::Program).

use crate::ast::*;
use crate::lex::{Line, Token};
use crate::{Error, Pos, fail};

/// Limits how deeply a file can nest, so that no input can overflow the stack.
pub const MAX_DEPTH: usize = 64;
/// The same, for chains such as `1 + 1 + 1`.
pub const MAX_CHAIN: usize = 256;

/// `expect`, `match`, `test` and `wait` don't do anything yet.
pub const KEYWORDS: [&str; 24] = [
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
    "not",
    "on",
    "or",
    "return",
    "spawn",
    "test",
    "true",
    "wait",
    "while",
    "noira",
];

/// Binary operators, loosest first.
pub const LEVELS: [&[(&str, Op)]; 5] = [
    &[("or", Op::Or)],
    &[("and", Op::And)],
    &[("==", Op::Eq), ("!=", Op::Ne), ("<=", Op::Le), (">=", Op::Ge), ("<", Op::Lt), (">", Op::Gt)],
    &[("+", Op::Add), ("-", Op::Sub)],
    &[("*", Op::Mul), ("/", Op::Div), ("%", Op::Rem)],
];

type Result<T> = std::result::Result<T, Error>;

pub fn parse(lines: &[Line]) -> Result<Program> {
    let start = Pos { line: 1, col: 1 };
    let Some(first) = lines.first() else {
        return fail(start, "this file is empty. Its first line must be `noira 1`.");
    };
    let header: Vec<&Token> = first.tokens.iter().map(|t| &t.1).collect();
    match header[..] {
        [Token::Word(w), Token::Number(1.0)] if w == "noira" => {}
        [Token::Word(w), Token::Number(n)] if w == "noira" => {
            return fail(
                first.tokens[0].0,
                format!("this file is for Noira {n}, but this version only reads `noira 1`."),
            );
        }
        _ => return fail(first.tokens[0].0, "the first line must be `noira 1`."),
    }
    let mut p = Parser { lines, line: 1, at: 0, depth: 0, calls: vec![] };
    let mut program = Program { components: vec![], handlers: vec![], functions: vec![], calls: vec![] };
    while p.line < lines.len() {
        p.at = 0;
        let pos = p.pos();
        if lines[p.line].indent > 0 {
            return fail(pos, "this line is indented, but nothing above it takes a block.");
        }
        if p.eat("component") {
            program.components.push(p.component(pos)?);
        } else if p.eat("on") {
            let event = if p.eat("start") {
                Event::Start
            } else if p.eat("tick") {
                Event::Tick
            } else if p.eat("late") {
                Event::Late
            } else {
                return fail(p.pos(), format!("write `on start`, `on tick` or `on late`{}.", p.found()));
            };
            program.handlers.push(Handler { pos, event, body: p.block(1)? });
        } else if p.eat("fn") {
            let name = p.name()?.1;
            p.need("(")?;
            let params = p.items(")", Parser::name)?;
            let first = p.calls.len();
            let body = p.block(1)?;
            program.functions.push(Function { pos, name, params, body, calls: first..p.calls.len() });
        } else {
            return fail(pos, format!("a line here starts with `component`, `on` or `fn`{}.", p.found()));
        }
    }
    program.calls = p.calls;
    Ok(program)
}

struct Parser<'a> {
    lines: &'a [Line],
    line: usize,
    at: usize,
    depth: usize,
    /// The calls read so far.
    calls: Vec<(Pos, String)>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.lines[self.line].tokens.get(self.at).map(|t| &t.1)
    }
    fn pos(&self) -> Pos {
        let line = &self.lines[self.line];
        line.tokens.get(self.at).map_or(line.end, |t| t.0)
    }
    fn found(&self) -> String {
        self.peek().map_or(", but the line ends here".into(), |t| format!(", not {t}"))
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
        if self.eat(text) { Ok(()) } else { fail(self.pos(), format!("expected `{text}`{}.", self.found())) }
    }
    fn name(&mut self) -> Result<(Pos, String)> {
        let pos = self.pos();
        match self.peek() {
            Some(Token::Word(w)) if KEYWORDS.contains(&w.as_str()) => {
                fail(pos, format!("`{w}` is a word Noira uses itself; pick another name."))
            }
            _ => self.field_name(),
        }
    }
    /// NoirEngine has fields that are called `on` and the like.
    fn field_name(&mut self) -> Result<(Pos, String)> {
        let pos = self.pos();
        let Some(Token::Word(w)) = self.peek().cloned() else {
            return fail(pos, format!("expected a name{}.", self.found()));
        };
        self.at += 1;
        Ok((pos, w))
    }
    /// Moves to the next line, once this one has nothing left on it.
    fn next_line(&mut self) -> Result<()> {
        if self.peek().is_some() {
            return fail(self.pos(), format!("expected the end of the line{}.", self.found()));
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
            return fail(self.pos(), "this is nested too deeply; split it up.");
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
                return fail(self.pos(), format!("expected `,` or `{close}`{}.", self.found()));
            }
        }
    }

    fn component(&mut self, pos: Pos) -> Result<Component> {
        let name = self.name()?.1;
        let mut fields = vec![];
        while self.peek().is_some() {
            let (pos, name) = self.field_name()?;
            let whole = self.eat(":");
            if whole && !self.eat("whole") {
                fields.push(Field { pos, name, default: Default::Target(self.name()?.1) });
                continue;
            }
            self.need("=")?;
            let at = self.pos();
            let minus = self.eat("-");
            let default = match self.peek() {
                Some(Token::Number(n)) if whole => {
                    // Above 2^24 an f32 skips whole numbers, so the value could silently change.
                    if minus || n.fract() != 0.0 || *n > 16_777_216.0 {
                        return fail(at, "a `whole` field holds 0, 1, 2 and so on, up to 16777216.");
                    }
                    Default::Whole(*n as u32)
                }
                _ if whole => return fail(at, format!("expected a whole number{}.", self.found())),
                Some(Token::Number(n)) => Default::Number(if minus { -n } else { *n }),
                Some(Token::Text(t)) if !minus => Default::Text(t.clone()),
                Some(Token::Color(c)) if !minus => Default::Color(*c),
                Some(Token::Word(w)) if !minus && w == "true" => Default::Bool(true),
                Some(Token::Word(w)) if !minus && w == "false" => Default::Bool(false),
                _ => {
                    return fail(
                        at,
                        format!("a field starts as a number, true, false, text or a color{}.", self.found()),
                    );
                }
            };
            self.at += 1;
            fields.push(Field { pos, name, default });
        }
        self.next_line()?;
        Ok(Component { pos, name, fields })
    }

    /// Finishes the current line and reads the block under it.
    fn block(&mut self, indent: usize) -> Result<Vec<Stmt>> {
        let head = Pos { line: self.pos().line, col: 1 + 2 * (indent - 1) };
        self.next_line()?;
        self.deeper(|p| {
            let mut body = vec![];
            while p.indent().is_some_and(|i| i >= indent) {
                if p.indent() > Some(indent) {
                    return fail(p.pos(), "this line is indented further than the block it is in.");
                }
                body.push(p.stmt(indent)?);
            }
            if body.is_empty() { fail(head, "this line needs an indented block under it.") } else { Ok(body) }
        })
    }

    fn stmt(&mut self, indent: usize) -> Result<Stmt> {
        let pos = self.pos();
        let kind = if self.eat("if") {
            let mut arms = vec![(self.expr()?, self.block(indent + 1)?)];
            let mut otherwise = None;
            while otherwise.is_none() && self.indent() == Some(indent) && self.eat("else") {
                if self.eat("if") {
                    arms.push((self.expr()?, self.block(indent + 1)?));
                } else {
                    otherwise = Some(self.block(indent + 1)?);
                }
            }
            return Ok(Stmt { pos, kind: StmtKind::If(arms, otherwise) });
        } else if self.eat("for") {
            let name = self.name()?.1;
            self.need("in")?;
            let from = self.expr()?;
            let kind = if self.eat("..") {
                let to = self.expr()?;
                StmtKind::ForRange(name, from, to, self.block(indent + 1)?)
            } else {
                let near = if self.eat("near") {
                    let thing = self.expr()?;
                    self.need("within")?;
                    Some(Near { thing, within: self.expr()? })
                } else {
                    None
                };
                StmtKind::ForEach(name, from, near, self.block(indent + 1)?)
            };
            return Ok(Stmt { pos, kind });
        } else if self.eat("spawn") {
            self.next_line()?;
            let mut inits = vec![];
            while self.indent().is_some_and(|i| i > indent) {
                if self.indent() > Some(indent + 1) {
                    return fail(self.pos(), "this line is indented further than the block it is in.");
                }
                let (pos, component) = self.name()?;
                let mut fields = vec![];
                while self.peek().is_some() {
                    let (pos, name) = self.field_name()?;
                    self.need("=")?;
                    fields.push((pos, name, self.expr()?));
                }
                self.next_line()?;
                inits.push(Init { pos, component, fields });
            }
            if inits.is_empty() {
                return fail(pos, "`spawn` needs an indented line for each component, such as `Position x=0 y=0`.");
            }
            return Ok(Stmt { pos, kind: StmtKind::Spawn(inits) });
        } else if self.eat("let") {
            let name = self.name()?.1;
            self.need("=")?;
            StmtKind::Let(name, self.expr()?)
        } else if self.eat("return") {
            StmtKind::Return(if self.peek().is_some() { Some(self.expr()?) } else { None })
        } else if self.eat("break") {
            StmtKind::Break
        } else if self.eat("continue") {
            StmtKind::Continue
        } else if self.is("while") {
            return fail(pos, "Noira has no `while`, so that every tick finishes. Use `for i in 0..10` and `break`.");
        } else if self.is("else") {
            return fail(pos, "this `else` has no `if` right above it at the same indent.");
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
                if !matches!(target.kind, ExprKind::Name(_) | ExprKind::Field(..)) {
                    return fail(pos, "only a name or a field can be set.");
                }
                StmtKind::Assign(target, op, self.expr()?)
            } else if self.peek().is_some() {
                return fail(self.pos(), format!("expected the end of the line{}.", self.found()));
            } else if matches!(target.kind, ExprKind::Call(..)) {
                StmtKind::Call(target)
            } else {
                return fail(pos, "this line works out a value and then does nothing with it.");
            }
        };
        self.next_line()?;
        Ok(Stmt { pos, kind })
    }

    fn expr(&mut self) -> Result<Expr> {
        self.deeper(|p| p.binary(0))
    }
    fn binary(&mut self, level: usize) -> Result<Expr> {
        let pos = self.pos();
        if level == 2 && self.eat("not") {
            let inner = self.deeper(|p| p.binary(2))?;
            return Ok(Expr { pos, kind: ExprKind::Not(Box::new(inner)) });
        }
        let Some(ops) = LEVELS.get(level) else { return self.unary() };
        let mut left = self.binary(level + 1)?;
        for _ in 0..MAX_CHAIN {
            let Some((_, op)) = ops.iter().find(|(s, _)| self.eat(s)) else { return Ok(left) };
            let right = self.binary(level + 1)?;
            left = Expr { pos, kind: ExprKind::Binary(*op, Box::new(left), Box::new(right)) };
        }
        fail(self.pos(), "this line is too long; split it up with `let`.")
    }
    fn unary(&mut self) -> Result<Expr> {
        let pos = self.pos();
        if self.eat("-") {
            let inner = self.deeper(Self::unary)?;
            return Ok(Expr { pos, kind: ExprKind::Neg(Box::new(inner)) });
        }
        let mut e = self.atom()?;
        for _ in 0..MAX_CHAIN {
            if self.eat(".") {
                let field = self.field_name()?;
                // A field's own position is the useful one: that is where a typo is.
                e = Expr { pos: field.0, kind: ExprKind::Field(Box::new(e), field.1) };
            } else if self.eat("[") {
                let index = self.expr()?;
                self.need("]")?;
                e = Expr { pos, kind: ExprKind::Index(Box::new(e), Box::new(index)) };
            } else {
                return Ok(e);
            }
        }
        fail(self.pos(), "this line is too long; split it up with `let`.")
    }
    fn atom(&mut self) -> Result<Expr> {
        let pos = self.pos();
        let kind = match self.peek().cloned() {
            Some(Token::Number(n)) => ExprKind::Number(n),
            Some(Token::Text(t)) => ExprKind::Text(t),
            Some(Token::Color(c)) => ExprKind::Color(c),
            Some(Token::Word(w)) if w == "true" || w == "false" => ExprKind::Bool(w == "true"),
            Some(Token::Sign("(")) => {
                self.at += 1;
                let inner = self.expr()?;
                self.need(")")?;
                return Ok(inner);
            }
            Some(Token::Sign("[")) => {
                self.at += 1;
                return Ok(Expr { pos, kind: ExprKind::List(self.items("]", Self::expr)?) });
            }
            Some(Token::Word(w)) if w == "all" => {
                self.at += 1;
                return Ok(Expr { pos, kind: ExprKind::All(self.name()?.1) });
            }
            Some(Token::Word(_)) => {
                let name = self.name()?.1;
                let kind = if self.eat("(") {
                    self.calls.push((pos, name.clone()));
                    ExprKind::Call(name, self.items(")", Self::expr)?)
                } else {
                    ExprKind::Name(name)
                };
                return Ok(Expr { pos, kind });
            }
            _ => return fail(pos, format!("expected a value{}.", self.found())),
        };
        self.at += 1;
        Ok(Expr { pos, kind })
    }
}
