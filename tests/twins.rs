//! `noira run` and compiled games must agree on every frame, to the last bit, and stop on the same mistakes.
//!
//! This plays the examples and randomly changed versions of them both ways. `NOIRA_TWINS=500` tries more of those,
//! and `NOIRA_SEED=2` tries others. `NOIRA_OWN=noira.exe` names the compiler that `noira build compiler/main.noira`
//! makes. Then each game also has to be the same when that one builds it.

mod games;

use std::fs;
use std::path::Path;
use std::process::Command;

use noira::{check, compile, read_scene};

/// Whether this processor can take eight entities at a time.
fn wide() -> bool {
    #[cfg(target_arch = "x86_64")]
    return std::arch::is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// Two loops in one that find different things at different distances. Before 0.0.85, the first one searched where the
/// second one had to.
const TWO_SEARCHES: &str = "noira 1
component Rock hits=0
component Tree hits=0
component Ball
on start
  for i in 0..400
    spawn
      Position x=i % 20 * 8 y=floor(i / 20) * 8
      Rock
    spawn
      Position x=i % 20 * 8 + 300 y=floor(i / 20) * 8 + 100
      Tree
    spawn
      Position x=i % 20 * 23 y=floor(i / 20) * 13
      Ball
on tick
  for ball in all Ball
    for rock in all Rock near ball within 30
      rock.hits += 1
    for tree in all Tree near ball within 2
      tree.hits += 1
  for ball in all Ball
    for rock in all Rock near ball within 1
      rock.hits += 0.5
    for rock in all Rock near ball within 40
      rock.hits += 0.25
";

/// Everything is in one place, and the first searches have a distance that isn't a number. Before 0.0.96, those after them
/// found nothing.
const ONE_PLACE: &str = "noira 1
component Rock hits=0
on start
  for i in 0..100
    spawn
      Position x=5 y=5
      Rock
on tick
  let first = pick(all Rock)
  for i in 0..20
    for rock in all Rock near first within [0 / 0, 3][floor(i / 10)]
      rock.hits += 1
";

#[test]
fn compiled_games_play_the_same() {
    let (changed, seed) = games::asked();
    let (mut twins, mut lengths) = games::games(changed, &mut games::dice(seed));
    for source in [TWO_SEARCHES, ONE_PLACE] {
        twins.push(games::Twin {
            source: source.into(),
            scene: "noir-scene 1\nview 320 180\n".into(),
            replay: "noir-replay 1\nseed 1\nframes 4\n".into(),
        });
        lengths.push(4);
    }

    // One program with every game in it builds much faster than one for each.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("twins");
    fs::create_dir_all(folder.join("src")).unwrap();
    let (mut mods, mut arms) = (String::new(), String::new());
    for (i, twin) in twins.iter().enumerate() {
        let scene = read_scene(&twin.scene).unwrap();
        let rules = check(&twin.source, &scene).unwrap();
        for (path, text) in compile(&rules, &scene, "twins", "main.na").unwrap() {
            let path = path.replace("src/game", &format!("src/g{i}_"));
            fs::write(folder.join(path), text).unwrap();
        }
        mods += &format!("mod g{i}_;\n#[cfg(target_arch = \"x86_64\")]\nmod g{i}_8;\n");
        arms += &format!("        \"{i}\" => g{i}_::main_of_game(\"main.na\"),\n");
        arms += "        #[cfg(target_arch = \"x86_64\")]\n";
        arms += &format!("        \"{i} wide\" => unsafe {{ g{i}_8::main_of_game(\"main.na\") }},\n");
        let own = folder.join(i.to_string());
        fs::create_dir_all(&own).unwrap();
        for (name, text) in [("main.na", &twin.source), ("main.scene", &twin.scene), ("exam.replay", &twin.replay)] {
            fs::write(own.join(name), text).unwrap();
        }
    }
    let main = format!(
        "#![allow(warnings)]\nmod lanes;\n#[cfg(target_arch = \"x86_64\")]\nmod lanes8;\nmod shared;\n{mods}\nfn main() -> std::process::ExitCode {{
    std::process::ExitCode::from(match &*std::env::var(\"TWIN\").unwrap() {{\n{arms}        _ => 99,\n    }})\n}}\n"
    );
    fs::write(folder.join("src/main.rs"), main).unwrap();
    let cargo = Command::new(env!("CARGO"))
        .args(["build", "--release", "--quiet", "--manifest-path"])
        .arg(folder.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(folder.join("target"))
        // The same code, built much faster than for a real game.
        .env("CARGO_PROFILE_RELEASE_LTO", "off")
        .env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "16")
        .status();
    assert!(cargo.unwrap().success(), "the compiled games don't build");

    let program = folder.join("target/release/twins").with_extension(std::env::consts::EXE_EXTENSION);
    let own_compiler = std::env::var("NOIRA_OWN").ok();
    let (mut stopped, mut all) = (0, 0xcbf2_9ce4_8422_2325u64);
    for (i, length) in lengths.iter().enumerate() {
        assert!(*length > 0, "game {i} plays no frames, so nothing would be compared");
        let own = folder.join(i.to_string());
        let play = |command: &mut Command| {
            let options = ["--replay", "exam.replay", "--frames", &length.to_string(), "--hashes"];
            let out = command.args(options).current_dir(&own).output().unwrap();
            let text = |bytes| String::from_utf8(bytes).unwrap();
            // Only `noira run` reads the scene, so only it can say what it skipped there.
            let errors: Vec<String> =
                text(out.stderr).lines().filter(|l| !l.starts_with("note: ")).map(String::from).collect();
            (out.status.code(), text(out.stdout), errors)
        };
        let run = play(Command::new(env!("CARGO_BIN_EXE_noira")).args(["run", "main.na"]));
        let names = [Some(i.to_string()), wide().then(|| format!("{i} wide"))];
        let compiled = names.into_iter().flatten().map(|name| play(Command::new(&program).env("TWIN", name)));
        let own_program = own_compiler.as_ref().map(|compiler| {
            let game = own.join("own").with_extension(std::env::consts::EXE_EXTENSION);
            let built =
                Command::new(compiler).args(["build", "main.na", "--out"]).arg(&game).current_dir(&own).output();
            let built = built.unwrap();
            assert!(built.status.success(), "{}: {}", own.display(), String::from_utf8_lossy(&built.stderr));
            play(&mut Command::new(&game))
        });
        let compiled = compiled.chain(own_program);
        stopped += usize::from(run.0 == Some(1));
        for b in run.1.bytes().chain(run.2.concat().bytes()).filter(|b| *b != b'\r') {
            all = (all ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        for (which, compiled) in compiled.enumerate() {
            let first = run.1.lines().zip(compiled.1.lines()).find(|(a, b)| a != b);
            assert!(run == compiled, "{} {which}: {first:?}\n{:?}\n{:?}", own.display(), run.2, compiled.2);
        }
        assert_eq!(run.1.is_empty(), run.0 == Some(1) && *length == 1, "{}", own.display());
    }
    println!("{} games, {stopped} of them stopped by a mistake", twins.len());
    // Other systems must get the same. GitHub's machines compare these lines.
    println!("same everywhere: seed {seed}, {changed} changed, {all:016x}");
}
