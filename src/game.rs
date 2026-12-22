//! A running game: its entities, and the steps NoirEngine takes in a frame.

use std::collections::{HashMap, HashSet};
use std::mem::discriminant;

use crate::ast::{Component, Default};
use crate::check::did_you_mean;
use crate::engine::*;
use crate::rules::{Function, Rules, Value, starting_value};
use crate::run::Run;
use crate::scene::read_value;
use crate::{Error, Pos, SceneEntity};

/// A frame is always this long, in seconds, so that a game plays the same everywhere.
const DT: f32 = 1.0 / 60.0;

/// For each of the rules' components, its field values if the entity has it.
pub type Parts = Vec<Option<Vec<Value>>>;

#[derive(Clone)]
pub struct Thing {
    pub id: u32,
    /// Destroyed, and gone once the frame ends.
    pub dead: bool,
    pub parts: Parts,
}

#[derive(Clone)]
pub struct World {
    /// In the order they were made, which is also the order of their ids.
    // shortcut: finding all things with a component looks at every entity; the compiler needs a list per component.
    pub things: Vec<Thing>,
    /// The entities that came from the scene.
    pub names: HashMap<String, u32>,
    pub next: u32,
    pub frame: u32,
    pub random: Random,
    pub held: HashSet<String>,
    /// Went down this frame.
    pub pressed: HashSet<String>,
}

impl World {
    pub fn get(&self, id: u32) -> Option<&Thing> {
        self.things.binary_search_by_key(&id, |t| t.id).ok().map(|i| &self.things[i]).filter(|t| !t.dead)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Thing> {
        self.things.binary_search_by_key(&id, |t| t.id).ok().map(|i| &mut self.things[i]).filter(|t| !t.dead)
    }
    pub fn part(&self, id: u32, component: usize) -> Option<&Vec<Value>> {
        self.get(id)?.parts[component].as_ref()
    }
    pub fn part_mut(&mut self, id: u32, component: usize) -> Option<&mut Vec<Value>> {
        self.get_mut(id)?.parts[component].as_mut()
    }
    pub fn all(&self, component: usize) -> impl Iterator<Item = &Thing> {
        self.things.iter().filter(move |t| !t.dead && t.parts[component].is_some())
    }
    pub fn spawn(&mut self, parts: Parts) {
        self.things.push(Thing { id: self.next, dead: false, parts });
        self.next += 1;
    }
    pub fn show(&mut self, id: u32, text: Value) {
        if let Some(part) = self.part_mut(id, TEXT) {
            part[0] = text;
        }
    }
    fn alive(&mut self) -> impl Iterator<Item = &mut Thing> {
        self.things.iter_mut().filter(|t| !t.dead)
    }

    /// Steers what has a `Move`, by the actions that are held.
    fn steer(&mut self) {
        let World { things, held, .. } = self;
        for t in things.iter_mut().filter(|t| !t.dead) {
            let Some(keys) = &t.parts[MOVE] else { continue };
            let push = |i: usize| f32::from(u8::from(held.contains(keys[i].text())));
            let (x, y) = (push(1) - push(0), push(3) - push(2));
            let speed = keys[4].number();
            t.parts[VELOCITY] = Some(vec![Value::Number(x * speed), Value::Number(y * speed)]);
        }
    }
    /// Slows down what would leave its `Clamp`, so that it ends up on the edge.
    fn clamp(&mut self) {
        for t in self.alive() {
            let [Some(p), Some(v), Some(limits)] = pick_parts(&mut t.parts, [POSITION, VELOCITY, CLAMP]) else {
                continue;
            };
            for axis in 0..2 {
                let (at, low, high) = (p[axis].number(), limits[axis * 2].number(), limits[axis * 2 + 1].number());
                let to = (at + v[axis].number() * DT).max(low).min(high);
                v[axis] = Value::Number((to - at) / DT);
            }
        }
    }
    fn motion(&mut self) {
        for t in self.alive() {
            let [Some(p), Some(v)] = pick_parts(&mut t.parts, [POSITION, VELOCITY]) else { continue };
            for axis in 0..2 {
                p[axis] = Value::Number(p[axis].number() + v[axis].number() * DT);
            }
        }
    }
}

fn pick_parts<const N: usize>(parts: &mut Parts, which: [usize; N]) -> [Option<&mut Vec<Value>>; N] {
    parts.get_disjoint_mut(which).expect("different components").map(Option::as_mut)
}

pub struct Game {
    rules: Rules,
    scene: Vec<SceneEntity>,
    world: World,
    seed: u64,
}

impl Game {
    /// Sets up the scene. Errors are mistakes in the scene file.
    pub fn new(rules: Rules, scene: Vec<SceneEntity>, seed: u64) -> Result<Game, Vec<Error>> {
        let names = scene.iter().zip(1..).map(|(e, id)| (e.id.clone(), id)).collect();
        let parts = starting_parts(&rules, &scene, &names)?;
        let mut world = World {
            things: vec![],
            names,
            next: 1,
            frame: 0,
            random: Random::new(seed),
            held: HashSet::new(),
            pressed: HashSet::new(),
        };
        parts.into_iter().for_each(|p| world.spawn(p));
        Ok(Game { rules, scene, world, seed })
    }

