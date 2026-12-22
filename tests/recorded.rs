//! Random games, reloads and broken files, whose results `tests/all.noira` compares with what is written down in
//! `tests/all`. Here Rust works them out again. `NOIRA_RECORD=1` writes them down.
//!
//! Once Rust is gone, those files stay as they are, and they are what Noira is held to.

// `asked` is for the tests that try other games each night.
#[allow(dead_code)]
mod games;
#[path = "games/versions.rs"]
mod versions;

use std::fmt::Write;
use std::fs;
use std::path::Path;

use noira::{Game, SEED, check, game_typed, program_typed, read_replay, read_scene};

use versions::{Dice, version};

fn compare(name: &str, now: &str) {
    let file = format!("tests/all/{name}.out");
    if std::env::var_os("NOIRA_RECORD").is_some() {
        fs::write(&file, now).unwrap();
    }
    let before = fs::read_to_string(&file).unwrap();
    let first = before.lines().zip(now.lines()).enumerate().find(|(_, (a, b))| a != b);
    assert!(before == now, "{file} says something else: {first:?}");
}

/// A long output as `tests/all.noira` writes it: how many lines there are, and their hash.
fn short(lines: &[String]) -> String {
    let all = lines.join("\n");
    let hash = all.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("lines {} hash {hash:016x}", lines.len())
}

/// A file that a test writes first.
fn file(name: &str, text: &str) -> String {
    let mut out = format!("@ {name}\n");
    text.lines().for_each(|l| out += &format!("|{l}\n"));
    out
}

/// The same for one that is a changed copy of another: the lines of that one that go, and new ones before a line.
fn changed_file(name: &str, base: &str, old: &str, new: &str) -> String {
    let (old, new): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
    // How many lines the rest of both have in common, from each place on.
    let mut same = vec![vec![0u32; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            same[i][j] = if old[i] == new[j] { same[i + 1][j + 1] + 1 } else { same[i + 1][j].max(same[i][j + 1]) };
        }
    }
    let mut out = format!("@ {name} {base}\n");
    let (mut i, mut j) = (0, 0);
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            (i, j) = (i + 1, j + 1);
        } else if j < new.len() && (i == old.len() || same[i][j + 1] >= same[i + 1][j]) {
            out += &format!("|+{} {}\n", i + 1, new[j]);
            j += 1;
        } else {
            out += &format!("|-{}\n", i + 1);
            i += 1;
        }
    }
    out
}

/// Plays up to so many frames, and gives back what `--hashes` prints, and the exit code.
fn play(game: &mut Game, frames: u32, file: &str, input: impl Fn(u32) -> Vec<String>) -> (Vec<String>, u8) {
    let mut out = vec![];
    for frame in 0..frames {
        let input = input(frame);
        if let Err(e) = game.step(&input.iter().map(String::as_str).collect::<Vec<_>>()) {
            out.push(format!("the game stopped in frame {frame}:"));
            out.push(format!("{file}:{e}"));
            return (out, 1);
        }
        out.push(format!("{frame} {:016x}", game.hash()));
    }
    out.extend(game.texts().iter().map(|(id, text)| format!("{id}: {text}")));
    (out, 0)
}

#[test]
fn random_games() {
    let (mut twins, lengths) = games::games(200, &mut games::dice(77));
    let mut out = String::new();
    // Noira would say which components of the scene the rules don't have, and that isn't what this is about.
    for twin in &mut twins {
        let scene = read_scene(&twin.scene).unwrap();
        let game = Game::new(check(&twin.source, &scene).unwrap(), scene, 1).unwrap();
        let known = |l: &&str| !game.skipped().iter().any(|name| l.split(' ').next() == Some(name));
        twin.scene = twin.scene.lines().filter(known).map(|l| format!("{l}\n")).collect();
    }
    let mut bases: Vec<&games::Twin> = vec![];
    for (twin, frames) in twins.iter().zip(lengths) {
        let replay = read_replay(&twin.replay).unwrap();
        let scene = read_scene(&twin.scene).unwrap();
        let mut game = Game::new(check(&twin.source, &scene).unwrap(), scene, replay.seed).unwrap();
        // The original that this is a changed copy of has the most in common with it.
        let near = |i: &usize| {
            let lines: std::collections::HashSet<_> = bases[*i].source.lines().collect();
            twin.source.lines().filter(|l| lines.contains(l)).count()
        };
        let best = (0..bases.len())
            .filter(|i| bases[*i].scene == twin.scene && bases[*i].replay == twin.replay)
            .max_by_key(near);
        let best = best.filter(|i| near(i) > twin.source.lines().count() / 2);
        let name = match best {
            Some(i) => {
                out += &changed_file(&format!("{i}/main.na"), &format!("{i}/base.na"), &bases[i].source, &twin.source);
                i
            }
            None => {
                let i = bases.len();
                bases.push(twin);
                out += &file(&format!("{i}/base.na"), &twin.source);
                out += &file(&format!("{i}/main.scene"), &twin.scene);
                // Only what a game needs from its recording.
                let needed = |l: &&str| ["noir-replay", "seed", "frames", "input"].iter().any(|w| l.starts_with(w));
                let replay: Vec<&str> = twin.replay.lines().filter(needed).collect();
                out += &file(&format!("{i}/exam.replay"), &replay.join("\n"));
                out += &file(&format!("{i}/main.na"), &twin.source);
                i
            }
        };
        let input = |frame| replay.at(frame).into_iter().map(String::from).collect();
        let (lines, code) = play(&mut game, frames, &format!("{name}/main.na"), input);
        out += &format!("$ noira run {name}/main.na --replay {name}/exam.replay --frames {frames} --hashes\n");
        out += &format!("{}\nexit {code}\n", short(&lines));
    }
    compare("random_games", &out);
}

