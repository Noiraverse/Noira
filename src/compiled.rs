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

/// An entity: its number, and its row in the columns. A row stays the same until the frame ends.
#[derive(Clone, Copy)]
pub struct Thing {
    id: u32,
    row: usize,
}
impl PartialEq for Thing {
    fn eq(&self, other: &Thing) -> bool {
        self.id == other.id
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
        w.dead.get(self.row) == Some(&false)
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
fn keep<T>(column: &mut Vec<T>, dead: &[bool]) {
    let mut row = 0;
    column.retain(|_| {
        row += 1;
        !dead[row - 1]
    });
}

fn all_whole(n: F, of: M) -> bool {
    of.but(M::new(n.get().map(is_whole_field))).none()
}
/// The rows of the targets in four rows, and which of them are still in the game. The row of one that isn't is 0.
#[inline(always)]
fn targets(ids: Ids, dead: Option<&[bool]>, column: &[u32], row: usize) -> ([usize; 4], M) {
    let four = &column[row..row + 4];
    let rows = [four[0], four[1], four[2], four[3]].map(|id| ids.row(id));
    let here = rows.map(|row| row != usize::MAX && dead.is_none_or(|dead| !dead[row]));
    (rows.map(|row| if row == usize::MAX { 0 } else { row }), M::new(here))
}

/// The entities' numbers, to find their rows by.
#[derive(Clone, Copy)]
struct Ids<'a> {
    ids: &'a [u32],
    /// The first number, when none is missing after it.
    first: Option<u32>,
}
impl Ids<'_> {
    #[inline(always)]
    fn new(ids: &[u32]) -> Ids<'_> {
        // Numbers only go up. So when the first and the last fit the count, there are no gaps.
        let whole = |(first, last): (&u32, &u32)| ((last - first) as usize + 1 == ids.len()).then_some(*first);
        Ids { ids, first: ids.first().zip(ids.last()).and_then(whole) }
    }
    // shortcut: once things are destroyed, this searches for the row; keep a table of rows if that shows up in a game.
    #[inline(always)]
    fn row(self, id: u32) -> usize {
        match self.first {
            Some(first) => {
                let row = id.wrapping_sub(first) as usize;
                if row < self.ids.len() { row } else { usize::MAX }
            }
            None => self.ids.binary_search(&id).unwrap_or(usize::MAX),
        }
    }
}

/// Where things are, so that a search looks only at the squares around it.
#[derive(Default)]
struct Grid {
    /// The `World::moves` it was last searched at, how often, and the one the squares are right for.
    asked: u64,
    times: u32,
    built: u64,
    left: f64,
    top: f64,
    side: f64,
    wide: usize,
    high: usize,
    /// Where each square's rows start in `rows`.
    first: Vec<u32>,
    rows: Vec<u32>,
    /// Lists that are free to use again.
    spare: Vec<Vec<u32>>,
}
/// Building a grid costs about as much as this many searches without one.
const WORTH_A_GRID: u32 = 4;