    /// Plays one frame. An action in `input` goes down, or up when it ends in `:up`.
    /// After an error the frame is undone, so that the game can go on once its rules are fixed.
    pub fn step(&mut self, input: &[&str]) -> Result<(), Error> {
        // shortcut: this copies the whole game every frame; keep only what changed if big games run slowly.
        let before = self.world.clone();
        let result = self.play_frame(input);
        if result.is_err() {
            self.world = before;
        }
        result
    }
    fn play_frame(&mut self, input: &[&str]) -> Result<(), Error> {
        self.world.pressed.clear();
        for action in input {
            if let Some(name) = action.strip_suffix(":up") {
                self.world.held.remove(name);
            } else {
                self.world.held.insert(action.to_string());
                self.world.pressed.insert(action.to_string());
            }
        }
        if self.world.frame == 0 {
            self.handle(|r| &r.start)?;
        }
        self.world.steer();
        self.handle(|r| &r.tick)?;
        self.world.clamp();
        self.world.motion();
        self.handle(|r| &r.late)?;
        self.world.frame += 1;
        self.world.things.retain(|t| !t.dead);
        Ok(())
    }
    fn handle(&mut self, handlers: fn(&Rules) -> &Vec<Function>) -> Result<(), Error> {
        let Game { rules, world, .. } = self;
        let things = rules.ids.iter().map(|id| world.names[id]).collect();
        let mut run = Run { rules, world, things, depth: 0 };
        handlers(rules).iter().try_for_each(|f| run.call(f, vec![]).map(drop))
    }

    /// Swaps in changed rules or a changed scene and keeps the game going.
    ///
    /// A value the game has changed stays. One that is still what it started as follows the new file.
    pub fn reload(&mut self, rules: Rules, scene: Vec<SceneEntity>) -> Result<(), Vec<Error>> {
        let mut next = self.world.next;
        let names: HashMap<String, u32> = scene
            .iter()
            .map(|e| {
                let id = self.world.names.get(&e.id).copied().unwrap_or_else(|| {
                    next += 1;
                    next - 1
                });
                (e.id.clone(), id)
            })
            .collect();
        let old_start =
            by_id(&self.scene, &self.world.names, starting_parts(&self.rules, &self.scene, &self.world.names)?);
        let new_start = by_id(&scene, &names, starting_parts(&rules, &scene, &names)?);
        let came_from: Vec<Option<usize>> =
            rules.components.iter().map(|c| self.rules.components.iter().position(|o| o.name == c.name)).collect();

        self.world.things.retain(|t| !old_start.contains_key(&t.id) || new_start.contains_key(&t.id));
        for t in &mut self.world.things {
            let merge = |(component, old_index): (usize, &Option<usize>)| {
                let new = &rules.components[component];
                let old = old_index.and_then(|i| Some((i, &self.rules.components[i], t.parts[i].as_ref()?)));
                let start = match new_start.get(&t.id) {
                    Some(parts) => parts[component].clone()?,
                    None => old.map(|_| defaults(new))?,
                };
                let Some((old_index, old, now)) = old else { return Some(start) };
                let old_started = old_start.get(&t.id).and_then(|parts| parts[old_index].clone());
                let old_started = old_started.unwrap_or_else(|| defaults(old));
                let value = |(field, start): (&crate::ast::Field, Value)| {
                    let same = |f: &crate::ast::Field| f.name == field.name && same_type(&f.default, &field.default);
                    match old.fields.iter().position(same) {
                        Some(i) if now[i] != old_started[i] => now[i].clone(),
                        _ => start,
                    }
                };
                Some(new.fields.iter().zip(start).map(value).collect())
            };
            t.parts = came_from.iter().enumerate().map(merge).collect();
        }
        let first_new = self.world.next;
        for e in scene.iter().filter(|e| names[&e.id] >= first_new) {
            self.world.spawn(new_start[&names[&e.id]].clone());
        }
        self.world.names = names;
        self.rules = rules;
        self.scene = scene;
        Ok(())
    }

