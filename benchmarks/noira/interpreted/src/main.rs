//! Times a game the way `noira run` plays it, without compiling. Usage: interpreted <folder of the game> <frames>
use std::path::Path;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |file: &str| std::fs::read_to_string(Path::new(&args[1]).join(file)).unwrap();
    let frames: usize = args[2].parse().unwrap();
    let scene = noira::read_scene(&read("main.scene")).unwrap();
    let rules = noira::check(&read("main.noira"), &scene).unwrap();
    let mut game = noira::Game::new(rules, scene, noira::SEED).unwrap();
    let mut times = vec![];
    for i in 0..frames {
        let start = Instant::now();
        game.step(&[]).unwrap();
        let t = start.elapsed().as_secs_f64() * 1000.0;
        if i >= frames / 2 {
            times.push(t);
        }
    }
    times.sort_by(f64::total_cmp);
    println!("{:.6} {:016x}", times[times.len() / 2], game.hash());
}
