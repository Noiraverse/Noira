use std::fs;
use std::process::Command;

use noira::{Event, Game, Host, Value, check, check_with, declared, read_replay, read_scene};

const SCENE: &str = "noir-scene 1
view 320 180
[player]
Position x=10 y=20
Velocity
Sprite w=4 h=4
[score]
Text
Counter label=\"HP \" end_at=5 end_text=DONE
[orc]
Position x=100
Enemy hp=7 target=player
";

fn game(source: &str, scene: &str) -> Game {
    let scene = read_scene(scene).unwrap();
    let rules = check(source, &scene).unwrap_or_else(|e| panic!("{source}\n{e:?}"));
    Game::new(rules, scene, 42).unwrap_or_else(|e| panic!("{e:?}"))
}

fn rules(body: &str) -> String {
    format!("noira 1\ncomponent Enemy hp=3 n:whole=1 target:Position\n{body}")
}

/// Runs `lines` in the first frame and gives back the error that stops it.
fn stops(lines: &str) -> String {
    let body = format!("on tick\n  {}\n", lines.replace('\n', "\n  "));
    game(&rules(&body), SCENE).step(&[]).expect_err(lines).to_string()
}

/// Each line is a condition that must hold.
#[test]
fn values_come_out_right() {
    for (setup, holds) in [
        ("", "7 % 4 == 3 and -7 % 4 == -3 and 1 - 2 - 3 == -4 and 2 + 3 * 4 == 14"),
        ("", "sign(-3) == -1 and sign(0) == 0 and sign(9) == 1"),
        ("", "min(2, 1) == 1 and max(2, 1) == 2 and abs(-2) == 2 and floor(-1.5) == -2"),
        ("", "sqrt(9) == 3 and hypot(3, 4) == 5 and sin(0) == 0 and cos(0) == 1"),
        // Dividing by zero is no mistake.
        (
            "let inf = 1 / 0\nlet nan = 0 / 0",
            "inf > 1 and -inf < 1 and nan != nan and min(nan, 1) == 1 and min(1, nan) != 1",
        ),
        ("", "every(1) and frame() == 0 and count(all Enemy) == 1"),
        ("", "orc.hp == 7 and orc.n == 1 and orc.target == player and player.y == 20"),
        ("let l = [[1, 2], [3]]", "l[0][1] == 2 and l == [[1, 2], [3]] and l != [[1]]"),
        ("let n = 0\nfor i in -2..3\n  if i == 1\n    continue\n  n += i", "n == -1"),
        ("let n = 0\nfor i in 3..0\n  n = 1", "n == 0"),
        // A loop visits what was there when it began, and skips what is destroyed on the way.
        (
            "for i in 0..3\n  spawn\n    Enemy hp=i\nlet seen = 0\nfor e in all Enemy\n  seen += 1\n  spawn\n    Enemy\n  if seen == 1\n    destroy(pick([orc]))\n    clear(all Enemy)",
            "seen == 1 and count(all Enemy) == 0",
        ),
        // Exactly at the distance is not near.
        ("let n = 0\nfor e in all Enemy near player within hypot(90, 20)\n  n = 1", "n == 0"),
        ("let n = 0\nfor e in all Enemy near player within 93\n  n = 1", "n == 1"),
        ("destroy(player)\ndestroy(player)", "not player and not orc.target and orc"),
        ("let n = add(score, 2)", "n == 2 and score.Text.text == \"HP 2\""),
        ("let n = add(score, 9)", "n == 5 and score.Text.text == \"DONE\""),
        (
            "spawn\n  Position x=11 y=20\n  Sprite w=1 h=1\n  Enemy hp=0\nlet e = pick(all Enemy)\nfor other in all Enemy\n  if other.hp == 0\n    e = other",
            "overlap(e, player) and overlap(player, player)",
        ),
        ("let r = random(5, 6)", "r >= 5 and r < 6"),
        // The right side is left alone once the left side settles it.
        ("destroy(score)", "true or add(score, 1) == 0"),
    ] {
        let test = format!("{setup}\nif not ({holds})\n  let fail = [0][1]");
        let body = format!("on tick\n  {}\n", test.trim_start().replace('\n', "\n  "));
        if let Err(e) = game(&rules(&body), SCENE).step(&[]) {
            panic!("{body}\n{e}");
        }
    }
}

