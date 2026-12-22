//! Noira: a programming language for games made with NoirEngine.
//!
//! [`check`] parses a `main.noira` file and finds the mistakes that can be
//! found before the game runs.

pub mod ast;
mod check;
mod lex;
mod parse;

use std::fmt;

/// Where something starts in a file. Both count from 1; columns count characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

/// A mistake in a Noira file, worded so that whoever wrote it can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub pos: Pos,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}: {}", self.pos.line, self.pos.col, self.message)
    }
}

/// Parses and checks a Noira file. `scene` is what [`read_scene`] found in its scene.
///
/// Syntax errors stop at the first one. After that, every mistake is reported at once.
pub fn check(source: &str, scene: &[SceneEntity]) -> Result<ast::Program, Vec<Error>> {
    let program = lex::lex(source).and_then(|lines| parse::parse(&lines)).map_err(|e| vec![e])?;
    let errors = check::check(&program, scene);
    if errors.is_empty() { Ok(program) } else { Err(errors) }
}

/// An entity in a scene: its id and the names of its components.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneEntity {
    pub id: String,
    pub components: Vec<String>,
}

/// The entities in a `.scene` file. NoirEngine checks the rest of the scene when it loads it.
pub fn read_scene(scene: &str) -> Vec<SceneEntity> {
    let mut entities: Vec<SceneEntity> = vec![];
    for line in scene.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        if let Some(id) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            entities.push(SceneEntity { id: id.to_string(), components: vec![] });
        } else if let (Some(e), Some(name)) = (entities.last_mut(), line.split_whitespace().next()) {
            e.components.push(name.to_string());
        }
    }
    entities
}

fn fail<T>(pos: Pos, message: impl Into<String>) -> Result<T, Error> {
    Err(Error { pos, message: message.into() })
}
