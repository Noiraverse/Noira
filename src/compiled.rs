// Made by `noira build` from a Noira file. Change that file and build again; changes here are lost.
//
// The first part is the same for every game. What the rules became is below it.

use crate::lanes::{F, M};
use crate::shared::*;
use std::collections::HashSet;
use std::rc::Rc;

type Text = Rc<str>;
type Color = [u8; 4];
type List<T> = Rc<Vec<T>>;

/// An entity: its row + 1 in the low half, and how often that row was used before in the high half.
#[derive(Clone, Copy, PartialEq)]
pub struct Thing(u64);
impl Thing {
    /// Far past the last row for an empty target.
    #[inline(always)]
    fn row(self) -> usize {
        (self.0 as u32).wrapping_sub(1) as usize
    }
}

/// What counts as true, and which items of a list are still in the game.
trait Here {
    fn here(&self, _: &World) -> bool {
        true
    }
}
impl Here for f32 {}
impl Here for Text {}
impl Here for Color {}
impl<T> Here for List<T> {}
impl Here for Thing {
    fn here(&self, w: &World) -> bool {
        w.ids.get(self.row()) == Some(&self.0)
    }
}
trait Truth {
    fn truth(&self, w: &World) -> bool;
}
impl Truth for bool {
    fn truth(&self, _: &World) -> bool {
        *self
    }
}
impl Here for bool {}
impl Truth for Thing {
    fn truth(&self, w: &World) -> bool {
        self.here(w)
    }
}

const POSITION: usize = 0;
const VELOCITY: usize = 1;
const SPRITE: usize = 2;
const TEXT: usize = 3;
const COUNTER: usize = 4;
const AGAIN: usize = 5;
const MOVE: usize = 6;
const CLAMP: usize = 7;

const fn pos(line: usize, col: usize) -> Pos {
    Pos { line, col }
}
fn new_list<T>(items: Vec<T>) -> List<T> {
    Rc::new(items)
}
fn living<T: Here + Clone>(w: &World, items: &List<T>) -> Vec<T> {
    items.iter().filter(|i| i.here(w)).cloned().collect()
}
fn all_whole(n: F, of: M) -> bool {
    of.but(n.round().and(F::all(0.0).le(n)).and(n.le(F::all(MAX_WHOLE)))).none()
}
/// The rows of the targets in four rows, and which of them are still in the game. The row of one that isn't is 0.
#[inline(always)]
fn targets(ids: &[u64], column: &[u64], row: usize) -> ([usize; 4], M) {
    let four = &column[row..row + 4];
    let rows = [four[0], four[1], four[2], four[3]].map(|id| (Thing(id).row(), id));
    let here = rows.map(|(row, id)| ids.get(row) == Some(&id));
    (rows.map(|(row, _)| if row < ids.len() { row } else { 0 }), M::new(here))
}

/// Where things are, so that a search looks only at the squares around it.
#[derive(Default)]
struct Grid {
    /// The `World::moves` it was last searched at, how often, how often at the one before, and the one the
    /// squares are right for.
    asked: u64,
    times: u32,
    before: u32,
    built: u64,
    left: f64,
    top: f64,
    /// Squares per unit.
    scale: f64,
    wide: usize,
    high: usize,
    /// Where each square's rows start in `rows`.
    first: Vec<u32>,
    rows: Vec<u32>,
    /// While it is built: each row and its square.
    found: Vec<(u32, u32)>,
    /// Lists that are free to use again.
    spare: Vec<Vec<u32>>,
}
/// Building a grid costs about as much as this many searches without one.
const WORTH_A_GRID: u32 = 4;

