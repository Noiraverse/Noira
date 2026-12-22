//! The four rules and the game in Rust. Usage: bench <rule> <plain|tuned>. See ../README.md for what every version must do.
use std::arch::x86_64::*;
use std::time::Instant;

const DT: f32 = 1.0 / 60.0;
const PX: f32 = 1536.0;
const PY: f32 = 764.0;
const ENEMIES: usize = 10_000;
const SHOTS: usize = 1_000;

struct Dice {
    sx: i32,
    sy: i32,
}
impl Dice {
    fn new() -> Dice {
        Dice { sx: 1, sy: 1 }
    }
    fn roll(&mut self) {
        self.sx = (self.sx * 1229 + 1) % 4096;
        self.sy = (self.sy * 1013 + 7) % 2039;
    }
    fn place(&mut self) -> (f32, f32) {
        self.roll();
        (self.sx as f32 * 0.75, self.sy as f32 * 0.75)
    }
    fn target(&mut self) -> usize {
        self.roll();
        (self.sx * 625 / 256) as usize
    }
}

#[derive(Default)]
struct Sum {
    hash: u32,
    total: f64,
}
impl Sum {
    fn add(&mut self, values: &[f32]) {
        let mut h = 2_166_136_261u32;
        for v in values {
            h = (h ^ v.to_bits()).wrapping_mul(16_777_619);
            self.total += f64::from(*v);
        }
        self.hash = self.hash.wrapping_add(h);
    }
}

