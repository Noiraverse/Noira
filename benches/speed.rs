//! `cargo bench` measures compiled rules against the same work written by hand in Rust, in `by_hand.rs`.
//! It prints a table of milliseconds per frame.

use std::fs;
use std::path::Path;
use std::process::Command;

use noira::{check, compile, read_scene};

const SCENE: &str = "noir-scene 1\n[player]\nPosition\n";

/// Goes into each compiled game, to fill its columns and to reach its rules without the rest of a frame.
/// Row 0 is the player. Component 8 is the first one of the game's own.
const BENCH: &str = "
pub mod bench {
    use super::*;
    pub fn world(s: &crate::Start) -> World {
        let mut w = World::new(1);
        (w.c0_x[0], w.c0_y[0]) = s.player;
        for (i, &(x, y)) in s.enemies.iter().enumerate() {
            let row = w.push();
            (w.c0_x[row], w.c0_y[row]) = (x, y);
            w.has[POSITION][row] = true;
            w.has[VELOCITY][row] = true;
            w.has[8][row] = true;
            //TARGET
        }
        //SHOTS
        w
    }
    pub fn tick(w: &mut World) {
        // As if everything had moved since the last frame, so that a grid has to be built again.
        w.moves += 1;
        on_tick(w).unwrap();
    }
    pub fn velocities(w: &World) -> (&[f32], &[f32]) {
        (&w.c1_x[1..], &w.c1_y[1..])
    }
    /// A frame with everything around the rules, and how many are left with how much life.
    pub fn step(w: &mut World) {
        w.step(&[]).unwrap();
    }
    pub fn alive(w: &World) -> usize {
        w.ids.len() - w.free.len()
    }
    //HP
}
";
/// 100 new shots every frame, which fly for 64 to 127 frames.
const SHOTS_RULE: &str = "noira 1
component Enemy hp=1
component Shot life:whole=64
on tick
  for i in 0..100
    spawn
      Position x=i y=frame()
      Velocity x=i y=5
      Shot life=64 + (frame() * 7 + i) % 64
  for shot in all Shot
    shot.life -= 1
    if shot.life == 0
      destroy(shot)
";
const TARGET: &str = "w.c8_target[row] = w.ids[1] + s.targets[i] as u64;";
const SHOTS: &str = "for &(x, y) in &s.shots {
            let row = w.push();
            (w.c0_x[row], w.c0_y[row]) = (x, y);
            w.has[POSITION][row] = true;
            w.has[9][row] = true;
        }";
const HP: &str = "pub fn hp(w: &World) -> &[f32] {
        &w.c8_hp[1..=w.has[8].iter().filter(|h| **h).count()]
    }";

fn main() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("speed");
    fs::create_dir_all(folder.join("src")).unwrap();
    let scene = read_scene(SCENE).unwrap();
    for name in ["chase", "follow", "hits", "shots"] {
        let file = fs::read_to_string(format!("examples/{name}/main.noira"));
        let source = file.unwrap_or(SHOTS_RULE.into());
        let rules = check(&source, &scene).unwrap();
        for (path, mut text) in compile(&rules, &scene, "speed", "main.noira").unwrap() {
            let mut path = path.to_string();
            if path == "src/game.rs" {
                path = format!("src/{name}.rs");
                text += BENCH;
                if name == "follow" {
                    text = text.replace("//TARGET", TARGET);
                }
                if name == "hits" {
                    text = text.replace("//SHOTS", SHOTS).replace("//HP", HP);
                }
            }
            fs::write(folder.join(path), text).unwrap();
        }
    }
    fs::write(folder.join("src/main.rs"), include_str!("by_hand.rs")).unwrap();
    let cargo = Command::new(env!("CARGO"))
        .args(["run", "--release", "--quiet", "--manifest-path"])
        .arg(folder.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(folder.join("target"))
        .status();
    assert!(cargo.unwrap().success(), "the benchmark failed");
}
