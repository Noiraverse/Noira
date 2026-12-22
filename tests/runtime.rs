//! `compiler/game_runtime.noira` has to give the same results as what Rust puts into games.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use noira::{Game, check, read_scene};

#[allow(dead_code)]
#[path = "../src/shared.rs"]
mod shared;
use shared::*;

/// Builds a program from `tests/runtime/` together with the runtime. Every test has a folder of its own.
///
/// On Windows and Linux, Noira's own compiler does it, with the processor's instructions that finished games use. Elsewhere it is
/// the compiler in Rust, which doesn't know those, and `slow.noira` stands in for them.
fn build(name: &str, test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("runtime").join(test);
    fs::create_dir_all(&folder).unwrap();
    let exact = cfg!(all(any(windows, target_os = "linux"), target_arch = "x86_64"));
    let source = fs::read_to_string(format!("tests/runtime/{name}.noira")).unwrap().replace("\r\n", "\n");
    assert!(source.contains("\nuse slow\n"));
    let file = folder.join(format!("{name}.noira"));
    fs::write(&file, if exact { source.replace("\nuse slow\n", "\n") } else { source }).unwrap();
    for part in ["tests/runtime/slow.noira", "compiler/game_runtime.noira"] {
        fs::copy(part, folder.join(Path::new(part).file_name().unwrap())).unwrap();
    }
    let compiler = if exact { open_compiler() } else { Path::new(env!("CARGO_BIN_EXE_noira")) };
    let program = folder.join(name).with_extension(std::env::consts::EXE_EXTENSION);
    build_with(compiler, &file, &program);
    program
}
fn build_with(compiler: &Path, file: &Path, program: &Path) {
    let out = Command::new(compiler).arg("build").arg(file).arg("--out").arg(program).output().unwrap();
    assert!(out.status.success(), "{}: {}", file.display(), String::from_utf8_lossy(&out.stderr));
}
/// Noira's own compiler, changed so that every program may use what only its runtimes can.
fn open_compiler() -> &'static Path {
    static COMPILER: OnceLock<PathBuf> = OnceLock::new();
    COMPILER.get_or_init(|| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("runtime").join("open compiler");
        fs::create_dir_all(&folder).unwrap();
        for file in fs::read_dir("compiler").unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
            fs::copy(&file, folder.join(file.file_name().unwrap())).unwrap();
        }
        for (file, from, to) in [
            ("commands.noira", "return check(program)", "return check_with(program, machine())"),
            ("x64.noira", "if w.first > 0 and add_machine(", "if add_machine("),
        ] {
            let source = fs::read_to_string(folder.join(file)).unwrap();
            assert_eq!(source.matches(from).count(), 1, "{file}");
            fs::write(folder.join(file), source.replace(from, to)).unwrap();
        }
        let program = folder.join("noira").with_extension(std::env::consts::EXE_EXTENSION);
        build_with(Path::new(env!("CARGO_BIN_EXE_noira")), &folder.join("first.noira"), &program);
        program
    })
}
fn lines(program: &Path, words: &[&str]) -> Vec<String> {
    let out = Command::new(program).args(words).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().lines().map(String::from).collect()
}

/// The bits of a number, with the same ones for every NaN.
fn bits(n: f32) -> i64 {
    if n.is_nan() { 0x7fc0_0000 } else { n.to_bits().into() }
}

#[test]
fn numbers_chance_and_hashes_are_the_same() {
    let got = lines(&build("numbers", "numbers"), &[]);
    let mut random = Random::new(7);
    let mut hash = Hash::new(0, &random, &[]);
    let odd = [0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1.0, -1.0, 8_388_608.0, -8_388_607.5];
    for i in 0..4000usize {
        let (mut a, mut b) = (f32::from_bits(random.next()), f32::from_bits(random.next()));
        if i % 2 == 0 {
            (a, b) = (random.between(-9.0, 9.0), random.between(-99_999.0, 99_999.0));
        }
        if i % 8 == 0 {
            (a, b) = (a.floor(), b.floor());
        }
        if i % 11 == 0 {
            a = odd[i / 11 % 9];
        }
        if i % 13 == 0 {
            b = odd[i / 13 % 9];
        }
        let numbers = [a, b, min(a, b), max(a, b), sign(a), a.abs(), a.floor(), a.sqrt(), b.sqrt(), hypot(a, b)];
        let mut out: Vec<i64> = numbers.map(bits).to_vec();
        out.extend([clamp(a, b, -5.0, 5.0), clamp(a, 60.0, b, b), random.between(a, b), a.next_down()].map(bits));
        out.push(random.below(1 + i) as i64);
        a.add_to(&mut hash);
        b.add_to(&mut hash);
        (bits(a) as u32).to_be_bytes().add_to(&mut hash);
        (a < b).add_to(&mut hash);
        std::rc::Rc::<str>::from(format!("{i}é")).add_to(&mut hash);
        random.0.add_to(&mut hash);
        let mut words: Vec<String> = out.iter().map(i64::to_string).collect();
        words.push((a.fract() == 0.0).to_string());
        words.push(overlap([a, b, 9.0, 9.0], [1.0, 1.0, b, a]).to_string());
        words.push(format!("{:016x}", hash.0));
        assert_eq!(got[i], words.join(" "), "line {i}: {a} {b}");
    }
    assert_eq!(got.len(), 4000);
}

