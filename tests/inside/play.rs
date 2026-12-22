//! Plays every game in NoirEngine twice: with the engine running the rules, and with their Rust module.
#![allow(warnings)]
use noir_core::scene::{Registry, load};
use noir_core::{System, World};

pub struct Game {
    parts: [fn(&mut World) -> Result<(), String>; 3],
    source: &'static str,
    scene: &'static str,
    replay: &'static str,
    frames: u32,
    /// Gives two things a component that the checker never saw them have.
    strange: bool,
}
mod games {
    include!("list.rs");
}
struct Now(&'static Game);
struct Stopped(String);
fn part(w: &mut World, which: usize) {
    if w.resource::<Stopped>().is_some() || which == 0 && w.frame() > 0 {
        return;
    }
    let game = w.resource::<Now>().unwrap().0;
    if let Err(e) = game.parts[which](w) {
        w.insert_resource(Stopped(e));
    }
}
fn world(g: &Game, seed: u64) -> World {
    let mut r = Registry::new();
    noir_physics::register(&mut r);
    noir_rules::declare("main.na", g.source, &mut r).unwrap();
    let mut w = load(g.scene, &r, seed).unwrap().world;
    r.declare_in(&mut w);
    noir_rules::install("main.na", g.source, r, &mut w, &[]).unwrap();
    if g.strange {
        use noir_core::fields::FieldData::{Number, Whole};
        for id in ["player", "drone"] {
            let e = noir_core::scene::find(&w, id).unwrap();
            w.insert_declared(e, "Enemy", vec![Number(1.0), Whole(16777217)]);
        }
    }
    w
}
/// Set `NARROW` to take four at a time.
pub fn wide() -> bool {
    static WIDE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WIDE.get_or_init(|| std::env::var("NARROW").is_err())
}
fn main() {
    let only: Option<usize> = std::env::args().nth(1).and_then(|n| n.parse().ok());
    let live: [System; 3] = [noir_rules::start, noir_rules::tick, noir_rules::late];
    let compiled: [System; 3] = [|w| part(w, 0), |w| part(w, 1), |w| part(w, 2)];
    let schedule = |[a, b, c]: [System; 3]| {
        noir_physics::scene_schedule_starting(&[("rules_start", a)], &[("rules", b)], &[("rules_late", c)])
    };
    let (live, compiled) = (schedule(live), schedule(compiled));
    let (mut bad, mut stopped, mut all) = (0, 0, 0u64);
    for (i, g) in games::GAMES.iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == *i)) {
        let replay = noira::read_replay(g.replay).unwrap();
        let (mut a, mut b) = (world(g, replay.seed), world(g, replay.seed));
        b.insert_resource(Now(g));
        for frame in 0..g.frames {
            let actions: Vec<String> = replay.at(frame).iter().map(|a| a.to_string()).collect();
            a.set_actions(actions.clone());
            b.set_actions(actions);
            live.run_frame(&mut a);
            compiled.run_frame(&mut b);
            all += 1;
            if a.len() > 1500 {
                break;
            }
            // The engine may have another name for the file.
            let place = |e: &str| e.split_once(':').expect("starts with the file").1.to_string();
            let errors = (noir_rules::error(&a).map(place), b.resource::<Stopped>().map(|s| place(&s.0)));
            let sounds = |w: &World| noir_core::audio::log(w).len();
            // After a mistake the live rules take the event back, and the compiled ones don't.
            let same = errors.0.is_some() || a.state_hash() == b.state_hash() && sounds(&a) == sounds(&b);
            if errors.0 != errors.1 || !same {
                bad += 1;
                println!("{i}, frame {frame}: {errors:?}");
                let (x, y) = (a.dump(), b.dump());
                for (x, y) in x.lines().zip(y.lines()).filter(|(x, y)| x != y).take(4) {
                    println!("  live     {x}\n  compiled {y}");
                }
                break;
            }
            if errors.0.is_some() {
                stopped += 1;
                println!("{i} stops at frame {frame}: {}", errors.0.unwrap());
                break;
            }
        }
    }
    // The live rules may still count in `f32`, so this goes by the engine's own functions.
    let (g, mut a) = (&games::COUNTS, world(&games::COUNTS, 3));
    let mut b = world(g, 3);
    for frame in 0..g.frames {
        for (id, n) in [("score", 1.0), ("part", 0.1), ("done", 1.0), ("down", -3.0f32)] {
            noir_physics::arcade::count(&mut a, id, n).unwrap();
        }
        g.parts[1](&mut b).unwrap();
        if a.dump() != b.dump() {
            bad += 1;
            println!("frame {frame} counts differently\n{}\n{}", a.dump(), b.dump());
            break;
        }
    }
    assert!(b.dump().contains("16777223"), "{}", b.dump());
    println!("{} games, {all} frames, {stopped} stopped by the same mistake, {bad} differ", games::GAMES.len());
    std::process::exit((bad > 0) as i32);
}