fn median(frames: usize, mut frame: impl FnMut()) -> f64 {
    let mut times = vec![];
    for i in 0..frames {
        let start = Instant::now();
        frame();
        let t = start.elapsed().as_secs_f64() * 1000.0;
        if i >= frames / 2 {
            times.push(t);
        }
    }
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

// Plain: a list of structs with everything an enemy has, and the rule as a loop.

struct Enemy {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    speed: f32,
    hp: f32,
    target: usize,
}
struct Shot {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    damage: f32,
    life: i32,
}
fn enemies(dice: &mut Dice) -> Vec<Enemy> {
    let mut enemy = || {
        let (x, y) = dice.place();
        Enemy { x, y, vx: 0.0, vy: 0.0, speed: 30.0, hp: 100.0, target: 0 }
    };
    (0..ENEMIES).map(|_| enemy()).collect()
}
fn move_enemies(enemies: &mut [Enemy]) {
    for e in enemies {
        e.x += e.vx * DT;
        e.y += e.vy * DT;
    }
}
fn move_shots(shots: &mut [Shot]) {
    for s in shots {
        s.x += s.vx * DT;
        s.y += s.vy * DT;
    }
}
fn walk(e: &mut Enemy, tx: f32, ty: f32) {
    let (dx, dy) = (tx - e.x, ty - e.y);
    let far = (dx * dx + dy * dy).sqrt();
    if far > 4.0 {
        e.vx = dx / far * e.speed;
        e.vy = dy / far * e.speed;
    } else {
        e.vx = 0.0;
        e.vy = 0.0;
    }
}

fn chase_plain(frames: usize, sum: &mut Sum) -> f64 {
    let mut list = enemies(&mut Dice::new());
    let t = median(frames, || {
        for e in &mut list {
            walk(e, PX, PY);
        }
        move_enemies(&mut list);
    });
    list.iter().for_each(|e| sum.add(&[e.x, e.y, e.vx, e.vy]));
    t
}
fn follow_plain(frames: usize, sum: &mut Sum) -> f64 {
    let mut dice = Dice::new();
    let mut list = enemies(&mut dice);
    list.iter_mut().for_each(|e| e.target = dice.target());
    let t = median(frames, || {
        for i in 0..list.len() {
            let target = &list[list[i].target];
            let (x, y) = (target.x, target.y);
            walk(&mut list[i], x, y);
        }
        move_enemies(&mut list);
    });
    list.iter().for_each(|e| sum.add(&[e.x, e.y, e.vx, e.vy]));
    t
}
fn hits_plain(frames: usize, sum: &mut Sum) -> f64 {
    let mut dice = Dice::new();
    let mut list = enemies(&mut dice);
    list.iter_mut().for_each(|e| e.vy = 15.0);
    let mut shot = || {
        let (x, y) = dice.place();
        Shot { x, y, vx: 60.0, vy: 0.0, damage: 1.0, life: 0 }
    };
    let mut shots: Vec<Shot> = (0..SHOTS).map(|_| shot()).collect();
    let t = median(frames, || {
        for s in &shots {
            for e in &mut list {
                let (dx, dy) = (e.x - s.x, e.y - s.y);
                if dx * dx + dy * dy < 64.0 {
                    e.hp -= s.damage;
                }
            }
        }
        move_enemies(&mut list);
        move_shots(&mut shots);
    });
    list.iter().for_each(|e| sum.add(&[e.x, e.y, e.hp]));
    t
}
fn spray_plain(frames: usize, sum: &mut Sum) -> f64 {
    let mut dice = Dice::new();
    let mut shots: Vec<Shot> = vec![];
    let t = median(frames, || {
        for _ in 0..100 {
            dice.roll();
            let (vx, vy) = ((dice.sx - 2048) as f32 * 0.125, (dice.sy - 1019) as f32 * 0.25);
            shots.push(Shot { x: PX, y: PY, vx, vy, damage: 1.0, life: 64 + dice.sx / 64 });
        }
        shots.retain_mut(|s| {
            s.life -= 1;
            s.life > 0
        });
        move_shots(&mut shots);
    });
    shots.iter().for_each(|s| sum.add(&[s.x, s.y, s.vx, s.vy]));
    t
}

// Tuned: one list per field, four at a time with SSE2, a grid for the hits, and dead shots swapped with the last one.

fn load(column: &[f32], i: usize) -> __m128 {
    let four: &[f32; 4] = column[i..i + 4].try_into().unwrap();
    unsafe { _mm_loadu_ps(four.as_ptr()) }
}
fn store(column: &mut [f32], i: usize, value: __m128) {
    let four: &mut [f32; 4] = (&mut column[i..i + 4]).try_into().unwrap();
    unsafe { _mm_storeu_ps(four.as_mut_ptr(), value) }
}

#[derive(Default)]
struct Columns {
    x: Vec<f32>,
    y: Vec<f32>,
    vx: Vec<f32>,
    vy: Vec<f32>,
}
impl Columns {
    fn push(&mut self, x: f32, y: f32, vx: f32, vy: f32) {
        self.x.push(x);
        self.y.push(y);
        self.vx.push(vx);
        self.vy.push(vy);
    }
    fn enemies(dice: &mut Dice, vy: f32) -> Columns {
        let mut c = Columns::default();
        for _ in 0..ENEMIES {
            let (x, y) = dice.place();
            c.push(x, y, 0.0, vy);
        }
        c
    }
    fn go(&mut self) {
        for (at, v) in [(&mut self.x, &self.vx), (&mut self.y, &self.vy)] {
            let fours = at.len() / 4 * 4;
            for i in (0..fours).step_by(4) {
                let moved = unsafe { _mm_add_ps(load(at, i), _mm_mul_ps(load(v, i), _mm_set1_ps(DT))) };
                store(at, i, moved);
            }
            for i in fours..at.len() {
                at[i] += v[i] * DT;
            }
        }
    }
    // ENEMIES is a multiple of four, so there are no leftovers.
    #[inline(always)]
    fn walk4(&mut self, speed: &[f32], i: usize, tx: __m128, ty: __m128) {
        unsafe {
            let (dx, dy) = (_mm_sub_ps(tx, load(&self.x, i)), _mm_sub_ps(ty, load(&self.y, i)));
            let far = _mm_sqrt_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)));
            let (moves, speed) = (_mm_cmpgt_ps(far, _mm_set1_ps(4.0)), load(speed, i));
            store(&mut self.vx, i, _mm_and_ps(moves, _mm_mul_ps(_mm_div_ps(dx, far), speed)));
            store(&mut self.vy, i, _mm_and_ps(moves, _mm_mul_ps(_mm_div_ps(dy, far), speed)));
        }
    }
    fn sum(&self, sum: &mut Sum) {
        (0..self.x.len()).for_each(|i| sum.add(&[self.x[i], self.y[i], self.vx[i], self.vy[i]]));
    }
}