    /// A number that differs when any part of the game's state differs.
    pub fn hash(&self) -> u64 {
        let mut hash = Hash(0xcbf2_9ce4_8422_2325);
        hash.number(self.world.frame);
        hash.bytes(&self.world.random.0.to_le_bytes());
        hash.number(self.world.next);
        for t in &self.world.things {
            hash.number(t.id);
            for (component, part) in t.parts.iter().enumerate() {
                let Some(part) = part else { continue };
                hash.number(component as u32);
                part.iter().for_each(|v| hash.value(v));
            }
        }
        hash.0
    }
    /// The whole state as text, laid out like NoirEngine's `World::dump`. Entities have Noira's own numbers.
    pub fn dump(&self) -> String {
        let mut out = format!(
            "frame {}\nseed {}\nrng {:016x} {:016x}\n",
            self.world.frame,
            self.seed,
            self.world.random.0,
            Random::STEP
        );
        let ids: HashMap<u32, &String> = self.world.names.iter().map(|(name, id)| (*id, name)).collect();
        for t in &self.world.things {
            out += &format!("entity {}\n", t.id);
            let part = |(c, part): (&Component, &Option<Vec<Value>>)| {
                // The engine leaves out an empty font.
                let shown =
                    |(f, v): &(&crate::ast::Field, &Value)| f.name != "font" || c.name != "Text" || v.text() != "";
                let fields = c.fields.iter().zip(part.as_ref()?).filter(shown);
                let fields: Vec<String> =
                    fields.map(|(f, v)| format!("{}: {}", f.name, field_text(&f.default, v))).collect();
                let all = if fields.is_empty() { String::new() } else { format!(" {{ {} }}", fields.join(", ")) };
                Some(format!("  {0} {0}{all}\n", c.name))
            };
            let mut parts: Vec<String> = self.rules.components.iter().zip(&t.parts).filter_map(part).collect();
            parts.extend(ids.get(&t.id).map(|name| format!("  Name Name({name:?})\n")));
            parts.sort();
            out += &parts.concat();
        }
        out
    }
    pub fn frame(&self) -> u32 {
        self.world.frame
    }
    /// The scene's entities that show a text, and what it says now.
    pub fn texts(&self) -> Vec<(&str, &str)> {
        let text = |e: &'_ SceneEntity| self.world.part(self.world.names[&e.id], TEXT).map(|part| part[0].text());
        self.scene.iter().filter_map(|e| Some((e.id.as_str(), text(e)?))).collect()
    }
    /// What the scene asks NoirEngine for and Noira doesn't do.
    pub fn skipped(&self) -> Vec<String> {
        let mut skipped = vec![];
        for c in self.scene.iter().flat_map(|e| &e.components) {
            match self.rules.components.iter().find(|known| known.name == c.name) {
                Some(known) => {
                    let unknown = c.fields.iter().filter(|(name, _)| known.fields.iter().all(|f| f.name != *name));
                    skipped.extend(unknown.map(|(name, _)| format!("{}.{name}", c.name)));
                }
                None => skipped.push(c.name.clone()),
            }
        }
        skipped.sort();
        skipped.dedup();
        skipped
    }
}

fn field_text(default: &Default, value: &Value) -> String {
    match value {
        Value::Number(n) if matches!(default, Default::Whole(_)) => format!("{n}"),
        Value::Number(n) => format!("{n:?}"),
        Value::Bool(b) => format!("{b}"),
        Value::Text(t) => format!("{t:?}"),
        Value::Color(c) => format!("{c:?}"),
        Value::Thing(id) => format!("{id}"),
        Value::Nothing | Value::List(_) => unreachable!("fields don't hold these"),
    }
}

fn same_type(a: &Default, b: &Default) -> bool {
    match (a, b) {
        (Default::Target(a), Default::Target(b)) => a == b,
        _ => discriminant(a) == discriminant(b),
    }
}

fn defaults(component: &Component) -> Vec<Value> {
    component.fields.iter().map(|f| starting_value(&f.default)).collect()
}

fn by_id(scene: &[SceneEntity], names: &HashMap<String, u32>, parts: Vec<Parts>) -> HashMap<u32, Parts> {
    scene.iter().map(|e| names[&e.id]).zip(parts).collect()
}

/// What each entity in the scene starts with, or every mistake in the scene's values.
fn starting_parts(
    rules: &Rules,
    scene: &[SceneEntity],
    names: &HashMap<String, u32>,
) -> Result<Vec<Parts>, Vec<Error>> {
    let (mut all, mut errors) = (vec![], vec![]);
    let target = |id: &str, component: &str| {
        let entity = scene.iter().find(|e| e.id == id)?;
        entity.components.iter().any(|c| c.name == component).then(|| names[id])
    };
    for entity in scene {
        let mut parts = vec![None; rules.components.len()];
        for c in &entity.components {
            let Some(index) = rules.components.iter().position(|known| known.name == c.name) else { continue };
            let known = &rules.components[index];
            let mut values = defaults(known);
            for (name, text) in &c.fields {
                let result = match known.fields.iter().position(|f| f.name == *name) {
                    Some(i) => read_value(text, &known.fields[i].default, target).map(|v| values[i] = v),
                    // The engine knows more fields of its own components than Noira does.
                    None if index < COUNT => Ok(()),
                    None => {
                        let hint = did_you_mean(name, known.fields.iter().map(|f| f.name.as_str()));
                        Err(format!("`{}` has no field `{name}`.{hint}", c.name))
                    }
                };
                if let Err(message) = result {
                    errors.push(Error { pos: Pos { line: c.line, col: 1 }, message });
                }
            }
            parts[index] = Some(values);
        }
        all.push(parts);
    }
    if errors.is_empty() { Ok(all) } else { Err(errors) }
}

/// The same random numbers as NoirEngine's for the same seed (PCG32).
#[derive(Clone)]
pub struct Random(u64);

impl Random {
    const STEP: u64 = (0xda3e_39cb_94b9_5bdb << 1) | 1;

