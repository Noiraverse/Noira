//! What `noira run` needs besides the compiler, written in Noira. It has to do what the version in Rust does.

use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use noira::{Game, check, read_scene};

/// Builds `tests/play/NAME.noira` together with one file of the compiler.
fn build(name: &str, part: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("play").join(name);
    fs::create_dir_all(&folder).unwrap();
    for file in [format!("tests/play/{name}.noira"), format!("compiler/{part}.noira")] {
        fs::copy(&file, folder.join(Path::new(&file).file_name().unwrap())).unwrap();
    }
    let program = folder.join(name).with_extension(std::env::consts::EXE_EXTENSION);
    let file = folder.join(format!("{name}.noira"));
    let out = Command::new(env!("CARGO_BIN_EXE_noira")).arg("build").arg(file).arg("--out").arg(&program).output();
    let out = out.unwrap();
    assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
    program
}

struct Dice(u64);
impl Dice {
    fn roll(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % count
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.roll(100) < percent
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.roll(items.len())]
    }
}

/// A random version of a game that changes, adds and destroys most of what it has.
fn version(dice: &mut Dice) -> (String, String) {
    let mut source = String::from("noira 1\n");
    let mut start = String::from("on start\n");
    // Some A is always there to pick.
    let mut tick = String::from("on tick\n  spawn\n    A\n");
    let mut scene = String::from("noir-scene 1\n");
    let mut all: Vec<(&str, Vec<(&str, &str)>)> = vec![];
    for component in ["A", "B", "C"] {
        if component != "A" && dice.chance(20) {
            continue;
        }
        let mut fields = vec![];
        for field in ["p", "q", "r", "s"] {
            if dice.chance(75) {
                // A field mostly has the same type in every version.
                let usual = ["number", "text", "target", "bool"][(field.as_bytes()[0] - b'p') as usize];
                let any = dice.pick(&["number", "whole", "bool", "text", "color", "target"]);
                fields.push((field, if dice.chance(80) { usual } else { any }));
            }
        }
        all.push((component, fields));
    }
    let value = |dice: &mut Dice, kind: &str| match kind {
        "number" => dice.pick(&["0", "-0", "1", "2.5", "-7"]),
        "whole" => dice.pick(&["0", "1", "3"]),
        "bool" => dice.pick(&["true", "false"]),
        "text" => dice.pick(&["\"\"", "\"a b\"", "\"x\"", "\"é = 1\""]),
        "color" => dice.pick(&["#ffffff", "#10203040"]),
        _ => "",
    };
    for (component, fields) in &all {
        source += &format!("component {component}");
        for (field, kind) in fields {
            source += &match *kind {
                "target" => format!(" {field}:A"),
                "whole" => format!(" {field}:whole={}", value(dice, kind)),
                kind => format!(" {field}={}", value(dice, kind)),
            };
        }
        source += "\n";
        let _ = write!(start, "  for i in 0..{}\n    spawn\n      {component}\n", dice.roll(4));
        let _ = write!(tick, "  if random(0, 1) < 0.6\n    spawn\n      {component}\n");
        let _ = write!(tick, "  for thing in all {component}\n    if random(0, 1) < 0.15\n      destroy(thing)\n");
        for (field, kind) in fields {
            let to = match *kind {
                "target" => "pick(all A)",
                "number" => dice.pick(&["0 / 0", "random(0, 9)", "-0", "1"]),
                kind => value(dice, kind),
            };
            let _ = write!(tick, "    else if random(0, 1) < 0.2\n      thing.{component}.{field} = {to}\n");
        }
    }
    let start = start + "  spawn\n    A\n";
    let mut ids = vec!["e0", "e1", "e2", "e3", "e4", "e5"];
    for _ in 0..dice.roll(6) {
        let id = ids.remove(dice.roll(ids.len()));
        scene += &format!("[{id}]\n");
        if dice.chance(30) {
            scene += &format!("Position x={}\n", dice.roll(3));
        }
        for (component, fields) in &all {
            if dice.chance(60) {
                scene += component;
                for (field, kind) in fields.iter().filter(|(_, kind)| *kind != "target") {
                    if dice.chance(50) {
                        scene += &format!(" {field}={}", value(dice, kind));
                    }
                }
                scene += "\n";
            }
        }
    }
    // Targets can only be what the scene has an A for.
    let with_a: Vec<String> = scene
        .split("\n[")
        .skip(1)
        .filter(|e| e.lines().any(|l| l == "A" || l.starts_with("A ")))
        .map(|e| e.split(']').next().unwrap().to_string())
        .collect();
    let mut placed = String::new();
    for line in scene.lines() {
        placed += line;
        let component = line.split(' ').next().unwrap();
        for (field, _) in all.iter().filter(|a| a.0 == component).flat_map(|a| &a.1).filter(|f| f.1 == "target") {
            if !with_a.is_empty() && dice.chance(60) {
                placed += &format!(" {field}={}", with_a[dice.roll(with_a.len())]);
            }
        }
        placed += "\n";
    }
    (source + &start + &tick, placed)
}