#[test]
fn mistakes_while_running_say_where() {
    for (lines, expected) in [
        (
            "destroy(player)\nplayer.x = 1",
            "5:10: `player` was destroyed, so it can't be used here. Check it first with `if`.",
        ),
        ("for e in all Position\n  e.vx = 1", ""),
        ("orc.n = 1.5", "4:7: `n` holds a whole number from 0 to 16777216, and this is 1.5."),
        ("orc.n -= 2", "4:7: `n` holds a whole number from 0 to 16777216, and this is -1."),
        ("let a = [1, 2][2]", "4:18: this list has 2 items, counted from 0, and none at 2."),
        ("let a = [1, 2][0.5]", "4:18: this list has 2 items, counted from 0, and none at 0.5."),
        (
            "clear(all Enemy)\nlet e = pick(all Enemy)",
            "5:11: there is nothing to pick from. Check that `count(...)` is above 0 first.",
        ),
        ("if every(0)\n  return", "4:6: `every` takes a whole number of frames from 1 up, and this is 0."),
        (
            "for i in 0..1 / 2\n  return",
            "4:12: a range goes between whole numbers up to 16777216, and one of these is 0.5. `floor` drops the part after the dot.",
        ),
        ("show(player, \"\")", "4:3: `player` has no `Text`."),
    ] {
        let found = stops(lines);
        if expected.is_empty() {
            assert!(found.ends_with("`orc` has no `Velocity`."), "{found}");
        } else {
            assert_eq!(found, expected, "{lines}");
        }
    }
}

#[test]
fn scene_mistakes_name_the_line() {
    let errors = |lines: &str| {
        let scene = format!("noir-scene 1\n[a]\nPosition\n[b]\n{lines}\n");
        let scene = match read_scene(&scene) {
            Ok(scene) => scene,
            Err(e) => return e.to_string(),
        };
        let rules = check(&rules("on tick\n  return\n"), &scene).unwrap();
        Game::new(rules, scene, 1).err().unwrap()[0].to_string()
    };
    for (lines, expected) in [
        ("Enemy hq=1", "5:1: `Enemy` has no field `hq`. Did you mean `hp`?"),
        ("Enemy hp=lots", "5:1: expected a number, not `lots`."),
        ("Enemy n=1.5", "5:1: expected a whole number from 0 to 16777216, not `1.5`."),
        ("Enemy target=b", "5:1: expected the id of an entity with `Position`, not `b`."),
        ("Sprite color=red", "5:1: expected a color such as `#ff8800`, not `red`."),
        ("Enemy\nEnemy", "6:1: `b` already has a `Enemy` on line 5."),
        ("[a]", "5:1: the id `a` is already used on line 2."),
        ("Text text=\"a", "5:1: a `\"` is never closed on this line."),
        ("Enemy 5", "5:1: expected `field=value`, not `5`."),
    ] {
        assert_eq!(errors(lines), expected);
    }
}

fn example(name: &str) -> (String, String) {
    let read = |file: &str| fs::read_to_string(format!("examples/{name}/{file}")).unwrap();
    (read("main.na"), read("main.scene"))
}

/// The replays were recorded with the Rust versions of these games in NoirEngine, and must end the same way here.
#[test]
fn recorded_games_end_as_they_did_in_noirengine() {
    for (name, id, text) in
        [("flappy", "score", "SCORE 10"), ("swarm", "banner", "WAVE CLEAR"), ("asteroids", "banner", "FIELD CLEAR")]
    {
        let (source, scene) = example(name);
        let replay = read_replay(&fs::read_to_string(format!("examples/{name}/exam.replay")).unwrap()).unwrap();
        let play = |reload_every: Option<u32>| {
            let mut game = game(&source, &scene);
            let mut hashes = vec![];
            for frame in 0..replay.frames {
                if reload_every.is_some_and(|n| frame % n == 0) {
                    let scene = read_scene(&scene).unwrap();
                    game.reload(check(&source, &scene).unwrap(), scene).unwrap();
                }
                game.step(&replay.at(frame)).unwrap();
                hashes.push(game.hash());
            }
            assert!(game.texts().contains(&(id, text)), "{name}: {:?}", game.texts());
            hashes
        };
        let hashes = play(None);
        assert_eq!(hashes, play(None), "{name} plays the same twice");
        assert_eq!(hashes, play(Some(7)), "{name}: reloading an unchanged file changes nothing");
    }
}

