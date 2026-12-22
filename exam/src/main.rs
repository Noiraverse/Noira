//! Scores Noira on a fixed list of checks. See README.md.
//!
//! What isn't built yet is on the list too and fails, so the list doubles as the roadmap.

use std::fmt::Write;
use std::fs;
use std::panic::catch_unwind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use noira::{Game, SEED, SceneEntity, check, read_replay, read_scene};

/// What was measured, or why it failed.
type Outcome = Result<String, String>;

enum Test {
    Run(fn() -> Outcome),
    /// The game from benchmarks/rules, the Rust version to beat, and how many times its time Noira may take.
    Speed(&'static str, &'static str, f64),
    /// Not built yet, and what it needs.
    Missing(&'static str),
}
use Test::*;

/// The id, what it takes to pass, and the test.
const ITEMS: &[(&str, &str, Test)] = &[
    ("check.examples", "Every example and benchmark rule passes the checker", Run(examples)),
    (
        "check.mistakes",
        "20 common mistakes are each reported on the right line, and typos with the right name",
        Run(mistakes),
    ),
    ("check.together", "Mistakes in different places are reported in one go", Run(together)),
    ("check.fuzz", "20,000 broken files give errors, never a crash", Run(fuzz)),
    ("check.speed", "A file of 10,000 lines is checked in under 100 ms", Run(check_speed)),
    ("run.same_twice", "A game with the same input gives the same hash on every frame, twice", Run(same_twice)),
    ("run.recordings", "Games recorded in NoirEngine end the same way in Noira", Run(recordings)),
    (
        "run.changed_input",
        "One changed key press shows in the hash from that frame on, and not before",
        Run(changed_input),
    ),
    ("run.errors", "A mistake while playing stops the game with its line and column", Run(run_errors)),
    ("reload.keeps_state", "After an edit the game goes on where it was, with the new rule", Run(keeps_state)),
    ("reload.broken_edit", "After a broken edit the game goes on with the old rules", Run(broken_edit)),
    ("reload.speed", "Swarm checks and reloads in under 16 ms, less than a frame", Run(reload_speed)),
    ("build.same", "Compiled examples and benchmark rules match `noira run` on every frame", Run(build_same)),
    ("build.errors", "A compiled game stops on the same mistake, with the same words", Run(build_errors)),
    ("build.time", "Swarm compiles from nothing in under 10 s, and again after an edit in under 5 s", Run(build_time)),
    ("build.size", "Compiled Swarm is under 1 MB", Run(build_size)),
    ("speed.game", "A whole game with 20,000 things: no slower than plain Rust", Speed("game", "plain", 1.0)),
    ("speed.game_tuned", "The same, at most twice the time of Rust tuned by hand", Speed("game", "tuned", 2.0)),
    ("speed.chase", "10,000 enemies walk to the player: no slower than plain Rust", Speed("chase", "plain", 1.0)),
    ("speed.follow", "10,000 enemies follow each other: no slower than plain Rust", Speed("follow", "plain", 1.0)),
    ("speed.hits", "1,000 shots against 10,000 enemies: no slower than plain Rust", Speed("hits", "plain", 1.0)),
    ("speed.spray", "100 shots appear and vanish each frame: no slower than plain Rust", Speed("spray", "plain", 1.0)),
    ("speed.chase_tuned", "The same, at most twice the time of Rust tuned by hand", Speed("chase", "tuned", 2.0)),
    ("speed.follow_tuned", "The same, at most twice the time of Rust tuned by hand", Speed("follow", "tuned", 2.0)),
    ("speed.hits_tuned", "The same, at most twice the time of Rust tuned by hand", Speed("hits", "tuned", 2.0)),
    ("speed.spray_tuned", "The same, at most twice the time of Rust tuned by hand", Speed("spray", "tuned", 2.0)),
    ("agent.game_size", "Each whole game is under 150 lines that aren't blank", Run(game_size)),
    ("agent.docs_work", "Every Noira program in the README passes the checker", Run(docs_work)),
    (
        "agent.guide",
        "One page has the whole language, under 16 KB",
        Missing("a language guide next to the README's summary"),
    ),
    ("language.files", "A game can have more than one file", Missing("a way to use one file from another")),
    ("language.touch", "A rule can run when two things touch", Missing("`on touch`")),
    ("language.text", "A rule can put numbers into text", Missing("text formatting")),
    ("language.stable", "A game that works keeps working in later versions", Missing("a promise about the syntax")),
    ("engine.window", "A game opens a window, draws and plays sound", Missing("Noira inside NoirEngine")),
    ("engine.components", "Rules can use every NoirEngine component", Missing("all but 8 of them")),
    ("engine.gamepad", "Recorded gamepad sticks play back", Missing("stick input in replays")),
    ("engine.web", "A game runs in a browser", Missing("a web build")),
    ("engine.phone", "A game runs on Android", Missing("an Android build")),
    (
        "platform.same_hashes",
        "Windows, Linux and macOS give the same hashes in the last finished CI run",
        Run(same_hashes),
    ),
    ("tools.editor", "Editors show mistakes while you type", Missing("a language server")),
    ("tools.format", "A command puts a file in the standard layout", Missing("a formatter")),
    ("tools.debugger", "You can stop a game at a line and look at its values", Missing("a debugger")),
];

const EXAMPLES: [&str; 11] = [
    "examples/asteroids",
    "examples/chase",
    "examples/flappy",
    "examples/follow",
    "examples/hits",
    "examples/swarm",
    "benchmarks/rules/chase",
    "benchmarks/rules/follow",
    "benchmarks/rules/game",
    "benchmarks/rules/hits",
    "benchmarks/rules/spray",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}
fn work() -> PathBuf {
    let folder = root().join("exam/target/games");
    fs::create_dir_all(&folder).unwrap();
    folder
}
fn read(path: impl AsRef<Path>) -> String {
    let path = root().join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).replace("\r\n", "\n")
}
fn source(folder: &str) -> String {
    read(format!("{folder}/main.na"))
}
fn scene(folder: &str) -> Vec<SceneEntity> {
    read_scene(&read(format!("{folder}/main.scene"))).unwrap()
}
fn game(source: &str, scene: Vec<SceneEntity>) -> Result<Game, String> {
    let errors = |errors: Vec<noira::Error>| errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ");
    let rules = check(source, &scene).map_err(errors)?;
    Game::new(rules, scene, SEED).map_err(errors)
}
/// A pass when it's true.
fn pass(good: bool, measured: String) -> Outcome {
    if good { Ok(measured) } else { Err(measured) }
}
fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
/// The fastest of five tries, because anything else on the PC can only make one slower.
fn fastest(mut work: impl FnMut()) -> f64 {
    let mut try_once = || {
        let start = Instant::now();
        work();
        ms(start.elapsed())
    };
    (0..5).map(|_| try_once()).fold(f64::INFINITY, f64::min)
}
struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % n
    }
}