#[test]
fn a_reload_gives_the_same_state() {
    let program = build("merging", "reload");
    let folder = program.with_file_name("states");
    fs::create_dir_all(&folder).unwrap();
    let mut dice = Dice(5);
    let load = |(source, scene): &(String, String)| {
        let scene = read_scene(scene).unwrap_or_else(|e| panic!("{scene}\n{e}"));
        (check(source, &scene).unwrap_or_else(|e| panic!("{source}\n{e:?}")), scene)
    };
    let (mut files, mut wants) = (vec![], vec![]);
    for round in 0..60 {
        let mut now = version(&mut dice);
        let (rules, scene) = load(&now);
        let mut game = Game::new(rules, scene, round).unwrap();
        // One change after another, as somebody works on a game that keeps running.
        for turn in 0..5 {
            for _ in 0..dice.roll(12) {
                game.step(&[]).unwrap_or_else(|e| panic!("{}\n{e}", now.0));
            }
            let next = version(&mut dice);
            let started = |of: &(String, String)| {
                let (rules, scene) = load(of);
                Game::new(rules, scene, 1).unwrap().state()
            };
            for (part, state) in [("old", started(&now)), ("now", game.state()), ("new", started(&next))] {
                // Windows only takes short commands, so these are names without the folder.
                let file = format!("{round}-{turn}-{part}");
                fs::write(folder.join(&file), state).unwrap();
                files.push(file);
            }
            let (rules, scene) = load(&next);
            game.reload(rules, scene).unwrap();
            wants.push(game.state());
            now = next;
        }
    }
    let out = Command::new(program).args(&files).current_dir(&folder).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    for (files, want) in files.chunks(3).zip(&wants) {
        let got = fs::read_to_string(folder.join(format!("{}.merged", files[0]))).unwrap();
        let first = got.lines().zip(want.lines()).enumerate().find(|(_, (a, b))| a != b);
        assert!(got == *want, "{}: {first:?}", files[0]);
    }
}

/// Only where Noira's own compiler can run.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
mod live {
    use std::fs;
    use std::io::{BufRead, BufReader};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use noira::{Game, check, read_scene};