impl Grid {
    fn build(&mut self, within: f32, has: &[bool], placed: &[bool], xs: &[f32], ys: &[f32]) {
        let (has, placed, ys) = (&has[..xs.len()], &placed[..xs.len()], &ys[..xs.len()]);
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        self.found.clear();
        for row in 0..xs.len() {
            let (x, y) = (xs[row], ys[row]);
            // A thing that is nowhere, or infinitely far away, is near nothing.
            if has[row] && placed[row] && x.is_finite() && y.is_finite() {
                (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
                self.found.push((row as u32, 0));
            }
        }
        self.first.clear();
        self.rows.clear();
        let count = self.found.len();
        if count == 0 {
            (self.wide, self.high) = (0, 0);
            return;
        }
        // Never many more squares than things.
        (self.left, self.top) = (f64::from(left), f64::from(top));
        let (width, height) = (f64::from(right) - self.left, f64::from(bottom) - self.top);
        let least = (width * height / count as f64).sqrt().max(width.max(height) / count as f64);
        self.scale = 1.0 / least.max(f64::from(within.abs()).min(1e30) * 2.0).max(1e-30);
        self.wide = (width * self.scale) as usize + 1;
        self.high = (height * self.scale) as usize + 1;
        self.first.resize(self.wide * self.high + 1, 0);
        self.rows.resize(count, 0);
        for (row, square) in &mut self.found {
            let across = ((f64::from(xs[*row as usize]) - self.left) * self.scale) as usize;
            let down = ((f64::from(ys[*row as usize]) - self.top) * self.scale) as usize;
            *square = (down * self.wide + across) as u32;
            self.first[*square as usize] += 1;
        }
        let mut total = 0;
        for first in &mut self.first {
            total += *first;
            *first = total;
        }
        for (row, square) in self.found.iter().rev() {
            let first = &mut self.first[*square as usize];
            *first -= 1;
            self.rows[*first as usize] = *row;
        }
    }
}

impl World {
    /// The rows with a component that are nearer to a place than `within`, in order.
    fn near(&mut self, component: usize, x: f32, y: f32, within: f32) -> Vec<u32> {
        let rows = self.ids.len();
        let limit = within * within;
        let mut found = self.grids[0].spare.pop().unwrap_or_default();
        found.clear();
        let grid = &mut self.grids[component];
        if grid.asked != self.moves {
            (grid.asked, grid.before, grid.times) = (self.moves, grid.times, 0);
        }
        grid.times += 1;
        let (has, placed) = (&self.has[component], &self.has[POSITION]);
        if rows >= 64 && grid.times.max(grid.before) > WORTH_A_GRID && grid.built != self.moves {
            grid.build(within, has, placed, &self.c0_x, &self.c0_y);
            grid.built = self.moves;
        }
        let is_near = |row: usize| {
            let (dx, dy) = (self.c0_x[row] - x, self.c0_y[row] - y);
            dx * dx + dy * dy < limit
        };
        if grid.built == self.moves {
            // A little wider, because the distance is rounded.
            let reach = f64::from(within.abs()) * 1.00001 + 1e-18;
            let squares = |at: f32, start: f64, count: usize| {
                let square = |at: f64| (at - start) * grid.scale;
                let (from, to) = (square(f64::from(at) - reach).max(0.0), square(f64::from(at) + reach));
                // Nothing when it is all to one side, or not a number.
                if to >= 0.0 && from < count as f64 { from as usize..(to as usize).min(count - 1) + 1 } else { 0..0 }
            };
            let across = squares(x, grid.left, grid.wide);
            for down in squares(y, grid.top, grid.high) {
                let line = down * grid.wide;
                let some = grid.first[line + across.start] as usize..grid.first[line + across.end] as usize;
                let close = |row: &u32| has[*row as usize] && is_near(*row as usize);
                found.extend(grid.rows[some].iter().copied().filter(close));
            }
            found.sort_unstable();
            return found;
        }
        let (xs, ys, limits) = (F::all(x), F::all(y), F::all(limit));
        for start in (0..rows).step_by(4) {
            if start + 4 <= rows {
                let (dx, dy) = (F::load(&self.c0_x, start) - xs, F::load(&self.c0_y, start) - ys);
                let mut near = (dx * dx + dy * dy).lt(limits).bits();
                while near != 0 {
                    let row = start + near.trailing_zeros() as usize;
                    if has[row] && placed[row] {
                        found.push(row as u32);
                    }
                    near &= near - 1;
                }
            } else {
                found.extend((start..rows).filter(|r| has[*r] && placed[*r] && is_near(*r)).map(|r| r as u32));
            }
        }
        found
    }

