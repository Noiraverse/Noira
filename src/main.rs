use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use noira::{Game, Options, Rules, SEED, SceneEntity, Trouble};

const USAGE: &str = "usage: noira check [main.na]
       noira run [main.na] [--frames N] [--replay FILE] [--hashes]
       noira build [main.na] [--out FILE]

check  Looks for mistakes in a Noira file and the `main.scene` next to it.
run    Plays the game without a window, 60 frames a second, until you press Ctrl+C.
       When you save one of the two files, it picks up the change and plays on.

  --frames N     play N frames as fast as possible, then print a hash of the game and what its texts say
  --replay FILE  the same, with the input and the number of frames in a NoirEngine replay
  --hashes       with one of those, print the hash after every frame, to find where two runs start to differ

build  Makes a program of the game with Cargo, and prints where it is. The Rust code is in `build` next to
       the game. The program has no window yet. It takes the same options and gives the same results.
       A file with `fn main()` isn't a game but a program that runs once. `build` and `check` take those too.

  --out FILE     also copy the program to FILE

A Noira file can end in .na, .noi or .noira. Without a name, these look for `main` with each of them in that order.

Exits with 0 when all went well, 1 when the game has a mistake, 2 when a file can't be read.";

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A Noira file may nest deeper than the main thread's small stack on Windows has room for.
    let game = std::thread::Builder::new().stack_size(256 << 20).spawn(move || command(&args));
    ExitCode::from(game.expect("can start a thread").join().unwrap_or(101))
}

fn command(args: &[String]) -> u8 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["check"] => main_file().and_then(|file| check(&file)),
        ["check", file] if !file.starts_with('-') => check(file),
        ["run", ref options @ ..] => match noira::read_options(options) {
            Some(options) => match options.file {
                Some(file) => run(file, &options),
                None => main_file().and_then(|file| run(&file, &options)),
            },
            None => usage(),
        },
        ["build"] => main_file().and_then(|file| build(&file, None)),
        ["build", file] if !file.starts_with('-') => build(file, None),
        ["build", file, "--out", out] if !file.starts_with('-') => build(file, Some(out)),
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => usage(),
    };
    result.err().unwrap_or(0)
}

/// The game in this folder.
fn main_file() -> Result<String, u8> {
    let files = noira::find_files(Path::new("main"));
    let Some((file, others)) = files.split_first() else {
        eprintln!("There is no main.na in this folder, and no main.noi or main.noira. Say which file to use.");
        return Err(2);
    };
    for other in others {
        eprintln!("warning: {} is ignored, because {} is here too.", other.display(), file.display());
    }
    Ok(file.display().to_string())
}

fn usage() -> Result<(), u8> {
    eprintln!("{USAGE}");
    Err(2)
}

/// The two files of a game, as text.
#[derive(PartialEq)]
struct Files {
    noira: PathBuf,
    scene: PathBuf,
    source: String,
    /// `None` when there is no scene file.
    entities: Option<String>,
}

impl Files {
    fn read(file: &str) -> Result<Files, u8> {
        let (noira, scene) = (PathBuf::from(file), Path::new(file).with_file_name("main.scene"));
        let source = read(&noira)?;
        let entities = if scene.exists() { Some(read(&scene)?) } else { None };
        Ok(Files { noira, scene, source, entities })
    }
    /// Checks both files. Prints the mistakes.
    fn load(&self) -> Result<(Rules, Vec<SceneEntity>), u8> {
        let scene = noira::read_scene(self.entities.as_deref().unwrap_or_default());
        let scene = scene.map_err(|e| report(&self.scene, &[e]))?;
        let rules = noira::check(&self.source, &scene).map_err(|e| report(&self.noira, &e))?;
        Ok((rules, scene))
    }
    fn start(&self, seed: u64) -> Result<Game, u8> {
        if self.entities.is_none() {
            eprintln!("note: no {} here, so no scene ids are known.", self.scene.display());
        }
        let (rules, scene) = self.load()?;
        Game::new(rules, scene, seed).map_err(|e| report(&self.scene, &e))
    }
}

fn read(path: &Path) -> Result<String, u8> {
    std::fs::read_to_string(path).map_err(|e| {
        eprintln!("{}: {e}", path.display());
        2
    })
}

fn report(path: &Path, errors: &[noira::Error]) -> u8 {
    for e in errors {
        eprintln!("{}:{e}", path.display());
    }
    1
}

fn trouble(trouble: Trouble) -> u8 {
    match trouble {
        Trouble::Mistakes(lines) => {
            lines.iter().for_each(|line| eprintln!("{line}"));
            1
        }
        Trouble::Unreadable(line) => {
            eprintln!("{line}");
            2
        }
    }
}

fn check(file: &str) -> Result<(), u8> {
    if noira::is_program(&read(Path::new(file))?) {
        noira::check_program(Path::new(file)).map_err(trouble)?;
        println!("{file}: ok");
        return Ok(());
    }
    Files::read(file)?.start(SEED)?;
    println!("{file}: ok");
    Ok(())
}

