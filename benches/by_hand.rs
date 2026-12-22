//! Compares compiled rules with the same work written by hand in Rust. `speed.rs` puts this next to the
//! compiled games as `main.rs`. Everything here must give the same results as the rules, which it checks.

#![allow(warnings)]
mod chase;
mod chase8;
mod follow;
mod follow8;
mod hits;
mod hits8;
mod lanes;
mod lanes8;
mod shared;
mod shooter;
mod shooter8;
mod shots;
mod shots8;

use std::hint::black_box;
use std::time::Instant;

struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 >> 8
    }
    fn place(&mut self) -> (f32, f32) {
        ((self.next() % 32000) as f32 / 10.0, (self.next() % 18000) as f32 / 10.0)
    }
}

/// What both sides start from.
pub struct Start {
    pub player: (f32, f32),
    pub enemies: Vec<(f32, f32)>,
    /// Which enemy each enemy follows.
    pub targets: Vec<usize>,
    pub shots: Vec<(f32, f32)>,
}
fn start(n: usize) -> Start {
    let mut r = Random(1);
    let enemies = (0..n).map(|_| r.place()).collect();
    let targets = (0..n).map(|_| r.next() as usize % n).collect();
    Start { player: (1600.0, 900.0), enemies, targets, shots: (0..n / 10).map(|_| r.place()).collect() }
}

/// The size of a typical entity in a game written with structs.
#[derive(Clone, Default)]
struct Enemy {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    speed: f32,
    hp: f32,
    target: Option<usize>,
    size: (f32, f32),
    color: [u8; 4],
    animation: (f32, f32),
    team: u32,
    score: f32,
}
struct Shot {
    x: f32,
    y: f32,
    damage: f32,
}
fn structs(s: &Start) -> Vec<Enemy> {
    let enemy = |(&(x, y), &t): (&(f32, f32), &usize)| Enemy {
        x,
        y,
        speed: 30.0,
        hp: 100.0,
        target: Some(t),
        ..Default::default()
    };
    s.enemies.iter().zip(&s.targets).map(enemy).collect()
}
fn shots(s: &Start) -> Vec<Shot> {
    s.shots.iter().map(|&(x, y)| Shot { x, y, damage: 1.0 }).collect()
}

#[inline(never)]
fn chase_structs(enemies: &mut [Enemy], player: (f32, f32)) {
    for e in enemies {
        let (dx, dy) = (player.0 - e.x, player.1 - e.y);
        let far = (dx * dx + dy * dy).sqrt();
        (e.vx, e.vy) = if far > 4.0 { (dx / far * e.speed, dy / far * e.speed) } else { (0.0, 0.0) };
    }
}
#[inline(never)]
fn follow_structs(enemies: &mut [Enemy]) {
    for i in 0..enemies.len() {
        let (mut vx, mut vy) = (0.0, 0.0);
        let e = &enemies[i];
        if let Some(t) = e.target.and_then(|t| enemies.get(t)) {
            let (dx, dy) = (t.x - e.x, t.y - e.y);
            let far = (dx * dx + dy * dy).sqrt();
            if far > 4.0 {
                (vx, vy) = (dx / far * e.speed, dy / far * e.speed);
            }
        }
        (enemies[i].vx, enemies[i].vy) = (vx, vy);
    }
}
#[inline(never)]
fn hits_structs(enemies: &mut [Enemy], shots: &[Shot]) {
    for s in shots {
        for e in enemies.iter_mut() {
            let (dx, dy) = (e.x - s.x, e.y - s.y);
            if dx * dx + dy * dy < 64.0 {
                e.hp -= s.damage;
            }
        }
    }
}

