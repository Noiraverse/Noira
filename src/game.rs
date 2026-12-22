//! A running game: its entities, and the steps NoirEngine takes in a frame.

use std::collections::{HashMap, HashSet};
use std::mem::discriminant;
use std::rc::Rc;

use crate::ast::{Component, Default, Event};
use crate::check::did_you_mean;
use crate::engine::*;
use crate::rules::{Rules, Value, starting_value};
use crate::run::Host;
use crate::scene::read_value;
use crate::shared::{DT, Hash, Hashed, Play, Random, clamp};
use crate::{Error, Pos, SceneEntity};

/// For each of the rules' components, its field values if the entity has it.
pub type Parts = Vec<Option<Vec<Value>>>;

/// All values of one component. A copy shares them with the original until one of the two changes, so that keeping the
/// state from before a frame costs little.
#[derive(Clone, std::default::Default)]
struct Column {
    /// Which slots have the component. Both this and the fields end after the last slot that ever had it.
    has: Rc<Vec<bool>>,
    /// For each field, its value in every slot.
    fields: Vec<Rc<Vec<Value>>>,
}
impl Column {
    fn has(&self, slot: usize) -> bool {
        self.has.get(slot).is_some_and(|has| *has)
    }
    fn get(&self, slot: usize, field: usize) -> Option<&Value> {
        if self.has(slot) { Some(&self.fields.get(field)?[slot]) } else { None }
    }
    /// Only for a slot that has the component.
    fn number(&self, slot: usize, field: usize) -> f32 {
        self.fields[field][slot].number()
    }
    fn set(&mut self, slot: usize, field: usize, value: Value) {
        Rc::make_mut(&mut self.fields[field])[slot] = value;
    }
    fn part(&self, slot: usize) -> Option<Vec<Value>> {
        self.has(slot).then(|| self.fields.iter().map(|f| f[slot].clone()).collect())
    }
    fn put(&mut self, slot: usize, part: Vec<Value>) {
        if self.fields.is_empty() {
            self.fields = vec![Rc::default(); part.len()];
        }
        if slot >= self.has.len() {
            Rc::make_mut(&mut self.has).resize(slot + 1, false);
            self.fields.iter_mut().for_each(|f| Rc::make_mut(f).resize(slot + 1, Value::Nothing));
        }
        Rc::make_mut(&mut self.has)[slot] = true;
        part.into_iter().enumerate().for_each(|(field, value)| self.set(slot, field, value));
    }
    fn remove(&mut self, slot: usize) {
        if self.has(slot) {
            Rc::make_mut(&mut self.has)[slot] = false;
        }
    }
}

#[derive(Clone)]
struct World {
    /// The entity in each slot, or 0. Slots get used again as in NoirEngine.
    ids: Vec<u64>,
    /// How many entities have been in each slot and are gone. It tells them apart from the one that is here now.
    versions: Vec<u32>,
    /// The empty slots. The next entity takes the last one.
    free: Vec<u32>,
    /// One for each component that the rules know.
    columns: Vec<Column>,
    /// The entities that came from the scene.
    names: HashMap<String, u64>,
    frame: u32,
    random: Random,
    held: HashSet<String>,
    /// Went down this frame.
    pressed: HashSet<String>,
}

/// The components there are, and what is in them.
fn present(parts: Parts) -> impl Iterator<Item = (usize, Vec<Value>)> {
    parts.into_iter().enumerate().filter_map(|(component, part)| Some((component, part?)))
}

fn thing(slot: usize, version: u32) -> u64 {
    u64::from(version) << 32 | (slot as u64 + 1)
}

