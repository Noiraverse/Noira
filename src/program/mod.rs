//! Programs: files with `fn main()`, which run once instead of frame by frame.
//!
//! They exist so that Noira's compiler can be written in Noira. This is the first compiler for them, and only has to
//! be good enough to build the one in `compiler/`. Games don't go through here.

mod check;
mod emit;
mod parse;
mod tree;

use std::path::{Path, PathBuf};

use crate::ast::Op;
use crate::lex::{Token, lex_program};
use crate::{Error, Pos};

/// A place in one of the program's files, which are counted in the order they were read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct At {
    file: usize,
    line: usize,
    col: usize,
}

struct Mistake {
    at: At,
    message: String,
}
type Result<T> = std::result::Result<T, Mistake>;

fn fail<T>(at: At, message: impl Into<String>) -> Result<T> {
    Err(Mistake { at, message: message.into() })
}

#[derive(Clone, Debug, PartialEq)]
enum Type {
    Int,
    Number,
    Bool,
    Text,
    List(Box<Type>),
    Record(String),
    /// A record that may be empty: `Node?`, and every field that holds a record.
    Maybe(String),
    /// What a function without `->` gives back.
    Nothing,
    /// `none`, where nothing says yet which record it stands for.
    Empty,
}

#[derive(Default)]
struct Program {
    /// Where the first file is. `embed` looks there.
    folder: PathBuf,
    /// The names of the files, without their folders.
    files: Vec<String>,
    /// The names after `use`.
    uses: Vec<(At, String)>,
    records: Vec<Record>,
    functions: Vec<Function>,
}

struct Record {
    at: At,
    name: String,
    fields: Vec<Field>,
}

struct Field {
    at: At,
    name: String,
    ty: Type,
    /// The starting value. A record starts empty, and a list without items.
    default: Option<Expr>,
}

struct Function {
    at: At,
    name: String,
    params: Vec<(At, String, Type)>,
    gives: Type,
    body: Vec<Stmt>,
}

struct Stmt {
    at: At,
    kind: StmtKind,
}

