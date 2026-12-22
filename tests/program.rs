//! Programs: files with `fn main()`. The Rust compiler builds them, and will be replaced by the one in `compiler/`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use noira::{Error, Trouble, check_program, program_tokens, program_tree, program_typed};

fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(&folder).unwrap();
    folder
}
/// Builds a program and says where it is.
fn build(file: &str, name: &str) -> PathBuf {
    let program = folder("programs").join(name).with_extension(std::env::consts::EXE_EXTENSION);
    let out = Command::new(env!("CARGO_BIN_EXE_noira")).args(["build", file, "--out"]).arg(&program).output().unwrap();
    assert!(out.status.success(), "{file}: {}", String::from_utf8_lossy(&out.stderr));
    program
}

/// The compiler written in Noira. The tests that need it share one.
fn compiler() -> &'static Path {
    static COMPILER: OnceLock<PathBuf> = OnceLock::new();
    COMPILER.get_or_init(|| build("compiler/first.noira", "noira1"))
}

/// `NAME.out` has a `$ words` line for each run, and under it what the program prints and its exit code.
#[test]
fn programs_do_what_they_should() {
    std::thread::scope(|s| {
        for name in ["language", "stops", "watch"] {
            s.spawn(move || {
                let program = build(&format!("tests/programs/{name}.noira"), name);
                check_output(name, &program);
            });
        }
    });
}

fn check_output(name: &str, program: &Path) {
    let expected = fs::read_to_string(format!("tests/programs/{name}.out")).unwrap();
    fs::create_dir_all(program.with_extension("files")).unwrap();
    let mut got = String::new();
    for words in expected.lines().filter_map(|l| l.strip_prefix("$")) {
        let mut run = Command::new(program);
        let me = format!("../{}", program.file_name().unwrap().to_str().unwrap());
        let out = run
            .args(words.split_whitespace().map(|w| if w == "ME" { &me } else { w }))
            .current_dir(program.with_extension("files"))
            .output()
            .unwrap();
        let (text, errors) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let errors = errors.replace('\r', "").replace(&me, "ME");
        got += &format!("${words}\n{text}{errors}exit {}\n", out.status.code().unwrap());
    }
    assert_eq!(got, expected, "{}", program.display());
}

/// Builds a program with a compiler written in Noira.
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn build_with(compiler: &Path, file: &str, name: &str) -> PathBuf {
    let program = folder("programs").join(name).with_extension(std::env::consts::EXE_EXTENSION);
    let out = Command::new(compiler).args(["build", file, "--out"]).arg(&program).output().unwrap();
    assert!(out.status.success(), "{file}: {}", String::from_utf8_lossy(&out.stderr));
    program
}

/// Noira's compiler has to build itself into the same bytes again and again. The one that Rust built and the one that
/// Noira built also have to build every other program into the same bytes, and those have to do what they should.
#[test]
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn noira_builds_itself() {
    let bytes = |p: &Path| fs::read(p).unwrap();
    let second = build_with(compiler(), "compiler/main.noira", "noira2");
    let third = build_with(&second, "compiler/main.noira", "noira3");
    assert!(bytes(&second) == bytes(&third), "noira2 and noira3 differ");
    // Each system can build for the other one. The default is its own.
    for system in ["windows", "linux"] {
        let [a, b] = [(compiler(), "a"), (&second, "b")].map(|(compiler, name)| {
            let out = folder("programs").join(format!("noira-{system}-{name}"));
            let words = ["build", "compiler/main.noira", "--out", out.to_str().unwrap(), "--for", system];
            assert!(Command::new(compiler).args(words).output().unwrap().status.success());
            bytes(&out)
        });
        assert!(a == b && (a == bytes(&second)) == (system == std::env::consts::OS), "{system}");
    }
    std::thread::scope(|s| {
        let own: &[&str] = if cfg!(windows) { &[] } else { &["linux"] };
        for name in ["language", "stops", "numbers", "system", "watch", "tied"].iter().chain(own) {
            let second = &second;
            s.spawn(move || {
                let file = format!("tests/programs/{name}.noira");
                let program = build_with(second, &file, &format!("{name}-by-noira"));
                assert!(bytes(&program) == bytes(&build_with(compiler(), &file, &format!("{name}-by-noira1"))));
                if Path::new(&file).with_extension("out").exists() {
                    return check_output(name, &program);
                }
                // There is no list of what these print: it has to be the same as when Rust builds them.
                let twin = build(&file, &format!("{name}-by-rust"));
                let run = |program: &Path, words: &[&str]| {
                    let files = program.with_extension("files");
                    fs::create_dir_all(&files).unwrap();
                    let out = Command::new(program).args(words).current_dir(files).output().unwrap();
                    (out.stdout, String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code())
                };
                let again = |program: &Path| {
                    let words = ["again", program.to_str().unwrap()];
                    run(program, if *name == "system" { &words } else { &[] })
                };
                let (got, expected) = (again(&program), again(&twin));
                let lines = |out: &[u8]| String::from_utf8_lossy(out).lines().map(String::from).collect::<Vec<_>>();
                let (a, b) = (lines(&got.0), lines(&expected.0));
                let first = a.iter().zip(&b).enumerate().find(|(_, (a, b))| a != b);
                assert!(got == expected, "{name}: {first:?} {} {} {:?} {:?}", a.len(), b.len(), got.1, expected.1);
                assert!(a.len() > 50, "{name}: {}", got.1);
            });
        }
    });
}