impl World {
    fn slot(&self, id: u64) -> Option<usize> {
        let slot = (id as u32).checked_sub(1)? as usize;
        self.ids.get(slot).filter(|here| **here == id).map(|_| slot)
    }
    /// Every slot with an entity that has all these components.
    fn with<const N: usize>(&self, components: [usize; N]) -> Vec<usize> {
        let slots = 0..self.ids.len();
        slots.filter(|slot| components.iter().all(|c| self.columns[*c].has(*slot))).collect()
    }
    fn parts(&self, slot: usize) -> Parts {
        self.columns.iter().map(|c| c.part(slot)).collect()
    }
    /// Every entity that is in the game.
    fn things(&self) -> impl Iterator<Item = u64> {
        self.ids.iter().copied().filter(|id| *id != 0)
    }
    fn add(&mut self, parts: impl Iterator<Item = (usize, Vec<Value>)>) -> u64 {
        let slot = self.free.pop().map_or(self.ids.len(), |slot| slot as usize);
        if slot == self.ids.len() {
            self.ids.push(0);
            self.versions.push(0);
        }
        self.ids[slot] = thing(slot, self.versions[slot]);
        parts.for_each(|(component, part)| self.columns[component].put(slot, part));
        self.ids[slot]
    }
    /// Steers what has a `Move`, by the actions that are held.
    fn steer(&mut self) {
        for slot in self.with([MOVE]) {
            let keys = &self.columns[MOVE];
            let push = |i: usize| f32::from(u8::from(self.held.contains(keys.fields[i][slot].text())));
            let (x, y) = (push(1) - push(0), push(3) - push(2));
            let speed = keys.number(slot, 4);
            self.columns[VELOCITY].put(slot, vec![Value::Number(x * speed), Value::Number(y * speed)]);
        }
    }
    /// Slows down what would leave its `Clamp`, so that it ends up on the edge.
    fn clamp(&mut self) {
        for slot in self.with([POSITION, VELOCITY, CLAMP]) {
            for axis in 0..2 {
                let limits = &self.columns[CLAMP];
                let (low, high) = (limits.number(slot, axis * 2), limits.number(slot, axis * 2 + 1));
                let (at, speed) =
                    (self.columns[POSITION].number(slot, axis), self.columns[VELOCITY].number(slot, axis));
                self.columns[VELOCITY].set(slot, axis, Value::Number(clamp(at, speed, low, high)));
            }
        }
    }
    fn motion(&mut self) {
        for slot in self.with([POSITION, VELOCITY]) {
            for axis in 0..2 {
                let (at, speed) =
                    (self.columns[POSITION].number(slot, axis), self.columns[VELOCITY].number(slot, axis));
                self.columns[POSITION].set(slot, axis, Value::Number(at + speed * DT));
            }
        }
    }
}