    /// Lines that a program prints while it runs. Those that say what is wrong come with a `!`.
    struct Running {
        process: Child,
        lines: Receiver<String>,
    }
    impl Running {
        fn new(command: &mut Command) -> Running {
            let mut process = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            let (send, lines) = channel();
            let (out, errors) = (process.stdout.take().unwrap(), process.stderr.take().unwrap());
            let also = send.clone();
            std::thread::spawn(move || {
                BufReader::new(out).lines().map_while(Result::ok).try_for_each(|l| send.send(l))
            });
            std::thread::spawn(move || {
                BufReader::new(errors).lines().map_while(Result::ok).try_for_each(|l| also.send(format!("!{l}")))
            });
            Running { process, lines }
        }
        /// Everything up to the first line that starts like this.
        fn until(&self, start: &str) -> Vec<String> {
            let mut out = vec![];
            loop {
                match self.lines.recv_timeout(Duration::from_secs(30)) {
                    Ok(line) => out.push(line.trim_end().to_string()),
                    Err(e) => panic!("waited for `{start}`: {e}\n{out:#?}"),
                }
                if out.last().unwrap().starts_with(start) {
                    return out;
                }
            }
        }
    }
    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }

    /// The game plays in real time here, so where a change comes in differs from run to run. Rust plays the same afterwards.
    #[test]
    fn a_live_game_goes_on_after_a_change() {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("play").join("live");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        // Rust only knows enough to build `first.noira`, and that builds the whole compiler.
        let mut compiler = PathBuf::from(env!("CARGO_BIN_EXE_noira"));
        for part in ["first", "main"] {
            let program = folder.join(part).with_extension(std::env::consts::EXE_EXTENSION);
            let file = format!("compiler/{part}.noira");
            let built = Command::new(&compiler).args(["build", &file, "--out"]).arg(&program).output().unwrap();
            assert!(built.status.success(), "{file}: {}", String::from_utf8_lossy(&built.stderr));
            compiler = program;
        }

        let source = fs::read_to_string("tests/play/counting.na").unwrap();
        let placed = "noir-scene 1\n[orc]\nPosition x=5 y=60\nEnemy friend=orc\n".to_string();
        let load = |source: &str, scene: &str| {
            let scene = read_scene(scene).unwrap();
            (check(source, &scene).unwrap_or_else(|e| panic!("{e:?}")), scene)
        };
        let (rules, scene) = load(&source, &placed);
        let mut game = Game::new(rules, scene, 42).unwrap();
        // An editor that writes a new file and gives it the old one's name never leaves half of a file.
        let save = |name: &str, text: &str| {
            fs::write(folder.join("new"), text).unwrap();
            fs::rename(folder.join("new"), folder.join(name)).unwrap();
        };
        save("main.na", &source);
        save("main.scene", &placed);
        let live = Running::new(Command::new(&compiler).args(["run", "main.na"]).current_dir(&folder));
        let number = |line: &str| line.split([' ', '.']).find_map(|w| w.parse::<u32>().ok()).unwrap();
        // Plays the same frames in Rust, and compares every hash on the way.
        let follow = |game: &mut Game, lines: &[String]| {
            for line in lines.iter().filter(|l| l.starts_with("frame ")) {
                while game.frame() < number(line) {
                    game.step(&[]).unwrap();
                }
                assert_eq!(*line, format!("frame {} {:016x}", game.frame(), game.hash()));
            }
        };
        follow(&mut game, &live.until("frame 60 "));

        // The game stops by itself in frame 100, and waits for a change that helps.
        let mut lines = live.until("The game waits in frame ");
        assert_eq!(lines.pop().unwrap(), "The game waits in frame 100 until you fix this.");
        // It comes through another pipe, so it can be here before that line or after it.
        let error = if lines.iter().any(|l| l.starts_with('!')) { vec![] } else { live.until("!") };
        let expected = "main.na:16:9: `orc` was destroyed, so it can't be used here. Check it first with `if`.";
        assert!(lines.iter().chain(&error).any(|l| l[1..] == *expected), "{lines:?} {error:?}");
        while game.frame() < 100 {
            game.step(&[]).unwrap();
        }

        // Saves a change, and goes on with it in Rust from the same frame.
        let change = |game: &mut Game, source: &str, scene: &str| {
            save("main.na", source);
            save("main.scene", scene);
            let mut lines = live.until("Reloaded in frame ");
            let reloaded = number(&lines.pop().unwrap());
            follow(game, &lines);
            while game.frame() < reloaded {
                game.step(&[]).unwrap();
            }
            let (rules, scene) = load(source, scene);
            game.reload(rules, scene).unwrap();
            follow(game, &live.until("frame "));
            reloaded
        };
        let source = source.replace("frame() == 100", "orc and frame() == 100");
        assert_eq!(change(&mut game, &source, &placed), 100);

        // Another default, a new field and a new component. The scene has a new thing, and one that is gone.
        let source =
            source.replace("hp=3", "hp=5 armor=2").replace("component Enemy", "component Boss rage=1\ncomponent Enemy");
        change(&mut game, &source, &placed);
        let more = placed.replace("[orc]", "[pet]\nPosition x=7\nBoss rage=4\n[orc]");
        let source = source + "  pet.rage += pet.x\n";
        change(&mut game, &source, &more);
        let without =
            more.replace("[orc]\nPosition x=5 y=60\nEnemy friend=orc\n", "[hat]\nPosition y=3\nEnemy friend=pet\n");
        let source =
            source.replace("orc and ", "").replace("frame() == 100", "every(7)").replace("orc.x = 1", "hat.y += 1");
        change(&mut game, &source, &without);

        // A change with a mistake says so, and the game goes on.
        save("main.na", &source.replace("every(4)", "evry(4)"));
        let mut lines = live.until("Not reloaded. ");
        assert_eq!(lines.pop().unwrap(), "Not reloaded. The game goes by the last version that worked.");
        follow(&mut game, &lines);
        let lines = live.until("frame ");
        follow(&mut game, &lines);
        change(&mut game, &source.replace("enemy.hp += 1", "enemy.hp += 2"), &without);
    }
}