#[test]
fn replays_are_read_or_refused() {
    let replay =
        read_replay("# made by hand\n\nnoir-replay 1\nseed 7\n# hi\nframes 9\ninput 3 fire\ninput 3 pointer:1,2\n")
            .unwrap();
    assert_eq!((replay.seed, replay.frames, replay.at(3)), (7, 9, vec!["fire"]));
    let refused = |text: &str| read_replay(text).err().unwrap();
    assert_eq!(refused("seed 7\n"), "1: the first line must be `noir-replay 1`.");
    assert_eq!(refused("noir-replay 1\nframes 9\n"), "1: this replay has no `seed` line.");
    assert_eq!(
        refused("noir-replay 1\ninput 0 stick:left:1,0\n"),
        "2: Noira can't play the input of a gamepad stick yet."
    );
}

/// The engine steers without a `Velocity` line too, and a `Clamp` stops at its edge.
#[test]
fn the_engine_steers_and_stops() {
    let source = "noira 1\non late\n  let v = ship.vx\n  show(at, \"\")\n  set(at, ship.x)\n";
    let mut game = game(source, "[ship]\nPosition x=1\nMove speed=60\nClamp max_x=3\n[at]\nText\nCounter\n");
    for (input, x) in [(&["right"][..], "2"), (&[], "3"), (&[], "3"), (&["right:up", "left"], "2")] {
        game.step(input).unwrap();
        assert_eq!(game.texts(), [("at", x)]);
    }
}

#[test]
fn a_reload_keeps_what_the_game_changed() {
    let source = "noira 1\ncomponent Enemy speed=30 hp=3\non start\n  spawn\n    Enemy hp=9\non tick\n  orc.x += 1\n  orc.hp -= 1\n";
    let scene = "[orc]\nPosition x=5 y=5\nEnemy\n[label]\nText text=hi\n";
    let mut game = game(source, scene);
    game.step(&[]).unwrap();
    // The new rules check what they were given, and stop the game if it is wrong.
    let mut reload = |components: &str, scene: &str, holds: &str| {
        let source = format!(
            "noira 1\n{components}\non start\n  let a = [0][1]\non tick\n  if not ({holds})\n    let a = [0][1]\n"
        );
        let scene = read_scene(scene).unwrap();
        let rules = check(&source, &scene).unwrap_or_else(|e| panic!("{holds}: {e:?}"));
        game.reload(rules, scene).unwrap();
        game.step(&[]).unwrap_or_else(|e| panic!("{holds}: {e}"));
    };
    // `x` and `hp` were changed by the game. `y` and `speed` were not, so they follow the file.
    let moved = "[orc]\nPosition x=50 y=60\nEnemy\n[label]\nText text=hi\n";
    let enemy = "component Enemy hp=100 speed=45 armor=2";
    reload(enemy, moved, "orc.x == 6 and orc.y == 60 and orc.hp == 2 and orc.speed == 45 and orc.armor == 2");
    reload(enemy, moved, "count(all Enemy) == 2");
    // A field of another type starts over.
    reload("component Enemy hp=true", moved, "orc.hp");
    // A new component and a new entity come in, and a removed one leaves.
    let added = "[orc]\nPosition x=50 y=60\nEnemy\nBoss rage=4\n[pet]\nPosition x=1\n";
    let both = "component Enemy hp=true\ncomponent Boss rage=1";
    reload(both, added, "orc.rage == 4 and orc.x == 6 and pet.x == 1 and count(all Text) == 0");
}

#[test]
fn a_failed_frame_or_reload_changes_nothing() {
    let mut game = game(&rules("on tick\n  orc.hp -= 1\n  if orc.hp < 6\n    let a = [0][1]\n"), SCENE);
    game.step(&[]).unwrap();
    let hash = game.hash();
    game.step(&["fire"]).unwrap_err();
    assert_eq!((game.hash(), game.frame()), (hash, 1));
    let scene = read_scene("[orc]\nPosition x=wide\n").unwrap();
    let rules = check(&rules("on tick\n  return\n"), &scene).unwrap();
    game.reload(rules, scene).unwrap_err();
    assert_eq!(game.hash(), hash);
}