enum StmtKind {
    /// The type is `Nothing` until the checker fills it in, when none is written.
    Let(String, Type, Expr),
    Assign(Expr, Option<Op>, Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    /// Also visits what is pushed to the list on the way.
    ForEach(String, Expr, Vec<Stmt>),
    ForRange(String, Expr, Expr, Vec<Stmt>),
    Call(Expr),
    Return(Option<Expr>),
    Break,
    Continue,
}

struct Expr {
    at: At,
    /// Filled in by the checker.
    ty: Type,
    kind: ExprKind,
}

enum ExprKind {
    Int(i64),
    Number(f32),
    Bool(bool),
    Text(String),
    None,
    Name(String),
    List(Vec<Expr>),
    /// `Node(kind=1)`.
    New(String, Vec<(At, String, Expr)>),
    Call(String, Vec<Expr>),
    Field(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
}

/// Whether a file is a program and not a game.
pub fn is_program(source: &str) -> bool {
    source.lines().any(|line| line.starts_with("fn main("))
}

/// Why a program can't be built. The lines say which file and place they are about.
#[derive(Debug)]
pub enum Trouble {
    Mistakes(Vec<String>),
    /// A file can't be read.
    Unreadable(String),
}

/// Checks a program and every file it uses.
pub fn check_program(path: &Path) -> std::result::Result<(), Trouble> {
    load(path).map(drop)
}

/// The files of a Cargo project that builds the program: their paths and what is in them.
pub fn compile_program(path: &Path, name: &str) -> std::result::Result<Vec<(&'static str, String)>, Trouble> {
    Ok(emit::project(&load(path)?, name))
}

enum Failed {
    Mistakes(Vec<Mistake>),
    Unreadable(String),
}

fn load(path: &Path) -> std::result::Result<Program, Trouble> {
    let mut paths = vec![path.to_path_buf()];
    let checked = read_all(path, &mut paths).and_then(|mut program| {
        check::check(&mut program).map_err(Failed::Mistakes)?;
        Ok(program)
    });
    checked.map_err(|failed| match failed {
        Failed::Unreadable(line) => Trouble::Unreadable(line),
        Failed::Mistakes(mistakes) => {
            let line = |m: Mistake| format!("{}:{}:{}: {}", paths[m.at.file].display(), m.at.line, m.at.col, m.message);
            Trouble::Mistakes(mistakes.into_iter().map(line).collect())
        }
    })
}

/// Reads the first of `paths` and every file it uses, which are added to `paths`.
fn read_all(path: &Path, paths: &mut Vec<PathBuf>) -> std::result::Result<Program, Failed> {
    let folder = path.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut program = Program { folder, ..Program::default() };
    // The files after `use` end like the first one: `.na`, `.noi` or `.noira`.
    let first = path.file_name().unwrap_or_default().to_string_lossy();
    let ending = first.rfind('.').map_or("", |dot| &first[dot..]);
    let mut next = 0;
    while next < paths.len() {
        let file = paths[next].clone();
        let source = std::fs::read_to_string(&file).map_err(|e| {
            // Says which line asked for a file that isn't there.
            let from = program.uses.iter().find(|(_, name)| next > 0 && file.ends_with(format!("{name}{ending}")));
            let from = from.map_or(String::new(), |(at, _)| {
                format!("{}:{}:{}: can't use this file. ", paths[at.file].display(), at.line, at.col)
            });
            Failed::Unreadable(format!("{from}{}: {e}", file.display()))
        })?;
        program.files.push(file.file_name().unwrap_or_default().to_string_lossy().into_owned());
        let parsed = lex_program(&source)
            .map_err(|e| Mistake { at: At { file: next, line: e.pos.line, col: e.pos.col }, message: e.message });
        parsed.and_then(|lines| parse::parse(&lines, next, &mut program)).map_err(|m| Failed::Mistakes(vec![m]))?;
        for (_, name) in &program.uses {
            let used = path.with_file_name(format!("{name}{ending}"));
            if !paths.contains(&used) {
                paths.push(used);
            }
        }
        next += 1;
    }
    Ok(program)
}

/// The tokens of a program, one on each line, to compare with those of `compiler/lex.noira`.
pub fn program_tokens(source: &str) -> std::result::Result<String, Error> {
    let mut out = String::new();
    for line in lex_program(source)? {
        for (Pos { line, col }, token) in &line.tokens {
            let token = match token {
                Token::Word(w) => format!("word {w}"),
                Token::Int(n) => format!("int {n}"),
                Token::Number(n) => format!("number {}", n.to_bits()),
                Token::Text(t) => format!("text {}", tree::escaped(t)),
                Token::Color(c) => format!("color {}", u32::from_be_bytes(*c)),
                Token::Sign(s) => format!("sign {s}"),
            };
            out += &format!("{line}:{col} {token}\n");
        }
        out += &format!("{}:{} end {}\n", line.end.line, line.end.col, line.indent);
    }
    Ok(out)
}

/// The syntax tree of one file, to compare with that of `compiler/parse.noira`.
pub fn program_tree(source: &str) -> std::result::Result<String, Error> {
    let mut program = Program::default();
    let parsed = parse::parse(&lex_program(source)?, 0, &mut program);
    parsed.map_err(|m| Error { pos: Pos { line: m.at.line, col: m.at.col }, message: m.message })?;
    Ok(tree::tree(&program))
}

/// A whole program with its types, or every mistake with the number of its file. To compare with `compiler/check.noira`.
pub fn program_typed(path: &Path) -> String {
    match read_all(path, &mut vec![path.to_path_buf()]).and_then(|mut program| {
        check::check(&mut program).map_err(Failed::Mistakes)?;
        Ok(tree::tree(&program))
    }) {
        Ok(tree) => tree,
        Err(Failed::Mistakes(mistakes)) => {
            let line = |m: &Mistake| format!("{}:{}:{}: {}\n", m.at.file, m.at.line, m.at.col, m.message);
            mistakes.iter().map(line).collect()
        }
        Err(Failed::Unreadable(_)) => "unreadable".into(),
    }
}

/// `FEATURES.md` has to name every word and function.
#[test]
fn features_are_listed() {
    let list = std::fs::read_to_string("FEATURES.md").unwrap();
    let games = crate::parse::KEYWORDS.into_iter().chain(crate::check::BUILTINS.map(|b| b.0));
    let programs = parse::KEYWORDS.into_iter().chain(check::BUILTINS.map(|b| b.0));
    for (start, words) in [("\n## Games\n", games.collect::<Vec<_>>()), ("\n## Programs\n", programs.collect())] {
        let part = list.split_once(start).unwrap().1;
        let part = part.split("\n## ").next().unwrap();
        let named: Vec<&str> = part.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').collect();
        for word in words {
            assert!(named.contains(&word), "`{word}` is missing under{start}");
        }
    }
}
