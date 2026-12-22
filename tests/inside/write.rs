//! `write FOLDER` writes a Rust module for every game, for `play.rs` to play. `write GAME FILE` does it for one
//! game's folder.

#[path = "../games/mod.rs"]
mod games;

use std::fs;
use std::path::Path;

use games::{Twin, change};
use noir_core::fields::{FieldData, Schema, intern};
use noir_core::scene::{FieldTexts, Registry, load};
use noira::{SceneComponent, SceneEntity, check_with, compile_module};

/// Uses what only the engine has, and what it keeps in other ways than Noira.
const PHYSICS: &str = "noira 1
component Crate n:whole=0 seen=0 note=\"\"
component Spin rate=3 turns:whole=2 color=#102030
on start
  spawn
    Position x=50 y=10
    Body
    Collider shape=\"ball\" r=5
    Crate
  fire.on = false
on tick
  if every(20) and count(all Crate) < 30
    spawn
      Position x=random(30, 70) y=random(0, 20)
      Body
      Collider shape=\"box\" w=random(4, 9) h=6
      Crate note=\"new\"
      Spin rate=random(-9, 9)
      Angle deg=random(0, 360)
      Light2d radius=30 color=#ff8040
      Image file=\"a.png\" cols=2 cell=1
  for s in all Spin
    s.deg += s.rate
    s.cell = s.turns
    s.radius = s.radius * 0.99
    s.turns += 1
    if s.turns > 40
      s.turns = 0
      s.kind = \"kinematic\"
  for c in all Crate
    if c.shape == \"ball\"
      c.r = c.r + 0.01
    if every(50) and c.n > 1
      destroy(c)
on late
  for c in all Crate
    if c.y > 85
      c.n += 1
      c.note = \"down\"
  for c in all Crate near floor within 40
    c.seen += 1
    if c.seen > 90
      destroy(c)
      spawn
        Position x=c_x() y=5
        Body kind=\"dynamic\"
        Collider shape=\"ball\" r=3
        Crate
  if frame() == 333
    floor.r = -1
fn c_x()
  return random(40, 60)
";
const PHYSICS_SCENE: &str = "noir-scene 1
[floor]
Position x=50 y=100
Body kind=fixed
Collider w=100 h=10
[fire]
Position
Emitter
";
/// The program that plays this gives `drone` and `player` an `Enemy` that the checker never sees.
const STRANGE: &str = "noira 1
component Enemy hp=1 n:whole=0
component Log sum=0
on start
  for i in 0..90
    spawn
      Position x=random(0, 300) y=random(0, 100)
      Velocity x=random(-20, 20)
      Enemy
on tick
  for e in all Enemy near player within 60
    drone.x = e.x + 1
    drone.y = e.y
    player.x += 0.5
    e.hp += 1
    log.sum = log.sum * 0.9 + e.x
  for e in all Enemy
    e.n += 1
    for f in all Enemy near e within 9
      drone.x += 3
      f.hp += 0.5
      if f.hp > 70 and f != player and f != drone
        destroy(f)
  if count(all Enemy) < 60
    spawn
      Position x=drone.x y=drone.y
      Enemy hp=log.sum
  player.x = player.x % 300
";
const STRANGE_SCENE: &str = "noir-scene 1
[player]
Position x=100 y=50
[a]
Position x=1
[log]
Log
[drone]
Position x=500 y=50
";

fn registry(source: &str) -> noir_core::scene::Registry {
    use noir_core::fields::{FieldData, intern};
    use noira::FieldDefault;
    let mut r = noir_core::scene::Registry::new();
    noir_physics::register(&mut r);
    for c in noira::declared(source).unwrap() {
        let field = |f: &noira::Field| {
            let default = match f.default.clone() {
                FieldDefault::Number(n) => FieldData::Number(n),
                FieldDefault::Whole(n) => FieldData::Whole(n),
                FieldDefault::Bool(b) => FieldData::Bool(b),
                FieldDefault::Text(t) => FieldData::Text(t.into()),
                FieldDefault::Color(c) => FieldData::Color(c),
                FieldDefault::Target(_) => FieldData::Target(None),
            };
            (intern(&f.name), default)
        };
        r.declare(&c.name, c.fields.iter().map(field).collect()).unwrap();
    }
    r
}
/// The same as `noir_rules` does it.
fn engine_check(source: &str, scene: &str) -> Result<noira::Rules, String> {
    use noir_core::fields::{FieldData, Schema};
    noira::declared(source).map_err(|e| e.message)?;
    let r = registry(source);
    let world = noir_core::scene::load(scene, &r, 1).map_err(|e| e.to_string())?.world;
    let line = |(name, schema): (&str, Schema)| {
        let field = |(name, default): &(&str, FieldData)| match default {
            FieldData::Whole(n) => format!(" {name}:whole={n}"),
            FieldData::Text(t) => format!(" {name}=\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\"")),
            value => format!(" {name}={}", value.text()),
        };
        format!("component {name}{}\n", schema.iter().map(field).collect::<String>())
    };
    let components: String = r.engine_schemas().into_iter().map(line).collect();
    let entity = |e| {
        let kept = r.keep(&world, e);
        let component = |(name, fields): (&str, noir_core::scene::FieldTexts)| SceneComponent {
            name: name.into(),
            line: 0,
            fields: fields.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        };
        Some(SceneEntity {
            id: kept.name?.0,
            line: 0,
            components: kept.components.into_iter().map(component).collect(),
        })
    };
    let scene: Vec<_> = world.entities().into_iter().filter_map(entity).collect();
    check_with(source, &scene, &[], &components).map_err(|e| format!("{e:?}"))
}