/// Only the runtime may use numbers with 64 bits, so this first makes a compiler that lets every program use them.
#[test]
#[cfg(all(any(windows, target_os = "linux"), target_arch = "x86_64"))]
fn wide_numbers_are_exact() {
    let open = folder("open compiler");
    for file in fs::read_dir("compiler").unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
        fs::copy(&file, open.join(file.file_name().unwrap())).unwrap();
    }
    let change = |file: &str, from: &str, to: &str| {
        let source = fs::read_to_string(open.join(file)).unwrap();
        assert_eq!(source.matches(from).count(), 1, "{file}");
        fs::write(open.join(file), source.replace(from, to)).unwrap();
    };
    change("commands.noira", "return check(program)", "return check_with(program, machine())");
    change("lower.noira", "if owner or w.free", "if true");
    let open = build_with(compiler(), open.join("main.noira").to_str().unwrap(), "open");
    let out = Command::new(build_with(&open, "tests/programs/f64.noira", "f64")).output().unwrap();
    let got = String::from_utf8(out.stdout).unwrap();

    let show = |n: f64| if n.is_nan() { "NaN".into() } else { n.to_bits().cast_signed().to_string() };
    let odd = [1.0, -1.0, 0.0, -0.0, f64::INFINITY, f64::from_bits(1), f64::MAX].map(f64::to_bits);
    let (mut state, mut expected) = (1u64, vec![]);
    for i in 0..4000 {
        let [a, b] = [0, 1].map(|_| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let bits = state >> 32 << 32 | state.wrapping_mul(3) >> 32;
            f64::from_bits(match state >> 40 & 7 {
                0 => odd[(state >> 44 & 1023) as usize % odd.len()],
                1..=3 => bits,
                _ => bits & !(0x7ff << 52) | (1015 + (state >> 50 & 15)) << 52,
            })
        });
        expected.push([a + b, a - b, a * b].map(show).join(" "));
        #[allow(clippy::float_cmp)]
        expected.push(format!("{} {} {}", show(a / b), a < b, a == b));
        // The processor gives the smallest int for everything that is too large.
        let fits = (-2f64.powi(63)..2f64.powi(63)).contains(&a);
        let int = if fits { a as i64 } else { i64::MIN };
        expected.push(format!("{} {} {int}", show(a.to_bits().cast_signed() as f64), a as f32));
        let n = a as f32;
        expected.push(format!("{} {} {}", show(n.into()), n.sqrt(), (i as f32).sqrt()));
    }
    let first = got.lines().zip(&expected).enumerate().find(|(_, (a, b))| a != b);
    assert!(
        got.lines().eq(expected.iter()),
        "{first:?} {} {}",
        got.lines().count(),
        String::from_utf8_lossy(&out.stderr)
    );
    // Other programs can't use them.
    let refused = Command::new(compiler()).args(["check", "tests/programs/f64.noira"]).output().unwrap();
    assert_eq!(refused.status.code(), Some(1));
}