    fn all(&self, component: usize) -> List<Thing> {
        let rows = (0..self.ids.len()).filter(|row| self.has[component][*row]);
        Rc::new(rows.map(|row| Thing(self.ids[row])).collect())
    }
    /// The row of a thing that must have a component.
    #[inline(always)]
    fn at(&self, pos: Pos, thing: Thing, component: usize) -> Result<usize, Error> {
        let row = thing.row();
        if self.ids.get(row) == Some(&thing.0) && self.has[component][row] {
            return Ok(row);
        }
        Err(self.missing(pos, thing, component))
    }
    #[cold]
    fn missing(&self, pos: Pos, thing: Thing, component: usize) -> Error {
        let name = SCENE.get((thing.0 as usize).wrapping_sub(1)).copied();
        missing(pos, name, thing.here(self), COMPONENTS[component])
    }
    fn destroy(&mut self, thing: Thing) {
        if thing.here(self) {
            // Nothing refers to the entity that comes here next yet.
            self.ids[thing.row()] += 1 << 32;
            self.free.push(thing.row() as u32);
            for component in (0..COMPONENTS.len()).filter(|c| USED[*c]) {
                self.has[component][thing.row()] = false;
            }
        }
    }

    fn overlap(&self, pos: Pos, a: Thing, b: Thing) -> Result<bool, Error> {
        let shape = |thing| -> Result<[f32; 4], Error> {
            let (p, s) = (self.at(pos, thing, POSITION)?, self.at(pos, thing, SPRITE)?);
            Ok([self.c0_x[p], self.c0_y[p], self.c2_w[s], self.c2_h[s]])
        };
        Ok(overlap(shape(a)?, shape(b)?))
    }
    fn write(&mut self, row: usize, text: Text) {
        if self.has[TEXT][row] {
            self.c3_text[row] = text;
        }
    }
    fn show(&mut self, pos: Pos, thing: Thing, text: Text) -> Result<(), Error> {
        let row = self.at(pos, thing, TEXT)?;
        self.write(row, text);
        Ok(())
    }
    fn stop(&mut self, pos: Pos, thing: Thing, text: Text) -> Result<(), Error> {
        self.show(pos, thing, text)?;
        self.c1_x.fill(0.0);
        self.c1_y.fill(0.0);
        Ok(())
    }
    fn add(&mut self, pos: Pos, thing: Thing, n: f32) -> Result<f32, Error> {
        let row = self.at(pos, thing, COUNTER)?;
        self.set(pos, thing, self.c4_value[row] + n)
    }
    fn set(&mut self, pos: Pos, thing: Thing, to: f32) -> Result<f32, Error> {
        let row = self.at(pos, thing, COUNTER)?;
        let (to, ended) = counter(self.c4_value[row], to, self.c4_end_at[row]);
        self.c4_value[row] = to;
        let text = if ended { self.c4_end_text[row].clone() } else { format!("{}{to}", self.c4_label[row]).into() };
        self.write(row, text);
        Ok(to)
    }
    fn play_again(&mut self) -> bool {
        let Some(row) = self.has[AGAIN].iter().position(|has| *has) else { return false };
        let pressed = self.c5_action[row].split_whitespace().any(|a| self.pressed.contains(a));
        let (ticks, asked) = again(self.c5_ticks[row], self.c5_wait[row], pressed);
        self.c5_ticks[row] = ticks;
        let text = if ticks >= self.c5_wait[row] { self.c5_text[row].clone() } else { "".into() };
        self.write(row, text);
        asked
    }

