//! Games that Noira's own compiler builds must play exactly like `noira run`, to the last bit, and stop on the same
//! mistakes.
//!
//! On systems it can't build for yet, this only builds them for Linux. When `NOIRA_WINE` names a script that starts Wine,
//! it plays the ones for Windows with that. `NOIRA_TWINS` and `NOIRA_SEED` are as for `twins.rs`.

mod games;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[test]
fn games_built_by_noira_play_the_same() {
    let (changed, seed) = games::asked();
    let (twins, lengths) = games::games(changed, &mut games::dice(seed));
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("plays");
    fs::create_dir_all(&folder).unwrap();
    let rust = env!("CARGO_BIN_EXE_noira");
    let compiler = folder.join("noira1").with_extension(std::env::consts::EXE_EXTENSION);
    let built = Command::new(rust).args(["build", "compiler/first.noira", "--out"]).arg(&compiler).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let wine = std::env::var_os("NOIRA_WINE");
    let system = if wine.is_some() || cfg!(windows) { "windows" } else { "linux" };
    let native = cfg!(target_arch = "x86_64") && (cfg!(windows) || cfg!(target_os = "linux"));

    let (next, played, stopped, wrong) =
        (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(vec![]));
    let work = || {
        while let Some(i) = Some(next.fetch_add(1, Relaxed)).filter(|i| *i < twins.len()) {
            let (twin, own) = (&twins[i], folder.join(i.to_string()));
            fs::create_dir_all(&own).unwrap();
            for (name, text) in [("main.na", &twin.source), ("main.scene", &twin.scene), ("exam.replay", &twin.replay)]
            {
                fs::write(own.join(name), text).unwrap();
            }
            let build = Command::new(&compiler)
                .args(["build", "main.na", "--out", "game.exe", "--for", system])
                .current_dir(&own)
                .output();
            let build = build.unwrap();
            if !build.status.success() {
                wrong.lock().unwrap().push(format!("{}: {}", own.display(), String::from_utf8_lossy(&build.stderr)));
                continue;
            }
            let play = |command: &mut Command| {
                let options = ["--replay", "exam.replay", "--frames", &lengths[i].to_string(), "--hashes"];
                let out = command.args(options).current_dir(&own).output().unwrap();
                let text = |bytes| String::from_utf8(bytes).unwrap().replace('\r', "");
                // Only `noira run` says what it skipped in the scene.
                let errors: Vec<String> =
                    text(out.stderr).lines().filter(|l| !l.starts_with("note: ")).map(String::from).collect();
                (out.status.code(), text(out.stdout), errors)
            };
            let mut game = match &wine {
                Some(wine) => Command::new(wine),
                None if native => Command::new(own.join("game.exe")),
                None => continue,
            };
            if wine.is_some() {
                game.arg("game.exe");
            }
            let (run, built) = (play(Command::new(rust).args(["run", "main.na"])), play(&mut game));
            played.fetch_add(1, Relaxed);
            stopped.fetch_add(usize::from(run.0 == Some(1)), Relaxed);
            if run != built {
                let first = run.1.lines().zip(built.1.lines()).find(|(a, b)| a != b);
                let ends = (run.0, &run.2, built.0, &built.2);
                wrong.lock().unwrap().push(format!("{}: {first:?} {ends:?}", own.display()));
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|s| (0..threads).for_each(|_| _ = s.spawn(work)));
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} of {} games are different:\n{}", wrong.len(), twins.len(), wrong.join("\n"));
    println!(
        "{} games built, {} played, {} of them stopped by a mistake",
        twins.len(),
        played.into_inner(),
        stopped.into_inner()
    );
}
