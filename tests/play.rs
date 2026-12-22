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