fn chase_tuned(frames: usize, sum: &mut Sum) -> f64 {
    let mut c = Columns::enemies(&mut Dice::new(), 0.0);
    let speed = vec![30.0; ENEMIES];
    let t = median(frames, || {
        let (px, py) = unsafe { (_mm_set1_ps(PX), _mm_set1_ps(PY)) };
        for i in (0..ENEMIES).step_by(4) {
            c.walk4(&speed, i, px, py);
        }
        c.go();
    });
    c.sum(sum);
    t
}
fn follow_tuned(frames: usize, sum: &mut Sum) -> f64 {
    let mut dice = Dice::new();
    let mut c = Columns::enemies(&mut dice, 0.0);
    let speed = vec![30.0; ENEMIES];
    let target: Vec<u32> = (0..ENEMIES).map(|_| dice.target() as u32).collect();
    let t = median(frames, || {
        for (i, at) in target.chunks_exact(4).enumerate() {
            let four = |column: &[f32]| unsafe {
                let [a, b, c, d] = [at[0], at[1], at[2], at[3]].map(|t| column[t as usize]);
                _mm_setr_ps(a, b, c, d)
            };
            let (x, y) = (four(&c.x), four(&c.y));
            c.walk4(&speed, i * 4, x, y);
        }
        c.go();
    });
    c.sum(sum);
    t
}
fn hits_tuned(frames: usize, sum: &mut Sum) -> f64 {
    const W: usize = 100;
    const H: usize = 50;
    const SIDE: f32 = 1.0 / 32.0;
    let mut dice = Dice::new();
    let mut c = Columns::enemies(&mut dice, 15.0);
    let mut hp = vec![100.0f32; ENEMIES];
    let mut s = Columns::default();
    for _ in 0..SHOTS {
        let (x, y) = dice.place();
        s.push(x, y, 60.0, 0.0);
    }
    let damage = vec![1.0f32; SHOTS];
    let (mut start, mut items, mut cell) = (vec![0u32; W * H + 1], vec![0u32; ENEMIES], vec![0u32; ENEMIES]);
    let t = median(frames, || {
        start.fill(0);
        for i in 0..ENEMIES {
            // By way of i32, because x86 has no instruction to make a u32 of a float.
            let at = (c.y[i] * SIDE) as i32 * W as i32 + (c.x[i] * SIDE) as i32;
            cell[i] = at as u32;
            start[at as usize] += 1;
        }
        let mut n = 0;
        for first in &mut start {
            n += *first;
            *first = n;
        }
        for i in (0..ENEMIES).rev() {
            let first = &mut start[cell[i] as usize];
            *first -= 1;
            items[*first as usize] = i as u32;
        }
        let range = |at: f32, end: usize| {
            let (from, to) = (((at - 8.0) * SIDE) as i32, ((at + 8.0) * SIDE) as i32);
            (from.max(0) as usize, (to as usize).min(end - 1))
        };
        for k in 0..SHOTS {
            let (x, y) = (s.x[k], s.y[k]);
            let ((left, right), (top, bottom)) = (range(x, W), range(y, H));
            for row in top..=bottom {
                for &i in &items[start[row * W + left] as usize..start[row * W + right + 1] as usize] {
                    let i = i as usize;
                    let (dx, dy) = (c.x[i] - x, c.y[i] - y);
                    if dx * dx + dy * dy < 64.0 {
                        hp[i] -= damage[k];
                    }
                }
            }
        }
        c.go();
        s.go();
    });
    (0..ENEMIES).for_each(|i| sum.add(&[c.x[i], c.y[i], hp[i]]));
    t
}
fn spray_tuned(frames: usize, sum: &mut Sum) -> f64 {
    let mut dice = Dice::new();
    let mut c = Columns::default();
    let mut life: Vec<i32> = vec![];
    let t = median(frames, || {
        for _ in 0..100 {
            dice.roll();
            c.push(PX, PY, (dice.sx - 2048) as f32 * 0.125, (dice.sy - 1019) as f32 * 0.25);
            life.push(64 + dice.sx / 64);
        }
        let mut i = 0;
        while i < life.len() {
            life[i] -= 1;
            if life[i] > 0 {
                i += 1;
                continue;
            }
            // The last one comes here and takes its turn next.
            c.remove(i);
            life.swap_remove(i);
        }
        c.go();
    });
    c.sum(sum);
    t
}

