use std::fs;
use std::process::Command;

use noira::{Game, check, read_replay, read_scene};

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
    (read("main.noira"), read("main.scene"))
}

/// The replays were recorded with the Rust versions of these games in NoirEngine, and must end the same way here.
#[test]
fn recorded_games_end_as_they_did_in_noirengine() {
    for (name, id, text) in [("flappy", "score", "SCORE 10"), ("swarm", "banner", "WAVE CLEAR")] {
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
fn the_command_prints_a_hash_for_each_frame() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_noira")).args(args).output().unwrap();
        (out.status.code().unwrap(), String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    let flappy = "examples/flappy/main.noira";
    let (code, out, _) = run(&["run", flappy, "--replay", "examples/flappy/exam.replay"]);
    assert_eq!((code, out.lines().count()), (0, 1125 + 3));
    assert!(out.contains("\nscore: SCORE 10\n"));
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
    assert_eq!((code, out.lines().count()), (0, 2 + 3));
    assert_eq!(run(&["check", flappy]).0, 0);
    assert_eq!(run(&["run", "examples/nothing.noira"]).0, 2);
    assert_eq!(run(&["run", flappy, "--frames"]).0, 2);
}

/// Turns Noira's entity numbers into NoirEngine's, which uses the place of the last removed entity again.
#[derive(Default)]
struct Slots {
    of: std::collections::BTreeMap<u32, usize>,
    last: std::collections::BTreeMap<u32, String>,
    free: Vec<usize>,
    versions: Vec<u32>,
    seen: u32,
}

impl Slots {
    fn dump(&mut self, dump: &str) -> String {
        let mut parts = dump.split("entity ");
        let head = parts.next().unwrap();
        let bodies: Vec<(u32, &str)> =
            parts.map(|p| p.split_once('\n').map(|(id, body)| (id.parse().unwrap(), body)).unwrap()).collect();
        // Both games spawn before they remove.
        for (id, _) in &bodies {
            if *id > self.seen {
                self.seen = *id;
                let slot = self.free.pop().unwrap_or_else(|| {
                    self.versions.push(0);
                    self.versions.len() - 1
                });
                self.of.insert(*id, slot);
            }
        }
        // The engine's loops go by place, so that is the order things are removed in.
        // A shot that hits comes right after the alien it hit.
        let mut left: Vec<(u32, usize)> = self.of.iter().map(|(id, slot)| (*id, *slot)).collect();
        left.retain(|(id, _)| bodies.iter().all(|b| b.0 != *id));
        let was = |id: &u32, what: &str| self.last.get(id).is_some_and(|body| body.contains(what));
        let shot = left.iter().find(|(id, _)| was(id, "Shot { up: true }")).map(|l| l.1);
        left.sort_by_key(|(id, slot)| if was(id, "Alien") { (shot.unwrap_or(*slot), 0) } else { (*slot, 1) });
        for (id, slot) in left {
            self.of.remove(&id);
            self.versions[slot] += 1;
            self.free.push(slot);
        }
        self.last = bodies.iter().map(|(id, body)| (*id, body.to_string())).collect();
        let mut placed: Vec<(usize, &str)> = bodies.iter().map(|(id, body)| (self.of[id], *body)).collect();
        placed.sort();
        let entity = |(slot, body): &(usize, &str)| format!("entity {slot}v{}\n{body}", self.versions[*slot]);
        head.to_string() + &placed.iter().map(entity).collect::<String>()
    }
}

#[test]
fn recorded_games_match_noirengines_checkpoints() {
    for (name, count) in [("flappy", 18), ("swarm", 22)] {
        let (source, scene) = example(name);
        let text = fs::read_to_string(format!("examples/{name}/exam.replay")).unwrap();
        let replay = read_replay(&text).unwrap();
        let mut game = game(&source, &scene);
        let (mut slots, mut matched) = (Slots::default(), 0);
        for frame in 0..replay.frames {
            game.step(&replay.at(frame)).unwrap();
            let dump = slots.dump(&game.dump());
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