#[test]
fn options_are_the_same() {
    let lines_of_options = [
        "",
        "a",
        "a|b",
        "a|--frames|3",
        "--frames|3|a|--hashes",
        "--frames|+007",
        "--frames|+",
        "--frames|-1",
        "--frames|4294967295",
        "--frames|4294967296",
        "--frames|3|--frames|4",
        "--frames",
        "--frames|x",
        "--frames|",
        "--replay|r",
        "--replay|--hashes",
        "--replay|r|--replay|s",
        "--replay",
        "--hashes",
        "--hashes|--hashes|a",
        "--replay|r|--hashes|--frames|2|g",
        "-x",
        "a|-",
        "--hashes|--frames|0",
        "--frames|00000000000000000000001",
    ];
    let mut words = vec!["options"];
    words.extend(lines_of_options);
    let got = lines(&build("playing", "options"), &words);
    for (line, got) in lines_of_options.iter().zip(&got) {
        let words: Vec<&str> = line.split('|').filter(|w| !w.is_empty()).collect();
        let want = read_options(&words).map_or("wrong".into(), |o| {
            let frames = o.frames.map_or(-1, i64::from);
            format!("{} {frames} {} {}", o.file.unwrap_or(""), o.replay.unwrap_or(""), o.hashes)
        });
        assert_eq!(*got, want, "{line}");
    }
    assert_eq!(got.len(), lines_of_options.len());
}

#[test]
fn replays_are_the_same() {
    let program = build("playing", "replays");
    let start = "noir-replay 1\nseed 9\nframes 5\n";
    let mut files = vec![String::new(), "seed 1".into(), "noir-replay 2".into(), "noir-replay 1\nseed 4".into()];
    files.push("noir-replay 1\r\n\r\nframes 3\r\n# end".into());
    files.push("# hi\n\n  # more\n\tnoir-replay   1 \r\nseed 18446744073709551615\nframes 4294967295\nseed 7".into());
    for line in [
        "",
        "input 0 flap",
        "input 1 flap\ninput 1 left\ninput 3 flap:up\ninput 4 flap",
        "input 2 a:b\ninput 5 a:b:up",
        "input 2 up\ninput 2 up:up\ninput 3 left:up",
        "input 3 flap:up\ninput 3 flap",
        "input 1 :up",
        "input 1 :",
        "input 4294967296 flap",
        "input x flap",
        "input -1 flap",
        "input +2 flap",
        "input 1",
        "input 1 flap up",
        "input 1 stick:left:0.5:1",
        "input 1 pointer:4:5",
        "input x pointer:4:5",
        "input x stick:4",
        "seed x",
        "seed",
        "seed 18446744073709551616",
        "frames 1 2",
        "frames -1",
        "checkpoint",
        "checkpoint_every 5",
        "checkpoint 5 a b",
        "noir-replay 1",
        "what is this",
        "Input 1 flap",
        "  input   2\tleft  # no",
        "# input x",
        "é 1",
    ] {
        files.push(format!("{start}{line}"));
        files.push(format!("{start}{line}\n"));
    }
    for (i, file) in files.iter().enumerate() {
        let path = program.with_file_name(format!("{i}.replay"));
        let path = path.to_str().unwrap();
        fs::write(path, file).unwrap();
        let out = Command::new(&program).args(["replay", path]).output().unwrap();
        let (got, error) = (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap());
        let replay = match read_replay(file) {
            Ok(replay) => replay,
            Err(e) => {
                assert_eq!((error.trim_end(), out.status.code()), (&*format!("{path}:{e}"), Some(2)), "{file}");
                continue;
            }
        };
        let mut want = vec![format!("{} {}", replay.seed as i64, replay.frames)];
        let random = Random::new(replay.seed).0 as i64;
        let (mut held, mut pressed) = (HashSet::new(), HashSet::new());
        for frame in 0..12 {
            pressed.clear();
            for action in replay.at(frame) {
                if let Some(name) = action.strip_suffix(":up") {
                    held.remove(name);
                } else {
                    held.insert(action);
                    pressed.insert(action);
                }
            }
            let mut line = random.to_string();
            for action in ["flap", "left", "up", "a:b", ""] {
                line += &format!(" {}{}", held.contains(action), pressed.contains(action));
            }
            want.push(format!("{line} {}", pressed.contains("left") || pressed.contains("up")));
        }
        assert_eq!(
            (got.lines().collect::<Vec<_>>(), error),
            (want.iter().map(|l| &**l).collect(), String::new()),
            "{file}"
        );
    }
}