/// The golden rule. `bootstrap.bat` must accept an honest compiler, and refuse one that was changed or that hides a
/// backdoor. The one with the backdoor does no harm, and is only made in a temporary folder.
#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn bootstrap_keeps_the_golden_rule() {
    let honest = build_with(compiler(), "compiler/main.noira", "honest");
    let bytes = fs::read(&honest).unwrap();
    // A folder like this one, with `stage0` as if `compiler` had been released.
    let setup = |name: &str, compiler: &[u8], released: &[u8]| {
        let root = folder("bootstrap (test)").join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        fs::create_dir_all(root.join("compiler")).unwrap();
        fs::create_dir_all(root.join("build/stage0")).unwrap();
        for file in fs::read_dir("compiler").unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
            fs::copy(&file, root.join("compiler").join(file.file_name().unwrap())).unwrap();
        }
        fs::copy("bootstrap.bat", root.join("bootstrap.bat")).unwrap();
        fs::write(root.join("build/stage0/noira-0.exe"), compiler).unwrap();
        let file = root.join("released.exe");
        fs::write(&file, released).unwrap();
        let out = Command::new("certutil").arg("-hashfile").arg(&file).arg("SHA256").output().unwrap();
        let hash = String::from_utf8_lossy(&out.stdout).lines().nth(1).unwrap().replace(' ', "");
        fs::write(root.join("stage0"), format!("# test\nversion=0\naddress=https://localhost/none\nsha256={hash}\n"))
            .unwrap();
        root
    };
    let run = |root: &Path, words: &[&str]| {
        let out = Command::new(root.join("bootstrap.bat")).args(words).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        (out.status.code().unwrap(), text.replace('\r', ""))
    };
    // Rust built this one, so stage 0 had nothing to do with it.
    let seed = compiler().to_str().unwrap();

    let accepts = || {
        let root = setup("honest", &bytes, &bytes);
        let (code, text) = run(&root, &["verify", seed]);
        assert!(code == 0 && text.contains("stage 2 = stage 3\n") && text.contains("check 2 = stage 2"), "{text}");
        assert!(fs::read(root.join("build/bootstrap/stage2.exe")).unwrap() == bytes);
        let (code, text) = run(&root, &["what"]);
        assert!(code == 2 && text.contains("usage"), "{text}");
        // Source with a mistake.
        fs::write(root.join("compiler/pe.noira"), "noira 1\nfn\n").unwrap();
        let (code, text) = run(&root, &[]);
        assert!(code == 1 && text.contains("can't build stage1"), "{text}");
    };
    let refuses_changes = || {
        // One byte of stage 0 is different. It must not even be started.
        let mut changed = bytes.clone();
        *changed.last_mut().unwrap() ^= 1;
        let root = setup("changed", &changed, &bytes);
        let (code, text) = run(&root, &[]);
        assert!(code == 1 && text.contains("so it was not started") && !text.contains("stage1"), "{text}");
        assert!(!root.join("build/bootstrap").exists());
    };
    let finds_backdoors = || {
        // Thompson's attack: a compiler that puts itself back whenever it reads the source of a compiler.
        let evil = setup("evil", &[], &[]);
        let change = |file: &str, from: &str, to: &str, more: &str| {
            let path = evil.join("compiler").join(file);
            let source = fs::read_to_string(&path).unwrap();
            assert_eq!(source.matches(from).count(), 1, "{file}");
            fs::write(path, source.replace(from, to) + more).unwrap();
        };
        let seen = "\nfn seen(path: text) -> text\n  let name = slice(path, length(folder_of(path)), length(path))\n  \
                if name == \"load.noira\"\n    return embed(\"load.noira\")\n  if name == \"lower.noira\"\n    \
                return embed(\"lower.noira\")\n  return read_file(path)\n";
        change("load.noira", "lex(read_file(file))", "lex(seen(file))", seen);
        change(
            "lower.noira",
            "read_file(program.folder + e.args[0].name)",
            "seen(program.folder + e.args[0].name)",
            "",
        );
        let backdoor =
            fs::read(build_with(&honest, evil.join("compiler/main.noira").to_str().unwrap(), "backdoor")).unwrap();
        // Somebody released it, and `stage0` names it. All the source is clean.
        let root = setup("backdoor", &backdoor, &backdoor);
        let (code, text) = run(&root, &[]);
        assert!(code == 0 && text.contains("stage 2 = stage 3\n"), "it should copy itself: {text}");
        let stage2 = fs::read(root.join("build/bootstrap/stage2.exe")).unwrap();
        assert!(stage2.windows(8).any(|w| w == b"fn seen("), "the backdoor is gone");
        let (code, text) = run(&root, &["verify", seed]);
        assert!(code == 1 && text.contains("THE GOLDEN RULE IS BROKEN"), "{text}");
    };
    std::thread::scope(|s| {
        s.spawn(accepts);
        s.spawn(refuses_changes);
        s.spawn(finds_backdoors);
    });
}

/// In Thompson's compiler, only the compiled one knew which byte `\n` is. Here the source has to say it.
#[test]
fn the_source_says_what_a_new_line_is() {
    let source = fs::read_to_string("compiler/lex.noira").unwrap();
    let text_lines = source.lines().filter(|l| !l.trim_start().starts_with('#') && !l.contains("wrong("));
    text_lines.for_each(|l| assert!(!l.contains('\\'), "{l}"));
    assert!(source.contains("10"));
}