    /// Steers what has a `Move`, by the actions that are held.
    fn steer(&mut self) {
        let rows = if USED[MOVE] { self.ids.len() } else { 0 };
        for row in 0..rows {
            if self.has[MOVE][row] {
                let push = |action: &Text| f32::from(u8::from(self.held.contains(&**action)));
                let (x, y) = (
                    push(&self.c6_right[row]) - push(&self.c6_left[row]),
                    push(&self.c6_down[row]) - push(&self.c6_up[row]),
                );
                self.has[VELOCITY][row] = true;
                self.c1_x[row] = x * self.c6_speed[row];
                self.c1_y[row] = y * self.c6_speed[row];
            }
        }
    }
    /// Slows down what would leave its `Clamp`, then moves everything.
    fn motion(&mut self) {
        self.moves += 1;
        let (rows, dt) = (self.ids.len(), F::all(DT));
        for start in (0..rows).step_by(4) {
            if start + 4 <= rows && (!USED[CLAMP] || M::load(&self.has[CLAMP], start).none()) {
                let moving = M::load(&self.has[POSITION], start).and(M::load(&self.has[VELOCITY], start));
                let (x, y) = (F::load(&self.c0_x, start), F::load(&self.c0_y, start));
                let (vx, vy) = (F::load(&self.c1_x, start), F::load(&self.c1_y, start));
                moving.pick(x + vx * dt, x).store(&mut self.c0_x, start);
                moving.pick(y + vy * dt, y).store(&mut self.c0_y, start);
            } else {
                self.move_rows(start..rows.min(start + 4));
            }
        }
    }
    fn move_rows(&mut self, rows: std::ops::Range<usize>) {
        for row in rows {
            if self.has[POSITION][row] && self.has[VELOCITY][row] {
                if self.has[CLAMP][row] {
                    self.c1_x[row] = clamp(self.c0_x[row], self.c1_x[row], self.c7_min_x[row], self.c7_max_x[row]);
                    self.c1_y[row] = clamp(self.c0_y[row], self.c1_y[row], self.c7_min_y[row], self.c7_max_y[row]);
                }
                self.c0_x[row] += self.c1_x[row] * DT;
                self.c0_y[row] += self.c1_y[row] * DT;
            }
        }
    }
}

impl Play for World {
    fn step(&mut self, input: &[&str]) -> Result<(), Error> {
        self.pressed.clear();
        for action in input {
            if let Some(name) = action.strip_suffix(":up") {
                self.held.remove(name);
            } else {
                self.held.insert(action.to_string());
                self.pressed.insert(action.to_string());
            }
        }
        if self.frame == 0 {
            on_start(self)?;
        }
        self.steer();
        on_tick(self)?;
        self.motion();
        on_late(self)?;
        self.frame += 1;
        Ok(())
    }
    fn hash(&self) -> u64 {
        let mut hash = Hash::new(self.frame, &self.random, &self.free);
        for row in 0..self.ids.len() {
            hash.number((self.ids[row] >> 32) as u32);
            self.hash_row(row, &mut hash);
        }
        hash.0
    }
    fn texts(&self) -> Vec<(&str, &str)> {
        let shown = SCENE.iter().enumerate().filter(|(row, _)| self.ids[*row] >> 32 == 0 && self.has[TEXT][*row]);
        shown.map(|(row, name)| (*name, &*self.c3_text[row])).collect()
    }
}

/// All of a compiled game's `main`.
pub fn main_of_game(file: &str) -> u8 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let options = read_options(&args).filter(|o| o.0.is_none() && (o.1.is_some() || o.2.is_some()));
    let Some((_, frames, replay)) = options else {
        eprintln!("This game has no window yet. Play it with `--frames N` or `--replay FILE`.");
        return 2;
    };
    let replay = match load_replay(replay) {
        Ok(replay) => replay,
        Err(code) => return code,
    };
    let mut game = World::new(replay.as_ref().map_or(SEED, |r| r.seed));
    let frames = frames.or(replay.as_ref().map(|r| r.frames)).unwrap_or(0);
    play(&mut game, file, frames, replay.as_ref())
}

// The game itself.

