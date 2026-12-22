// The first part is the same for every game. What the rules became is below it.

use super::lanes::{F, LANES, M, lane_bits};
use super::shared::*;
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

const fn pos(line: usize, col: usize) -> Pos {
    Pos { line, col }
}
/// Whether a row has a component, by the bits of that component.
#[inline(always)]
fn bit(has: &[u64], row: usize) -> bool {
    has[row / 64] >> (row % 64) & 1 == 1
}
fn mark(has: &mut [u64], row: usize) {
    has[row / 64] |= 1 << (row % 64);
}
fn new_list<T>(items: Vec<T>) -> List<T> {
    Rc::new(items)
}
fn living<T: Here + Clone>(w: &World, items: &List<T>) -> Vec<T> {
    items.iter().filter(|i| i.here(w)).cloned().collect()
}
/// The same as adding `step` to `sum` `times` times.
fn add_times(mut sum: f32, step: f32, times: f32) -> f32 {
    // Whole numbers this small are exact, so one step gives the same as many.
    if sum.fract() == 0.0 && sum.abs() + step.abs() * times <= MAX_WHOLE {
        // `-0 + 0` would be `0`.
        return if times == 0.0 { sum } else { sum + step * times };
    }
    for _ in 0..times as u32 {
        sum += step;
    }
    sum
}
/// Where `add_times` can do it in one step.
fn small(sum: F, step: F, times: F) -> M {
    sum.round().and((sum.abs() + step.abs() * times).le(F::all(MAX_WHOLE)))
}
fn all_whole(n: F, of: M) -> bool {
    of.but(n.round().and(F::all(0.0).le(n)).and(n.le(F::all(MAX_WHOLE)))).none()
}
/// The rows of the targets in the next rows, and which of them are still in the game. The row of one that isn't is 0.
#[inline(always)]
fn targets(ids: &[u64], column: &[u64], row: usize) -> ([usize; LANES], M) {
    let targets: [u64; LANES] = *column[row..].first_chunk().expect("the loop stops in time");
    let rows = targets.map(|id| (Thing(id).row(), id));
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
    /// Where those are. One that moved or vanished since is at NaN, which is near nothing. A few more NaNs follow.
    xs: Vec<f32>,
    ys: Vec<f32>,
    /// Where each row is in `rows`, or past the end.
    place: Vec<u32>,
    /// While it is built: each row and its square.
    found: Vec<(u32, u32)>,
    /// Lists that are free to use again.
    spare: Vec<Vec<u32>>,
}
/// Building a grid costs about as much as this many searches without one.
const WORTH_A_GRID: u32 = 4;