// The whole game: 10,000 enemies hunt a player who fires 100 shots a frame. See rules/game/main.noira.

const W: usize = 96;
const H: usize = 48;
const SIDE: f32 = 1.0 / 32.0;

struct Hero {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}
impl Hero {
    fn new() -> Hero {
        Hero { x: PX, y: PY, vx: 90.0, vy: 60.0 }
    }
    fn turn(&mut self) {
        if self.x > 2400.0 {
            self.vx = -90.0;
        }
        if self.x < 600.0 {
            self.vx = 90.0;
        }
        if self.y > 1100.0 {
            self.vy = -60.0;
        }
        if self.y < 400.0 {
            self.vy = 60.0;
        }
    }
    fn go(&mut self) {
        self.x += self.vx * DT;
        self.y += self.vy * DT;
    }
}
/// The cells of the grid, along one side, that something within reach can be in. None when it's off the map.
fn cells(at: f32, within: f32, end: usize) -> std::ops::Range<usize> {
    let (from, to) = (((at - within) * SIDE) as i32, ((at + within) * SIDE) as i32 + 1);
    from.max(0) as usize..to.clamp(0, end as i32) as usize
}
fn spark(i: i32) -> (f32, f32) {
    ((i / 2) as f32 * 40.0 - 60.0, (i % 2) as f32 * 100.0 - 50.0)
}

fn game_plain(frames: usize, sum: &mut Sum) -> f64 {
    let (mut dice, mut hero) = (Dice::new(), Hero::new());
    let (mut missing, mut score, mut hurt) = (ENEMIES, 0, 0);
    let (mut enemies, mut shots, mut sparks): (Vec<Enemy>, Vec<Shot>, Vec<Shot>) = (vec![], vec![], vec![]);
    let mut grid = vec![vec![]; W * H];
    let t = median(frames, || {
        for _ in 0..missing {
            let (x, y) = dice.place();
            enemies.push(Enemy { x, y, vx: 0.0, vy: 0.0, speed: 60.0, hp: 3.0, target: 0 });
        }
        missing = 0;
        hero.turn();
        grid.iter_mut().for_each(Vec::clear);
        for (i, e) in enemies.iter().enumerate() {
            grid[(e.y * SIDE) as usize * W + (e.x * SIDE) as usize].push(i);
        }
        for i in 0..enemies.len() {
            let (x, y) = (enemies[i].x, enemies[i].y);
            let mut crowd = 0;
            for row in cells(y, 16.0, H) {
                for column in cells(x, 16.0, W) {
                    for &other in &grid[row * W + column] {
                        let (dx, dy) = (enemies[other].x - x, enemies[other].y - y);
                        if dx * dx + dy * dy < 256.0 {
                            crowd += 1;
                        }
                    }
                }
            }
            let e = &mut enemies[i];
            let (dx, dy) = (hero.x - x, hero.y - y);
            let far = (dx * dx + dy * dy).sqrt();
            let speed = e.speed / crowd as f32;
            (e.vx, e.vy) = if far > 4.0 { (dx / far * speed, dy / far * speed) } else { (0.0, 0.0) };
        }
        for _ in 0..100 {
            dice.roll();
            let (vx, vy) = ((dice.sx - 2048) as f32 * 0.125, (dice.sy - 1019) as f32 * 0.25);
            shots.push(Shot { x: hero.x, y: hero.y, vx, vy, damage: 1.0, life: 64 + dice.sx / 64 });
        }
        shots.retain_mut(|s| {
            let mut hit = false;
            for row in cells(s.y, 8.0, H) {
                for column in cells(s.x, 8.0, W) {
                    for &i in &grid[row * W + column] {
                        let e = &mut enemies[i];
                        let (dx, dy) = (e.x - s.x, e.y - s.y);
                        if dx * dx + dy * dy < 64.0 {
                            e.hp -= s.damage;
                            hit = true;
                        }
                    }
                }
            }
            s.life -= 1;
            !hit && s.life > 0
        });
        enemies.retain(|e| {
            let (dx, dy) = (hero.x - e.x, hero.y - e.y);
            let dead = e.hp <= 0.0;
            if dead {
                score += 1;
                for i in 0..8 {
                    let (vx, vy) = spark(i);
                    sparks.push(Shot { x: e.x, y: e.y, vx, vy, damage: 0.0, life: 30 });
                }
            } else if dx * dx + dy * dy < 144.0 {
                hurt += 1;
            } else {
                return true;
            }
            missing += 1;
            false
        });
        sparks.retain_mut(|s| {
            s.life -= 1;
            s.life > 0
        });
        hero.go();
        move_enemies(&mut enemies);
        move_shots(&mut shots);
        move_shots(&mut sparks);
    });
    enemies.iter().for_each(|e| sum.add(&[e.x, e.y, e.vx, e.vy, e.hp]));
    shots.iter().chain(&sparks).for_each(|s| sum.add(&[s.x, s.y, s.vx, s.vy]));
    sum.add(&[score as f32, hurt as f32]);
    t
}