/// One change after another, as somebody works on a game that keeps running.
#[test]
fn random_reloads() {
    let mut dice = Dice(21);
    let mut out = String::new();
    let none = |_| vec![];
    let load = |(source, scene): &(String, String)| {
        let scene = read_scene(scene).unwrap();
        (check(source, &scene).unwrap_or_else(|e| panic!("{source}\n{e:?}")), scene)
    };
    for round in 0..10 {
        let mut game: Option<Game> = None;
        for turn in 0..6 {
            let next = version(&mut dice);
            let name = format!("{round}-{turn}");
            out += &file(&format!("{name}/main.na"), &next.0);
            out += &file(&format!("{name}/main.scene"), &next.1);
            out += &format!("$ noira build {name}/main.na --out {name}.exe\n{name}.exe\nexit 0\n");
            let (rules, scene) = load(&next);
            let start = Game::new(rules, scene, SEED).unwrap();
            let _ = write!(
                out,
                "$ {name}.exe --frames 0 --save {name}.start\n0 frames, hash {:016x}\nexit 0\n",
                start.hash()
            );
            let frames = 1 + dice.roll(12) as u32;
            let mut from = String::new();
            let mut now = match game.take() {
                None => start,
                Some(mut game) => {
                    let old = format!("{round}-{}", turn - 1);
                    out += &format!("$ merging.exe {old}.start {old}.now {name}.start\nexit 0\n");
                    from = format!(" --load {old}.start.merged");
                    let (rules, scene) = load(&next);
                    game.reload(rules, scene).unwrap();
                    game
                }
            };
            let (lines, code) = play(&mut now, frames, "", none);
            assert_eq!(code, 0);
            out += &format!("$ {name}.exe{from} --frames {frames} --hashes --save {name}.now\n");
            out += &format!("{}\nexit 0\n", lines.join("\n"));
            game = Some(now);
        }
    }
    compare("random_reloads", &out);
}

/// `test_broken` in `tests/all.noira` makes the same files from the same numbers.
#[test]
fn broken_files() {
    const ODD: [&str; 12] = ["\"", "$", "(", "]", "\t", "\n", "é", "#", "0.1.2", "..", "\r\n", "-"];
    let work = Path::new(env!("CARGO_TARGET_TMPDIR")).join("broken");
    let mut random = 1usize;
    let mut roll = |below: usize| {
        random = random * 48271 % 2_147_483_647;
        random % below
    };
    let mut out = String::new();
    for name in ["asteroids", "chase", "flappy", "follow", "hits", "swarm", "language"] {
        let folder = work.join(name);
        fs::create_dir_all(&folder).unwrap();
        let game = name != "language";
        let source = if game { format!("examples/{name}/main.na") } else { "tests/programs/language.noira".into() };
        let source = fs::read_to_string(source).unwrap();
        let words: Vec<&str> = source.split_inclusive([' ', '\n', '(', ',', '.']).collect();
        fs::copy("tests/programs/shapes.noira", folder.join("shapes.na")).unwrap();
        let scene = fs::read_to_string(format!("examples/{name}/main.scene")).unwrap_or_default();
        let mut lines = vec![];
        for i in 0..400 {
            let at = roll(words.len());
            let other = [words[roll(words.len())], ODD[roll(ODD.len())], ""][i % 3];
            let broken = [&words[..at], &[other], &words[at + 1..]].concat().concat();
            let result = if game {
                game_typed(&broken, &scene)
            } else {
                let file = folder.join(format!("{i}.na"));
                fs::write(&file, broken).unwrap();
                program_typed(&file)
            };
            lines.push(format!("== {i}.na"));
            lines.extend(result.trim_end_matches('\n').split('\n').map(String::from));
            if i % 40 == 39 {
                out += &format!("{name} up to {i}: {}\n", short(&lines));
                lines.clear();
            }
        }
    }
    compare("broken", &out);
}