impl Grid {
    fn build(&mut self, within: f32, has: &[bool], placed: &[bool], xs: &[f32], ys: &[f32]) {
        // A thing that is nowhere, or infinitely far away, is near nothing.
        let fits = |row: &usize| has[*row] && placed[*row] && xs[*row].is_finite() && ys[*row].is_finite();
        let (mut left, mut top, mut right, mut bottom) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut count = 0usize;
        for row in (0..xs.len()).filter(fits) {
            let (x, y) = (f64::from(xs[row]), f64::from(ys[row]));
            (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
            count += 1;
        }
        self.first.clear();
        self.rows.clear();
        if count == 0 {
            (self.wide, self.high) = (0, 0);
            return;
        }
        // Never many more squares than things.
        let (width, height) = (right - left, bottom - top);
        let least = (width * height / count as f64).sqrt().max(width.max(height) / count as f64);
        self.side = least.max(f64::from(within.abs()).min(1e30) * 2.0).max(1e-30);
        (self.left, self.top) = (left, top);
        self.wide = (width / self.side) as usize + 1;
        self.high = (height / self.side) as usize + 1;
        self.first.resize(self.wide * self.high + 1, 0);
        self.rows.resize(count, 0);
        let (wide, side) = (self.wide, self.side);
        let square = |row: usize| {
            let across = ((f64::from(xs[row]) - left) / side) as usize;
            ((f64::from(ys[row]) - top) / side) as usize * wide + across
        };
        (0..xs.len()).filter(fits).for_each(|row| self.first[square(row)] += 1);
        let mut total = 0;
        for first in &mut self.first {
            total += *first;
            *first = total;
        }
        for row in (0..xs.len()).rev().filter(fits) {
            let first = &mut self.first[square(row)];
            *first -= 1;
            self.rows[*first as usize] = row as u32;
        }
    }
}

impl World {
    /// The rows below `rows` with a component that are nearer to a place than `within`, in order.
    fn near(&mut self, component: usize, rows: usize, x: f32, y: f32, within: f32) -> Vec<u32> {
        let limit = within * within;
        let mut found = self.grids[0].spare.pop().unwrap_or_default();
        found.clear();
        let grid = &mut self.grids[component];
        if grid.asked != self.moves {
            (grid.asked, grid.times) = (self.moves, 0);
        }
        grid.times += 1;
        let (has, placed) = (&self.has[component], &self.has[POSITION]);
        if rows >= 64 && grid.times > WORTH_A_GRID && grid.built != self.moves {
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
                let square = |at: f64| ((at - start) / grid.side).floor();
                let (from, to) = (square(f64::from(at) - reach).max(0.0), square(f64::from(at) + reach));
                // Nothing when it is all to one side, or not a number.
                if to >= 0.0 && from < count as f64 { from as usize..(to as usize).min(count - 1) + 1 } else { 0..0 }
            };
            let across = squares(x, grid.left, grid.wide);
            for down in squares(y, grid.top, grid.high) {
                let line = down * grid.wide;
                let some = grid.first[line + across.start] as usize..grid.first[line + across.end] as usize;
                let close = |row: &u32| (*row as usize) < rows && has[*row as usize] && is_near(*row as usize);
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

    #[inline(always)]
    fn thing(&self, id: u32) -> Thing {
        Thing { id, row: Ids::new(&self.ids).row(id) }
    }
    fn all(&self, component: usize) -> List<Thing> {
        let rows = (0..self.ids.len()).filter(|row| self.has[component][*row]);
        Rc::new(rows.map(|row| Thing { id: self.ids[row], row }).collect())
    }
    /// The row of a thing that must have a component.
    #[inline(always)]
    fn at(&self, pos: Pos, thing: Thing, component: usize) -> Result<usize, Error> {
        if self.has[component].get(thing.row) == Some(&true) {
            return Ok(thing.row);
        }
        Err(self.missing(pos, thing, component))
    }
    #[cold]
    fn missing(&self, pos: Pos, thing: Thing, component: usize) -> Error {
        let name = SCENE.get((thing.id as usize).wrapping_sub(1)).copied();
        missing(pos, name, thing.here(self), COMPONENTS[component])
    }
    fn destroy(&mut self, thing: Thing) {
        if thing.here(self) {
            self.dead[thing.row] = true;
            self.dying = true;
            self.has.iter_mut().for_each(|has| has[thing.row] = false);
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
        for row in 0..self.ids.len() {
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
            if start + 4 <= rows && M::load(&self.has[CLAMP], start).none() {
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
        if self.dying {
            self.compact();
        }
        Ok(())
    }
    fn hash(&self) -> u64 {
        let mut hash = Hash::new(self.frame, &self.random, self.next);
        for row in 0..self.ids.len() {
            hash.number(self.ids[row]);
            self.hash_row(row, &mut hash);
        }
        hash.0
    }
    fn texts(&self) -> Vec<(&str, &str)> {
        let shown = (1..).zip(SCENE).map(|(id, name)| (name, self.thing(id)));
        shown
            .filter(|(_, t)| self.has[TEXT].get(t.row) == Some(&true))
            .map(|(name, t)| (*name, &*self.c3_text[t.row]))
            .collect()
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

