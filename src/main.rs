use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use noiralang::{Game, Replay, Rules, SceneEntity};

const USAGE: &str = "usage: noira check [main.noira]
       noira run [main.noira] [--frames N] [--replay FILE]

check  Looks for mistakes in a Noira file and the `main.scene` next to it.
run    Plays the game without a window, 60 frames a second, until you press Ctrl+C.
       When you save one of the two files, it picks up the change and plays on.

  --frames N     play N frames as fast as possible, and print a hash of the game after each one
  --replay FILE  the same, with the input and the number of frames in a NoirEngine replay

Exits with 0 when all went well, 1 when the game has a mistake, 2 when a file can't be read.";

/// Used when no replay gives one.
const SEED: u64 = 42;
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
        ["check"] => check("main.noira"),
        ["check", file] if !file.starts_with('-') => check(file),
        ["run", ref options @ ..] => match read_options(options) {
            Some((file, frames, replay)) => run(file, frames, replay),
            None => usage(),
        },
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => usage(),
    };
    result.err().unwrap_or(0)
}

fn usage() -> Result<(), u8> {
    eprintln!("{USAGE}");
    Err(2)
}

fn read_options<'a>(options: &[&'a str]) -> Option<(&'a str, Option<u32>, Option<&'a str>)> {
    let (mut file, mut frames, mut replay) = (None, None, None);
    let mut options = options.iter();
    while let Some(option) = options.next() {
        match *option {
            "--frames" if frames.is_none() => frames = Some(options.next()?.parse().ok()?),
            "--replay" if replay.is_none() => replay = Some(*options.next()?),
            name if file.is_none() && !name.starts_with('-') => file = Some(name),
            _ => return None,
        }
    }
    Some((file.unwrap_or("main.noira"), frames, replay))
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
        let scene = noiralang::read_scene(self.entities.as_deref().unwrap_or_default());
        let scene = scene.map_err(|e| report(&self.scene, &[e]))?;
        let rules = noiralang::check(&self.source, &scene).map_err(|e| report(&self.noira, &e))?;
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

fn report(path: &Path, errors: &[noiralang::Error]) -> u8 {
    for e in errors {
        eprintln!("{}:{e}", path.display());
    }
    1
}

fn check(file: &str) -> Result<(), u8> {
    Files::read(file)?.start(SEED)?;
    println!("{file}: ok");
    Ok(())
}

fn run(file: &str, frames: Option<u32>, replay: Option<&str>) -> Result<(), u8> {
    let files = Files::read(file)?;
    let replay = match replay {
        Some(path) => Some(noiralang::read_replay(&read(Path::new(path))?).map_err(|e| {
            eprintln!("{path}:{e}");
            2
        })?),
        None => None,
    };
    let game = files.start(replay.as_ref().map_or(SEED, |r| r.seed))?;
    let skipped = game.skipped();
    if !skipped.is_empty() {
        eprintln!("note: the scene also has {}, which Noira doesn't run yet.", skipped.join(", "));
    }
    match frames.or(replay.as_ref().map(|r| r.frames)) {
        Some(frames) => run_fast(game, &files, frames, replay.as_ref()),
        None => run_live(game, files, file),
    }
}

fn run_fast(mut game: Game, files: &Files, frames: u32, replay: Option<&Replay>) -> Result<(), u8> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    // Printing fails when whatever reads the output has had enough, as `head` does.
    let stopped = |_| 0;
    let mut result = Ok(());
    for frame in 0..frames {
        let input = replay.map_or(vec![], |r| r.at(frame));
        if let Err(e) = game.step(&input) {
            result = Err((frame, e));
            break;
        }
        writeln!(out, "{frame} {:016x}", game.hash()).map_err(stopped)?;
    }
    for (id, text) in game.texts() {
        writeln!(out, "{id}: {text}").map_err(stopped)?;
    }
    out.flush().map_err(stopped)?;
    result.map_err(|(frame, e)| {
        eprintln!("the game stopped in frame {frame}:");
        report(&files.noira, &[e])
    })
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