fn examples() -> Outcome {
    for folder in EXAMPLES {
        game(&source(folder), scene(folder)).map_err(|e| format!("{folder}: {e}"))?;
    }
    Ok(format!("{} files", EXAMPLES.len()))
}

/// A broken body, where the first mistake is, and a word that its message must have.
const MISTAKES: [(&str, &str, &str); 20] = [
    ("on tick\n  for e in all Enemy\n    e.sped = 1", "6:", "`speed`"),
    ("on tick\n  for e in all Enmy\n    e.x = 1", "5:", "`Enemy`"),
    ("on tick\n  plyer.x = 1", "5:", "`player`"),
    ("on tick\n  player.x = sqrtt(4)", "5:", "`sqrt`"),
    ("on tick\n  player.x = true", "5:", "number"),
    ("on tick\n  if 1\n    player.x = 1", "5:", "true"),
    ("on tick\n  player.x = sqrt(1, 2)", "5:", ""),
    ("on tick\n  let a = 1\n  let a = 2", "6:", "`a`"),
    ("on tick\n  a = 1", "5:", "`a`"),
    ("on tick\n    player.x = 1", "5:", ""),
    ("on tick\n\tplayer.x = 1", "5:", ""),
    ("on tik\n  player.x = 1", "4:", ""),
    ("on tick\n  if player.x > 1\n  player.x = 1", "5:", ""),
    ("on tick\n  player.x = (1 + 2", "5:", ""),
    ("on tick\n  break", "5:", ""),
    ("on tick\n  for e in all Enemy\n    e.target.x = 1", "6:", "if"),
    ("on tick\n  player.speed = 1", "5:", ""),
    ("on tick\n  spawn\n    Positon x=1", "6:", "`Position`"),
    ("fn a()\n  b()\nfn b()\n  a()", "", ""),
    ("on tick\n  while true\n    player.x = 1", "5:", ""),
];
const HEAD: &str = "noira 1\ncomponent Enemy speed=30 target:Enemy\n\n";

