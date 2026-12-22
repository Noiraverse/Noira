//! The compiler in Noira has to read games exactly as the one in Rust does, and find the same mistakes.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use noira::{game_tree, game_typed};

/// The compiler written in Noira, built by the one in Rust.
fn compiler() -> &'static Path {
    static COMPILER: OnceLock<PathBuf> = OnceLock::new();
    COMPILER.get_or_init(build)
}
fn build() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = folder.join("noira-for-games").with_extension(std::env::consts::EXE_EXTENSION);
    let mut build = Command::new(env!("CARGO_BIN_EXE_noira"));
    let out = build.args(["build", "compiler/first.noira", "--out"]).arg(&program).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    program
}

/// The folder of each example, and its rules.
fn examples() -> Vec<(PathBuf, String)> {
    let mut dirs: Vec<PathBuf> = fs::read_dir("examples").unwrap().map(|d| d.unwrap().path()).collect();
    dirs.sort();
    let read = |dir: PathBuf| (dir.clone(), fs::read_to_string(dir.join("main.na")).unwrap());
    dirs.into_iter().map(read).collect()
}

/// Pieces that go in the place of others.
const PIECES: &[&str] = &[
    "",
    " ",
    "  ",
    "\n",
    "\t",
    "\r",
    "\r\n",
    "\u{a0}",
    "\u{2003}",
    "é",
    "日",
    "$",
    "\"",
    "\"é\"",
    "#",
    "# ",
    "#12345",
    "#1234567g",
    "#ff880044",
    "-",
    "->",
    "?",
    "!",
    "..",
    ".",
    ",",
    ":",
    "(",
    ")",
    "[",
    "]",
    "[]",
    "[1, 2,]",
    "f(1,)",
    "=",
    "+=",
    "==",
    "0.1",
    "1.5.2",
    "16777217",
    "16777216.5",
    "0.000000000000000000000000000000000000000000001",
    "00012.50",
    "33554435",
    "340282346638528859811704183484516925440",
    "340282356779733661637539395458142568447",
    "8388608.5",
    "8388609.5",
    "340282356779733661637539395458142568448",
    "0.00000000000000000000000000000000000001175494",
    "9007199254740993",
    "1e5",
    "if",
    "else",
    "else if",
    "for",
    "in",
    "all",
    "near",
    "within",
    "spawn",
    "let",
    "not",
    "and",
    "or",
    "return",
    "while",
    "break",
    "continue",
    "true",
    "false",
    "component",
    "component A b",
    "component A b=-1.5 c=-\"x\" d:whole=1.5 e:B",
    "component A b:whole=3 c:whole=-1 d:whole=\"a\"",
    "component A on=true f=-0",
    "on",
    "on late",
    "on start\n  f()\n",
    "fn",
    "fn f(a, b)\n  return a\n",
    "wait",
    "match",
    "noira",
    "noira 1",
    "noira 2.5",
    "record",
    "none",
    "x",
    "f()",
    ".x",
    "[0]",
];

/// Whole files and lines that are hard to get right.
const FILES: &[&str] = &[
    "",
    "\n\n",
    "noira",
    "noira 1",
    "noira 2",
    "noira 0.1\n",
    "noira 1 1",
    "  noira 1",
    "# x\n\nnoira 1\n",
    "\u{feff}noira 1\n",
    "$",
    "noira $",
    "on tick\n$",
    "noira 1\n\ton tick\n",
    "noira 1\non tick\n   let a = 1\n     let b = $\n",
    "noira 1\non tick\n  if a\n  f()\n  else\n    let b 1\n",
    "noira 1\non tick\n      f()\n      f()\n  let a 1\n",
    "noira 1\non tick\n  spawn\n    Position x 1 y=2\n    Velocity x=1\n  let a 1\n",
    "noira 1\non tick\n  spawn\n",
    "noira 1\nlet a = 1\nif a\n  f()\nelse\n  f()\non late\n  let b 1\n",
    "noira 1\nfn $\n  let a 1\ncomponent ?\n",
];