impl Grid {
    /// `place` says where a row is.
    #[inline(always)]
    fn build(&mut self, within: f32, rows: usize, has: &[u64], placed: &[u64], place: impl Fn(usize) -> (f32, f32)) {
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        self.found.resize(rows, (0, 0));
        let mut count = 0;
        for row in 0..rows {
            let (x, y) = place(row);
            // A thing that is nowhere, or infinitely far away, is near nothing. No `if`, because what is in the
            // rows is often mixed, and then the processor can't guess the way it goes.
            let real = bit(has, row) & bit(placed, row) & x.is_finite() & y.is_finite();
            self.found[count] = (row as u32, 0);
            count += usize::from(real);
            (left, right) = (if real { left.min(x) } else { left }, if real { right.max(x) } else { right });
            (top, bottom) = (if real { top.min(y) } else { top }, if real { bottom.max(y) } else { bottom });
        }
        self.found.truncate(count);
        self.first.clear();
        self.rows.clear();
        self.place.clear();
        self.place.resize(rows, u32::MAX);
        for places in [&mut self.xs, &mut self.ys] {
            places.clear();
            places.resize(count + LANES, f32::NAN);
        }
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
            let (x, y) = place(*row as usize);
            let across = ((f64::from(x) - self.left) * self.scale) as i32 as usize;
            let down = ((f64::from(y) - self.top) * self.scale) as i32 as usize;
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
            let (at, row) = (*first as usize, *row as usize);
            self.rows[at] = row as u32;
            (self.xs[at], self.ys[at]) = place(row);
            self.place[row] = at as u32;
        }
    }
    /// For what is no longer where it was.
    fn forget(&mut self, row: usize) {
        if let Some(x) = self.place.get(row).and_then(|at| self.xs.get_mut(*at as usize)) {
            *x = f32::NAN;
        }
    }
    /// Gives a place in `rows` and which of those from there on are near, one bit each.
    #[inline(always)]
    fn search(&self, x: f32, y: f32, within: f32, mut near: impl FnMut(usize, i32)) {
        if self.rows.is_empty() {
            return;
        }
        // A little wider, because the distance is rounded.
        let reach = f64::from(within.abs()) * 1.00001 + 1e-18;
        // The first and the last square. The last is before the first when it is all to one side, or not a number.
        let squares = |at: f32, start: f64, count: usize| {
            let square = |at: f64| (at - start) * self.scale;
            let (from, to) = (square(f64::from(at) - reach), square(f64::from(at) + reach));
            if to >= 0.0 && from < count as f64 { (from.max(0.0) as i32, (to as i32).min(count as i32 - 1)) } else { (0, -1) }
        };
        let ((left, right), (top, bottom)) = (squares(x, self.left, self.wide), squares(y, self.top, self.high));
        if right < left || bottom < top {
            return;
        }
        let (xs, ys, limit) = (F::all(x), F::all(y), F::all(within * within));
        for down in top..=bottom {
            let line = down as usize * self.wide;
            let to = self.first[line + right as usize + 1] as usize;
            for at in (self.first[line + left as usize] as usize..to).step_by(LANES) {
                let (dx, dy) = (F::load(&self.xs, at) - xs, F::load(&self.ys, at) - ys);
                near(at, (dx * dx + dy * dy).lt(limit).bits() & ((1 << (to - at).min(LANES)) - 1));
            }
        }
    }
}

