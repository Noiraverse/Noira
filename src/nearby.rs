//! Finds what is near a place without going through everything, for rules that run line by line.
//!
//! Compiled games have a faster grid in `compiled.rs`. This one is made for rules that move things while they search.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The things a loop goes over: all with one component and a `Position`, in the order that loops visit them.
/// Everything here counts them by their place in this list.
pub struct Things {
    pub all: Vec<u64>,
    places: OnceCell<HashMap<u64, u32>>,
}
impl Things {
    pub fn find(&self, thing: u64) -> Option<u32> {
        // Most rules search without moving anything, and then nobody asks.
        let places = self.places.get_or_init(|| self.all.iter().copied().zip(0..).collect());
        places.get(&thing).copied()
    }
}

/// No thing.
const END: u32 = u32::MAX;

/// Where these things are now, sorted into squares.
pub struct Nearby {
    pub things: Rc<Things>,
    xs: Vec<f32>,
    ys: Vec<f32>,
    /// How wide a square is.
    side: f64,
    /// The first thing in each group of squares. The world has no edge, so squares far apart can share a group.
    first: Vec<u32>,
    /// The things before and after each one in its group, and which group that is.
    before: Vec<u32>,
    after: Vec<u32>,
    group: Vec<u32>,
}

impl Nearby {
    /// `all` has each thing and where it is.
    pub fn new(all: Vec<(u64, f32, f32)>) -> Nearby {
        let count = all.len();
        let mut nearby = Nearby {
            things: Rc::new(Things { all: all.iter().map(|t| t.0).collect(), places: OnceCell::new() }),
            xs: all.iter().map(|t| t.1).collect(),
            ys: all.iter().map(|t| t.2).collect(),
            side: 0.0,
            first: vec![],
            before: vec![END; count],
            after: vec![END; count],
            group: vec![0; count],
        };
        // One square for all, until the first search says how large they should be.
        nearby.sort(f64::INFINITY);
        nearby
    }
    /// Puts everything into squares of this size.
    fn sort(&mut self, side: f64) {
        self.side = side;
        self.first.clear();
        self.first.resize((self.xs.len() * 2).next_power_of_two(), END);
        for i in 0..self.xs.len() {
            self.enter(i, self.group_at(i));
        }
    }
    /// The row or column of squares for a coordinate. A larger coordinate never gives a smaller number, also where
    /// this is rounded or cut off, and no search misses anything because of that.
    fn square(&self, at: f64) -> i64 {
        (at / self.side).floor() as i64
    }
    fn group_of(&self, across: i64, down: i64) -> usize {
        let mixed =
            (across as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (down as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
        (mixed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as usize & (self.first.len() - 1)
    }
    fn group_at(&self, i: usize) -> usize {
        self.group_of(self.square(self.xs[i].into()), self.square(self.ys[i].into()))
    }
    fn enter(&mut self, i: usize, group: usize) {
        let next = std::mem::replace(&mut self.first[group], i as u32);
        (self.before[i], self.after[i], self.group[i]) = (END, next, group as u32);
        if next != END {
            self.before[next as usize] = i as u32;
        }
    }
    fn leave(&mut self, i: usize) {
        let (before, after) = (self.before[i], self.after[i]);
        if before == END {
            self.first[self.group[i] as usize] = after;
        } else {
            self.after[before as usize] = after;
        }
        if after != END {
            self.before[after as usize] = before;
        }
    }
    /// For when a thing is somewhere else now. False when it isn't one of these.
    pub fn moved(&mut self, thing: u64, x: f32, y: f32) -> bool {
        let Some(i) = self.things.find(thing) else { return false };
        let i = i as usize;
        (self.xs[i], self.ys[i]) = (x, y);
        let group = self.group_at(i);
        if group != self.group[i] as usize {
            self.leave(i);
            self.enter(i, group);
        }
        true
    }
    /// The things nearer to a place than `within`, in order. Some of them may be gone from the game.
    pub fn near(&mut self, (x, y, within): (f32, f32, f32)) -> Vec<u32> {
        // Small searches in large squares would look at far too much.
        if side(within) * 4.0 < self.side {
            self.sort(side(within));
        }
        let close = |i: &u32| {
            let (dx, dy) = (self.xs[*i as usize] - x, self.ys[*i as usize] - y);
            is_close(dx, dy, within)
        };
        // A little further than asked, because distances are rounded.
        let reach = f64::from(within).abs() * 1.00001 + 1e-18;
        let ends = |at: f32| (self.square(f64::from(at) - reach), self.square(f64::from(at) + reach));
        let ((left, right), (top, bottom)) = (ends(x), ends(y));
        let size = |low: i64, high: i64| high.saturating_sub(low).saturating_add(1);
        // Past this many squares, it is faster to go through all things.
        if size(left, right).saturating_mul(size(top, bottom)) > self.xs.len() as i64 / 4 {
            return (0..self.xs.len() as u32).filter(close).collect();
        }
        let mut found = vec![];
        for down in top..=bottom {
            for across in left..=right {
                let mut i = self.first[self.group_of(across, down)];
                while i != END {
                    if close(&i) {
                        found.push(i);
                    }
                    i = self.after[i as usize];
                }
            }
        }
        found.sort_unstable();
        // Two of these squares can share a group.
        found.dedup();
        found
    }
}

/// Whether something this far away is nearer than `within`.
pub fn is_close(dx: f32, dy: f32, within: f32) -> bool {
    dx * dx + dy * dy < within * within
}

/// How wide squares should be for a search.
fn side(within: f32) -> f64 {
    let side = f64::from(within).abs();
    if side.is_finite() { side.max(1e-3) } else { 1e3 }
}