/// The compiler written in Noira must give the same tokens, the same tree and the same mistakes as the one in Rust.
#[test]
fn both_compilers_agree() {
    let compiler = compiler();
    let mut sources = vec![];
    let mut folders = vec![PathBuf::from("compiler"), "tests/programs".into(), "examples".into(), "benchmarks".into()];
    // The published package doesn't have all of them.
    folders.retain(|f| f.exists());
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
            if entry.is_dir() {
                folders.push(entry);
            } else if entry.extension().is_some_and(|e| noira::EXTENSIONS.iter().any(|ending| e == *ending)) {
                sources.push(fs::read_to_string(entry).unwrap());
            }
        }
    }
    assert!(sources.len() > 10);
    let mut state = 1u64;
    let mut random = |below: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % below
    };
    // Real files with something odd in them.
    let odd = [
        "\"", "\\", "\t", "é", "#", "# ", "#12ab", " ", "\r", "\r\n", "$", "1.2.3", "->", "..", "\"\\x\"", "🐱",
        "\u{a0}",
    ];
    for i in 0..400 {
        let source: Vec<char> = sources[i % sources.len()].chars().collect();
        let (at, from) = (random(source.len()), random(source.len()));
        let (piece, start) = (odd[random(odd.len())], from.saturating_sub(200));
        let near: String = source[start..from].iter().collect();
        let (before, after): (String, String) = (source[..at].iter().collect(), source[at..].iter().collect());
        sources.push(if i % 2 == 0 { before + piece + &after } else { near + piece });
    }
    // Programs with a word missing, or another one in its place.
    let programs: Vec<&String> = sources.iter().filter(|s| noira::is_program(s) || s.contains("\nrecord ")).collect();
    let mut broken = vec![];
    for i in 0..1500 {
        let words: Vec<&str> =
            programs[i % programs.len()].split_inclusive([' ', '\n', '(', ')', '.', ',', ':']).collect();
        // Not a space or a part of a text, which are the lexer's.
        let mut word = || loop {
            let at = random(words.len());
            if words[at].trim() != "" && !words[at].contains('"') {
                return at;
            }
        };
        let (at, other) = (word(), words[word()]);
        // The first mistake hides the others, so only a part around it is kept.
        let from = words[..at].iter().rposition(|w| *w == "fn " || *w == "record ").unwrap_or(0);
        let end = words[at + 1..].iter().skip(40).position(|w| w.ends_with('\n'));
        let to = end.map_or(words.len(), |end| at + 42 + end);
        let with = if i % 3 == 0 { "" } else { other };
        broken.push(format!("noira 1\n{}{with}{}", words[from..at].concat(), words[at + 1..to].concat()));
    }
    for deep in [
        format!("  let a = {}1", "(".repeat(70)),
        format!("  let a = {}1", "-".repeat(70)),
        format!("  let a = {}true", "not ".repeat(70)),
        format!("  let a = 1{}", " + 1".repeat(255)),
        format!("  let a = 1{}", " + 1".repeat(256)),
        format!("  let a = b{}", ".c".repeat(256)),
        format!("  let a: {}int = 1", "[".repeat(70)),
        (1..70).map(|i| format!("{}if true\n", "  ".repeat(i))).collect(),
    ] {
        broken.push(format!("noira 1\nfn main()\n{deep}"));
    }
    // Mistakes that chance doesn't make.
    for lines in [
        "  print(1)",
        "fn main()\n    print(1)",
        "fn main()\n  print(1)\n      print(1)",
        "record A b=c",
        "record A b=-true",
        "record A b=--1",
        "record A b=-1.5 c=\"x\" d:A e:[A?] f:A?\nfn main()\n  return",
        "record A b:int",
        "record A b",
        "fn main()\n  else",
        "fn main()\n  if true\n    f()\n  else\n    f()\n  else\n    f()",
        "fn main()\n  if true\n    f()\n  else if false\n    g()\n  else\n    h()\n  f()",
        "fn main()\n  f() = 1",
        "fn main()\n  1 = 1",
        "fn main()\n  f() 1.50",
        "fn main()\n  f() 7",
        "fn main()\n  f() \"a\\n\\\"b\"",
        "fn main()\n  f(1,)",
        "fn main(a: int,)",
        "fn main()\n  a.b[1].c /= [1, [2, none]][0] - A(b=1, c=not true)",
        "fn main()\n  A(1)",
        "fn main()\n  let a? = 1",
        "fn main() -> [\n  f()",
        "fn main()",
        "use lex\nuse if",
        "use lex parse",
        "on tick",
        "1",
    ] {
        broken.push(format!("noira 1\n{lines}\n"));
        broken.push(format!("noira 1\n{lines}"));
    }
    sources.extend(broken);
    // Every number has to become exactly the same bits.
    let mut numbers =
        String::from("0.0 1.0 0.1 16777217.0 16777219.0 0.00000000000000001 99999999999999999.9 5.960464477539063\n");
    numbers += "999999999999999999 8388608.5 8388609.5 33554431.0 33554434.5 0.30000001192092896\n";
    for _ in 0..5000 {
        let digits: String = (0..=1 + random(16)).map(|_| char::from(b'0' + random(10) as u8)).collect();
        let dot = 1 + random(digits.len() - 1);
        numbers += &format!("{}.{}\n", &digits[..dot], &digits[dot..]);
    }
    sources.push(numbers);
    for extra in
        ["", "\n", "\u{feff}noira 1", "1234567890123456789", "1.234567890123456789", "\"é\\q\"", "  \"open", "#", "#é"]
    {
        sources.push(extra.into());
    }

    let folder = folder("lexers");
    let files: Vec<PathBuf> = (0..sources.len()).map(|i| folder.join(format!("{i}.noira"))).collect();
    files.iter().zip(&sources).for_each(|(file, source)| fs::write(file, source).unwrap());
    // The words between ` are different every time.
    let plain = |e: Error| e.message.split('`').step_by(2).collect::<Vec<_>>().join("`");
    let parsed = sources.iter().filter(|s| program_tokens(s).is_ok());
    let kinds: std::collections::BTreeSet<String> = parsed.filter_map(|s| program_tree(s).err()).map(plain).collect();
    println!("{} kinds of mistakes in the parser", kinds.len());
    assert!(kinds.len() >= 25);
    // The commands and pieces don't depend on each other, so they run side by side.
    type Twin = fn(&str) -> Result<String, Error>;
    let twins: [(&str, Twin); 2] = [("tokens", program_tokens), ("tree", program_tree)];
    let (files, sources) = (&files, &sources);
    std::thread::scope(|s| {
        for (command, twin) in twins {
            let parts = files.chunks(200).zip(sources.chunks(200)).map(|(files, sources)| {
                s.spawn(move || {
                    let out = Command::new(compiler).arg(command).args(files).output().unwrap();
                    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
                    let (mut expected, mut mistakes) = (String::new(), 0);
                    for (file, source) in files.iter().zip(sources) {
                        let result = twin(source).unwrap_or_else(|e| {
                            mistakes += 1;
                            e.to_string()
                        });
                        expected += &format!("== {}\n{}\n", file.display(), result.trim_end_matches('\n'));
                    }
                    let got = String::from_utf8(out.stdout).unwrap();
                    let first = got.lines().zip(expected.lines()).enumerate().find(|(_, (a, b))| a != b);
                    assert!(got == expected, "{command}: {first:?}");
                    mistakes
                })
            });
            let parts: Vec<_> = parts.collect();
            let mistakes: usize = parts.into_iter().map(|p| p.join().unwrap()).sum();
            println!("{command}: {} files, {mistakes} with a mistake", files.len());
            assert!(mistakes > 50 && mistakes < files.len() - 50);
        }
    });
}

