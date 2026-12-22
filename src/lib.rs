//! Noira: a programming language for games made with NoirEngine.
//!
//! [`check`] parses a Noira file, such as `main.na`, and finds the mistakes that can be
//! found before the game runs. [`Game`] runs the result frame by frame,
//! and [`compile()`] turns it into a Rust program.

mod ast;
mod check;
mod compile;
mod engine;
mod fast;
mod game;
mod lex;
mod module;
mod nearby;
mod order;
mod parse;
mod program;
mod rules;
mod run;
mod scene;
mod shared;
mod tree;

pub use ast::{Component, Default as FieldDefault, Event, Field};
pub use compile::compile;
#[doc(hidden)]
pub use compile::with_avx2;
pub use game::Game;
pub use module::compile_module;
pub use program::{Trouble, check_program, compile_program, is_program};
#[doc(hidden)]
pub use program::{program_tokens, program_tree, program_typed};
pub use rules::{Rules, Value};
pub use run::Host;
pub use scene::{SceneComponent, SceneEntity, read_scene};
pub use shared::{Error, Options, Play, Pos, Replay, SEED, load_replay, play, read_options, read_replay};

use shared::fail;

/// What the name of a Noira file can end in. They all mean the same. Where a folder has one name with several of these
/// endings, the first of them counts.
pub const EXTENSIONS: [&str; 3] = ["na", "noi", "noira"];

/// The Noira files there are with this name, such as `game/main`. The first one is the one to use.
pub fn find_files(name: &std::path::Path) -> Vec<std::path::PathBuf> {
    let file = |ending| {
        let mut file = name.as_os_str().to_owned();
        file.push(format!(".{ending}"));
        std::path::PathBuf::from(file)
    };
    EXTENSIONS.iter().map(file).filter(|file| file.is_file()).collect()
}

/// Parses and checks a Noira file. `scene` is what [`read_scene`] found in its scene.
///
/// Every mistake is reported at once, but the types and names are only checked in a file without syntax errors.
pub fn check(source: &str, scene: &[SceneEntity]) -> Result<Rules, Vec<Error>> {
    check_game(source, scene, &[], engine::components())
}

/// What the parser makes of a game, or every mistake it finds. Only for the tests, which compare it with the compiler in
/// Noira.
#[doc(hidden)]
pub fn game_tree(source: &str) -> String {
    match parse::parse(source) {
        Ok(program) => tree::tree(&program, &Default::default()),
        Err(errors) => errors.iter().map(|e| format!("{e}\n")).collect(),
    }
}

/// The same after checking the game and its scene.
#[doc(hidden)]
pub fn game_typed(source: &str, scene: &str) -> String {
    let all = |start: &str, errors: &[Error]| errors.iter().map(|e| format!("{start}{e}\n")).collect::<String>();
    let scene = match read_scene(scene) {
        Ok(scene) => scene,
        Err(e) => return all("scene ", &[e]),
    };
    let engine = engine::components();
    let typed = parse::parse(source).and_then(|game| tree::typed(&game, &engine, &scene));
    let rules = typed.and_then(|typed| Ok((typed, check(source, &scene)?)));
    match rules {
        Err(errors) => all("", &errors),
        Ok((typed, rules)) => match game::scene_parts(&rules, &scene) {
            Err(errors) => all("scene ", &errors),
            Ok(parts) => typed + &tree::starts(&scene, &parts, &rules.components),
        },
    }
}

/// The same for a [`Host`] with other components than [`Game`] has. `components` holds a line for each, such as
/// `component Position x=0 y=0`, and the host is asked for them in that order.
///
/// `others` are entities from other scenes, such as levels. They tell which components a thing can have, but rules
/// can't use their ids.
pub fn check_with(
    source: &str,
    scene: &[SceneEntity],
    others: &[SceneEntity],
    components: &str,
) -> Result<Rules, Vec<Error>> {
    check_game(source, scene, others, declared(&format!("noira 1\n{components}")).map_err(|e| vec![e])?)
}

/// The components that a Noira file declares, without checking the rest of it.
pub fn declared(source: &str) -> Result<Vec<Component>, Error> {
    parse::parse(source).map(|program| program.components).map_err(|mut errors| errors.swap_remove(0))
}

fn check_game(
    source: &str,
    scene: &[SceneEntity],
    others: &[SceneEntity],
    mut components: Vec<Component>,
) -> Result<Rules, Vec<Error>> {
    if is_program(source) {
        let message = "this is a program and not a game, because it has `fn main()`. `noira build` turns it into one.";
        return Err(vec![Error { pos: Pos { line: 1, col: 1 }, message: message.into() }]);
    }
    let program = parse::parse(source)?;
    let checked = check::check(&program, &components, scene, others)?;
    components.extend(program.components.iter().cloned());
    Ok(rules::lower(&program, components, &checked, scene))
}