fn mistakes() -> Outcome {
    let scene = read_scene("noir-scene 1\n[player]\nPosition\n").unwrap();
    for (body, at, word) in MISTAKES {
        let Err(errors) = check(&format!("{HEAD}{body}\n"), &scene) else {
            return Err(format!("no mistake found in {body:?}"));
        };
        let first = errors[0].to_string();
        if !first.starts_with(at) || !first.contains(word) {
            return Err(format!("expected line {at} and {word:?} for {body:?}, but got: {first}"));
        }
    }
    Ok(format!("{} mistakes", MISTAKES.len()))
}

fn together() -> Outcome {
    let source = format!("{HEAD}on tick\n  plyer.x = 1\n  player.x = true\nfn go()\n  oops()\n");
    let scene = read_scene("noir-scene 1\n[player]\nPosition\n").unwrap();
    let lines: Vec<usize> = check(&source, &scene).err().unwrap_or_default().iter().map(|e| e.pos.line).collect();
    pass(lines == [5, 6, 8], format!("mistakes on lines 5, 6 and 8, reported: {lines:?}"))
}

fn fuzz() -> Outcome {
    // The crash itself becomes the outcome, so nothing needs to be printed when it happens.
    std::panic::set_hook(Box::new(|_| {}));
    let mut random = Random(1);
    let mut accepted = 0;
    let games: Vec<_> = EXAMPLES[..6].iter().map(|folder| (source(folder), scene(folder))).collect();
    let mut result = Ok(());
    for i in 0..20_000 {
        let (source, scene) = &games[i % games.len()];
        let mut parts: Vec<&str> = source.split_inclusive([' ', '\n', '(', ')', '.', ',']).collect();
        for _ in 0..=random.below(3) {
            let (a, b) = (random.below(parts.len()), random.below(parts.len()));
            match random.below(3) {
                0 => _ = parts.remove(a),
                1 => parts.swap(a, b),
                _ => parts.insert(a, parts[b]),
            }
        }
        let broken = parts.concat();
        let played = catch_unwind(|| {
            let Ok(mut game) = game(&broken, scene.clone()) else { return false };
            (0..20).all(|frame| game.step(if frame == 5 { &["flap", "fire"] } else { &[] }).is_ok());
            true
        });
        match played {
            Ok(fine) => accepted += usize::from(fine),
            Err(_) => {
                let file = work().join("crash.na");
                fs::write(&file, broken).unwrap();
                result = Err(format!("file {i} crashed Noira; it is in {}", file.display()));
                break;
            }
        }
    }
    _ = std::panic::take_hook();
    result.map(|()| format!("20,000 files, {accepted} of them still fine and played for 20 frames"))
}