impl Host for World {
    fn get(&self, thing: u64, component: usize, field: usize) -> Option<Value> {
        self.columns.get(component)?.get(self.slot(thing)?, field).cloned()
    }
    fn set(&mut self, thing: u64, component: usize, field: usize, value: Value) -> Result<(), String> {
        if let Some(slot) = self.slot(thing)
            && self.columns[component].has(slot)
        {
            self.columns[component].set(slot, field, value);
        }
        Ok(())
    }
    fn alive(&self, thing: u64) -> bool {
        self.slot(thing).is_some()
    }
    fn all(&self, component: usize) -> Vec<u64> {
        self.columns[component].has.iter().zip(&self.ids).filter(|(has, _)| **has).map(|(_, id)| *id).collect()
    }
    fn spawn(&mut self, parts: Vec<(usize, Vec<Value>)>) -> Result<(), String> {
        self.add(parts.into_iter());
        Ok(())
    }
    fn destroy(&mut self, thing: u64) {
        if let Some(slot) = self.slot(thing) {
            self.ids[slot] = 0;
            self.versions[slot] += 1;
            self.columns.iter_mut().for_each(|c| c.remove(slot));
            self.free.push(slot as u32);
        }
    }
    fn named(&self, id: &str) -> u64 {
        self.names[id]
    }
    fn held(&self, action: &str) -> bool {
        self.held.contains(action)
    }
    fn pressed(&self, action: &str) -> bool {
        self.pressed.contains(action)
    }
    fn frame(&self) -> u32 {
        self.frame
    }
    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.random.between(low, high)
    }
    fn pick(&mut self, count: usize) -> usize {
        self.random.below(count)
    }
    /// There is no sound without a window.
    fn play(&mut self, _: &str, _: f32) {}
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
        let names = first_names(&scene);
        let parts = scene_parts(&rules, &scene)?;
        let mut world = World {
            ids: vec![],
            versions: vec![],
            free: vec![],
            columns: vec![Column::default(); rules.components.len()],
            names,
            frame: 0,
            random: Random::new(seed),
            held: HashSet::new(),
            pressed: HashSet::new(),
        };
        parts.into_iter().for_each(|p| _ = world.add(present(p)));
        Ok(Game { rules, scene, world, seed })
    }

    /// Plays one frame. An action in `input` goes down, or up when it ends in `:up`.
    /// After an error the frame is undone, so that the game can go on once its rules are fixed.
    pub fn step(&mut self, input: &[&str]) -> Result<(), Error> {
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
            self.rules.run(Event::Start, &mut self.world)?;
        }
        self.world.steer();
        self.rules.run(Event::Tick, &mut self.world)?;
        self.world.clamp();
        self.world.motion();
        self.rules.run(Event::Late, &mut self.world)?;
        self.world.frame += 1;
        Ok(())
    }
    /// Swaps in changed rules or a changed scene and keeps the game going.
    ///
    /// A value the game has changed stays. One that is still what it started as follows the new file.
    pub fn reload(&mut self, rules: Rules, scene: Vec<SceneEntity>) -> Result<(), Vec<Error>> {
        // What is new in the scene gets 0 until it has a slot.
        let known = |e: &SceneEntity| self.world.names.get(&e.id).copied();
        let mut names: HashMap<String, u64> = scene.iter().map(|e| (e.id.clone(), known(e).unwrap_or(0))).collect();
        // A target is stored as a slot, so the new ones need theirs before anything can refer to them.
        let mut world = self.world.clone();
        let gone: Vec<u64> = world.names.iter().filter(|(id, _)| !names.contains_key(*id)).map(|(_, t)| *t).collect();
        let mut gone: Vec<u64> = gone.into_iter().filter(|t| world.slot(*t).is_some()).collect();
        gone.sort_by_key(|t| *t as u32);
        gone.into_iter().for_each(|t| world.destroy(t));
        for e in &scene {
            if known(e).is_none() {
                names.insert(e.id.clone(), world.add([].into_iter()));
            }
        }
        let old_start =
            by_id(&self.scene, &self.world.names, starting_parts(&self.rules, &self.scene, &self.world.names)?);
        let new_start = by_id(&scene, &names, starting_parts(&rules, &scene, &names)?);
        let came_from: Vec<Option<usize>> =
            rules.components.iter().map(|c| self.rules.components.iter().position(|o| o.name == c.name)).collect();

        let new: HashSet<u64> = scene.iter().filter(|e| known(e).is_none()).map(|e| names[&e.id]).collect();
        let mut columns = vec![Column::default(); rules.components.len()];
        for id in world.things() {
            let slot = id as u32 as usize - 1;
            if new.contains(&id) {
                present(new_start[&id].clone()).for_each(|(component, part)| columns[component].put(slot, part));
                continue;
            }
            let parts = world.parts(slot);
            let merge = |(component, old_index): (usize, &Option<usize>)| {
                let new = &rules.components[component];
                let old = old_index.and_then(|i| Some((i, &self.rules.components[i], parts[i].as_ref()?)));
                let start = match new_start.get(&id) {
                    Some(start) => start[component].clone()?,
                    None => old.map(|_| defaults(new))?,
                };
                let Some((old_index, old, now)) = old else { return Some(start) };
                let old_started = old_start.get(&id).and_then(|start| start[old_index].clone());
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
            let merged = came_from.iter().enumerate().map(merge).collect();
            present(merged).for_each(|(component, part)| columns[component].put(slot, part));
        }
        world.columns = columns;
        world.names = names;
        self.world = world;
        self.rules = rules;
        self.scene = scene;
        Ok(())
    }

    /// A number that differs when any part of the game's state differs.
    pub fn hash(&self) -> u64 {
        let mut hash = Hash::new(self.world.frame, &self.world.random, &self.world.free);
        for (slot, version) in self.world.versions.iter().enumerate() {
            hash.number(*version);
            for (component, column) in self.world.columns.iter().enumerate().filter(|(_, c)| c.has(slot)) {
                hash.number(component as u32);
                column.fields.iter().for_each(|f| f[slot].add_to(&mut hash));
            }
        }
        hash.0
    }
    /// The whole state as text, exactly as NoirEngine's `World::dump` gives it.
    pub fn dump(&self) -> String {
        let mut out = format!(
            "frame {}\nseed {}\nrng {:016x} {:016x}\n",
            self.world.frame,
            self.seed,
            self.world.random.0,
            Random::STEP
        );
        let ids: HashMap<u64, &String> = self.world.names.iter().map(|(name, id)| (*id, name)).collect();
        for id in self.world.things() {
            let all = self.world.parts(id as u32 as usize - 1);
            out += &format!("entity {}\n", place(id));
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
            let mut parts: Vec<String> = self.rules.components.iter().zip(&all).filter_map(part).collect();
            parts.extend(ids.get(&id).map(|name| format!("  Name Name({name:?})\n")));
            parts.sort();
            out += &parts.concat();
        }
        out
    }
    /// The whole state in the form that `compiler/reload.noira` describes, for the tests of that file.
    #[doc(hidden)]
    pub fn state(&self) -> String {
        let line = |value: &Value| match value {
            Value::Number(n) => n.to_bits().to_string(),
            Value::Bool(b) => u8::from(*b).to_string(),
            Value::Text(t) => t.replace('\\', "\\\\").replace('\n', "\\n"),
            Value::Color(c) => u32::from_be_bytes(*c).to_string(),
            Value::Thing(id) => id.cast_signed().to_string(),
            Value::Nothing | Value::List(_) => unreachable!("fields don't hold these"),
        };
        let w = &self.world;
        let mut out = format!("noira-state 1\nframe {}\nrandom {}\n", w.frame, w.random.0.cast_signed());
        for c in &self.rules.components {
            out += &format!("component {}\n", c.name);
            for f in &c.fields {
                let kind = match &f.default {
                    Default::Number(_) => "number",
                    Default::Whole(_) => "whole",
                    Default::Bool(_) => "bool",
                    Default::Text(_) => "text",
                    Default::Color(_) => "color",
                    Default::Target(component) => component,
                };
                out += &format!("field {} {kind} {}\n", f.name, line(&starting_value(&f.default)));
            }
        }
        w.free.iter().for_each(|slot| out += &format!("free {slot}\n"));
        self.scene.iter().for_each(|e| out += &format!("name {} {}\n", e.id, w.names[&e.id].cast_signed()));
        for (slot, version) in w.versions.iter().enumerate() {
            let id = if w.ids[slot] == 0 { u64::from(*version) << 32 } else { w.ids[slot] };
            out += &format!("thing {}\n", id.cast_signed());
            for (component, part) in present(w.parts(slot)) {
                out += &format!("has {}\n", self.rules.components[component].name);
                part.iter().for_each(|value| out += &format!("= {}\n", line(value)));
            }
        }
        out
    }
    pub fn frame(&self) -> u32 {
        self.world.frame
    }
    /// How many entities there are.
    pub fn entities(&self) -> usize {
        self.world.things().count()
    }
    /// The scene's entities that show a text, and what it says now.
    pub fn texts(&self) -> Vec<(&str, &str)> {
        let text = |e: &SceneEntity| {
            let slot = self.world.slot(self.world.names[&e.id])?;
            self.world.columns[TEXT].get(slot, 0).map(Value::text)
        };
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

/// An entity as NoirEngine names it: its slot, and how often that was used before.
fn place(id: u64) -> String {
    format!("{}v{}", id as u32 - 1, id >> 32)
}

fn field_text(default: &Default, value: &Value) -> String {
    match value {
        Value::Number(n) if matches!(default, Default::Whole(_)) => format!("{n}"),
        Value::Number(n) => format!("{n:?}"),
        Value::Bool(b) => format!("{b}"),
        Value::Text(t) => format!("{t:?}"),
        Value::Color(c) => format!("{c:?}"),
        Value::Thing(0) => "none".into(),
        Value::Thing(id) => place(*id),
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

fn by_id(scene: &[SceneEntity], names: &HashMap<String, u64>, parts: Vec<Parts>) -> HashMap<u64, Parts> {
    scene.iter().map(|e| names[&e.id]).zip(parts).collect()
}

impl Play for Game {
    fn step(&mut self, input: &[&str]) -> Result<(), Error> {
        Game::step(self, input)
    }
    fn hash(&self) -> u64 {
        Game::hash(self)
    }
    fn texts(&self) -> Vec<(&str, &str)> {
        Game::texts(self)
    }
}

impl Hashed for Value {
    fn add_to(&self, hash: &mut Hash) {
        match self {
            Value::Number(n) => n.add_to(hash),
            Value::Bool(b) => b.add_to(hash),
            Value::Text(t) => t.add_to(hash),
            Value::Color(c) => c.add_to(hash),
            Value::Thing(id) => id.add_to(hash),
            Value::Nothing | Value::List(_) => unreachable!("fields don't hold these"),
        }
    }
}

/// The numbers the scene's entities get when a game starts.
fn first_names(scene: &[SceneEntity]) -> HashMap<String, u64> {
    scene.iter().enumerate().map(|(i, e)| (e.id.clone(), thing(i, 0))).collect()
}
/// What each entity in the scene has when a game starts.
pub fn scene_parts(rules: &Rules, scene: &[SceneEntity]) -> Result<Vec<Parts>, Vec<Error>> {
    starting_parts(rules, scene, &first_names(scene))
}

/// What each entity in the scene starts with, or every mistake in the scene's values.
fn starting_parts(
    rules: &Rules,
    scene: &[SceneEntity],
    names: &HashMap<String, u64>,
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
