//! Turns lines of tokens into an [`ast::Program`](crate::ast::Program).

use crate::ast::*;
use crate::lex::{Line, Token, lex};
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

/// Reads a file. After a mistake it goes on at the next line that can be read without knowing what that one meant.
pub fn parse(source: &str) -> std::result::Result<Program, Vec<Error>> {
    let (lines, mut errors) = lex(source);
    if let Err(e) = header(&lines) {
        // It may not be a Noira file at all.
        let first = errors.into_iter().next().filter(|first| first.pos.line == e.pos.line);
        return Err(vec![first.unwrap_or(e)]);
    }
    let mut p = Parser { lines: &lines, line: 1, at: 0, depth: 0, calls: vec![], errors: vec![] };
    let mut program = Program { components: vec![], handlers: vec![], functions: vec![], calls: vec![] };
    let mut lost = false;
    while p.line < lines.len() {
        p.at = 0;
        let (start, known) = (p.line, ["component", "on", "fn"].iter().any(|word| p.is(word)));
        let before = p.errors.len();
        if let Err(e) = p.item(&mut program) {
            // These lines probably belong to what went wrong just before.
            if known || !lost {
                p.mistake(e);
            }
            p.skip(start, 0);
        }
        lost = p.errors.len() > before || lost && !known;
    }
    errors.append(&mut p.errors);
    program.calls = p.calls;
    errors.sort_by_key(|e| e.pos);
    if errors.is_empty() { Ok(program) } else { Err(errors) }
}

fn header(lines: &[Line]) -> Result<()> {
    let Some(first) = lines.first() else {
        return fail(Pos { line: 1, col: 1 }, "this file is empty. Its first line must be `noira 1`.");
    };
    let start = first.tokens.first().map_or(first.end, |t| t.0);
    let words: Vec<&Token> = first.tokens.iter().map(|t| &t.1).collect();
    match words[..] {
        [Token::Word(w), Token::Number(1.0)] if w == "noira" => Ok(()),
        [Token::Word(w), Token::Number(n)] if w == "noira" => {
            fail(start, format!("this file is for Noira {n}, but this version only reads `noira 1`."))
        }
        _ => fail(start, "the first line must be `noira 1`."),
    }
}

struct Parser<'a> {
    lines: &'a [Line],
    line: usize,
    at: usize,
    depth: usize,
    /// The calls read so far.
    calls: Vec<(Pos, String)>,
    errors: Vec<Error>,
}

impl Parser<'_> {
    /// Reads a component, an event or a function.
    fn item(&mut self, program: &mut Program) -> Result<()> {
        let pos = self.pos();
        if self.lines[self.line].indent > 0 {
            return fail(pos, "this line is indented, but nothing above it takes a block.");
        }
        if self.eat("component") {
            program.components.push(self.component(pos)?);
        } else if self.eat("on") {
            let event = if self.eat("start") {
                Event::Start
            } else if self.eat("tick") {
                Event::Tick
            } else if self.eat("late") {
                Event::Late
            } else {
                return fail(self.pos(), format!("write `on start`, `on tick` or `on late`{}.", self.found()));
            };
            program.handlers.push(Handler { pos, event, body: self.block(1)? });
        } else if self.eat("fn") {
            let name = self.name()?.1;
            self.need("(")?;
            let params = self.items(")", Parser::name)?;
            let first = self.calls.len();
            let body = self.block(1)?;
            program.functions.push(Function { pos, name, params, body, calls: first..self.calls.len() });
        } else {
            return fail(pos, format!("a line here starts with `component`, `on` or `fn`{}.", self.found()));
        }
        Ok(())
    }

    /// Keeps a mistake for later. In a broken line, the lexer has said what is wrong.
    fn mistake(&mut self, e: Error) {
        if !self.lines.iter().any(|line| line.broken && line.end.line == e.pos.line) {
            self.errors.push(e);
        }
    }
    /// Goes past what began at line `start` with this indent and has a mistake. Looks for others in the blocks in it.
    fn skip(&mut self, start: usize, indent: usize) {
        self.at = 0;
        if self.line == start {
            let head = ["if", "else", "for", "while", "on", "fn"].iter().any(|word| self.is(word));
            self.line += 1;
            if head {
                self.look_into(indent + 1);
            }
        }
        self.skip_deeper(indent);
        while indent > 0 && self.indent() == Some(indent) && self.is("else") {
            self.line += 1;
            self.look_into(indent + 1);
            self.skip_deeper(indent);
        }
    }
    fn look_into(&mut self, indent: usize) {
        // Too deep is a mistake that was reported already.
        _ = self.deeper(|p| {
            p.statements(indent);
            Ok(())
        });
    }
    fn skip_deeper(&mut self, indent: usize) {
        while self.indent().is_some_and(|i| i > indent) {
            self.line += 1;
        }
        self.at = 0;
    }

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
        if self.peek().is_some() || self.lines[self.line].broken {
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
            if p.indent().is_none_or(|i| i < indent) {
                return fail(head, "this line needs an indented block under it.");
            }
            Ok(p.statements(indent))
        })
    }
    /// Reads the lines with this indent. Keeps their mistakes and goes on after each of them.
    fn statements(&mut self, indent: usize) -> Vec<Stmt> {
        let (mut body, mut wrong) = (vec![], false);
        while self.indent().is_some_and(|i| i >= indent) {
            self.at = 0;
            let (start, lonely) = (self.line, self.is("else"));
            let result = if self.indent() > Some(indent) {
                fail(self.pos(), "this line is indented further than the block it is in.")
            } else {
                self.stmt(indent)
            };
            match result {
                Ok(s) => body.push(s),
                Err(e) => {
                    // An `else` may have lost its `if` to an earlier mistake.
                    if !(lonely && wrong) {
                        self.mistake(e);
                    }
                    wrong = true;
                    self.skip(start, indent);
                }
            }
        }
        body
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
