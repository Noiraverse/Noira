//! Rules that run as a Rust module inside NoirEngine must do on every frame what the engine does when it runs them.
//!
//! This needs the engine's source: `NOIRENGINE=../NoirEngine cargo test --test inside`. Without it, it does nothing.
//! `NOIRA_TWINS` and `NOIRA_SEED` work as in `twins.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[test]
fn modules_play_the_same_in_noirengine() {
    let Some(engine) = std::env::var_os("NOIRENGINE") else {
        println!("NOIRENGINE isn't set, so nothing ran inside the engine");
        return;
    };
    let full = |path: PathBuf| std::path::absolute(path).unwrap().to_str().unwrap().replace('\\', "/");
    let (noira, engine) = (full(env!("CARGO_MANIFEST_DIR").into()), full(engine.into()));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("inside");
    for name in ["write", "play"] {
        let own = folder.join(name);
        fs::create_dir_all(own.join("src")).unwrap();
        let source = fs::read_to_string(format!("tests/inside/{name}.rs")).unwrap();
        fs::write(own.join("src/main.rs"), source.replace("../games", &format!("{noira}/tests/games"))).unwrap();
        let part = |name: &str| format!("{name} = {{ path = \"{engine}/crates/{name}\" }}\n");
        // The engine plays the rules with the version of Noira that it was made with.
        let rules = if name == "play" { part("noir_rules") } else { String::new() };
        let cargo = format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[dependencies]\n{}{}{rules}\
             noira = {{ path = \"{noira}\" }}\n[workspace]\n[profile.release]\ncodegen-units = 16\n",
            part("noir_core"),
            part("noir_physics")
        );
        fs::write(own.join("Cargo.toml"), cargo).unwrap();
        // The versions that the engine uses of everything else.
        fs::copy(format!("{engine}/Cargo.lock"), own.join("Cargo.lock")).unwrap();
        let build = ["build", "--release", "--quiet", "--manifest-path"];
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args(build).arg(own.join("Cargo.toml")).arg("--target-dir").arg(folder.join("target"));
        assert!(cargo.status().unwrap().success(), "`{name}` doesn't build");
        let program = folder.join("target/release").join(name).with_extension(std::env::consts::EXE_EXTENSION);
        if name == "write" {
            fs::create_dir_all(folder.join("play/src")).unwrap();
            assert!(Command::new(program).arg(folder.join("play/src")).status().unwrap().success());
            continue;
        }
        for narrow in [false, true] {
            let mut play = Command::new(&program);
            if narrow {
                play.env("NARROW", "1");
            }
            assert!(play.status().unwrap().success(), "a module plays differently");
        }
    }
}
