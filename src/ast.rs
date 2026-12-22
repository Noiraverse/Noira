//! The parsed form of a Noira file.

use crate::Pos;

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub components: Vec<Component>,
    pub handlers: Vec<Handler>,
    pub functions: Vec<Function>,
    /// Every call, to built-in functions too, in the order they are written.
    pub calls: Vec<(Pos, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub pos: Pos,
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub pos: Pos,
    pub name: String,
    /// The starting value, which also gives the field its type.
    pub default: Default,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Default {
    Number(f32),
    Whole(u32),
    Bool(bool),
    Text(String),
    Color([u8; 4]),
    /// Refers to a thing that has this component, and starts out empty.
    Target(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Once, when the game starts.
    Start,
    /// Every frame, before physics.
    Tick,
    /// Every frame, after physics.
    Late,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handler {
    pub pos: Pos,
    pub event: Event,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub pos: Pos,
    pub name: String,
    pub params: Vec<(Pos, String)>,
    pub body: Vec<Stmt>,
    /// Where its calls are in `Program::calls`.
    pub calls: std::ops::Range<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub pos: Pos,
    pub kind: StmtKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    Let(String, Expr),
    /// `target = value`, or `target += value` and the like.
    Assign(Expr, Option<Op>, Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>),
    ForEach(String, Expr, Option<Near>, Vec<Stmt>),
    /// `for name in from..to`, which stops before `to`.
    ForRange(String, Expr, Expr, Vec<Stmt>),
    Spawn(Vec<Init>),
    Call(Expr),
    Return(Option<Expr>),
    Break,
    Continue,
}

/// `near thing within distance`, which keeps only the closer things.
#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub thing: Expr,
    pub within: Expr,
}

/// One component line under `spawn`.
#[derive(Clone, Debug, PartialEq)]
pub struct Init {
    pub pos: Pos,
    pub component: String,
    pub fields: Vec<(Pos, String, Expr)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub pos: Pos,
    pub kind: ExprKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Number(f32),
    Bool(bool),
    Text(String),
    Color([u8; 4]),
    Name(String),
    List(Vec<Expr>),
    /// Every entity that has the component.
    All(String),
    Call(String, Vec<Expr>),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl Op {
    /// The same operator in Rust.
    pub fn sign(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
            Op::Rem => "%",
            Op::Eq => "==",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Gt => ">",
            Op::Ge => ">=",
            Op::And => "&&",
            Op::Or => "||",
        }
    }
}