/// Counts past what an `f32` can. `play.rs` lets the engine do the same.
const COUNTS: &str = "noira 1
on tick
  add(score, 1)
  add(part, 0.1)
  add(done, 1)
  add(down, -3)
";
const COUNTS_SCENE: &str = "noir-scene 1
[score]
Counter value=16777214 label=N
Text text=\"\"
[part]
Counter value=0.5
Text text=\"\"
[done]
Counter value=16777214 end_at=16777219 end_text=END
Text text=\"\"
[down]
Counter value=4294967301 end_at=4294967290 end_text=END
Text text=\"\"
";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, game, file] = &args[..] {
        let read = |name: &str| fs::read_to_string(format!("{game}/{name}")).unwrap().replace('\r', "");
        let rules = engine_check(&read("main.na"), &read("main.scene")).unwrap();
        fs::write(file, compile_module(&rules, "main.na").unwrap()).unwrap();
        return;
    }
    let out = Path::new(&args[1]);
    let (changed, seed) = games::asked();
    let mut random = games::dice(seed);
    let (mut twins, mut lengths) = games::games(changed, &mut random);
    let replay = "noir-replay 1\nseed 3\nframes 340\n";
    for (source, scene) in [(PHYSICS, PHYSICS_SCENE), (STRANGE, STRANGE_SCENE)] {
        let mut sources = vec![source.to_string()];
        while sources.len() <= changed / 2 {
            let other = change(source, &mut random);
            if other != source && engine_check(&other, scene).is_ok() {
                sources.push(other);
            }
        }
        for source in sources {
            twins.push(Twin { source, scene: scene.into(), replay: replay.into() });
            lengths.push(340);
        }
    }
    let (mut mods, mut list, mut n) = (String::new(), String::new(), 0);
    for (twin, frames) in twins.iter().zip(lengths) {
        // A changed game can have a scene with components that it no longer declares. The engine wants those.
        let Ok(rules) = engine_check(&twin.source, &twin.scene) else { continue };
        // So that `play.rs` can say how many entities to take at a time.
        let wide = "std::arch::is_x86_feature_detected!(\"avx2\")";
        let module = compile_module(&rules, "main.na").unwrap().replace(wide, "crate::wide()");
        fs::write(out.join(format!("g{n}.rs")), module).unwrap();
        mods += &format!("#[path = \"g{n}.rs\"]\nmod g{n};\n");
        let (Twin { source, scene, replay }, strange) = (twin, twin.scene == STRANGE_SCENE);
        list += &format!(
            "    Game {{ parts: [g{n}::start, g{n}::tick, g{n}::late], source: {source:?}, scene: {scene:?}, \
             replay: {replay:?}, frames: {frames}, strange: {strange} }},\n"
        );
        n += 1;
    }
    let counts = compile_module(&engine_check(COUNTS, COUNTS_SCENE).unwrap(), "main.na").unwrap();
    fs::write(out.join("counts.rs"), counts).unwrap();
    mods += "#[path = \"counts.rs\"]\nmod counts;\n";
    mods += &format!(
        "pub static COUNTS: Game = Game {{ parts: [counts::start, counts::tick, counts::late], \
         source: {COUNTS:?}, scene: {COUNTS_SCENE:?}, replay: \"\", frames: 9, strange: false }};\n"
    );
    let list = format!("use super::*;\n{mods}\npub static GAMES: &[Game] = &[\n{list}];\n");
    fs::write(out.join("list.rs"), list).unwrap();
}