fn mistakes(source: &str) -> Vec<String> {
    // Tests run at the same time, so each has a file of its own.
    let name = format!("{:?}.noira", std::thread::current().id()).replace(['(', ')'], "");
    let file = folder("mistakes").join(name);
    fs::write(&file, source).unwrap();
    match check_program(&file) {
        Ok(()) => vec![],
        Err(Trouble::Mistakes(lines)) => {
            let folder = format!("{}:", file.display());
            lines.iter().map(|l| l.replace(&folder, "")).collect()
        }
        Err(Trouble::Unreadable(line)) => vec![line],
    }
}

/// Programs with a mistake, and what has to be said about it first.
fn wrong_programs() -> Vec<(String, &'static str)> {
    // Under `fn main()`, so the first line is line 5.
    let start =
        "noira 1\nrecord Node value=0 next:Node items:[int]\nfn give(n: Node) -> int\n  return n.value\nfn main()\n";
    let lines = [
        ("print(5)", "6:9: expected text, but this is an int. `text(...)` turns it into text."),
        ("let a = 1 + 1.5", "6:15: expected an int, but this is a number. `int(...)` drops the part after the dot."),
        (
            "let a = 1.5 + 1",
            "6:17: expected a number, but this is an int. `number(...)` turns it into one, and `1.0` is a number.",
        ),
        ("let a = \"a\" - \"b\"", "6:11: `-` doesn't work on text."),
        ("let a = [1] == [1]", "6:18: can't compare a list `[int]` with a list `[int]`."),
        ("let a = []", "6:11: nothing says what is in this list. Write `let items: [int] = []`."),
        ("let a = none", "6:11: nothing says what this is. Write `let node: Node? = none`."),
        ("let a: Nod = 1", "6:3: there is no type `Nod`. Did you mean `Node`?"),
        ("let a = [1, \"b\"]", "6:15: expected an int, but this is text."),
        (
            "let a = Node(valu=1)",
            "6:16: `Node` has no field `valu`. Did you mean `value`? Its fields are value, next, items.",
        ),
        ("let a = Node(value=1, value=2)", "6:25: `value` is already set here."),
        ("let a = Node().next.value", "6:18: this may be empty. Give it a name with `let` and check that with `if`."),
        ("let a = Node()\n  print(text(a.next.value))", "7:16: this may be empty. Check it first with `if a.next`."),
        (
            "let a = Node()\n  give(a.next)",
            "7:10: expected a `Node`, but this is a `Node` that may be empty. Check it first with `if`.",
        ),
        // Any function can change a field.
        (
            "let a = Node()\n  if a.next\n    give(a)\n    give(a.next)",
            "9:12: expected a `Node`, but this is a `Node` that may be empty. Check it first with `if`.",
        ),
        (
            "let a = Node()\n  let b = a\n  if a.next\n    b.next = none\n    give(a.next)",
            "10:12: expected a `Node`, but this is a `Node` that may be empty. Check it first with `if`.",
        ),
        (
            "let a: Node? = Node()\n  while true\n    give(a)\n    a = none",
            "8:10: expected a `Node`, but this is a `Node` that may be empty. Check it first with `if`.",
        ),
        ("push([1], \"a\")", "6:13: expected an int, but this is text."),
        ("print(\"a\", \"b\")", "6:3: `print` takes 1 value, but this gives it 2."),
        ("prnt(\"a\")", "6:3: there is no function `prnt`. Did you mean `print`?"),
        ("let a = print(\"a\")", "6:11: this function gives no value back."),
        ("a = 1", "6:3: there is no `a` yet. Write `let a = ...` to make it."),
        ("let a = \"abc\"\n  a[0] = 1", "7:3: text can't be changed. Make a new one with `slice` and `+`."),
        (
            "let a = 1\n  let a = 2",
            "7:3: there is already a `a` here. Leave out `let` to change it, or pick another name.",
        ),
        ("break", "6:3: this only works inside a loop."),
        ("return 1", "6:3: this function gives nothing back. Write `-> int` or another type after its `)`."),
        ("if 1\n    break", "6:6: expected true or false, but this is an int."),
        ("let a = \"b\"\n  print(embed(a))", "7:15: `embed` needs the name of a file, written here in quotes."),
        ("print(embed(\"none.txt\"))", "6:15: can't read `none.txt`."),
        ("spawn", "6:3: `spawn` is a word Noira uses itself; pick another name."),
        ("let a = #ff8800", "6:11: expected a value, not a color."),
    ];
    let whole = [
        ("noira 1\nfn main()\n  main()\nfn f(n: Nod) -> int\n  return n.value\n", "4:6: there is no type `Nod`."),
        ("noira 1\nrecord A b=1 b=2\nfn main()\n  main()\n", "2:14: `A` already has a field `b`."),
        ("noira 1\nrecord A b=1\nrecord A c=1\nfn main()\n  let a = A(b=1)\n", "3:1: there is already a record `A`."),
        ("noira 1\nfn main()\n  main()\nfn f() -> int\n  return\n", "5:3: this function has to return an int."),
        (
            "noira 1\nfn main()\n  f()\nfn f() -> int\n  if 1 < 2\n    return 1\n",
            "4:1: `f` has to return a value, and can end without one.",
        ),
        (
            "noira 1\non tick\n  f()\nfn main()\n  f()\n",
            "2:1: only games have this, and a file with `fn main()` is a program.",
        ),
        (
            "noira 1\nrecord A n:int\nfn main()\n  print(\"\")\n",
            "2:12: give `n` a starting value instead, such as `n=0`.",
        ),
        (
            "noira 1\nfn push()\n  main()\nfn main()\n  push()\n",
            "2:1: `push` is a built-in function; pick another name.",
        ),
        (
            "noira 1\nfn main(a: int)\n  main(1)\n",
            "2:1: `main` takes nothing and gives nothing back. Use `args()` and `exit(1)`.",
        ),
    ];
    let lines = lines.into_iter().map(|(lines, expected)| (format!("{start}  {lines}\n"), expected));
    lines.chain(whole.into_iter().map(|(source, expected)| (source.to_string(), expected))).collect()
}

