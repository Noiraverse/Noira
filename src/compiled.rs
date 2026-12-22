// The first part is the same for every game. What the rules became is below it.

use super::lanes::{F, LANES, ORDER, M, lane_bits, ones};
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
/// The first row from `from` on that has a component, or `rows` when there is none.
#[inline(always)]
fn next(has: &[u64], from: usize, rows: usize) -> usize {
    let mut row = from;
    while row < rows {
        let bits = has[row / 64] >> (row % 64);
        if bits != 0 {
            return rows.min(row + bits.trailing_zeros() as usize);
        }
        row = (row / 64 + 1) * 64;
    }
    rows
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
#[inline(always)]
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
/// `add_times` for each of these.
#[inline(always)]
fn add_counts(sum: F, step: f32, times: F) -> F {
    let more = F::all(step) * times;
    // Where it can be done in one step. `round` is only right for small numbers, so it looks at them after the other.
    let small = (sum.abs() + more.abs()).le(F::all(MAX_WHOLE)).and(sum.round());
    if small.not().none() {
        return F::all(0.0).lt(times).pick(sum + more, sum);
    }
    let (mut sum, times) = (sum.get(), times.get());
    for i in 0..LANES {
        sum[i] = add_times(sum[i], step, times[i]);
    }
    F::new(sum)
}
fn all_whole(n: F, of: M) -> bool {
    of.but(n.round().and(F::all(0.0).le(n)).and(n.le(F::all(MAX_WHOLE)))).none()
}
/// The rows of the targets in the next rows, and which of them are still in the game. The row of one that isn't is 0.
#[inline(always)]
fn targets(ids: &[u64], column: &[u64], row: usize) -> ([usize; LANES], M) {
    let targets: [u64; LANES] = *column[row..].first_chunk().expect("the loop stops in time");
    // No `map`, here and in other loops like this, because Rust compiles that without AVX2.
    let (mut rows, mut here) = ([0; LANES], [false; LANES]);
    for i in 0..LANES {
        let row = Thing(targets[i]).row();
        if row < ids.len() {
            (rows[i], here[i]) = (row, ids[row] == targets[i]);
        }
    }
    (rows, M::new(here))
}
/// Which of these rows have a component.
#[inline(always)]
fn bits_of(has: &[u64], rows: [usize; LANES]) -> M {
    let mut all = [false; LANES];
    for i in 0..LANES {
        all[i] = bit(has, rows[i]);
    }
    M::new(all)
}
/// Whether everything in the game has a component. A row that is free has none.
#[inline(always)]
fn covered(has: &[u64], rows: usize, free: usize) -> bool {
    has.iter().map(|word| word.count_ones() as usize).sum::<usize>() + free == rows
}

/// Where things are, so that a search looks only at the squares around it.
#[derive(Clone, Default)]
struct Grid {
    left: f32,
    top: f32,
    /// Squares per unit.
    scale: f32,
    /// How far off a place can be after rounding.
    slack: f32,
    wide: usize,
    high: usize,
    /// Where each square's rows start in `rows`.
    first: Vec<u32>,
    rows: Vec<u32>,
    /// Where those are. One that moved or vanished since is at NaN, which is near nothing. A few more NaNs follow.
    xs: Vec<f32>,
    ys: Vec<f32>,
    /// Where each row is in `rows`. Empty until something has to be found that way.
    place: Vec<u32>,
    /// While it is built: each row with where it is, and its square.
    found: Vec<(u32, f32, f32)>,
    squares: Vec<u32>,
    /// What `span` gave last, and for what.
    last_span: std::cell::Cell<(f32, usize)>,
}
/// When a grid was asked for and built. A `World` has one for each of its grids.
#[derive(Clone, Copy, Default)]
struct Use {
    /// The `World::moves` it was last searched at, how often, how often at the one before, and the one the
    /// squares are right for.
    asked: u64,
    times: u32,
    before: u32,
    built: u64,
}
/// Where the next searches of a loop start, found all at once.
#[derive(Clone, Copy, Default)]
struct Batch {
    /// The `World::stirs` this is right for. 0 is none.
    stirs: u64,
    span: usize,
    starts: [i32; LANES],
    /// Where the things are that search.
    xs: [f32; LANES],
    ys: [f32; LANES],
}
/// Building a grid costs about as much as this many searches without one.
const WORTH_A_GRID: u32 = 4;
/// A search always tests this many at once, because a test costs less than finding out how many there are.
const AT_ONCE: usize = 8;

impl Grid {
    /// `places` says where the rows from one on are, and `place` where one row is.
    #[inline(always)]
    fn build(
        &mut self,
        within: f32,
        rows: usize,
        has: &[u64],
        placed: &[u64],
        places: impl Fn(usize) -> (F, F),
        place: impl Fn(usize) -> (f32, f32),
    ) {
        let whole = rows / LANES * LANES;
        let (far, big) = (F::all(f32::MAX), F::all(f32::INFINITY));
        let (mut low_x, mut low_y, mut high_x, mut high_y) = (big, big, -big, -big);
        // The ones to look at come first, one after the other. What kinds of things are in the rows is often mixed,
        // and then the processor can't guess where the next one is. So this never asks: it always writes as many as
        // there could be, and the next ones go over those that weren't.
        self.found.resize(rows + LANES, (0, 0.0, 0.0));
        let mut count = 0;
        for start in (0..rows).step_by(LANES) {
            let (x, y) = if start < whole {
                places(start)
            } else {
                let mut at = ([f32::NAN; LANES], [f32::NAN; LANES]);
                for i in 0..rows - start {
                    (at.0[i], at.1[i]) = place(start + i);
                }
                (F::new(at.0), F::new(at.1))
            };
            // A thing that is nowhere, or infinitely far away, is near nothing.
            let here = M::of(lane_bits(has, start) & lane_bits(placed, start));
            let here = here.and(x.abs().le(far)).and(y.abs().le(far));
            (low_x, high_x) = (low_x.min(here.pick(x, big)), high_x.max(here.pick(x, -big)));
            (low_y, high_y) = (low_y.min(here.pick(y, big)), high_y.max(here.pick(y, -big)));
            let bits = here.bits() as usize;
            let (x, y, found) = (x.pack(bits).get(), y.pack(bits).get(), &mut self.found[count..count + LANES]);
            for i in 0..LANES {
                found[i] = (start as u32 + u32::from(ORDER[bits][i]), x[i], y[i]);
            }
            count += ones(bits as i32) as usize;
        }
        self.last_span.set((f32::NAN, 0));
        self.first.clear();
        self.place.clear();
        self.rows.clear();
        self.rows.resize(count, 0);
        for places in [&mut self.xs, &mut self.ys] {
            places.clear();
            places.resize(count + AT_ONCE, f32::NAN);
        }
        if count == 0 {
            return;
        }
        let least = |n: F| n.get().into_iter().fold(f32::INFINITY, f32::min);
        let (left, top, right, bottom) = (least(low_x), least(low_y), -least(-high_x), -least(-high_y));
        (self.left, self.top) = (left, top);
        self.slack = [left, top, right, bottom].into_iter().fold(0.0, |far: f32, n| far.max(n.abs())) * 5e-7 + 1e-18;
        // A square is a little wider than the search, and there are never many more squares than things.
        let (width, height) = (f64::from(right) - f64::from(left), f64::from(bottom) - f64::from(top));
        let most = (count * 2) as f64;
        let least = (width * height / most).sqrt().max(width.max(height) / most.min(30_000.0));
        // `within` can be NaN. The slack keeps a square from having no width when everything is in one place.
        let side = least.max(self.reach(within).into()).max(self.slack.into()).min(1e37) * 1.001;
        let side = side * (1.0 + width.max(height) / side * 1e-6);
        self.scale = (1.0 / side) as f32;
        // No search has to think about fewer than three.
        self.wide = (width / side) as usize + 3;
        self.high = (height / side) as usize + 3;
        // Each square's rows are counted two further on. After the sums and the filling, they start at its own number.
        self.first.resize(self.wide * self.high + 2, 0);
        self.squares.resize(count, 0);
        let (scale, most_x, most_y) = (self.scale, (self.wide - 1) as f32, (self.high - 1) as f32);
        for (square, (_, x, y)) in self.squares.iter_mut().zip(&self.found[..count]) {
            // Safe because they are real numbers from 0 to a few thousand.
            let whole = |n: f32| unsafe { n.to_int_unchecked::<i32>() };
            let (across, down) = (whole(((x - left) * scale).min(most_x)), whole(((y - top) * scale).min(most_y)));
            *square = (down * self.wide as i32 + across) as u32;
        }
        for square in &self.squares {
            self.first[*square as usize + 2] += 1;
        }
        let mut total = 0;
        for first in &mut self.first {
            total += *first;
            *first = total;
        }
        let (rows, xs, ys) = (&mut self.rows[..count], &mut self.xs[..count], &mut self.ys[..count]);
        for (square, found) in self.squares.iter().zip(&self.found) {
            let first = &mut self.first[*square as usize + 1];
            let at = *first as usize;
            *first += 1;
            (rows[at], xs[at], ys[at]) = *found;
        }
    }
    /// How far to look for what is nearer than `within`. A little further, because distances are rounded.
    #[inline(always)]
    fn reach(&self, within: f32) -> f32 {
        within.abs() * 1.00001 + self.slack
    }
    /// For what is no longer where it was.
    fn forget(&mut self, rows: &mut Vec<u32>) {
        if self.place.is_empty() {
            let count = self.rows.iter().max().map_or(0, |row| *row as usize + 1);
            self.place.resize(count, u32::MAX);
            for (at, row) in self.rows.iter().enumerate() {
                self.place[*row as usize] = at as u32;
            }
        }
        for row in rows.drain(..) {
            if let Some(x) = self.place.get(row as usize).and_then(|at| self.xs.get_mut(*at as usize)) {
                *x = f32::NAN;
            }
        }
    }
    /// Gives a place in `rows` and which of those from there on are near, one bit each.
    #[inline(always)]
    fn search(&self, x: f32, y: f32, within: f32, near: impl FnMut(usize, i32)) {
        let span = self.span(within);
        self.search_from(self.some_starts(F::all(x), F::all(y), within, span)[0], span, x, y, within, near);
    }
    /// The same when the first square is known.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn search_from(&self, start: i32, span: usize, x: f32, y: f32, within: f32, near: impl FnMut(usize, i32)) {
        // For most searches this is a number that Rust knows, and then nothing in them has to be guessed.
        match span {
            2 => self.lines(start, 2, 2, x, y, within, near),
            3 => self.lines(start, 3, 3, x, y, within, near),
            _ => self.lines(start, span.min(self.wide), span.min(self.high), x, y, within, near),
        }
    }
    /// `starts` for any `span`.
    #[inline(always)]
    fn some_starts(&self, x: F, y: F, within: f32, span: usize) -> [i32; LANES] {
        match span {
            2 => self.starts::<2>(x, y, within, 2),
            3 => self.starts::<3>(x, y, within, 3),
            _ => self.starts::<0>(x, y, within, span),
        }
    }
    /// How many squares a search can touch from side to side.
    #[inline(always)]
    fn span(&self, within: f32) -> usize {
        let (last, span) = self.last_span.get();
        if last == within {
            return span;
        }
        let most = self.wide.max(self.high) as f32;
        let span = ((2.0 * self.reach(within) * self.scale + most * 1e-6).ceil() as usize).saturating_add(1).max(2);
        self.last_span.set((within, span));
        span
    }
    /// The first square of each search. `SPAN` is `span`, or 0 when that is another number.
    #[inline(always)]
    fn starts<const SPAN: usize>(&self, x: F, y: F, within: f32, span: usize) -> [i32; LANES] {
        let span = if SPAN > 0 { SPAN } else { span };
        let reach = F::all(self.reach(within));
        // Never outside of the grid, where there is nothing. A place that is not a number is near nothing anyway.
        let (scale, zero) = (F::all(self.scale), F::all(0.0));
        let last = |count: usize| count.saturating_sub(span) as f32;
        let x = ((x - reach - F::all(self.left)) * scale).max(zero).min(F::all(last(self.wide)));
        let y = ((y - reach - F::all(self.top)) * scale).max(zero).min(F::all(last(self.high)));
        x.squares(y, self.wide)
    }
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn lines(
        &self,
        start: i32,
        across: usize,
        down: usize,
        x: f32,
        y: f32,
        within: f32,
        mut near: impl FnMut(usize, i32),
    ) {
        if self.rows.is_empty() {
            return;
        }
        let (xs, ys, limit) = (F::all(x), F::all(y), F::all(within * within));
        // One check for all lines. After it the ones below can't fail: `build` lets no square start past the last
        // row, and puts `AT_ONCE` places after that one.
        let last = start as usize + (down - 1) * self.wide + across;
        assert!(last < self.first.len() && self.xs.len() == self.rows.len() + AT_ONCE && self.ys.len() == self.xs.len());
        for line in 0..down {
            let line = start as usize + line * self.wide;
            let first = |square: usize| unsafe { *self.first.get_unchecked(square) } as usize;
            let (mut at, to) = (first(line), first(line + across));
            debug_assert!(at <= to && to <= self.rows.len());
            loop {
                let mut bits = 0;
                for i in (0..AT_ONCE).step_by(LANES) {
                    let load = |places: &[f32]| unsafe { *places.as_ptr().add(at + i).cast::<[f32; LANES]>() };
                    let (dx, dy) = (F::new(load(&self.xs)) - xs, F::new(load(&self.ys)) - ys);
                    bits |= (dx * dx + dy * dy).lt(limit).bits() << i;
                }
                near(at, bits & ((1 << (to - at).min(AT_ONCE)) - 1));
                at += AT_ONCE;
                if at >= to {
                    break;
                }
            }
        }
    }
    /// How many are near each of the things from `at` on. `SPAN` is as in `starts`.
    #[inline(always)]
    fn counts<const SPAN: usize>(&self, at: usize, within: f32, span: usize) -> F {
        let starts = self.starts::<SPAN>(F::load(&self.xs, at), F::load(&self.ys, at), within, span);
        let (across, down) = if SPAN > 0 { (SPAN, SPAN) } else { (span.min(self.wide), span.min(self.high)) };
        // No `from_fn`, because Rust compiles that without AVX2.
        let mut counts = [0.0; LANES];
        for i in 0..LANES.min(self.rows.len() - at) {
            let mut count = 0;
            self.lines(starts[i], across, down, self.xs[at + i], self.ys[at + i], within, |_, bits| count += ones(bits));
            counts[i] = count as f32;
        }
        F::new(counts)
    }
}

