//! Noira: a programming language for games made with NoirEngine.
//!
//! [`check`] parses a `main.noira` file and finds the mistakes that can be
//! found before the game runs. [`Game`] runs the result frame by frame.

mod ast;
mod check;
mod engine;
mod game;
mod lex;
mod parse;
mod replay;
mod rules;
mod run;
mod scene;

pub use game::Game;
pub use replay::{Replay, read_replay};
pub use rules::Rules;
pub use scene::{SceneComponent, SceneEntity, read_scene};

use std::fmt;

/// Where something starts in a file. Both count from 1; columns count characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

/// A mistake in a Noira file or a scene, worded so that whoever wrote it can fix it.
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
pub fn check(source: &str, scene: &[SceneEntity]) -> Result<Rules, Vec<Error>> {
    let program = lex::lex(source).and_then(|lines| parse::parse(&lines)).map_err(|e| vec![e])?;
    let mut components = engine::components();
    let meanings = check::check(&program, &components, scene)?;
    components.extend(program.components.iter().cloned());
    Ok(rules::lower(&program, components, &meanings, scene))
}

fn fail<T>(pos: Pos, message: impl Into<String>) -> Result<T, Error> {
    Err(Error { pos, message: message.into() })
}