impl World {
    /// Gets a grid ready for this many searches, when it is worth it.
    fn has_grid(&mut self, component: usize, within: f32, searches: u32) -> bool {
        let rows = self.ids.len();
        if self.grids[component].built == self.moves {
            // Checking what changed costs more and more. At some point a new grid is cheaper.
            self.checked += self.changed.len();
            if self.checked > rows * 2 {
                self.all_moved();
            }
        }
        let grid = &mut self.grids[component];
        if grid.asked != self.moves {
            (grid.asked, grid.before, grid.times) = (self.moves, grid.times, 0);
        }
        grid.times = grid.times.saturating_add(searches);
        if rows >= 64 && grid.times.max(grid.before) > WORTH_A_GRID && grid.built != self.moves {
            if !self.changed.is_empty() {
                // A new grid has these in the right squares. Any other grid has to be built again too, but only once.
                self.all_moved();
            }
            let mut grid = std::mem::take(&mut self.grids[component]);
            grid.asked = self.moves;
            grid.built = self.moves;
            grid.build(within, rows, &self.has[component], &self.has[POSITION], |row| self.place(row));
            self.grids[component] = grid;
            return true;
        }
        grid.built == self.moves
    }
    /// How many `near` finds.
    fn count_near(&mut self, component: usize, x: f32, y: f32, within: f32) -> usize {
        if !self.has_grid(component, within, 1) {
            let found = self.near(component, x, y, within);
            let count = found.len();
            self.grids[0].spare.push(found);
            return count;
        }
        let mut count = 0;
        self.grids[component].search(x, y, within, |_, bits| count += bits.count_ones() as usize);
        count + self.changed.iter().filter(|row| self.is_near(component, **row as usize, x, y, within)).count()
    }
    /// What `count_near` gives for each thing with `of`. This goes from square to square, so that one search needs
    /// what the last one did, which is far faster than any other order.
    fn count_all(&mut self, of: usize, component: usize, within: f32) -> Vec<f32> {
        let rows = self.ids.len();
        let mut counts = self.counts.pop().unwrap_or_default();
        counts.clear();
        counts.resize(rows, 0.0);
        let mut rest = 0..rows;
        if of == component && self.has_grid(component, within, rows as u32) {
            let grid = &self.grids[component];
            for (at, row) in grid.rows.iter().enumerate() {
                let mut count = 0;
                grid.search(grid.xs[at], grid.ys[at], within, |_, bits| count += bits.count_ones());
                counts[*row as usize] = count as f32;
            }
            if self.changed.is_empty() {
                rest = 0..0;
            }
        }
        for row in rest.filter(|row| bit(&self.has[of], *row) && bit(&self.has[POSITION], *row)).collect::<Vec<_>>() {
            let (x, y) = self.place(row);
            counts[row] = self.count_near(component, x, y, within) as f32;
        }
        counts
    }
    #[inline(always)]
    fn is_near(&self, component: usize, row: usize, x: f32, y: f32, within: f32) -> bool {
        let (at_x, at_y) = self.place(row);
        let (dx, dy) = (at_x - x, at_y - y);
        bit(&self.has[component], row) && bit(&self.has[POSITION], row) && dx * dx + dy * dy < within * within
    }
    /// The rows with a component that are nearer to a place than `within`, in order.
    fn near(&mut self, component: usize, x: f32, y: f32, within: f32) -> Vec<u32> {
        let rows = self.ids.len();
        let limit = within * within;
        let mut found = self.grids[0].spare.pop().unwrap_or_default();
        found.clear();
        if self.has_grid(component, within, 1) {
            let grid = &self.grids[component];
            grid.search(x, y, within, |at, mut bits| {
                while bits != 0 {
                    found.push(grid.rows[at + bits.trailing_zeros() as usize]);
                    bits &= bits - 1;
                }
            });
            // These may have left their squares, or never had one.
            let close = |row: &u32| self.is_near(component, *row as usize, x, y, within);
            found.extend(self.changed.iter().copied().filter(close));
            found.sort_unstable();
            return found;
        }
        let (has, placed) = (&self.has[component], &self.has[POSITION]);
        let (xs, ys, limits) = (F::all(x), F::all(y), F::all(limit));
        for start in (0..rows).step_by(LANES) {
            if start + LANES <= rows {
                let (at_x, at_y) = self.places(start);
                let (dx, dy) = (at_x - xs, at_y - ys);
                let here = M::of(lane_bits(has, start) & lane_bits(placed, start));
                let mut near = here.and((dx * dx + dy * dy).lt(limits)).bits();
                while near != 0 {
                    found.push((start + near.trailing_zeros() as usize) as u32);
                    near &= near - 1;
                }
            } else {
                let close = |row: &usize| self.is_near(component, *row, x, y, within);
                found.extend((start..rows).filter(close).map(|row| row as u32));
            }
        }
        found
    }

    /// Say this after a thing moved or was added.
    #[inline(always)]
    fn moved(&mut self, row: usize) {
        let mut searched = false;
        for c in (0..COMPONENTS.len()).filter(|c| SEARCHED[*c]) {
            if bit(&self.has[c], row) {
                searched = true;
                self.shifts[c] += 1;
            }
        }
        if searched && !self.away[row] {
            self.forget(row);
            self.away[row] = true;
            self.changed.push(row as u32);
        }
        self.touched = true;
    }
    #[inline(always)]
    fn forget(&mut self, row: usize) {
        for component in (0..COMPONENTS.len()).filter(|c| SEARCHED[*c]) {
            self.grids[component].forget(row);
        }
    }
    fn all_moved(&mut self) {
        self.moves += 1;
        self.shifts.iter_mut().for_each(|shifts| *shifts += 1);
        self.touched = true;
        self.checked = 0;
        for row in self.changed.drain(..) {
            self.away[row as usize] = false;
        }
    }