#[test]
fn the_command_prints_the_last_hash_or_all() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_noira")).args(args).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    let flappy = "examples/flappy/main.na";
    let (code, out, _) = run(&["run", flappy, "--replay", "examples/flappy/exam.replay"]);
    let short: Vec<&str> = out.lines().collect();
    assert_eq!((code, short.len()), (0, 1 + 3));
    assert!(short.contains(&"score: SCORE 10"));
    let (code, all, _) = run(&["run", flappy, "--hashes", "--replay", "examples/flappy/exam.replay"]);
    let all: Vec<&str> = all.lines().collect();
    assert_eq!((code, all.len()), (0, 1125 + 3));
    assert_eq!(short[0], all[1124].replace("1124 ", "1125 frames, hash "));
    assert_eq!(short[1..], all[1125..]);
    // Passes the checker, but would need more stack than there is.
    let mut deep = String::from("noira 1\non tick\n  f0()\nfn f60()\n  return 1\n");
    for i in 0..60 {
        let sum = "1 + ".repeat(60);
        let line = (0..20).fold(format!("f{}()", i + 1), |inner, _| format!("({inner}{})", " + 1".repeat(60)));
        deep += &format!("fn f{i}()\n  return {sum}{line}\n");
    }
    let file = std::env::temp_dir().join(format!("noira-deep-{}.noira", std::process::id()));
    fs::write(&file, deep).unwrap();
    let (code, _, errors) = run(&["run", file.to_str().unwrap(), "--frames", "1"]);
    fs::remove_file(&file).unwrap();
    assert!(code == 1 && errors.contains("too many calls are inside each other"), "{code} {errors}");
    let (code, out, _) = run(&["run", flappy, "--frames", "2"]);
    assert_eq!((code, out.lines().count()), (0, 1 + 3));
    // Without an end there is no last frame.
    assert_eq!(run(&["run", flappy, "--hashes"]).0, 2);
    assert_eq!(run(&["check", flappy]).0, 0);
    assert_eq!(run(&["run", "examples/nothing.na"]).0, 2);
    assert_eq!(run(&["run", flappy, "--frames"]).0, 2);
}