fn run(file: &str, options: &Options) -> Result<(), u8> {
    let files = Files::read(file)?;
    let replay = noira::load_replay(options.replay)?;
    let mut game = files.start(replay.as_ref().map_or(SEED, |r| r.seed))?;
    note_skipped(&game);
    match options.frames.or(replay.as_ref().map(|r| r.frames)) {
        Some(frames) => match noira::play(&mut game, file, frames, replay.as_ref(), options.hashes) {
            0 => Ok(()),
            code => Err(code),
        },
        None => run_live(game, files, file),
    }
}

fn note_skipped(game: &Game) {
    let skipped = game.skipped();
    if !skipped.is_empty() {
        eprintln!("note: the scene also has {}, which Noira doesn't run yet.", skipped.join(", "));
    }
}

/// Turns the game or program into a Rust project in `build` next to it, and lets Cargo make a program of that.
fn build(file: &str, out: Option<&str>) -> Result<(), u8> {
    let path = Path::new(file);
    let folder = path.with_file_name("build");
    // In letters that Cargo takes.
    let plain = |name: &str| name.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let program = if noira::is_program(&read(path)?) {
        // Several programs can be in one folder.
        let name = plain(&path.file_stem().unwrap_or_default().to_string_lossy());
        let folder = folder.join(&name);
        let name = "program-".to_string() + &name;
        cargo(&folder, &name, noira::compile_program(path, &name).map_err(trouble)?)?
    } else {
        let files = Files::read(file)?;
        note_skipped(&files.start(SEED)?);
        let (rules, scene) = files.load()?;
        // The program is named after the game's folder.
        let full = std::path::absolute(&folder).map_err(|e| failed(&folder, e))?;
        let name = full.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
        let name = "game-".to_string() + &plain(&name);
        cargo(&folder, &name, noira::compile(&rules, &scene, &name, file).map_err(|e| report(&files.scene, &e))?)?
    };
    if let Some(out) = out {
        std::fs::copy(&program, out).map_err(|e| failed(Path::new(out), e))?;
    }
    println!("{}", out.map_or(program, PathBuf::from).display());
    Ok(())
}

fn failed(path: &Path, e: std::io::Error) -> u8 {
    eprintln!("{}: {e}", path.display());
    2
}

/// Writes a Cargo project into the folder and builds it. Gives back where the program is.
fn cargo(folder: &Path, name: &str, project: Vec<(&'static str, String)>) -> Result<PathBuf, u8> {
    std::fs::create_dir_all(folder.join("src")).map_err(|e| failed(folder, e))?;
    for (path, text) in project {
        let path = folder.join(path);
        std::fs::write(&path, text).map_err(|e| failed(&path, e))?;
    }
    let target = folder.join("target");
    let cargo = std::process::Command::new("cargo")
        .args(["build", "--release", "--quiet", "--manifest-path"])
        .arg(folder.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .status();
    match cargo {
        Ok(status) if status.success() => {
            Ok(target.join("release").join(name.to_string() + std::env::consts::EXE_SUFFIX))
        }
        Ok(_) => {
            eprintln!(
                "Cargo couldn't build the Rust code in {}. That is a mistake in Noira, not in your file.",
                folder.display()
            );
            Err(1)
        }
        Err(e) => {
            eprintln!("`noira build` needs Cargo, which comes with Rust from https://rustup.rs: {e}");
            Err(2)
        }
    }
}

fn run_live(mut game: Game, mut files: Files, file: &str) -> Result<(), u8> {
    println!("{file}: running. Save it to change the game while it plays; press Ctrl+C to stop.");
    let mut next = Instant::now();
    let (mut broken, mut scene_gone) = (false, false);
    for turn in 1..=u64::MAX {
        if !broken && let Err(e) = game.step(&[]) {
            report(&files.noira, &[e]);
            println!("The game waits in frame {} until you fix this.", game.frame());
            broken = true;
        }
        if turn.is_multiple_of(60) && !broken {
            println!("frame {} {:016x}", game.frame(), game.hash());
        }
        // Four times a second. A file that is being saved can be missing for a moment, so wait for it.
        if turn.is_multiple_of(15)
            && let (true, Ok(now)) = (files.noira.exists(), Files::read(file))
            && now != files
            && (now.entities.is_some() || files.entities.is_none() || std::mem::replace(&mut scene_gone, true))
        {
            files = now;
            scene_gone = false;
            let loaded = files.load();
            let reloaded =
                loaded.and_then(|(rules, scene)| game.reload(rules, scene).map_err(|e| report(&files.scene, &e)));
            if reloaded.is_ok() {
                println!("Reloaded in frame {}.", game.frame());
                broken = false;
            } else {
                println!("Not reloaded. The game goes by the last version that worked.");
            }
        }
        next += FRAME;
        match next.checked_duration_since(Instant::now()) {
            Some(rest) => std::thread::sleep(rest),
            // Too slow to keep up: play on from here instead of rushing to catch up.
            None => next = Instant::now(),
        }
    }
    Ok(())
}