    fn all(&self, component: usize) -> List<Thing> {
        let rows = (0..self.ids.len()).filter(|row| bit(&self.has[component], *row));
        Rc::new(rows.map(|row| Thing(self.ids[row])).collect())
    }
    /// The row of a thing that must have a component.
    #[inline(always)]
    fn at(&self, pos: Pos, thing: Thing, component: usize) -> Result<usize, Error> {
        let row = thing.row();
        if self.ids.get(row) == Some(&thing.0) && bit(&self.has[component], row) {
            return Ok(row);
        }
        Err(self.missing(pos, thing, component))
    }
    /// A row for a new entity. What is in its columns counts only once `has` says so.
    fn push(&mut self) -> usize {
        self.spawned += 1;
        let row = self.free.pop().map_or(self.ids.len(), |row| row as usize);
        if row == self.ids.len() {
            self.ids.push(0);
            if row == self.born.len() {
                self.grow(row + 64);
            }
        }
        self.ids[row] |= row as u64 + 1;
        self.born[row] = self.spawned;
        row
    }
    fn destroy(&mut self, thing: Thing) {
        if thing.here(self) {
            let row = thing.row();
            self.gone(thing);
            // Only a row in use has its own number in the low half.
            self.ids[row] = (thing.0 >> 32).wrapping_add(1) << 32;
            self.forget(row);
            self.free.push(row as u32);
            for component in (0..COMPONENTS.len()).filter(|c| USED[*c]) {
                self.has[component][row / 64] &= !(1 << (row % 64));
            }
            self.touched = true;
        }
    }

    fn overlap(&self, pos: Pos, a: Thing, b: Thing) -> Result<bool, Error> {
        let shape = |thing| -> Result<[f32; 4], Error> {
            let (p, s) = (self.at(pos, thing, POSITION)?, self.at(pos, thing, SPRITE)?);
            let ((x, y), (w, h)) = (self.place(p), self.size(s));
            Ok([x, y, w, h])
        };
        Ok(overlap(shape(a)?, shape(b)?))
    }
    fn write(&mut self, row: usize, text: Text) {
        if bit(&self.has[TEXT], row) {
            self.set_text(row, text);
        }
    }
    fn show(&mut self, pos: Pos, thing: Thing, text: Text) -> Result<(), Error> {
        let row = self.at(pos, thing, TEXT)?;
        self.write(row, text);
        Ok(())
    }
    fn stop(&mut self, pos: Pos, thing: Thing, text: Text) -> Result<(), Error> {
        self.show(pos, thing, text)?;
        self.halt();
        Ok(())
    }
    fn add(&mut self, pos: Pos, thing: Thing, n: f32) -> Result<f32, Error> {
        let row = self.at(pos, thing, COUNTER)?;
        self.set(pos, thing, self.value(row) + n)
    }
    fn set(&mut self, pos: Pos, thing: Thing, to: f32) -> Result<f32, Error> {
        let row = self.at(pos, thing, COUNTER)?;
        let (to, ended) = counter(self.value(row), to, self.end_at(row));
        self.set_value(row, to);
        let text = if ended { self.end_text(row) } else { format!("{}{to}", self.label(row)).into() };
        self.write(row, text);
        Ok(to)
    }
    fn play_again(&mut self) -> bool {
        let Some(row) = (0..self.ids.len()).find(|row| bit(&self.has[AGAIN], *row)) else { return false };
        let pressed = self.again_action(row).split_whitespace().any(|a| self.pressed(a));
        let (ticks, asked) = again(self.again_ticks(row), self.again_wait(row), pressed);
        self.set_again_ticks(row, ticks);
        let text = if ticks >= self.again_wait(row) { self.again_text(row) } else { "".into() };
        self.write(row, text);
        asked
    }
}