/// The same with a list for each field, in a form the Rust compiler can do several at a time.
struct Columns {
    x: Vec<f32>,
    y: Vec<f32>,
    vx: Vec<f32>,
    vy: Vec<f32>,
    speed: Vec<f32>,
    hp: Vec<f32>,
    target: Vec<u32>,
}
fn columns(s: &Start) -> Columns {
    let n = s.enemies.len();
    Columns {
        x: s.enemies.iter().map(|e| e.0).collect(),
        y: s.enemies.iter().map(|e| e.1).collect(),
        vx: vec![0.0; n],
        vy: vec![0.0; n],
        speed: vec![30.0; n],
        hp: vec![100.0; n],
        target: s.targets.iter().map(|t| *t as u32).collect(),
    }
}
#[inline(never)]
fn chase_columns(c: &mut Columns, player: (f32, f32)) {
    let n = c.x.len();
    let (x, y, speed, vx, vy) = (&c.x[..n], &c.y[..n], &c.speed[..n], &mut c.vx[..n], &mut c.vy[..n]);
    for i in 0..n {
        let (dx, dy) = (player.0 - x[i], player.1 - y[i]);
        let far = (dx * dx + dy * dy).sqrt();
        let (a, b) = (dx / far * speed[i], dy / far * speed[i]);
        vx[i] = if far > 4.0 { a } else { 0.0 };
        vy[i] = if far > 4.0 { b } else { 0.0 };
    }
}
#[inline(never)]
fn follow_columns(c: &mut Columns) {
    let n = c.x.len();
    let (x, y, speed, target) = (&c.x[..n], &c.y[..n], &c.speed[..n], &c.target[..n]);
    let (vx, vy) = (&mut c.vx[..n], &mut c.vy[..n]);
    for i in 0..n {
        let t = target[i] as usize;
        let (dx, dy) = (x[t] - x[i], y[t] - y[i]);
        let far = (dx * dx + dy * dy).sqrt();
        let (a, b) = (dx / far * speed[i], dy / far * speed[i]);
        vx[i] = if far > 4.0 { a } else { 0.0 };
        vy[i] = if far > 4.0 { b } else { 0.0 };
    }
}
/// With a grid, so that each shot looks only at the enemies around it.
#[inline(never)]
fn hits_grid(c: &mut Columns, shots: &[Shot], first: &mut Vec<u32>, items: &mut Vec<u32>) {
    const SIDE: f32 = 1.0 / 24.0;
    const WIDE: usize = 134;
    const HIGH: usize = 76;
    let n = c.x.len();
    let cell = |i: usize| (c.y[i] * SIDE) as usize * WIDE + (c.x[i] * SIDE) as usize;
    first.clear();
    first.resize(WIDE * HIGH + 1, 0);
    items.resize(n, 0);
    (0..n).for_each(|i| first[cell(i)] += 1);
    let mut total = 0;
    for f in first.iter_mut() {
        total += *f;
        *f = total;
    }
    for i in (0..n).rev() {
        let at = &mut first[cell(i)];
        *at -= 1;
        items[*at as usize] = i as u32;
    }
    for s in shots {
        let range = |at: f32, end: usize| {
            ((at - 8.0).max(0.0) * SIDE) as usize..=(((at + 8.0) * SIDE) as usize).min(end - 1)
        };
        let columns = range(s.x, WIDE);
        for row in range(s.y, HIGH) {
            let cells = first[row * WIDE + columns.start()]..first[row * WIDE + columns.end() + 1];
            for &i in &items[cells.start as usize..cells.end as usize] {
                let i = i as usize;
                let (dx, dy) = (c.x[i] - s.x, c.y[i] - s.y);
                if dx * dx + dy * dy < 64.0 {
                    c.hp[i] -= s.damage;
                }
            }
        }
    }
}

struct Bullet {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u32,
    rest: [f32; 8],
}
#[inline(never)]
fn shots_structs(bullets: &mut Vec<Bullet>, frame: &mut u32) {
    for i in 0..100 {
        let life = 64 + (*frame * 7 + i) % 64;
        bullets.push(Bullet { x: i as f32, y: *frame as f32, vx: i as f32, vy: 5.0, life, rest: [0.0; 8] });
    }
    bullets.retain_mut(|b| {
        b.life -= 1;
        b.life > 0
    });
    for b in bullets {
        b.x += b.vx * shared::DT;
        b.y += b.vy * shared::DT;
    }
    *frame += 1;
}

