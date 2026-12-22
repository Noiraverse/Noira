//! Finds what is near a place without looking at everything, while rules run one line at a time.

use std::collections::HashMap;
use std::rc::Rc;

/// All things with one component, by the square they are in.
pub struct Nearby {
    /// In the order that loops visit them. A loop skips those that are gone by now.
    pub things: Rc<Vec<u64>>,
    /// Where each of them is in `things`.
    index: HashMap<u64, usize>,
    squares: HashMap<(i64, i64), Vec<usize>>,
    side: f64,
    /// Those that moved since. They can be anywhere.
    moved: Vec<usize>,
}

impl Nearby {
    /// `within` is how far most searches will go. `place` gives where a thing is.
    pub fn new(things: Rc<Vec<u64>>, within: f32, place: impl Fn(u64) -> Option<(f32, f32)>) -> Nearby {
        let mut new = Nearby {
            index: things.iter().enumerate().map(|(i, id)| (*id, i)).collect(),
            things,
            squares: HashMap::new(),
            side: f64::from(within.abs()).max(1e-6),
            moved: vec![],
        };
        for (i, id) in new.things.iter().enumerate() {
            // What is nowhere, or infinitely far away, is near nothing.
            if let Some((x, y)) = place(*id).filter(|(x, y)| x.is_finite() && y.is_finite()) {
                let square = (new.square(x.into()), new.square(y.into()));
                new.squares.entry(square).or_default().push(i);
            }
        }
        new
    }
    fn square(&self, n: f64) -> i64 {
        (n / self.side).floor() as i64
    }
    pub fn has(&self, thing: u64) -> bool {
        self.index.contains_key(&thing)
    }
    /// Says that a thing moved. False when so many did that new squares are cheaper.
    pub fn moves(&mut self, thing: u64) -> bool {
        if let Some(i) = self.index.get(&thing)
            && self.moved.last() != Some(i)
        {
            self.moved.push(*i);
        }
        self.moved.len() <= 16 + self.things.len() / 8
    }
    /// Where in `things` those are that can be nearer than `within`, in order. `None` when it could be any of them.
    pub fn search(&self, x: f32, y: f32, within: f32) -> Option<Vec<usize>> {
        // A little further, because distances are rounded.
        let reach = f64::from(within.abs()) * 1.00001 + 1e-18;
        let range = |n: f32| (self.square(f64::from(n) - reach), self.square(f64::from(n) + reach));
        let ((left, right), (top, bottom)) = (range(x), range(y));
        let count = |from: i64, to: i64| to as f64 - from as f64 + 1.0;
        let few = count(left, right) * count(top, bottom) <= self.things.len() as f64;
        if !few || !reach.is_finite() {
            return None;
        }
        let mut found = self.moved.clone();
        for down in top..=bottom {
            for across in left..=right {
                found.extend(self.squares.get(&(across, down)).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        Some(found)
    }
}