impl World {
    /// Gets a grid ready for this many searches, when it is worth it.
    fn has_grid(&mut self, component: usize, within: f32, searches: u32) -> bool {
        let rows = self.ids.len();
        if self.uses[component].built == self.moves {
            // Checking what changed costs more and more. At some point a new grid is cheaper.
            self.checked += self.changed.len();
            if self.checked > rows * 2 {
                self.all_moved();
            }
        }
        let used = &mut self.uses[component];
        if used.asked != self.moves {
            (used.asked, used.before, used.times) = (self.moves, used.times, 0);
        }
        used.times = used.times.saturating_add(searches);
        if rows >= 64 && used.times.max(used.before) > WORTH_A_GRID && used.built != self.moves {
            if !self.changed.is_empty() {
                // A new grid has these in the right squares. Any other grid has to be built again too, but only once.
                self.all_moved();
            }
            let used = &mut self.uses[component];
            (used.asked, used.built) = (self.moves, self.moves);
            self.forgotten[component].clear();
            let mut grid = std::mem::take(&mut self.grids[component]);
            let (has, placed) = (&self.has[component], &self.has[POSITION]);
            let own = Rc::make_mut(&mut grid);
            own.build(within, rows, has, placed, |row| self.places(row), |row| self.place(row));
            self.grids[component] = grid;
            return true;
        }
        let built = used.built == self.moves;
        if built && !self.forgotten[component].is_empty() {
            Rc::make_mut(&mut self.grids[component]).forget(&mut self.forgotten[component]);
        }
        built
    }
    /// How many `near` finds.
    fn count_near(&mut self, component: usize, x: f32, y: f32, within: f32) -> usize {
        if !self.has_grid(component, within, 1) {
            let found = self.near(component, x, y, within);
            let count = found.len();
            self.spare.push(found);
            return count;
        }
        let mut count = 0;
        self.grids[component].search(x, y, within, |_, bits| count += ones(bits) as usize);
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
            for (i, rows) in grid.rows.chunks(LANES).enumerate() {
                let near = grid.counts::<0>(i * LANES, within, grid.span(within)).get();
                rows.iter().zip(near).for_each(|(row, near)| counts[*row as usize] = near);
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
    /// The grid with all of these, when that can stand in for going through the rows: everything with this
    /// component is in it, and has the `others` too.
    #[inline(always)]
    fn in_squares(&mut self, component: usize, within: f32, others: &[usize]) -> Option<Rc<Grid>> {
        // Safe because both halves of a game run only where their instructions are.
        #[allow(unused_unsafe)]
        if !unsafe { self.has_grid(component, within, self.ids.len() as u32) } || !self.changed.is_empty() {
            return None;
        }
        let mut count = 0;
        for (i, own) in self.has[component].iter().enumerate() {
            count += own.count_ones() as usize;
            if others.iter().any(|other| own & !self.has[*other][i] != 0) {
                return None;
            }
        }
        let grid = self.grids[component].clone();
        (count == grid.rows.len()).then_some(grid)
    }
    /// Does something with each row that `near` finds, in any order.
    #[inline(always)]
    fn each_near(&mut self, component: usize, x: f32, y: f32, within: f32, mut each: impl FnMut(&mut World, usize)) {
        // Mostly the last search left a grid that is still right.
        // Safe because both halves of a game run only where their instructions are.
        #[allow(unused_unsafe)]
        if self.is_right(component) {
            let used = &mut self.uses[component];
            used.times = used.times.saturating_add(1);
        } else if !unsafe { self.has_grid(component, within, 1) } {
            let found = unsafe { self.near(component, x, y, within) };
            found.iter().for_each(|row| each(self, *row as usize));
            self.spare.push(found);
            return;
        }
        // Safe because `each` only sets fields: `any_order` lets nothing else through, so the grid stays as it is.
        // Counting one more user of it for every search takes longer than some searches.
        let grid = unsafe { &*Rc::as_ptr(&self.grids[component]) };
        grid.search(x, y, within, |at, mut bits| {
            while bits != 0 {
                each(self, grid.rows[at + bits.trailing_zeros() as usize] as usize);
                bits &= bits - 1;
            }
        });
        for i in 0..self.changed.len() {
            let row = self.changed[i] as usize;
            if self.is_near(component, row, x, y, within) {
                each(self, row);
            }
        }
    }
    /// The rows with a component. No branch in here depends on which those are, so it takes the same time for any mix.
    fn list(&mut self, component: usize) -> Vec<u32> {
        let mut list = self.spare.pop().unwrap_or_default();
        let has = &self.has[component][..self.ids.len().div_ceil(64)];
        list.resize(has.len() * 64 + 8, 0);
        let mut count = 0;
        for (i, word) in has.iter().enumerate() {
            for (part, bits) in word.to_le_bytes().into_iter().enumerate() {
                let (first, order, next) = ((i * 64 + part * 8) as u32, ORDER[bits as usize], &mut list[count..count + 8]);
                for i in 0..8 {
                    next[i] = first + u32::from(order[i]);
                }
                count += ones(bits.into()) as usize;
            }
        }
        list.truncate(count);
        list
    }
    /// Finds out where the first of these rows start to search, if there is a grid. Nothing that searches may move
    /// until they have.
    #[inline(always)]
    fn batch(&mut self, component: usize, within: f32, rows: &[u32]) -> Batch {
        if !self.is_right(component) {
            return Batch::default();
        }
        let mut batch = Batch { stirs: self.stirs, ..Batch::default() };
        let count = LANES.min(rows.len());
        self.uses[component].times = self.uses[component].times.saturating_add(count as u32);
        for i in 0..count {
            let row = rows[i] as usize;
            if !bit(&self.has[POSITION], row) {
                return Batch::default();
            }
            (batch.xs[i], batch.ys[i]) = self.place(row);
        }
        let grid = &self.grids[component];
        batch.span = grid.span(within);
        batch.starts = grid.some_starts(F::new(batch.xs), F::new(batch.ys), within, batch.span);
        batch
    }
    /// Whether the grid has everything with this component where it is now.
    #[inline(always)]
    fn is_right(&self, component: usize) -> bool {
        self.uses[component].built == self.moves && self.forgotten[component].is_empty() && self.changed.is_empty()
    }
    /// `each_near` for number `i` of a batch.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn each_from(
        &mut self,
        batch: &Batch,
        i: usize,
        component: usize,
        x: f32,
        y: f32,
        within: f32,
        mut each: impl FnMut(&mut World, usize),
    ) {
        if batch.stirs != self.stirs {
            return self.each_near(component, x, y, within, each);
        }
        // Safe for the same reason as in `each_near`.
        let grid = unsafe { &*Rc::as_ptr(&self.grids[component]) };
        grid.search_from(batch.starts[i], batch.span, x, y, within, |at, mut bits| {
            while bits != 0 {
                each(self, grid.rows[at + bits.trailing_zeros() as usize] as usize);
                bits &= bits - 1;
            }
        });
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
        let mut found = self.spare.pop().unwrap_or_default();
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
                self.stirs += 1;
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
            // Only if something looks for it again before everything moves.
            if bit(&self.has[component], row) {
                self.forgotten[component].push(row as u32);
                self.stirs += 1;
            }
        }
    }
    fn all_moved(&mut self) {
        self.moves += 1;
        self.stirs += 1;
        self.shifts.iter_mut().for_each(|shifts| *shifts += 1);
        self.forgotten.iter_mut().for_each(Vec::clear);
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
        self.set_count(pos, thing, count(self.value(row), n))
    }
    fn set(&mut self, pos: Pos, thing: Thing, to: f32) -> Result<f32, Error> {
        self.set_count(pos, thing, to.into())
    }
    fn set_count(&mut self, pos: Pos, thing: Thing, to: f64) -> Result<f32, Error> {
        let row = self.at(pos, thing, COUNTER)?;
        let (to, ended) = counter(self.value(row), to, self.end_at(row));
        self.set_value(row, to);
        let text = if ended { self.end_text(row) } else { format!("{}{}", self.label(row), count_text(to)).into() };
        self.write(row, text);
        Ok(to as f32)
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