// Squares a little larger than the farthest search, with empty ones around them. So the enemies within 16 are always in
// 3 by 3 squares, and those within 8 in 2 by 2.
const PER: f32 = 1.0 / 16.016;
const ACROSS: usize = 3072 / 16 + 5;
const DOWN: usize = 1536 / 16 + 5;

/// The enemies, kept in the order of the squares they are in, so that a search reads them from one stretch of memory.
struct Sorted {
    /// Where each square's enemies start, one further along: square s starts at first[s - 1].
    first: Vec<u32>,
    square: Vec<u32>,
    /// x, y, hp and speed, and the ones from before they were sorted. All have room to read past the end.
    now: [Vec<f32>; 4],
    old: [Vec<f32>; 4],
    vx: Vec<f32>,
    vy: Vec<f32>,
    crowd: Vec<f32>,
}
impl Sorted {
    fn new() -> Sorted {
        let room = || vec![0.0f32; ENEMIES + 16];
        Sorted {
            first: vec![0; ACROSS * DOWN],
            square: vec![0; ENEMIES],
            now: std::array::from_fn(|_| room()),
            old: std::array::from_fn(|_| room()),
            vx: room(),
            vy: room(),
            crowd: room(),
        }
    }
    fn sort(&mut self) {
        std::mem::swap(&mut self.now, &mut self.old);
        self.first.fill(0);
        let [xs, ys, hps, speeds] = self.old.each_ref().map(|column| &column[..ENEMIES]);
        for i in 0..ENEMIES {
            let at = (ys[i] * PER + 2.0) as i32 * ACROSS as i32 + (xs[i] * PER + 2.0) as i32;
            self.square[i] = at as u32;
            self.first[at as usize] += 1;
        }
        let mut n = 0;
        for first in &mut self.first {
            n += std::mem::replace(first, n);
        }
        let [x, y, hp, speed] = self.now.each_mut().map(|column| &mut column[..ENEMIES]);
        for i in 0..ENEMIES {
            let first = &mut self.first[self.square[i] as usize];
            let at = *first as usize;
            *first += 1;
            (x[at], y[at], hp[at], speed[at]) = (xs[i], ys[i], hps[i], speeds[i]);
        }
    }
    /// Calls `found` with a place and a mask, for the four from there on that are within reach.
    #[inline(always)]
    fn near<const SPAN: usize>(first: &[u32], xs: &[f32], ys: &[f32], at: (f32, f32), within: f32, mut found: impl FnMut(usize, __m128)) {
        let corner = |v: f32, end: usize| (((v - within * 1.0001) * PER + 2.0) as i32).clamp(1, (end - SPAN) as i32) as usize;
        let (column, row) = (corner(at.0, ACROSS), corner(at.1, DOWN));
        let mut look = |at_: usize, left: usize| {
            // Leaves out those after the last one of a line.
            const LEFT: [i32; 8] = [-1, -1, -1, -1, 0, 0, 0, 0];
            unsafe {
                // `sort` leaves room for this after the last enemy.
                let dx = _mm_sub_ps(_mm_loadu_ps(xs.as_ptr().add(at_)), _mm_set1_ps(at.0));
                let dy = _mm_sub_ps(_mm_loadu_ps(ys.as_ptr().add(at_)), _mm_set1_ps(at.1));
                let far = _mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy));
                let real = _mm_loadu_ps(LEFT.as_ptr().add(4 - left.min(4)).cast());
                found(at_, _mm_and_ps(_mm_cmplt_ps(far, _mm_set1_ps(within * within)), real));
            }
        };
        for line in row..row + SPAN {
            let s = line * ACROSS + column;
            let (from, to) = unsafe { (*first.get_unchecked(s - 1) as usize, *first.get_unchecked(s + SPAN - 1) as usize) };
            // Always eight, without asking how many there are, because a wrong guess of the processor costs more.
            look(from, to - from);
            look(from + 4, (to - from).saturating_sub(4));
            let mut i = from + 8;
            while i < to {
                look(i, to - i);
                i += 4;
            }
        }
    }
    fn count_crowds(&mut self) {
        let (x, y) = (&self.now[0][..], &self.now[1][..]);
        for i in 0..ENEMIES {
            unsafe {
                let mut n = _mm_setzero_si128();
                Sorted::near::<3>(&self.first, x, y, (x[i], y[i]), 16.0, |_, close| n = _mm_sub_epi32(n, _mm_castps_si128(close)));
                n = _mm_add_epi32(n, _mm_shuffle_epi32::<14>(n));
                self.crowd[i] = _mm_cvtsi128_si32(_mm_add_epi32(n, _mm_shuffle_epi32::<1>(n))) as f32;
            }
        }
    }
}
/// Things that fly in a line until their time is up.
#[derive(Default)]
struct Flying {
    c: Columns,
    life: Vec<i32>,
}
impl Flying {
    fn push(&mut self, x: f32, y: f32, (vx, vy): (f32, f32), life: i32) {
        self.c.push(x, y, vx, vy);
        self.life.push(life);
    }
    fn age(&mut self, mut keep: impl FnMut(f32, f32) -> bool) {
        let mut i = 0;
        while i < self.life.len() {
            self.life[i] -= 1;
            if keep(self.c.x[i], self.c.y[i]) && self.life[i] > 0 {
                i += 1;
                continue;
            }
            self.c.remove(i);
            self.life.swap_remove(i);
        }
    }
}
impl Columns {
    fn remove(&mut self, i: usize) {
        self.x.swap_remove(i);
        self.y.swap_remove(i);
        self.vx.swap_remove(i);
        self.vy.swap_remove(i);
    }
}

