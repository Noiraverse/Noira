//! Noira: a programming language for games made with NoirEngine.
//!
//! [`check`] parses a `main.noira` file and finds the mistakes that can be
//! found before the game runs. [`Game`] runs the result frame by frame,
//! and [`compile()`] turns it into a Rust program.

mod ast;
mod check;
mod compile;
mod engine;
mod fast;
mod game;
mod lex;
mod parse;
mod rules;
mod run;
mod scene;
mod shared;

pub use compile::compile;
pub use game::Game;
pub use rules::Rules;
pub use scene::{SceneComponent, SceneEntity, read_scene};
pub use shared::{Error, Play, Pos, Replay, SEED, load_replay, play, read_options, read_replay};

use shared::fail;

/// Parses and checks a Noira file. `scene` is what [`read_scene`] found in its scene.
///
/// Syntax errors stop at the first one. After that, every mistake is reported at once.
pub fn check(source: &str, scene: &[SceneEntity]) -> Result<Rules, Vec<Error>> {
    let program = lex::lex(source).and_then(|lines| parse::parse(&lines)).map_err(|e| vec![e])?;
    let mut components = engine::components();
    let checked = check::check(&program, &components, scene)?;
    components.extend(program.components.iter().cloned());
    Ok(rules::lower(&program, components, &checked, scene))
}
