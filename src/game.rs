//! A running game: its entities, and the steps NoirEngine takes in a frame.

use std::collections::{HashMap, HashSet};
use std::mem::discriminant;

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

/// A place for an entity, which gets used again as in NoirEngine.
#[derive(Clone, std::default::Default)]
struct Slot {
    /// How many entities have been here and are gone. It tells them apart from the one that is here now.
    version: u32,
    /// `None` when nothing is here.
    parts: Option<Parts>,
}

#[derive(Clone)]
struct World {
    // shortcut: finding all things with a component looks at every entity. Compiled games do that faster.
    slots: Vec<Slot>,
    /// The empty slots. The next entity takes the last one.
    free: Vec<u32>,
    /// How many components the rules know.
    components: usize,
    /// The entities that came from the scene.
    names: HashMap<String, u64>,
    frame: u32,
    random: Random,
    held: HashSet<String>,
    /// Went down this frame.
    pressed: HashSet<String>,
}

fn thing(slot: usize, version: u32) -> u64 {
    u64::from(version) << 32 | (slot as u64 + 1)
}

impl World {
    fn slot(&self, id: u64) -> Option<usize> {
        let slot = (id as u32).checked_sub(1)? as usize;
        self.slots.get(slot).filter(|s| s.parts.is_some() && s.version == (id >> 32) as u32).map(|_| slot)
    }
    fn part(&self, id: u64, component: usize) -> Option<&Vec<Value>> {
        self.slots[self.slot(id)?].parts.as_ref()?.get(component)?.as_ref()
    }
    /// Every entity that is in the game.
    fn things(&self) -> impl Iterator<Item = (u64, &Parts)> {
        self.slots.iter().enumerate().filter_map(|(i, s)| Some((thing(i, s.version), s.parts.as_ref()?)))
    }
    fn alive(&mut self) -> impl Iterator<Item = &mut Parts> {
        self.slots.iter_mut().filter_map(|s| s.parts.as_mut())
    }
    fn add(&mut self, parts: Parts) -> u64 {
        let slot = self.free.pop().map_or(self.slots.len(), |slot| slot as usize);
        if slot == self.slots.len() {
            self.slots.push(Slot::default());
        }
        self.slots[slot].parts = Some(parts);
        thing(slot, self.slots[slot].version)
    }
    /// Steers what has a `Move`, by the actions that are held.
    fn steer(&mut self) {
        let World { slots, held, .. } = self;
        for parts in slots.iter_mut().filter_map(|s| s.parts.as_mut()) {
            let Some(keys) = &parts[MOVE] else { continue };
            let push = |i: usize| f32::from(u8::from(held.contains(keys[i].text())));
            let (x, y) = (push(1) - push(0), push(3) - push(2));
            let speed = keys[4].number();
            parts[VELOCITY] = Some(vec![Value::Number(x * speed), Value::Number(y * speed)]);
        }
    }
    /// Slows down what would leave its `Clamp`, so that it ends up on the edge.
    fn clamp(&mut self) {
        for parts in self.alive() {
            let [Some(p), Some(v), Some(limits)] = pick_parts(parts, [POSITION, VELOCITY, CLAMP]) else {
                continue;
            };
            for axis in 0..2 {
                let (at, low, high) = (p[axis].number(), limits[axis * 2].number(), limits[axis * 2 + 1].number());
                v[axis] = Value::Number(clamp(at, v[axis].number(), low, high));
            }
        }
    }
    fn motion(&mut self) {
        for parts in self.alive() {
            let [Some(p), Some(v)] = pick_parts(parts, [POSITION, VELOCITY]) else { continue };
            for axis in 0..2 {
                p[axis] = Value::Number(p[axis].number() + v[axis].number() * DT);
            }
        }
    }
}

impl Host for World {
    fn get(&self, thing: u64, component: usize, field: usize) -> Option<Value> {
        self.part(thing, component)?.get(field).cloned()
    }
    fn set(&mut self, thing: u64, component: usize, field: usize, value: Value) -> Result<(), String> {
        if let Some(slot) = self.slot(thing)
            && let Some(Some(part)) = self.slots[slot].parts.as_mut().map(|parts| &mut parts[component])
        {
            part[field] = value;
        }
        Ok(())
    }
    fn alive(&self, thing: u64) -> bool {
        self.slot(thing).is_some()
    }
    fn all(&self, component: usize) -> Vec<u64> {
        self.things().filter(|(_, parts)| parts[component].is_some()).map(|(id, _)| id).collect()
    }
    fn spawn(&mut self, parts: Vec<(usize, Vec<Value>)>) -> Result<(), String> {
        let mut all = vec![None; self.components];
        parts.into_iter().for_each(|(component, values)| all[component] = Some(values));
        self.add(all);
        Ok(())
    }
    fn destroy(&mut self, thing: u64) {
        if let Some(slot) = self.slot(thing) {
            self.slots[slot].parts = None;
            self.slots[slot].version += 1;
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
        let names = first_names(&scene);
        let parts = scene_parts(&rules, &scene)?;
        let mut world = World {
            slots: vec![],
            free: vec![],
            components: rules.components.len(),
            names,
            frame: 0,
            random: Random::new(seed),
            held: HashSet::new(),
            pressed: HashSet::new(),
        };
        parts.into_iter().for_each(|p| _ = world.add(p));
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
        world.components = rules.components.len();
        let gone: Vec<u64> = world.names.iter().filter(|(id, _)| !names.contains_key(*id)).map(|(_, t)| *t).collect();
        let mut gone: Vec<u64> = gone.into_iter().filter(|t| world.slot(*t).is_some()).collect();
        gone.sort_by_key(|t| *t as u32);
        gone.into_iter().for_each(|t| world.destroy(t));
        for e in &scene {
            if known(e).is_none() {
                names.insert(e.id.clone(), world.add(vec![]));
            }
        }
        let old_start =
            by_id(&self.scene, &self.world.names, starting_parts(&self.rules, &self.scene, &self.world.names)?);
        let new_start = by_id(&scene, &names, starting_parts(&rules, &scene, &names)?);
        let came_from: Vec<Option<usize>> =
            rules.components.iter().map(|c| self.rules.components.iter().position(|o| o.name == c.name)).collect();

        let new: HashSet<u64> = scene.iter().filter(|e| known(e).is_none()).map(|e| names[&e.id]).collect();
        for (i, slot) in world.slots.iter_mut().enumerate() {
            let (id, Some(parts)) = (thing(i, slot.version), slot.parts.as_mut()) else { continue };
            if new.contains(&id) {
                *parts = new_start[&id].clone();
                continue;
            }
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
            *parts = came_from.iter().enumerate().map(merge).collect();
        }
        world.names = names;
        self.world = world;
        self.rules = rules;
        self.scene = scene;
        Ok(())
    }

    /// A number that differs when any part of the game's state differs.
    pub fn hash(&self) -> u64 {
        let mut hash = Hash::new(self.world.frame, &self.world.random, &self.world.free);
        for slot in &self.world.slots {
            hash.number(slot.version);
            for (component, part) in slot.parts.iter().flatten().enumerate() {
                let Some(part) = part else { continue };
                hash.number(component as u32);
                part.iter().for_each(|v| v.add_to(&mut hash));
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
        for (id, all) in self.world.things() {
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
            let mut parts: Vec<String> = self.rules.components.iter().zip(all).filter_map(part).collect();
            parts.extend(ids.get(&id).map(|name| format!("  Name Name({name:?})\n")));
            parts.sort();
            out += &parts.concat();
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