fn check_speed() -> Outcome {
    let mut source = String::from("noira 1\ncomponent Enemy speed=30\n");
    for i in 0..1_250 {
        write!(source, "fn walk{i}(px)\n  for e in all Enemy\n    let dx = px - e.x\n    let far = sqrt(dx * dx + 1)\n    if far > 4\n      e.vx = dx / far * e.speed\n    else\n      e.vx = 0\n").unwrap();
    }
    let lines = source.lines().count();
    let time = fastest(|| check(&source, &[]).map(drop).expect("a correct file"));
    pass(lines >= 10_000 && time < 100.0, format!("{lines} lines in {time:.1} ms"))
}

/// Plays an example's recording, and lets `change` edit its input first. Gives the hash after each frame and the game.
fn play_recording(folder: &str, change: impl Fn(&mut noira::Replay)) -> Result<(Vec<u64>, Game), String> {
    let mut replay = read_replay(&read(format!("{folder}/exam.replay")))?;
    change(&mut replay);
    let scene = scene(folder);
    let rules = check(&source(folder), &scene).map_err(|e| e[0].to_string())?;
    let mut game = Game::new(rules, scene, replay.seed).map_err(|e| e[0].to_string())?;
    let mut hashes = vec![];
    for frame in 0..replay.frames {
        game.step(&replay.at(frame)).map_err(|e| e.to_string())?;
        hashes.push(game.hash());
    }
    Ok((hashes, game))
}
fn same_twice() -> Outcome {
    let mut frames = 0;
    for folder in ["examples/asteroids", "examples/flappy", "examples/swarm"] {
        let (once, twice) = (play_recording(folder, |_| ())?.0, play_recording(folder, |_| ())?.0);
        if once != twice {
            return Err(format!("{folder} played out differently the second time"));
        }
        frames += once.len();
    }
    Ok(format!("{frames} frames"))
}
fn recordings() -> Outcome {
    for (folder, id, text) in [
        ("examples/flappy", "score", "SCORE 10"),
        ("examples/swarm", "banner", "WAVE CLEAR"),
        ("examples/asteroids", "banner", "FIELD CLEAR"),
    ] {
        let (_, game) = play_recording(folder, |_| ())?;
        if !game.texts().contains(&(id, text)) {
            return Err(format!("{folder} should end with {text}, but its texts are {:?}", game.texts()));
        }
    }
    Ok("Flappy ends with SCORE 10, Swarm with WAVE CLEAR and Asteroids with FIELD CLEAR".into())
}
fn changed_input() -> Outcome {
    let (right, _) = play_recording("examples/flappy", |_| ())?;
    let replay = read_replay(&read("examples/flappy/exam.replay"))?;
    let flaps: Vec<u32> = replay.inputs.iter().filter(|i| i.1 == "flap").map(|i| i.0).collect();
    let at = flaps[flaps.len() / 2];
    let (changed, _) = play_recording("examples/flappy", |r| r.inputs.retain(|(frame, _)| *frame != at))?;
    let first = right.iter().zip(&changed).position(|(a, b)| a != b);
    let first = first.map_or("no frame".into(), |frame| format!("frame {frame}"));
    pass(first == format!("frame {at}"), format!("without the flap in frame {at}, the first other hash is in {first}"))
}
/// Stops in frame 3, on line 6.
const STOPS: &str = "noira 1\non tick\n  let items = [1, 2, 3]\n  # The list has no fourth item.\n  let i = frame()\n  player.x = items[i]\n";
const PLAYER: &str = "noir-scene 1\n[player]\nPosition\n";
fn run_errors() -> Outcome {
    let mut game = game(STOPS, read_scene(PLAYER).unwrap())?;
    for frame in 0..4 {
        if let Err(e) = game.step(&[]) {
            return pass(frame == 3 && e.pos.line == 6, format!("frame {frame}: {e}"));
        }
    }
    Err("the game went on past the end of a list".into())
}