fn game_tuned(frames: usize, sum: &mut Sum) -> f64 {
    let (mut dice, mut hero) = (Dice::new(), Hero::new());
    let (mut missing, mut score, mut hurt) = (ENEMIES, 0, 0);
    let mut e = Sorted::new();
    let mut dead = vec![];
    let (mut shots, mut sparks) = (Flying::default(), Flying::default());
    let t = median(frames, || {
        for i in ENEMIES - missing..ENEMIES {
            let (x, y) = dice.place();
            for (column, value) in e.now.iter_mut().zip([x, y, 3.0, 60.0]) {
                column[i] = value;
            }
        }
        hero.turn();
        e.sort();
        e.count_crowds();
        let [x, y, hp, speed] = &mut e.now;
        let (px, py) = unsafe { (_mm_set1_ps(hero.x), _mm_set1_ps(hero.y)) };
        for i in (0..ENEMIES).step_by(4) {
            unsafe {
                let (dx, dy) = (_mm_sub_ps(px, load(x, i)), _mm_sub_ps(py, load(y, i)));
                let far = _mm_sqrt_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)));
                let pace = _mm_div_ps(load(speed, i), load(&e.crowd, i));
                let moves = _mm_cmpgt_ps(far, _mm_set1_ps(4.0));
                let v = |d| _mm_and_ps(moves, _mm_mul_ps(_mm_div_ps(d, far), pace));
                _mm_storeu_ps(e.vx[i..i + 4].as_mut_ptr(), v(dx));
                _mm_storeu_ps(e.vy[i..i + 4].as_mut_ptr(), v(dy));
            }
        }
        for _ in 0..100 {
            dice.roll();
            let v = ((dice.sx - 2048) as f32 * 0.125, (dice.sy - 1019) as f32 * 0.25);
            shots.push(hero.x, hero.y, v, 64 + dice.sx / 64);
        }
        shots.age(|sx, sy| {
            let mut hit = false;
            Sorted::near::<2>(&e.first, x, y, (sx, sy), 8.0, |at, close| {
                let mut bits = unsafe { _mm_movemask_ps(close) } as u32;
                while bits != 0 {
                    hp[at + bits.trailing_zeros() as usize] -= 1.0;
                    hit = true;
                    bits &= bits - 1;
                }
            });
            !hit
        });
        for i in (0..ENEMIES).step_by(4) {
            let mut bits = unsafe {
                let (dx, dy) = (_mm_sub_ps(px, load(x, i)), _mm_sub_ps(py, load(y, i)));
                let far = _mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy));
                let shot = _mm_cmple_ps(load(hp, i), _mm_setzero_ps());
                _mm_movemask_ps(_mm_or_ps(shot, _mm_cmplt_ps(far, _mm_set1_ps(144.0)))) as u32
            };
            while bits != 0 {
                dead.push(i + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
        missing = dead.len();
        // From the end, so that the enemy that takes the place of a dead one is alive.
        for (gone, i) in dead.drain(..).rev().enumerate() {
            if hp[i] <= 0.0 {
                score += 1;
                (0..8).for_each(|k| sparks.push(x[i], y[i], spark(k), 30));
            } else {
                hurt += 1;
            }
            for column in [&mut *x, &mut *y, &mut *hp, &mut *speed, &mut e.vx, &mut e.vy] {
                column[i] = column[ENEMIES - 1 - gone];
            }
        }
        sparks.age(|_, _| true);
        hero.go();
        for (at, v) in [(x, &e.vx), (y, &e.vy)] {
            at[..ENEMIES - missing].iter_mut().zip(v).for_each(|(at, v)| *at += v * DT);
        }
        shots.c.go();
        sparks.c.go();
    });
    let [x, y, hp, _] = &e.now;
    (0..ENEMIES - missing).for_each(|i| sum.add(&[x[i], y[i], e.vx[i], e.vy[i], hp[i]]));
    shots.c.sum(sum);
    sparks.c.sum(sum);
    sum.add(&[score as f32, hurt as f32]);
    t
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut sum = Sum::default();
    let (run, frames): (fn(usize, &mut Sum) -> f64, usize) = match (args[1].as_str(), args[2].as_str()) {
        ("chase", "plain") => (chase_plain, 600),
        ("chase", "tuned") => (chase_tuned, 600),
        ("follow", "plain") => (follow_plain, 600),
        ("follow", "tuned") => (follow_tuned, 600),
        ("hits", "plain") => (hits_plain, 120),
        ("hits", "tuned") => (hits_tuned, 120),
        ("spray", "plain") => (spray_plain, 600),
        ("spray", "tuned") => (spray_tuned, 600),
        ("game", "plain") => (game_plain, 600),
        ("game", "tuned") => (game_tuned, 600),
        _ => std::process::exit(2),
    };
    let t = run(frames, &mut sum);
    println!("{t:.6} {:08x} {:.3}", sum.hash, sum.total);
}