#[test]
fn a_noira_file_can_end_in_three_ways() {
    let folder = std::env::temp_dir().join(format!("noira-endings-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let check = |args: &[&str]| {
        let out =
            Command::new(env!("CARGO_BIN_EXE_noira")).arg("check").args(args).current_dir(&folder).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap())
    };
    let (code, text) = check(&[]);
    assert!(code == 2 && text.contains("no main.na in this folder"), "{text}");
    // Each one that is added counts more than those before it.
    let mut others = vec![];
    for ending in noira::EXTENSIONS.iter().rev() {
        let file = format!("main.{ending}");
        fs::write(folder.join(&file), "noira 1\non tick\n  let a = frame()\n").unwrap();
        let (code, text) = check(&[]);
        assert!(code == 0 && text.contains(&format!("{file}: ok")), "{text}");
        for other in &others {
            assert!(text.contains(&format!("warning: {other} is ignored, because {file} is here too.")), "{text}");
        }
        assert_eq!(text.matches("warning").count(), others.len());
        others.push(file);
    }
    // One that is named is used, whatever else is there.
    let (code, text) = check(&["main.noira"]);
    assert!(code == 0 && text.contains("main.noira: ok") && !text.contains("warning"), "{text}");
    assert_eq!(noira::EXTENSIONS, ["na", "noi", "noira"]);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn recorded_games_match_noirengines_checkpoints() {
    for (name, count) in [("flappy", 18), ("swarm", 22), ("asteroids", 11)] {
        let (source, scene) = example(name);
        let text = fs::read_to_string(format!("examples/{name}/exam.replay")).unwrap();
        let replay = read_replay(&text).unwrap();
        let mut game = game(&source, &scene);
        let mut matched = 0;
        for frame in 0..replay.frames {
            game.step(&replay.at(frame)).unwrap();
            let dump = game.dump();
            let hash =
                dump.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
            if let Some(line) = text.lines().find(|l| l.starts_with(&format!("checkpoint {} ", frame + 1))) {
                assert!(line.ends_with(&format!(" {hash:016x}")), "{name}: {line}, not {hash:016x}\n{dump}");
                matched += 1;
            }
        }
        assert_eq!(matched, count, "{name}");
    }
}

/// Slots are used as in NoirEngine: the last one that was freed comes first, and loops go by slot.
#[test]
fn entities_go_by_slot() {
    let source = "noira 1
component Item n=0
component Log said=\"\"
fn make(n)
  spawn
    Item n=n
fn note(n)
  add(log, n)
  log.said = log.Text.text
on start
  for i in 0..5
    make(i)
on tick
  let old = pick(all Item)
  for item in all Item
    if item.n == 1 or item.n == 3
      destroy(item)
      make(item_number())
  for item in all Item
    note(item.n)
  if old
    note(1000)
fn item_number()
  return 10 + count(all Item)
";
    let scene = "noir-scene 1\n[log]\nText\nCounter\nLog\n";
    let mut game = game(source, scene);
    game.step(&[]).unwrap();
    // Items 1 and 3 were in slots 2 and 4. A new one takes the slot at once, and the running loop skips it.
    let items: Vec<String> = game
        .dump()
        .split("entity ")
        .filter_map(|e| Some(format!("{} {}", e.split_once('\n')?.0, e.split_once("Item { n: ")?.1.split_once(' ')?.0)))
        .collect();
    assert_eq!(items, ["1v0 0.0", "2v1 14.0", "3v0 2.0", "4v1 14.0", "5v0 4.0"]);
}

/// A host with one entity that keeps a speed, and refuses a negative one. It can also have a counter with a text,
/// as its second and third component.
#[derive(Default)]
struct Tiny {
    speed: f32,
    spawned: usize,
    count: f64,
    end: f64,
    text: String,
}
impl Host for Tiny {
    fn get(&self, thing: u64, component: usize, field: usize) -> Option<Value> {
        Some(match (thing, component, field) {
            (7, 0, 0) => Value::Number(self.speed),
            (7, 1, 0) => Value::Number(self.count as f32),
            (7, 1, 1) => Value::Text("N ".into()),
            (7, 1, 2) => Value::Number(self.end as f32),
            (7, 1, 3) => Value::Text("END".into()),
            (7, 2, 0) => Value::Text(self.text.as_str().into()),
            _ => return None,
        })
    }
    fn get_amount(&self, _: u64, _: usize, field: usize) -> Option<f64> {
        Some(if field == 0 { self.count } else { self.end })
    }
    fn set_amount(&mut self, _: u64, _: usize, _: usize, value: f64) -> Result<(), String> {
        self.count = value;
        Ok(())
    }
    fn set(&mut self, _: u64, component: usize, _: usize, value: Value) -> Result<(), String> {
        if let (2, Value::Text(text)) = (component, &value) {
            self.text = text.to_string();
            return Ok(());
        }
        let Value::Number(n) = value else { return Err("not a number".into()) };
        if n < 0.0 {
            return Err(format!("a speed can't be {n}."));
        }
        self.speed = n;
        Ok(())
    }
    fn alive(&self, thing: u64) -> bool {
        thing == 7
    }
    fn all(&self, component: usize) -> Vec<u64> {
        if component == 0 { vec![7] } else { vec![] }
    }
    fn spawn(&mut self, parts: Vec<(usize, Vec<Value>)>) -> Result<(), String> {
        self.spawned += 1;
        if parts.len() > 1 { Err("only one component fits.".into()) } else { Ok(()) }
    }
    fn destroy(&mut self, _: u64) {}
    fn named(&self, _: &str) -> u64 {
        7
    }
    fn held(&self, _: &str) -> bool {
        false
    }
    fn pressed(&self, _: &str) -> bool {
        false
    }
    fn frame(&self) -> u32 {
        0
    }
    fn random(&mut self, low: f32, _: f32) -> f32 {
        low
    }
    fn pick(&mut self, _: usize) -> usize {
        0
    }
    fn play(&mut self, _: &str, _: f32) {}
}

#[test]
fn rules_run_on_another_programs_state() {
    let scene = read_scene("noir-scene 1\n[car]\nEngine\n").unwrap();
    let source = "noira 1
component Wheel size=2
on start
  for e in all Engine
    e.Engine.speed += 5
  spawn
    Wheel size=3
on tick
  car.Engine.speed -= 20
on late
  spawn
    Wheel
    Engine
";
    assert_eq!(declared(source).unwrap()[0].name, "Wheel");
    let rules = check_with(source, &scene, &[], "component Engine speed=1\n").unwrap();
    assert_eq!(rules.components().iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Engine", "Wheel"]);
    assert_eq!(rules.own_components().len(), 1);
    let mut tiny = Tiny { speed: 1.0, ..Tiny::default() };
    rules.run(Event::Start, &mut tiny).unwrap();
    assert_eq!((tiny.speed, tiny.spawned), (6.0, 1));
    assert_eq!(rules.run(Event::Tick, &mut tiny).unwrap_err().to_string(), "9:14: a speed can't be -14.");
    assert_eq!(rules.run(Event::Late, &mut tiny).unwrap_err().to_string(), "11:3: only one component fits.");
}

#[test]
fn a_counter_counts_as_far_as_its_host_can() {
    let scene = read_scene("noir-scene 1\n[score]\nCounter\nText\n").unwrap();
    let engine = "component Engine speed=1\ncomponent Counter value=0 label=\"\" end_at=-1 end_text=\"\"\ncomponent Text text=\"\"\n";
    let play = |line: &str, count: f64, end: f64| {
        let rules = check_with(&format!("noira 1\non tick\n  {line}\n"), &scene, &[], engine).unwrap();
        let mut tiny = Tiny { count, end, ..Tiny::default() };
        rules.run(Event::Tick, &mut tiny).unwrap();
        (tiny.count, tiny.text)
    };
    let is = |count: f64, text: &str| (count, text.to_string());
    // An `f32` would stay at 16777216.
    assert_eq!(play("add(score, 1)", 16_777_216.0, -1.0), is(16_777_217.0, "N 16777217"));
    assert_eq!(play("add(score, -1)", 4_294_967_297.0, -1.0), is(4_294_967_296.0, "N 4294967296"));
    // It ends at exactly the number it should.
    assert_eq!(play("add(score, 1)", 16_777_216.0, 16_777_218.0), is(16_777_217.0, "N 16777217"));
    assert_eq!(play("add(score, 5)", 16_777_217.0, 16_777_219.0), is(16_777_219.0, "END"));
    // A sum with a fraction is that of two `f32`s.
    let tenth = f64::from(0.1f32 + 0.2f32);
    assert_eq!(play("add(score, 0.2)", 0.1f32.into(), -1.0), is(tenth, &format!("N {}", 0.1f32 + 0.2)));
    assert_eq!(play("set(score, 3)", 16_777_217.0, -1.0), is(3.0, "N 3"));
}

#[test]
fn engine_components_can_use_any_field_name() {
    let mut scene = read_scene("noir-scene 1\n[fire]\nEmitter on=false\nSize x=2\nMotor\n").unwrap();
    let engine = "component Emitter on=true rate=5\ncomponent Size x=1\ncomponent Motor speed=3\n";
    let first = |source: &str, scene: &[_], others: &[_]| match check_with(source, scene, others, engine) {
        Ok(_) => "fine".into(),
        Err(errors) => errors[0].to_string(),
    };
    let source = "noira 1
on tick
  fire.on = not fire.Emitter.on
  fire.rate += 1
  spawn
    Emitter on=false
";
    assert_eq!(first(source, &scene, &[]), "fine");
    assert_eq!(
        first("noira 1\ncomponent Own on=true\n", &scene, &[]),
        "2:15: `on` is a word Noira uses itself; pick another name."
    );
    assert!(first("noira 1\non tick\n  fire.x = 1\n", &scene, &[]).contains("has no field `x`"));

    // What a thing can have also comes from other scenes, but their ids aren't names.
    let source = "noira 1\ncomponent Rock speed=1\non tick\n  for r in all Rock\n    r.speed += 1\n";
    let others = read_scene("noir-scene 1\n[boulder]\nRock\nMotor\n").unwrap();
    assert_eq!(first(source, &scene, &[]), "fine");
    let both = "5:7: `.speed` could be `.Rock.speed` or `.Motor.speed`. Write the one you mean.";
    assert_eq!(first(source, &scene, &others), both);
    let named = first("noira 1\non tick\n  boulder.speed = 1\n", &scene, &others);
    assert!(named.contains("there is no `boulder` here or in the scene"), "{named}");

    // The engine gives no line numbers, so an error names the entity.
    scene[0].components.push(others[0].components[0].clone());
    scene[0].components.iter_mut().for_each(|c| c.line = 0);
    let which = first(source, &scene, &[]);
    assert!(which.contains("`.Motor.speed` (`fire` in the scene)"), "{which}");
}

/// A `near` loop goes over an index and not over everything. It must do what a loop over everything does, also when
/// things appear and vanish while it runs, or move while its own distance is worked out.
#[test]
fn near_visits_what_a_loop_over_everything_does() {
    let play = |visit: &str| {
        let source = format!(
            "noira 1
component Item n=0 hits=0
component Log sum=0
fn make(n)
  spawn
    Position x=random(-60, 60) y=random(-40, 40)
    Velocity x=random(-90, 90) y=random(-90, 90)
    Item n=n
fn reach(a)
  let chance = random(0, 60)
  if chance < 2
    make(a.n)
    a.x += 2
  else if chance < 4
    for other in all Item near a within 3
      other.hits += 1
    pick(all Item).x = a.x + 1
  else if chance < 5
    a.x = [0 / 0, 1 / 0, 100000000, -0][floor(random(0, 4))]
  return [0, 2, 5, -9, 14, 200, 1 / 0, 0 / 0, 0.001][floor(random(0, 9))]
fn act(e, a)
  log.sum = log.sum * 0.7 + e.n
  e.hits += 1
  let chance = random(0, 90)
  if chance < 2
    destroy(pick(all Item))
  else if chance < 3
    make(e.n + 1)
  else if chance < 5
    for other in all Item near e within 4
      log.sum += other.n
  return chance > 88
fn look(a)
{visit}
on tick
  for i in 0..100 - count(all Item)
    make(i)
  for a in all Item
    look(a)
"
        );
        let mut game = game(&source, "[log]\nLog\n");
        (0..60).map(|_| (game.step(&[]).unwrap(), game.hash()).1).collect::<Vec<_>>()
    };
    let near = play("  for e in all Item near a within reach(a)\n    if act(e, a)\n      return");
    let everything = play(
        "  let items = all Item
  let far = reach(a)
  let x = a.x
  let y = a.y
  for e in items
    let dx = e.x - x
    let dy = e.y - y
    if dx * dx + dy * dy < far * far and act(e, a)
      return",
    );
    assert_eq!(near, everything);
    assert_ne!(near[58], near[59]);
}

/// After a reload there can be things with components that the new rules never put together. The checker can't know that
/// those move, so the loop has to notice it.
#[test]
fn a_near_loop_notices_what_the_checker_cannot() {
    let start = "noira 1
component A n=0
component B m=0
on start
  for i in 0..9
    spawn
      Position x=[1, 90, 2, 90, 3, 90, 90, 90, 4][i]
      A n=i
      B m=i
";
    let search = "component Log said=0
on tick
  if every(1)
    for a in all A near player within -10
      log.said = 0
  for a in all A near player within 10
    log.said = log.said * 10 + a.n
    for b in all B
      if a.n == 2 and b.m == 6
        b.x = 5
      if a.n == 2 and b.m == 4
        b.x = 90
  let a = [0][log.said - 268]
";
    let scene = |lines: &str| read_scene(&format!("[player]\nPosition\n{lines}")).unwrap();
    let mut game = game(start, "[player]\nPosition\n");
    game.step(&[]).unwrap();
    let source = start.replace("      B m=i\n", "") + search;
    let scene = scene("[log]\nLog\n");
    game.reload(check(&source, &scene).unwrap_or_else(|e| panic!("{e:?}")), scene).unwrap();
    game.step(&[]).unwrap();
}
