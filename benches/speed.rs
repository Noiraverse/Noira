//! `cargo bench` measures compiled rules against the same work written by hand in Rust, in `by_hand.rs`.
//! It prints a table of milliseconds per frame.

use std::fs;
use std::path::Path;
use std::process::Command;

use noira::{check, compile, read_scene, with_avx2};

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
            mark(&mut w.has[POSITION], row);
            mark(&mut w.has[VELOCITY], row);
            mark(&mut w.has[8], row);
            //ENEMY
            //TARGET
        }
        //SHOTS
        w
    }
    pub fn tick(w: &mut World) {
        // As if everything had moved since the last frame, so that a grid has to be built again.
        w.all_moved();
        on_tick(w).unwrap();
    }
    pub fn velocities(w: &World) -> (&[f32], &[f32]) {
        (&w.c1_x[1..w.ids.len()], &w.c1_y[1..w.ids.len()])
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
/// A whole game: 10,000 enemies, about 9,500 shots, and sparks where they hit.
const SHOOTER_RULE: &str = "noira 1
component Enemy hp=3
component Shot life:whole=95
component Spark life:whole=20
on tick
  for i in count(all Enemy)..10000
    spawn
      Position x=random(0, 4000) y=random(0, 4000)
      Velocity x=random(-20, 20) y=random(-20, 20)
      Enemy
  for i in 0..100
    spawn
      Position x=random(0, 4000) y=random(0, 4000)
      Velocity x=random(-300, 300) y=random(-300, 300)
      Shot
  for enemy in all Enemy
    let far = hypot(player.x - enemy.x, player.y - enemy.y)
    if far > 4
      enemy.vx = (player.x - enemy.x) / far * 30
      enemy.vy = (player.y - enemy.y) / far * 30
  for shot in all Shot
    shot.life -= 1
    if shot.life == 0
      destroy(shot)
      continue
    for enemy in all Enemy near shot within 8
      enemy.hp -= 1
      spawn
        Position x=enemy.x y=enemy.y
        Velocity x=random(-60, 60) y=random(-60, 60)
        Spark
      if enemy.hp <= 0
        destroy(enemy)
      destroy(shot)
      break
  for spark in all Spark
    spark.life -= 1
    if spark.life == 0
      destroy(spark)
";
const SPEED: &str = "w.c8_speed[row] = 30.0;";
const LIFE: &str = "w.c8_hp[row] = 100.0;";
const TARGET: &str = "w.c8_target[row] = w.ids[1] + s.targets[i] as u64;";
const SHOTS: &str = "for &(x, y) in &s.shots {
            let row = w.push();
            (w.c0_x[row], w.c0_y[row]) = (x, y);
            mark(&mut w.has[POSITION], row);
            mark(&mut w.has[9], row);
            w.c9_damage[row] = 1.0;
        }";
const HP: &str = "pub fn hp(w: &World) -> &[f32] {
        &w.c8_hp[1..=w.has[8].iter().map(|bits| bits.count_ones() as usize).sum::<usize>()]
    }";

fn main() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("speed");
    fs::create_dir_all(folder.join("src")).unwrap();
    let scene = read_scene(SCENE).unwrap();
    for name in ["chase", "follow", "hits", "shots", "shooter"] {
        let file = fs::read_to_string(format!("examples/{name}/main.noira"));
        let source = file.unwrap_or(if name == "shots" { SHOTS_RULE } else { SHOOTER_RULE }.into());
        let rules = check(&source, &scene).unwrap();
        for (path, mut text) in compile(&rules, &scene, "speed", "main.noira").unwrap() {
            let mut path = path.to_string();
            if path == "src/game8.rs" {
                continue;
            }
            if path == "src/game.rs" {
                path = format!("src/{name}.rs");
                text += BENCH;
                if ["chase", "follow"].contains(&name) {
                    text = text.replace("//ENEMY", SPEED);
                }
                if name == "follow" {
                    text = text.replace("//TARGET", TARGET);
                }
                if name == "hits" {
                    text = text.replace("//ENEMY", LIFE).replace("//SHOTS", SHOTS).replace("//HP", HP);
                }
            }
            if path == format!("src/{name}.rs") {
                fs::write(folder.join(format!("src/{name}8.rs")), with_avx2(&text)).unwrap();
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