/// A different one for each number.
fn mixed(n: usize) -> usize {
    let n = (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((n ^ n >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 20) as usize
}

/// The examples, and many ways to break them.
fn sources() -> Vec<String> {
    let mut out: Vec<String> = FILES.iter().map(|f| f.to_string()).collect();
    out.extend(PIECES.iter().map(|p| format!("noira 1\n{p}\n  x = {p}\n")));
    out.extend(PIECES.iter().map(|p| format!("noira 1\non tick\n  x = {p}\n  {p}\n    y = 1{p}2\n  z(\n")));
    let nested = |what: &str, n: usize| format!("noira 1\non tick\n  let a = {}\n", what.repeat(n));
    for what in ["(", "-", "not ", "[", "1 + ", "a.b", "1 * ", "f("] {
        out.extend([60, 63, 64, 65, 257, 300].map(|n| nested(what, n)));
    }
    out.push(format!("noira 1\non tick\n  let a = 1{}\n  let b = a{}\n", " + 1".repeat(256), ".x".repeat(257)));
    out.push((1..70).fold("noira 1\non tick\n".into(), |all, i| all + &"  ".repeat(i) + "if true\n"));
    for (n, (_, source)) in examples().into_iter().enumerate() {
        let words: Vec<&str> = source.split_inclusive([' ', '\n', '(', '.', ',', ')']).collect();
        let piece = |i: usize| PIECES[mixed(i * 11 + n) % PIECES.len()];
        // Every third place is enough to find what goes wrong.
        for i in (n % 3..words.len()).step_by(3) {
            let around = |middle: &str| [&words[..i].concat(), middle, &words[i + 1..].concat()].concat();
            out.push(around(""));
            out.push(around(piece(i)));
            out.push(around(&format!("{}{}", words[i], piece(i + 7))));
            // Several at once, to see that the parser goes on in the same way.
            let many = words
                .iter()
                .enumerate()
                .map(|(j, w)| if mixed(i * 7919 + j).is_multiple_of(40) { piece(i + j) } else { w });
            out.push(many.collect());
        }
        out.push(source);
    }
    out
}

/// Compares what the two compilers say about each source. With it comes which of the scenes it has.
fn compare(command: &str, scenes: &[String], sources: &[(usize, String)], twin: fn(&str, &str) -> String) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(command);
    for (i, scene) in scenes.iter().enumerate() {
        fs::create_dir_all(folder.join(i.to_string())).unwrap();
        fs::write(folder.join(format!("{i}/main.scene")), scene).unwrap();
    }
    let file = |i: usize| folder.join(format!("{}/{i}.na", sources[i].0));
    let files: Vec<PathBuf> = (0..sources.len()).map(file).collect();
    files.iter().zip(sources).for_each(|(file, source)| fs::write(file, &source.1).unwrap());
    let compiler = compiler();
    // Windows takes only so many words at once.
    let parts: Vec<_> = files.chunks(150).zip(sources.chunks(150)).collect();
    let (next, wrong, kinds) = (AtomicUsize::new(0), Mutex::new(vec![]), Mutex::new(BTreeSet::new()));
    let work = || {
        let mut mistakes = 0;
        while let Some((files, sources)) = parts.get(next.fetch_add(1, Relaxed)) {
            let out = Command::new(compiler).arg(command).args(*files).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            let got = String::from_utf8(out.stdout).unwrap();
            let mut rest = got.as_str();
            for (i, file) in files.iter().enumerate() {
                rest = rest.strip_prefix(&format!("== {}\n", file.display())).unwrap();
                let next = files.get(i + 1).and_then(|next| rest.find(&format!("\n== {}\n", next.display())));
                let (got, after) = next.map_or((rest, ""), |at| (&rest[..at], &rest[at + 1..]));
                let expected = twin(&sources[i].1, &scenes[sources[i].0]);
                mistakes +=
                    usize::from(expected.starts_with(|c: char| c.is_ascii_digit()) || expected.starts_with("scene"));
                for line in expected.lines().filter(|l| l.contains(": ")) {
                    // What is between ` is different every time.
                    let plain = line.splitn(3, ':').nth(2).unwrap_or_default().split('`').step_by(2);
                    kinds.lock().unwrap().insert(plain.collect::<Vec<_>>().join("`"));
                }
                let different = got.lines().zip(expected.lines()).find(|(a, b)| a != b);
                if got.trim_end() != expected.trim_end() {
                    wrong.lock().unwrap().push(format!("{}: {different:?}", file.display()));
                }
                rest = after;
            }
        }
        mistakes
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mistakes: usize = std::thread::scope(|s| {
        let threads: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        threads.into_iter().map(|t| t.join().unwrap()).sum()
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} are different, such as\n{}", wrong.len(), wrong[..wrong.len().min(20)].join("\n"));
    let kinds = kinds.into_inner().unwrap();
    println!("{command}: {} games, {mistakes} with a mistake, of {} kinds", files.len(), kinds.len());
    assert!(kinds.len() > 40);
    assert!(mistakes > files.len() / 4 && mistakes < files.len() - 100);
}

#[test]
fn noira_reads_games_like_rust() {
    let sources: Vec<_> = sources().into_iter().map(|s| (0, s)).collect();
    compare("game-tree", &[String::new()], &sources, |source, _| game_tree(source));
}

/// The games in the tests of the checker, which are texts there.
fn small_games() -> Vec<String> {
    let mut out = vec![];
    for piece in include_str!("check.rs")
        .split("\"on ")
        .skip(1)
        .map(|p| format!("on {p}"))
        .chain(include_str!("check.rs").split("\"fn ").skip(1).map(|p| format!("fn {p}")))
        .chain(include_str!("check.rs").split("\"component ").skip(1).map(|p| format!("component {p}")))
    {
        let (mut text, mut chars) = (String::new(), piece.chars());
        while let Some(c) = chars.next().filter(|c| *c != '"') {
            text.push(match c {
                '\\' => match chars.next() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    c => c.unwrap(),
                },
                c => c,
            });
        }
        out.push(text);
    }
    out
}

const SCENES: &[&str] = &[
    "noir-scene 1\n[player]\nPosition x=1 y=1\nVelocity\n\n[score]\nCounter value=0\n\n[orc]\nPosition\nEnemy\n",
    "[orc]\nEnemy hp=1e2 speed=-.5 name=\"a b\\n\\\"c\" target=orc\nBoss every=7 tint=#+12345\n[player]\nPosition x=+3. y=1E-3\nMove\n",
    "[player]\nEnemy target=orc\nPosition z=1\n[orc]\nBoss hp=0.1\nPosition\n[é]\nSprite color=#1234567g\n",
    "[player]\nEnemy hp=nan speed=1e39 target=player name=\nBoss every=1.5 tint=ff8800 hq=1\n[orc]\nShot damage=1 # a\nText on=3\n",
    "[a]\nPosition\n[a]\n",
    "[a\nPosition",
    "[a]\nPosition x\n",
    "[a]\nPosition x=1 x=2\n",
    "[a]\nPosition\nPosition\n",
    "[a]\nText \"\n",
    "[a]\nText text=\"\\\n",
    "view 1 2\n[a]\ninclude b\ninclude c\n",
];
const COMPONENTS: &str = "noira 1
component Enemy speed=30 hp=100 name=\"orc\" target:Enemy
component Boss hp=900 every:whole=90 tint=#ff8800
component Shot damage=1
";

/// Games that can all be read, but often don't make sense.
fn typed_sources() -> (Vec<String>, Vec<(usize, String)>) {
    let mut scenes: Vec<String> = SCENES.iter().map(|s| s.to_string()).collect();
    let small = small_games();
    assert!(small.len() > 80);
    let mut out = vec![];
    for (i, body) in small.iter().enumerate() {
        // The scenes with a mistake need only a few.
        let few = if i < 3 { SCENES.len() } else { 4 };
        out.extend((0..few).map(|scene| (scene, format!("{COMPONENTS}{body}"))));
    }
    let words = |source: &str| -> Vec<String> {
        let mut words = vec![String::new()];
        for c in source.chars() {
            let last = words.last_mut().unwrap();
            let same = |a: char| a.is_ascii_alphanumeric() || a == '_';
            if last.chars().last().is_some_and(|l| same(l) != same(c) || !same(c)) {
                words.push(c.into())
            } else {
                last.push(c)
            }
        }
        words
    };
    let is_name = |w: &str| w.starts_with(|c: char| c.is_ascii_alphanumeric());
    // Puts other words of the game in the place of some.
    let mut change = |scene: usize, source: &str, more: &[&str], every: usize| {
        let words = words(source);
        let names: Vec<&str> =
            words.iter().map(String::as_str).filter(|w| is_name(w)).chain(more.iter().copied()).collect();
        for i in (0..words.len()).filter(|i| is_name(&words[*i]) && mixed(*i).is_multiple_of(every * 3)) {
            let other = |n: usize| names[mixed(i * 31 + n) % names.len()];
            let mut changed = words.clone();
            changed[i] = other(1).into();
            out.push((scene, changed.concat()));
            changed[i] = [&words[i][1..], &words[i][..1]].concat();
            out.push((scene, changed.concat()));
            // Several at once.
            for (j, word) in
                changed.iter_mut().enumerate().filter(|(j, w)| is_name(w) && mixed(i * 977 + j).is_multiple_of(60))
            {
                *word = other(j).into();
            }
            out.push((scene, changed.concat()));
        }
        out.push((scene, source.to_string()));
    };
    let more =
        ["1", "true", "\"a\"", "#ffffff", "[1]", "[]", "all Enemy", "pick(all Enemy)", "frame()", "x", "hp", "target"];
    for (i, body) in small.iter().enumerate() {
        change(i % 4, &format!("{COMPONENTS}{body}"), &more, 3);
    }
    for (folder, source) in examples() {
        scenes.push(fs::read_to_string(folder.join("main.scene")).unwrap());
        change(scenes.len() - 1, &source, &more, 1);
    }
    (scenes, out)
}

#[test]
fn noira_checks_games_like_rust() {
    let (scenes, sources) = typed_sources();
    compare("game-typed", &scenes, &sources, game_typed);
}

/// `check` prints the same in both, and ends with the same exit code.
#[test]
fn noira_checks_a_game_on_disk_like_rust() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-a-game");
    let good = "noira 1\non tick\n  player.x += 1\n";
    let scene = "[player]\nPosition\n";
    for (i, (source, scene)) in [
        (good, Some(scene)),
        (good, None),
        ("noira 1\non tick\n  player.x += true\n  a()\n", Some(scene)),
        (good, Some("[player]\nPosition x=a y=b\n")),
        (good, Some("[player\n")),
        ("noira 1\non tick\n  let a = 1\n", None),
    ]
    .into_iter()
    .enumerate()
    {
        let folder = folder.join(i.to_string());
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("main.na"), source).unwrap();
        if let Some(scene) = scene {
            fs::write(folder.join("main.scene"), scene).unwrap();
        }
        let check = |program: &Path| {
            let out = Command::new(program).arg("check").arg(folder.join("main.na")).output().unwrap();
            let text = |bytes| String::from_utf8(bytes).unwrap().replace('\r', "");
            (text(out.stdout), text(out.stderr), out.status.code())
        };
        assert_eq!(check(compiler()), check(Path::new(env!("CARGO_BIN_EXE_noira"))));
    }
}

/// What the compiler finds out about the loops of a game. `plan.txt` was checked by hand.
#[test]
fn noira_plans_loops() {
    let out = Command::new(compiler()).args(["game-plan", "tests/plan/main.na"]).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap().replace('\r', "");
    let (_, plan) = text.split_once('\n').unwrap();
    assert_eq!(plan, fs::read_to_string("tests/plan/plan.txt").unwrap(), "{}", String::from_utf8_lossy(&out.stderr));
}
