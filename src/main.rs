use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: noira check [main.noira]

Checks a Noira file and the `main.scene` next to it without running the game.
Exits with 0 when the file is fine, 1 when it has mistakes, 2 when it can't be read.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["check"] => check("main.noira"),
        ["check", file] if !file.starts_with('-') => check(file),
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn check(file: &str) -> ExitCode {
    let source = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{file}: {e}");
            return ExitCode::from(2);
        }
    };
    let scene = Path::new(file).with_file_name("main.scene");
    let entities = match std::fs::read_to_string(&scene) {
        Ok(s) => noiralang::read_scene(&s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("note: no {} here, so no scene ids are known.", scene.display());
            vec![]
        }
        Err(e) => {
            eprintln!("{}: {e}", scene.display());
            return ExitCode::from(2);
        }
    };
    match noiralang::check(&source, &entities) {
        Ok(_) => {
            println!("{file}: ok");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for e in &errors {
                eprintln!("{file}:{e}");
            }
            ExitCode::FAILURE
        }
    }
}
