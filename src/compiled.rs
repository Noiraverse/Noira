// Made by `noira build` from a Noira file. Change that file and build again; changes here are lost.
//
// The first part is the same for every game. What the rules became is below it.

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

impl World {
    fn thing(&self, id: u32) -> Thing {
        Thing { id, row: self.ids.binary_search(&id).unwrap_or(usize::MAX) }
    }
    fn all(&self, component: usize) -> List<Thing> {
        let rows = (0..self.ids.len()).filter(|row| self.has[component][*row]);
        Rc::new(rows.map(|row| Thing { id: self.ids[row], row }).collect())
    }
    /// The row of a thing that must have a component.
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
        for row in 0..self.ids.len() {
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
        if self.dead.contains(&true) {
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