const WALK: &str = "noira 1\non tick\n  player.x += 1\n";
fn walker() -> Result<Game, String> {
    let mut game = game(WALK, read_scene(PLAYER).unwrap())?;
    for _ in 0..10 {
        game.step(&[]).map_err(|e| e.to_string())?;
    }
    Ok(game)
}
/// Where the player is, as the dump writes it, such as `10.0`.
fn x(game: &Game) -> String {
    let dump = game.dump();
    dump.split_once("{ x: ").and_then(|(_, rest)| rest.split(',').next()).unwrap_or("nowhere").into()
}
fn keeps_state() -> Outcome {
    let mut game = walker()?;
    let scene = read_scene(PLAYER).unwrap();
    let rules =
        check(&WALK.replace("1\n", "5\n").replace("noira 5", "noira 1"), &scene).map_err(|e| e[0].to_string())?;
    let before = x(&game);
    game.reload(rules, scene).map_err(|e| e[0].to_string())?;
    game.step(&[]).map_err(|e| e.to_string())?;
    let after = x(&game);
    pass(
        before == "10.0" && after == "15.0",
        format!("at {before} after ten steps of 1, at {after} after an edit and a step of 5"),
    )
}
fn broken_edit() -> Outcome {
    let mut game = walker()?;
    if check(&WALK.replace("player", "plyer"), &read_scene(PLAYER).unwrap()).is_ok() {
        return Err("the broken edit passed the checker".into());
    }
    game.step(&[]).map_err(|e| e.to_string())?;
    pass(x(&game) == "11.0", format!("the edit was refused, and the game went on from 10.0 to {}", x(&game)))
}
fn reload_speed() -> Outcome {
    let (source, scene) = (source("examples/swarm"), scene("examples/swarm"));
    let mut game = game(&source, scene.clone())?;
    for frame in 0..120 {
        game.step(if frame == 60 { &["fire"] } else { &[] }).map_err(|e| e.to_string())?;
    }
    let edited = source.replace("speed=12", "speed=13");
    let time = fastest(|| {
        let rules = check(&edited, &scene).expect("a correct edit");
        game.reload(rules, scene.clone()).expect("a correct edit");
    });
    pass(time < 16.0, format!("{time:.2} ms"))
}

