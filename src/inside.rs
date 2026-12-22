
// What a game needs when its rules run inside NoirEngine. The engine keeps everything about its entities. An event
// takes that out, works on it where it is, and puts it back.

use noir_core::components::Name;
use noir_core::fields::{Column, FieldData};
use noir_core::scene::{ByName, Registry};
use noir_core::{Component, Entity, Slots, World as Engine};
use std::cell::Cell;

impl World {
    /// Takes over the engine's entities for one event.
    fn begin(engine: &mut Engine) -> Box<World> {
        let mut w = engine.remove_resource::<Box<World>>().unwrap_or_else(|| Box::new(World::new()));
        // An empty world takes its place until the event is over.
        std::mem::swap(&mut w.engine, engine);
        for (i, id) in NAMES.iter().enumerate() {
            let same = |e: &Entity| w.engine.get::<Name>(*e).is_some_and(|name| name.0 == *id);
            let e = w.names[i].filter(same).or_else(|| noir_core::scene::find(&w.engine, id));
            w.names[i] = e;
            w.things[i] = Thing(e.map_or(0, Entity::id));
        }
        w.look();
        w.take_slots();
        w.take();
        w.grow(w.ids.len().next_multiple_of(64));
        w.all_moved();
        w.touched = false;
        w
    }
    /// Gives them back, and says where the rules went wrong if they did.
    fn end(mut self: Box<World>, engine: &mut Engine, result: Result<(), Error>) -> Result<(), String> {
        self.put_slots();
        self.put();
        if std::mem::take(&mut self.touched) {
            self.engine.moved();
        }
        let result = result.map_err(|mut e| {
            // `missing` can't find out what a thing is called while the entities are out of the engine.
            if let Some((pos, thing, component)) = self.lost.take() {
                let id = Entity::from_id(thing.0).and_then(|e| Some(self.engine.get::<Name>(e)?.0.clone()));
                e = missing(pos, id.as_deref(), true, COMPONENTS[component]);
            }
            format!("main.noira:{e}")
        });
        std::mem::swap(&mut self.engine, engine);
        engine.insert_resource(self);
        result
    }
    fn take_slots(&mut self) {
        Slots { ids: self.ids, free: self.free } = self.engine.take_slots();
    }
    fn put_slots(&mut self) {
        let slots = Slots { ids: std::mem::take(&mut self.ids), free: std::mem::take(&mut self.free) };
        self.engine.put_slots(slots, &self.destroyed);
        self.destroyed.clear();
    }

    /// The way to a component that isn't a plain Rust type with these fields.
    fn by_name(&self, component: usize) -> Result<ByName, String> {
        let name = COMPONENTS[component];
        self.registry.by_name(name).ok_or_else(|| format!("compiled rules can't use `{name}` yet."))
    }
    /// Runs something that needs the entities in the engine.
    fn inside<R>(&mut self, work: impl FnOnce(&mut Engine) -> R) -> R {
        self.put_slots();
        let result = work(&mut self.engine);
        self.take_slots();
        result
    }
    /// Finds out which rows have such a component.
    fn look_for(&mut self, component: usize) {
        let has = &mut self.has[component];
        has.clear();
        let Some(of) = self.registry.by_name(COMPONENTS[component]) else { return };
        for e in of.entities(&self.engine) {
            let row = e.index() as usize;
            if has.len() <= row / 64 {
                has.resize(row / 64 + 1, 0);
            }
            mark(has, row);
        }
    }
    fn field(&mut self, component: usize, field: &str, row: usize) -> FieldData {
        let (of, e) = (self.by_name(component), Entity::from_id(self.ids[row]));
        let value = self.inside(|engine| of.ok()?.get(engine, e?, field));
        value.expect("the row has the component")
    }
    fn set_field(&mut self, pos: Pos, component: usize, field: &str, row: usize, value: FieldData) -> Result<(), Error> {
        let (of, e) = (self.by_name(component), Entity::from_id(self.ids[row]).expect("the row is in use"));
        self.inside(|engine| of?.set(engine, e, field, &value)).or_else(|message| fail(pos, message))
    }
    fn insert(&mut self, pos: Pos, component: usize, row: usize, values: &[(&str, FieldData)]) -> Result<(), Error> {
        let (of, e) = (self.by_name(component), Entity::from_id(self.ids[row]).expect("the row is in use"));
        self.inside(|engine| of?.insert(engine, e, values))
            .or_else(|message| fail(pos, format!("{}: {message}", COMPONENTS[component])))
    }

    #[cold]
    fn missing(&self, pos: Pos, thing: Thing, component: usize) -> Error {
        let name = self.things.iter().position(|t| *t == thing).map(|i| NAMES[i]);
        let alive = thing.here(self);
        if name.is_none() && alive {
            self.lost.set(Some((pos, thing, component)));
        }
        missing(pos, name, alive, COMPONENTS[component])
    }
    #[inline(always)]
    fn gone(&mut self, thing: Thing) {
        self.destroyed.push(thing.0);
    }
    fn frame(&self) -> u32 {
        self.engine.frame() as u32
    }
    fn between(&mut self, min: f32, max: f32) -> f32 {
        self.engine.rng.range_f32(min, max)
    }
    fn below(&mut self, count: usize) -> usize {
        self.engine.rng.next_u32() as usize % count
    }
    // shortcut: these look the action up every time. Find it once an event if a game asks that for each of many things.
    fn held(&self, action: &str) -> bool {
        self.engine.resource::<noir_core::input::Input>().is_some_and(|input| input.held(action))
    }
    fn pressed(&self, action: &str) -> bool {
        self.engine.resource::<noir_core::input::Input>().is_some_and(|input| input.pressed(action))
    }
    fn play(&mut self, sound: &str, volume: f32) {
        noir_core::audio::play(&mut self.engine, sound, volume, 0.0);
    }
}

// What `FieldData` holds, as rules have it.

const CHECKED: &str = "the checker makes sure of the type";

fn number(value: FieldData) -> f32 {
    match value {
        FieldData::Number(n) => n,
        FieldData::Whole(n) => n as f32,
        _ => unreachable!("{CHECKED}"),
    }
}
fn truth(value: FieldData) -> bool {
    if let FieldData::Bool(b) = value { b } else { unreachable!("{CHECKED}") }
}
fn text(value: FieldData) -> Text {
    if let FieldData::Text(text) = value { text } else { unreachable!("{CHECKED}") }
}
fn color(value: FieldData) -> Color {
    if let FieldData::Color(color) = value { color } else { unreachable!("{CHECKED}") }
}
fn target(value: FieldData) -> Thing {
    if let FieldData::Target(e) = value { Thing(e.map_or(0, Entity::id)) } else { unreachable!("{CHECKED}") }
}