/// The middle one of many tries, in milliseconds.
fn time(mut work: impl FnMut()) -> f64 {
    work();
    let began = Instant::now();
    let mut tries = vec![];
    while tries.len() < 15 || (tries.len() < 501 && began.elapsed().as_millis() < 700) {
        let start = Instant::now();
        work();
        tries.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    tries.sort_by(f64::total_cmp);
    tries[tries.len() / 2]
}
fn show(rule: &str, n: usize, times: [f64; 4]) {
    // Not a number when there is no such version.
    let times = times.map(|t| if t.is_nan() { "none".into() } else { format!("{t:.4}") });
    println!("| {rule} | {n} | {} |", times.join(" | "));
}

fn main() {
    // Every x86 PC since about 2013 has it, and this one must too.
    assert!(std::arch::is_x86_feature_detected!("avx2"), "this benchmark needs AVX2");
    println!("| Rule | Enemies | Rust, structs | Rust, tuned by hand | Noira, 4 at a time | Noira, 8 at a time |");
    println!("| --- | ---: | ---: | ---: | ---: | ---: |");
    {
        let none = Start { player: (0.0, 0.0), enemies: vec![], targets: vec![], shots: vec![] };
        let (mut a, mut frame, mut c) = (vec![], 0, shots::bench::world(&none));
        let mut d = unsafe { shots8::bench::world(&none) };
        // Until as many end as begin.
        for _ in 0..200 {
            shots_structs(&mut a, &mut frame);
            shots::bench::step(&mut c);
            unsafe { shots8::bench::step(&mut d) };
        }
        assert_eq!(a.len() + 1, shots::bench::alive(&c));
        assert_eq!(a.len() + 1, unsafe { shots8::bench::alive(&d) });
        let structs = time(|| shots_structs(black_box(&mut a), &mut frame));
        let noira = time(|| shots::bench::step(black_box(&mut c)));
        let wide = time(|| unsafe { shots8::bench::step(black_box(&mut d)) });
        show("shots, the whole frame", a.len(), [structs, f64::NAN, noira, wide]);
        // shortcut: only Noira has this one. `benchmarks/` is where whole games are compared between languages.
        let (mut c, mut d) = (shooter::bench::world(&none), unsafe { shooter8::bench::world(&none) });
        for _ in 0..200 {
            shooter::bench::step(&mut c);
            unsafe { shooter8::bench::step(&mut d) };
        }
        let n = shooter::bench::alive(&c);
        assert_eq!(n, unsafe { shooter8::bench::alive(&d) });
        let noira = time(|| shooter::bench::step(black_box(&mut c)));
        let wide = time(|| unsafe { shooter8::bench::step(black_box(&mut d)) });
        show("a whole shooter", n, [f64::NAN, f64::NAN, noira, wide]);
    }
    for n in [1_000, 10_000, 100_000] {
        let s = start(n);
        {
            let (mut a, mut b, mut c) = (structs(&s), columns(&s), chase::bench::world(&s));
            let mut d = unsafe { chase8::bench::world(&s) };
            let times = [
                time(|| chase_structs(black_box(&mut a), black_box(s.player))),
                time(|| chase_columns(black_box(&mut b), black_box(s.player))),
                time(|| chase::bench::tick(black_box(&mut c))),
                time(|| unsafe { chase8::bench::tick(black_box(&mut d)) }),
            ];
            show("chase", n, times);
            let (vx, vy) = chase::bench::velocities(&c);
            assert!((vx, vy) == unsafe { chase8::bench::velocities(&d) });
            assert!(a.iter().map(|e| e.vx).eq(vx.iter().copied()) && a.iter().map(|e| e.vy).eq(vy.iter().copied()));
            assert!(b.vx == vx && b.vy == vy);
        }
        {
            let (mut a, mut b, mut c) = (structs(&s), columns(&s), follow::bench::world(&s));
            let mut d = unsafe { follow8::bench::world(&s) };
            let times = [
                time(|| follow_structs(black_box(&mut a))),
                time(|| follow_columns(black_box(&mut b))),
                time(|| follow::bench::tick(black_box(&mut c))),
                time(|| unsafe { follow8::bench::tick(black_box(&mut d)) }),
            ];
            show("follow", n, times);
            let (vx, vy) = follow::bench::velocities(&c);
            assert!((vx, vy) == unsafe { follow8::bench::velocities(&d) });
            assert!(a.iter().map(|e| e.vx).eq(vx.iter().copied()) && a.iter().map(|e| e.vy).eq(vy.iter().copied()));
            assert!(b.vx == vx && b.vy == vy);
        }
        if n <= 10_000 {
            let shots = shots(&s);
            let (mut a, mut b, mut c) = (structs(&s), columns(&s), hits::bench::world(&s));
            let mut d = unsafe { hits8::bench::world(&s) };
            let (mut first, mut items) = (vec![], vec![]);
            let times = [
                time(|| hits_structs(black_box(&mut a), black_box(&shots))),
                time(|| hits_grid(black_box(&mut b), black_box(&shots), &mut first, &mut items)),
                time(|| hits::bench::tick(black_box(&mut c))),
                time(|| unsafe { hits8::bench::tick(black_box(&mut d)) }),
            ];
            show("hits", n, times);
            // The number of tries differs, so compare one more round from the start.
            let (mut a, mut b, mut c) = (structs(&s), columns(&s), hits::bench::world(&s));
            let mut d = unsafe { hits8::bench::world(&s) };
            hits_structs(&mut a, &shots);
            hits_grid(&mut b, &shots, &mut first, &mut items);
            hits::bench::tick(&mut c);
            unsafe { hits8::bench::tick(&mut d) };
            let hp = hits::bench::hp(&c);
            assert!(hp == unsafe { hits8::bench::hp(&d) });
            assert!(a.iter().map(|e| e.hp).eq(hp.iter().copied()) && b.hp == hp);
        }
    }
}