    pub fn new(seed: u64) -> Random {
        let mut r = Random(0);
        r.next();
        r.0 = r.0.wrapping_add(seed);
        r.next();
        r
    }
    pub fn next(&mut self) -> u32 {
        let old = self.0;
        self.0 = old.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(Self::STEP);
        let mixed = (((old >> 18) ^ old) >> 27) as u32;
        mixed.rotate_right((old >> 59) as u32)
    }
    /// From `min` up to but not including `max`.
    pub fn between(&mut self, min: f32, max: f32) -> f32 {
        let part = (self.next() >> 8) as f32 / (1 << 24) as f32;
        let v = min + (max - min) * part;
        if v >= max && max > min { max.next_down() } else { v }
    }
}

/// FNV-1a, 64 bits.
struct Hash(u64);

impl Hash {
    fn bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    fn number(&mut self, n: u32) {
        self.bytes(&n.to_le_bytes());
    }
    fn value(&mut self, value: &Value) {
        match value {
            // Which NaN a sum gives differs between machines, and no rule can tell them apart.
            Value::Number(n) => self.number(if n.is_nan() { f32::NAN.to_bits() } else { n.to_bits() }),
            Value::Bool(b) => self.number(u32::from(*b)),
            Value::Text(t) => {
                self.number(t.len() as u32);
                self.bytes(t.as_bytes());
            }
            Value::Color(c) => self.bytes(c),
            Value::Thing(id) => self.number(*id),
            Value::Nothing | Value::List(_) => unreachable!("fields don't hold these"),
        }
    }
}