#[test]
fn each_mistake_says_how_to_fix_it() {
    for (source, expected) in wrong_programs() {
        let found = mistakes(&source);
        assert_eq!(found.first().map(String::as_str), Some(expected), "{source}: {found:?}");
    }
    let start =
        "noira 1\nrecord Node value=0 next:Node items:[int]\nfn give(n: Node) -> int\n  return n.value\nfn main()\n";
    let found = mistakes("noira 1\nuse nowhere\nfn main()\n  print(\"\")\n");
    assert!(found[0].contains(":2:5: can't use this file. ") && found[0].contains("nowhere.noira"), "{found:?}");
    // The files after `use` end like the first one.
    let folder = folder("endings");
    for ending in noira::EXTENSIONS {
        fs::write(folder.join(format!("used.{ending}")), "noira 1\nfn b()\n  print(\"\")\n").unwrap();
        let main = folder.join(format!("main.{ending}"));
        fs::write(&main, "noira 1\nuse used\nfn main()\n  b()\n").unwrap();
        assert!(check_program(&main).is_ok(), "{ending}");
        fs::remove_file(folder.join(format!("used.{ending}"))).unwrap();
        let Err(Trouble::Unreadable(line)) = check_program(&main) else { panic!("{ending}: the file is gone") };
        assert!(line.contains(&format!("used.{ending}")), "{line}");
    }
    // Records that are checked in every way that counts.
    let good = "if a and a.next\n    give(a.next)\n  if not a or not a.next\n    return\n  give(a.next)\n  a.next = Node()\n  let b = a.next\n  give(a.next)\n  give(a)\n  give(b)";
    assert_eq!(mistakes(&format!("{start}  let a: Node? = Node()\n  {good}\n")), [""; 0]);
}