/// Compiles a game in its own folder, as `noira build` does. Gives the program.
fn build(name: &str, source: &str, scene_text: &str) -> Result<PathBuf, String> {
    let folder = work().join(name);
    fs::create_dir_all(folder.join("src")).unwrap();
    let scene = read_scene(scene_text).map_err(|e| e.to_string())?;
    let rules = check(source, &scene).map_err(|e| e[0].to_string())?;
    for (path, text) in noira::compile(&rules, &scene, name, "main.na").map_err(|e| e[0].to_string())? {
        fs::write(folder.join(path), text).unwrap();
    }
    let cargo = Command::new("cargo")
        .args(["build", "--release", "--quiet", "--manifest-path"])
        .arg(folder.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(folder.join("target"))
        .output()
        .map_err(|e| e.to_string())?;
    if !cargo.status.success() {
        return Err(format!("Cargo can't build {name}: {}", String::from_utf8_lossy(&cargo.stderr)));
    }
    Ok(folder.join("target/release").join(name.to_string() + std::env::consts::EXE_SUFFIX))
}
fn build_same() -> Outcome {
    let mut frames = 0;
    for folder in EXAMPLES {
        let (source, scene_text) = (source(folder), read(format!("{folder}/main.scene")));
        let program = build(&folder.replace('/', "-"), &source, &scene_text)?;
        let replay = root().join(folder).join("exam.replay");
        // Uncompiled, a frame of the benchmark rule with the most work takes a third of a second.
        let count = if folder.starts_with("benchmarks") { 10 } else { 300 };
        let mut command = Command::new(program);
        command.arg("--hashes");
        let expected = if replay.exists() {
            command.arg("--replay").arg(replay);
            play_recording(folder, |_| ())?.0
        } else {
            command.args(["--frames", &count.to_string()]);
            let mut game = game(&source, read_scene(&scene_text).unwrap())?;
            let mut step = || game.step(&[]).map(|()| game.hash()).map_err(|e| e.to_string());
            (0..count).map(|_| step()).collect::<Result<_, _>>()?
        };
        let output = String::from_utf8(command.output().map_err(|e| e.to_string())?.stdout).unwrap();
        for (frame, hash) in expected.iter().enumerate() {
            if output.lines().nth(frame) != Some(&format!("{frame} {hash:016x}")) {
                return Err(format!("{folder} differs in frame {frame}"));
            }
        }
        frames += expected.len();
    }
    Ok(format!("{} games, {frames} frames", EXAMPLES.len()))
}
fn build_errors() -> Outcome {
    let mut game = game(STOPS, read_scene(PLAYER).unwrap())?;
    let expected = (0..9).find_map(|_| game.step(&[]).err()).ok_or("`noira run` didn't stop")?.to_string();
    let program = build("stops", STOPS, PLAYER)?;
    let output = Command::new(program).args(["--frames", "9"]).output().map_err(|e| e.to_string())?;
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    pass(
        said.contains(&expected) && output.status.code() == Some(1),
        format!("expected `{expected}`, and it said `{}`", said.trim().replace("\r", "").replace('\n', " ")),
    )
}
fn build_time() -> Outcome {
    _ = fs::remove_dir_all(work().join("swarm-time"));
    let (source, scene) = (source("examples/swarm"), read("examples/swarm/main.scene"));
    let start = Instant::now();
    build("swarm-time", &source, &scene)?;
    let first = start.elapsed().as_secs_f64();
    let start = Instant::now();
    build("swarm-time", &source.replace("speed=12", "speed=13"), &scene)?;
    let again = start.elapsed().as_secs_f64();
    pass(first < 10.0 && again < 5.0, format!("{first:.1} s, and {again:.1} s after an edit"))
}
fn build_size() -> Outcome {
    let program = build("swarm-size", &source("examples/swarm"), &read("examples/swarm/main.scene"))?;
    let size = fs::metadata(program).map_err(|e| e.to_string())?.len() as f64 / 1e6;
    pass(size < 1.0, format!("{size:.2} MB"))
}

/// Times the game and the four rules once, with the program that also makes the tables in benchmarks/.
fn measure() -> Result<Vec<(String, f64)>, String> {
    let python = if cfg!(windows) { "python" } else { "python3" };
    let output = Command::new(python)
        .arg(root().join("benchmarks/run.py"))
        .args(["--only", "noira,rust", "--rounds", "3", "--lines"])
        .output()
        .map_err(|e| format!("benchmarks/run.py needs Python 3: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).lines().last().unwrap_or_default().into());
    }
    // Lines such as `Rust chase tuned 0.0061`.
    let output = String::from_utf8_lossy(&output.stdout).into_owned();
    let line = |line: &str| line.rsplit_once(' ').and_then(|(key, time)| Some((key.to_string(), time.parse().ok()?)));
    Ok(output.lines().filter_map(line).collect())
}
fn speed(times: &Result<Vec<(String, f64)>, String>, rule: &str, style: &str, limit: f64) -> Outcome {
    let times = times.as_ref().map_err(String::clone)?;
    let time = |key: String| times.iter().find(|t| t.0 == key).map(|t| t.1).ok_or(format!("no time for {key}"));
    let (noira, rust) = (time(format!("Noira {rule} plain"))?, time(format!("Rust {rule} {style}"))?);
    let ratio = noira / rust;
    pass(ratio <= limit, format!("{noira:.4} ms against {rust:.4} ms, {ratio:.2} times"))
}

fn game_size() -> Outcome {
    let lines = |name: &str| source(&format!("examples/{name}")).lines().filter(|l| !l.trim().is_empty()).count();
    let (asteroids, flappy, swarm) = (lines("asteroids"), lines("flappy"), lines("swarm"));
    pass(asteroids.max(flappy).max(swarm) < 150, format!("Asteroids {asteroids}, Flappy {flappy}, Swarm {swarm}"))
}
fn docs_work() -> Outcome {
    let readme = read("README.md");
    // Every other piece between the fences is code.
    let programs: Vec<&str> = readme
        .split("```")
        .skip(1)
        .step_by(2)
        .map(str::trim_start)
        .filter(|code| code.starts_with("noira 1"))
        .collect();
    for program in &programs {
        game(program, read_scene(PLAYER).unwrap())?;
    }
    pass(!programs.is_empty(), format!("{} program", programs.len()))
}

/// One PC can't check this, but the CI run compares them, so this asks GitHub how the last one went.
fn same_hashes() -> Outcome {
    let output = Command::new("gh")
        .args(["run", "list", "--workflow", "ci.yml", "--branch", "main", "--status", "completed", "--limit", "1"])
        .args(["--json", "conclusion,displayTitle", "--jq", ".[] | .conclusion + \": \" + .displayTitle"])
        .current_dir(root())
        .output()
        .map_err(|e| format!("needs GitHub's `gh`: {e}"))?;
    let said = String::from_utf8_lossy(if output.status.success() { &output.stdout } else { &output.stderr });
    pass(said.starts_with("success"), format!("CI: {}", said.trim()))
}

fn json(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out + "\""
}

const USAGE: &str = "usage: cargo run --release --manifest-path exam/Cargo.toml -- [--list] [--only PART]

  --list       print every item and what it takes to pass
  --only PART  only the items whose name has PART in it, such as `speed` or `run.errors`

Exits with 0 when everything that is built passes, 1 when something fails, 2 when the options are wrong.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (list, only) = match args[..] {
        [] => (false, ""),
        ["--list"] => (true, ""),
        ["--only", part] => (false, part),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let items: Vec<_> = ITEMS.iter().filter(|item| item.0.contains(only)).collect();
    if items.is_empty() {
        eprintln!("no item has `{only}` in its name. --list shows them all.");
        return ExitCode::from(2);
    }
    if list {
        for (id, bar, test) in items {
            println!("{id:22} {bar}{}", if let Missing(_) = test { " (not built yet)" } else { "" });
        }
        return ExitCode::SUCCESS;
    }
    let (mut passed, mut missing, mut results) = (0, 0, vec![]);
    let mut times = None;
    for (id, bar, test) in &items {
        let start = Instant::now();
        let outcome = match test {
            Run(test) => catch_unwind(test).unwrap_or_else(|_| Err("crashed".into())),
            Speed(rule, style, limit) => speed(times.get_or_insert_with(measure), rule, style, *limit),
            Missing(needs) => Err(format!("not built yet, needs {needs}")),
        };
        missing += usize::from(matches!(test, Missing(_)));
        passed += usize::from(outcome.is_ok());
        let (status, detail) = match &outcome {
            Ok(detail) => ("pass", detail),
            Err(detail) => (if let Missing(_) = test { "todo" } else { "FAIL" }, detail),
        };
        println!("{status}  {id:22} {detail}");
        let [id, bar, detail] = [id, bar, detail.as_str()].map(json);
        let (seconds, status) = (start.elapsed().as_secs_f64(), json(&status.to_lowercase()));
        results.push(format!(
            "  {{\"id\": {id}, \"bar\": {bar}, \"status\": {status}, \"detail\": {detail}, \"seconds\": {seconds:.2}}}"
        ));
    }
    let failed = items.len() - passed - missing;
    println!("\n{passed} of {} pass, {failed} fail, {missing} not built yet", items.len());
    let file = work().with_file_name("exam-result.json");
    fs::write(&file, format!("[\n{}\n]\n", results.join(",\n"))).unwrap();
    println!("The same as JSON: {}", file.display());
    ExitCode::from(u8::from(failed > 0))
}