#[test]
fn counters_are_the_same() {
    let got = lines(&build("playing", "counters"), &["counters"]);
    let mut random = Random::new(3);
    let (mut now, mut ticks) = (0.0f32, 0.0f32);
    for i in 0..20_000 {
        let (mut n, mut end) = (random.between(-9.0, 30.0).floor(), random.between(-20.0, 200.0).floor());
        match i % 10 {
            1 => n += 0.5,
            2 => n *= 1_000_000_007.0,
            3 => n *= 12_345_678_900.0,
            4 => end += 0.25,
            5 => now = f32::from_bits(random.next()),
            6 => n = -n,
            7 => end = now,
            8 => now = (n / 3.0).floor(),
            9 => n = f32::from_bits(random.next()),
            _ => {}
        }
        if i % 97 == 0 {
            n = [f32::INFINITY, f32::NAN, -0.0, 0.0][i / 97 % 4];
        }
        if i % 89 == 0 {
            now = f32::from_bits((127 + i as u32 / 89 % 127) << 23);
        }
        let to = if i % 3 == 0 { n.into() } else { count(now.into(), n) };
        let (to, ended) = counter(now.into(), to, end.into());
        let was = now;
        now = to as f32;
        ticks = again(ticks, end.abs(), i % 5 == 0).0;
        let (said, label) = (count_text(to), [" ", " é "][i % 2]);
        let want = format!("{} {ended} {said}{label}{said} {}", bits(now), bits(ticks));
        assert_eq!(got[i], want, "line {i}: {was} {n} {end}");
        if !now.is_finite() {
            now = 5.0;
        }
    }
    assert_eq!(got.len(), 20_000);
}

#[test]
fn things_and_searches_are_the_same() {
    let got = lines(&build("crowd", "crowd"), &[]);
    let source = fs::read_to_string("tests/runtime/crowd.na").unwrap();
    let scene = read_scene("noir-scene 1\n[middle]\nPosition x=0 y=0\n").unwrap();
    let mut game = Game::new(check(&source, &scene).unwrap(), scene, SEED).unwrap();
    for (frame, got) in got.iter().enumerate() {
        game.step(&[]).unwrap();
        assert_eq!(*got, format!("{frame} {:016x}", game.hash()));
    }
    assert_eq!(got.len(), 600);
}

/// Mistakes that stop a game, where Rust says the same.
#[test]
fn games_stop_with_the_same_words() {
    let program = build("stopping", "stopping");
    let at = Pos { line: 3, col: 14 };
    let numbers = [f32::NAN, f32::INFINITY, -1.0, 0.5, 0.0, 1.0, 2.0, 16_777_216.0, 16_777_218.0, -16_777_216.0, -0.0];
    for (i, n) in numbers.into_iter().enumerate() {
        let n_of_every = every(at, 12, n).map(|yes| yes.to_string());
        let wants = [
            ("whole", whole(at, "hp", n).map(|()| String::new())),
            ("range", range(at, 0.0, n).map(|_| String::new())),
            ("every", n_of_every),
            ("one", item(at, &[7], n).map(|_| (n as usize).to_string())),
            ("two", item(at, &[7, 8], n).map(|_| (n as usize).to_string())),
            ("some", some(at, &[1; 2][..i % 3]).map(|()| String::new())),
            ("alive", Err(missing(at, None, true, "Tag"))),
            ("named", Err(missing(at, Some("boss"), true, "Tag"))),
            ("gone", Err(missing(at, None, false, "Tag"))),
            ("named_gone", Err(missing(at, Some("boss"), false, "Tag"))),
        ];
        for (what, want) in wants {
            let out = Command::new(&program).args([what, &i.to_string()]).output().unwrap();
            let got =
                (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap(), out.status.code());
            let want = match want {
                Ok(said) => (said + "\n", String::new(), Some(0)),
                Err(e) => (String::new(), format!("the game stopped in frame 12:\nmain.na:{e}\n"), Some(1)),
            };
            assert_eq!(got, want, "{what} {n}");
        }
    }
}

#[test]
fn sines_and_cosines_are_the_same() {
    let got = lines(&build("angles", "angles"), &[]);
    let mut random = Random::new(11);
    let edges =
        [0u32, 1 << 23, 0x3980_0000, 0x3f49_0fda, 0x4016_cbe3, 0x407b_53d1, 0x40af_eddf, 0x40e2_31d5, 0x4dc9_0fdb];
    let edges = edges.into_iter().chain([0x7f80_0000]);
    let mut asked: Vec<u32> = edges.flat_map(|edge| [edge.wrapping_sub(1), edge, edge + 1]).collect();
    for _ in 0..5000 {
        asked.push(random.next());
        asked.push(random.between(-10.0, 10.0).to_bits());
        asked.push(random.between(-9999.0, 9999.0).to_bits());
        asked.push((random.below(99_999) as f32 * 1.570_796_4).to_bits());
        asked.push(0x4dc9_0fdb + random.below(834_072_613) as u32);
    }
    for (b, got) in asked.iter().zip(&got) {
        let n = f32::from_bits(*b);
        let got: Vec<i64> = got.split(' ').map(|w| w.parse().unwrap()).collect();
        assert_eq!(got[..2], [bits(sin(n)), bits(cos(n))], "{n}");
        // Working them out must not take more and more memory.
        assert!(got[2] <= 1);
    }
    assert_eq!(got.len(), asked.len());
}