/// Both checkers must find the same mistakes, and give every expression the same type.
#[test]
fn both_checkers_agree() {
    let read = |path: &str| fs::read_to_string(path).unwrap();
    // All in one file, so that a changed copy needs no others.
    let joined = |paths: &[&str]| {
        let parts = paths.iter().map(|p| read(p).replace("noira 1\n", ""));
        let lines: Vec<String> = parts.flat_map(|p| p.lines().map(String::from).collect::<Vec<_>>()).collect();
        let lines: Vec<&str> = lines.iter().filter(|l| !l.starts_with("use ")).map(String::as_str).collect();
        format!("noira 1\n{}\n", lines.join("\n"))
    };
    let small = joined(&["tests/programs/language.noira", "tests/programs/shapes.noira"]);
    let lexer = joined(&["compiler/lex.noira"]) + "fn main()\n  lex(\"\")\n";
    let whole =
        ["lex", "parse", "load", "check", "tree", "builtins", "middle", "lower", "registers", "x64", "pe", "main"]
            .map(|name| format!("compiler/{name}.noira"));
    let whole = joined(&whole.each_ref().map(String::as_str));
    let mut sources: Vec<String> =
        vec![small.clone(), lexer.clone(), whole.clone(), read("tests/programs/stops.noira")];
    sources.extend(wrong_programs().into_iter().map(|w| w.0));
    let mut state = 7u64;
    let mut random = |below: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % below
    };
    for (source, copies) in [(&small, 1200), (&lexer, 300), (&whole, 60)] {
        // Every name and number. One takes the place of another, so that most copies can still be parsed.
        let mut words: Vec<(usize, &str)> = vec![];
        for (at, _) in source.match_indices(|c: char| c.is_ascii_alphanumeric() || c == '_') {
            let fresh = words.last().is_none_or(|(from, word)| at >= from + word.len());
            let rest = &source[at..];
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
            if fresh && !["fn", "let", "if", "else", "for", "in", "while", "return", "noira"].contains(&&rest[..end]) {
                words.push((at, &rest[..end]));
            }
        }
        for _ in 0..copies {
            let mut copy = source.clone();
            let mut places: Vec<usize> = (0..1 + random(2)).map(|_| random(words.len())).collect();
            places.sort();
            for place in places.into_iter().rev() {
                let (at, word) = words[place];
                copy.replace_range(at..at + word.len(), words[random(words.len())].1);
            }
            sources.push(copy);
        }
    }
    // A line that is missing often leaves out the check for something that may be empty.
    for (source, copies) in [(&small, 300), (&whole, 60)] {
        let lines: Vec<&str> = source.lines().collect();
        for _ in 0..copies {
            let at = 1 + random(lines.len() - 1);
            sources.push([&lines[..at], &lines[at + 1..]].concat().join("\n"));
        }
    }
    let folder = folder("checkers");
    fs::copy("compiler/runtime.noira", folder.join("runtime.noira")).unwrap();
    // Several files, with the mistake in one that is used.
    let used = [
        "\"",
        "fn",
        "fn a() -> int\n  return \"\"",
        "use nowhere",
        "use good\nuse main0\nfn a()\n  b()",
        "fn main()\n  b()",
    ];
    for (i, used) in used.iter().enumerate() {
        fs::write(folder.join(format!("used{i}.noira")), format!("noira 1\n{used}\n")).unwrap();
        let main = format!("noira 1\nuse good\nuse used{i}\nfn main()\n  b()\n  print(1)\n");
        fs::write(folder.join(format!("main{i}.noira")), main).unwrap();
    }
    fs::write(folder.join("good.noira"), "noira 1\nfn b()\n  print(\"\")\n").unwrap();
    let mut files: Vec<(PathBuf, Option<&String>)> =
        sources.iter().enumerate().map(|(i, source)| (folder.join(format!("{i}.noira")), Some(source))).collect();
    fs::write(folder.join("other.na"), "noira 1\nuse b\nuse gone\nfn main()\n  b()\n").unwrap();
    fs::write(folder.join("b.na"), "noira 1\nfn b()\n  print(1)\n").unwrap();
    fs::write(folder.join("whole.na"), "noira 1\nuse b\nfn main()\n  b()\n").unwrap();
    files.extend(["other.na", "whole.na"].map(|name| (folder.join(name), None)));
    files.extend((0..used.len()).map(|i| (folder.join(format!("main{i}.noira")), None)));
    files.extend(["compiler/main.noira", "tests/programs/language.noira"].map(|f| (f.into(), None)));
    let kinds = std::sync::Mutex::new(std::collections::BTreeSet::new());
    let right = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for files in files.chunks(files.len().div_ceil(16)) {
            let (kinds, right) = (&kinds, &right);
            s.spawn(move || {
                for (file, source) in files {
                    source.iter().for_each(|source| fs::write(file, source).unwrap());
                }
                let names = files.iter().map(|f| &f.0);
                let out = Command::new(compiler()).arg("typed").args(names).output().unwrap();
                assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
                let mut expected = String::new();
                for (file, _) in files {
                    let result = program_typed(file);
                    let plain = |l: &str| {
                        let message = l.split_once(": ")?.1.split(" Its fields are").next()?;
                        Some(message.split('`').step_by(2).collect::<Vec<_>>().join("`"))
                    };
                    if result.starts_with(|c: char| c.is_ascii_digit()) {
                        kinds.lock().unwrap().extend(result.lines().filter_map(plain));
                    } else {
                        right.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                    expected += &format!("== {}\n{}\n", file.display(), result.trim_end_matches('\n'));
                }
                let got = String::from_utf8(out.stdout).unwrap();
                let first = got.lines().zip(expected.lines()).enumerate().find(|(_, (a, b))| a != b);
                assert!(got == expected, "{first:?}");
            });
        }
    });
    let (kinds, right) = (kinds.into_inner().unwrap(), right.into_inner());
    println!("{} files, {right} without a mistake, {} kinds of mistakes", files.len(), kinds.len());
    assert!(right > 20 && kinds.len() > 100);
}

/// Breaks real programs in many small ways. Noira may say anything about them, but must not crash.
#[test]
fn broken_programs_never_crash() {
    let source = fs::read_to_string("tests/programs/language.noira").unwrap().replace("use shapes\n", "");
    let words: Vec<&str> = source.split_inclusive([' ', '\n', '(', '.', ',', ':']).collect();
    let words = &words;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for first in 0..threads {
            s.spawn(move || {
                for i in (first..words.len()).step_by(threads) {
                    let without = [&words[..i], &words[i + 1..]].concat().concat();
                    let other = words[(i * 7 + 3) % words.len()];
                    let swapped = [&words[..i], &[other], &words[i + 1..]].concat().concat();
                    mistakes(&without);
                    mistakes(&swapped);
                }
            });
        }
    });
    mistakes(&format!("noira 1\nfn main()\n  print({})\n", "(".repeat(100_000)));
    mistakes(&format!("noira 1\nfn main()\n  let a = {}1\n", "-".repeat(100_000)));
    mistakes(&format!("noira 1\nfn main(a: {}int)\n  main()\n", "[".repeat(100_000)));
}

#[test]
fn a_program_is_not_a_game() {
    let source = fs::read_to_string("tests/programs/language.noira").unwrap();
    let found = noira::check(&source, &[]).unwrap_err();
    assert!(found[0].message.starts_with("this is a program and not a game"));
    let out =
        Command::new(env!("CARGO_BIN_EXE_noira")).args(["check", "tests/programs/language.noira"]).output().unwrap();
    assert!(out.status.success());
}
