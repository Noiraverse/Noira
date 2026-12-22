//! `noira run` and compiled games must agree on every frame, to the last bit, and stop on the same mistakes.
//!
//! This plays the examples and randomly changed versions of them both ways. `NOIRA_TWINS=500` tries more of those,
//! and `NOIRA_SEED=2` tries others.

use std::fs;
use std::path::Path;
use std::process::Command;

use noira::{Game, check, compile, read_replay, read_scene};

/// Uses every built-in function and every kind of line.
const EVERYTHING: &str = "noira 1
component Enemy hp=3 n:whole=1 target:Position close=false name=\"a\" tint=#102030
component Total sum=0 list_sum=0
fn far(a, b)
  return hypot(a.x - b.x, a.y - b.y)
fn heal(e, amount)
  if e.hp > 9
    return
  e.hp += amount
fn mix(items, i)
  return items[i % 3] * 2
on start
  spawn
    Position x=5 y=6
    Enemy hp=2 target=player name=\"start\"
on tick
  let t = pick(all Total)
  if every(7)
    spawn
      Position x=random(0, 200) y=random(-9, 90)
      Velocity x=cos(frame()) * 30 y=sin(frame()) * 30
      Sprite w=8 h=6
      Enemy hp=floor(random(1, 6)) target=pick(all Position)
  for e in all Enemy
    if e.target
      let goal = e.target
      let d = max(far(e, goal), 1)
      e.x += (goal.x - e.x) / d
      t.sum += sqrt(d) - abs(sign(e.x - 50)) % 3
      e.close = d < 40 and not (e.hp == 1 or e.name != \"start\")
    else
      e.tint = #ff0000
      e.n = min(e.n + 1, 20)
    if e.n > 12
      destroy(e)
      continue
    heal(e, 0.25)
  for e in all Enemy near player within 45
    e.hp -= 1
    if e.hp < 0
      destroy(e)
      add(score, 1)
      break
  for i in 0..4
    t.list_sum += mix([i, 2, 0.5], i) - [[1, 2], [3]][1][0]
  if pressed(\"fire\") or held(\"right\") and every(3)
    spawn
      Position x=player.x y=player.y
      Enemy
  if count(all Enemy) > 25
    clear(all Enemy)
    play(\"boom\", 1)
  if play_again()
    set(score, 0)
on late
  for e in all Sprite
    if overlap(e, player) and e != player
      show(banner, \"ouch\")
  if score.Counter.value >= 9
    stop(banner, \"done\")
";
const EVERYTHING_SCENE: &str = "noir-scene 1
view 320 180
[player]
Position x=100 y=50
Velocity
Sprite w=12 h=12
Move speed=70
Clamp min_x=10 max_x=200
[score]
Text
Counter label=\"HITS \" end_at=9 end_text=ALL
[banner]
Text
[again]
Text
Again action=fire wait=20
[total]
Total
";
/// Things come and go in the same tick, so it matters which slot each one gets, and what loops visit.
const TURNOVER: &str = "noira 1
component Item n=0 other:Item last=false
component Log sum=0
fn make(n)
  spawn
    Position x=n y=frame()
    Velocity x=n
    Item n=n other=pick(all Item)
  return n
fn note(n)
  for log in all Log
    log.sum = log.sum * 0.7 + n
on start
  spawn
    Item n=1
  for i in 0..40
    make(i)
on tick
  for item in all Item
    if item.n % 5 == frame() % 5
      destroy(item)
      make(item_number(1))
      if frame() % 3 == 0
        make(item_number(2))
    else if item.other
      note(item.other.n)
      item.last = item.other == item
  let kept = pick(all Item)
  destroy(pick(all Item))
  destroy(pick(all Item))
  make(7)
  if kept
    note(kept.n)
  for item in all Item near player within make(30) * 3
    note(item.n)
    if item.n > 60
      destroy(item)
      make(1)
  if every(50)
    clear(all Item)
    make(3)
    make(4)
    make(5)
on late
  for item in all Item
    note(item.n)
    if item.other and item.other.n > item.n
      item.n += 0.25
  let first = 0
  for item in all Item
    if item.n > 9
      first = item.n
      break
    item.vx += 0.5
  note(first + late(8))
  for item in all Item
    if item.other
      if item.other.n < 2
        for log in all Log
          log.sum += item.vx
        item.other = item
      else if item.n % 4 == 1
        item.other.vy += 1
        destroy(item.other)
        continue
    item.vx = item.vx * 0.9 + player.x
    if item.vx > 400
      player.x -= 9
  if count(all Item) > 90
    for item in all Item
      if item.n > 20
        destroy(item)
fn late(limit)
  for item in all Item
    item.vy += 0.25
    if item.vy > limit
      item.vy = 0
      return item.n
  return 0
fn item_number(n)
  return count(all Item) % 11 + n
";

/// Enough things for the grid behind `near`, some of them nowhere or very far away, and loops that take
/// four at a time over things of different kinds.
const CROWD: &str = "noira 1
component Enemy hp=3 seen=0 n:whole=0 target:Enemy up=true
component Total sum=0
on start
  for i in 0..300
    spawn
      Position x=random(-200, 500) y=random(0, 300)
      Velocity x=random(-40, 40) y=random(-40, 40)
      Enemy hp=random(1, 9)
    if i % 7 == 0
      spawn
        Position x=i y=i
    if i % 50 == 0
      spawn
        Position x=[0 / 0, 1 / 0, -1 / 0, 100000000, 0, -0][i / 50] y=5
        Enemy
  for e in all Enemy
    e.target = pick(all Enemy)
on tick
  let t = pick(all Total)
  let wave = sin(frame() / 10) * 20
  for e in all Enemy near player within [30, 0, -25, 1000, 0.001, 1 / 0, 0 / 0, 90][frame() % 8]
    t.sum = t.sum / 2 + e.hp
  for i in 0..12
    let center = pick(all Enemy)
    for e in all Enemy near center within i * 6
      e.seen += 1
      t.sum = t.sum * 0.9 + e.x
      if e.hp < 0
        destroy(e)
        continue
      for other in all Enemy near e within 4
        other.hp -= 0.05
  for e in all Enemy
    let far = 0
    if e.up and e.target and e.target.hp > 1
      far = hypot(e.target.x - e.x, e.target.y - e.y)
      if far > 100 or not e.up
        e.vx = (e.target.x - e.x) / far * 30 + wave
        continue
      e.vy = min(max(-e.vy, -50), 50) % 45
    else if e.seen > 20 and player
      e.vx = sign(player.x - e.x) * abs(e.vy) - floor(e.x / 9)
      e.up = e.vx > 0 == e.up
    e.seen *= 0.5
    e.n += 1
    if e.n >= 40
      e.n = 0
      e.up = not e.up
  if every(5)
    spawn
      Position x=wave y=wave
      Velocity x=9
      Enemy target=pick(all Enemy)
";
const EVERYTHING_REPLAY: &str = "noir-replay 1
seed 7
frames 400
input 3 right
input 60 right:up
input 61 left
input 90 fire
input 91 fire:up
input 120 left:up
input 200 fire
";

struct Twin {
    source: String,
    scene: String,
    replay: String,
}

/// Changes a few lines at random. Most results still pass the checker; the others are left out.
fn change(source: &str, random: &mut impl FnMut(usize) -> usize) -> String {
    const NUMBERS: [&str; 9] = ["0", "1", "2", "3", "0.5", "-1", "1.5", "7", "100"];
    const SWAPS: [(&str, &str); 14] = [
        (" + ", " - "),
        (" - ", " * "),
        (" * ", " / "),
        (" / ", " % "),
        (" < ", " >= "),
        (" > ", " <= "),
        (" == ", " != "),
        (" and ", " or "),
        (" += ", " -= "),
        ("min(", "max("),
        ("sin(", "sqrt("),
        ("floor(", "abs("),
        ("continue", "break"),
        ("if ", "if not "),
    ];
    let mut lines: Vec<String> = source.lines().map(String::from).collect();
    for _ in 0..=random(4) {
        let at = 1 + random(lines.len() - 1);
        match random(5) {
            0 => _ = lines.remove(at),
            1 => lines.insert(at, lines[at].clone()),
            2 if at + 1 < lines.len() => lines.swap(at, at + 1),
            3 => {
                let (from, to) = SWAPS[random(SWAPS.len())];
                let (from, to) = if random(2) == 0 { (from, to) } else { (to, from) };
                let fits: Vec<usize> = (1..lines.len()).filter(|i| lines[*i].contains(from)).collect();
                if !fits.is_empty() {
                    let line = &mut lines[fits[random(fits.len())]];
                    *line = line.replacen(from, to, 1);
                }
            }
            _ => {
                let line = &lines[at];
                let digit = |i: &usize| line.as_bytes()[*i].is_ascii_digit();
                let fits: Vec<usize> =
                    (1..line.len()).filter(|i| digit(i) && b" (=[".contains(&line.as_bytes()[i - 1])).collect();
                if !fits.is_empty() {
                    let from = fits[random(fits.len())];
                    let rest = line[from..].trim_start_matches(|c: char| c.is_ascii_digit());
                    lines[at] = format!("{}{}{rest}", &line[..from], NUMBERS[random(NUMBERS.len())]);
                }
            }
        }
    }
    lines.join("\n") + "\n"
}

/// How many frames to play, or `None` when the checker refuses the program. A change can make a game grow
/// without end, so this stops before its frames get slow. It counts entities and not time, so that
/// every machine plays the same frames.
fn frames(twin: &Twin) -> Option<u32> {
    let scene = read_scene(&twin.scene).unwrap();
    let replay = read_replay(&twin.replay).unwrap();
    let mut game = Game::new(check(&twin.source, &scene).ok()?, scene, replay.seed).ok()?;
    for frame in 0..replay.frames.min(300) {
        if game.step(&replay.at(frame)).is_err() {
            return Some(frame + 1);
        }
        if game.entities() > 1500 {
            return Some(frame);
        }
    }
    Some(replay.frames)
}

#[test]
fn compiled_games_play_the_same() {
    let example = |name: &str| {
        let read = |file: &str| fs::read_to_string(format!("examples/{name}/{file}"));
        let replay = read("exam.replay").unwrap_or("noir-replay 1\nseed 1\nframes 300\n".into());
        Twin { source: read("main.noira").unwrap(), scene: read("main.scene").unwrap(), replay }
    };
    let mut twins: Vec<Twin> = ["asteroids", "chase", "flappy", "follow", "hits", "swarm"].map(example).into();
    let scene = EVERYTHING_SCENE.to_string();
    twins.push(Twin { source: EVERYTHING.into(), scene, replay: EVERYTHING_REPLAY.into() });

    let replay = "noir-replay 1\nseed 3\nframes 200\ninput 9 right\n".to_string();
    twins.push(Twin { source: CROWD.into(), scene: EVERYTHING_SCENE.into(), replay });

    let replay = "noir-replay 1\nseed 5\nframes 300\n".to_string();
    twins.push(Twin { source: TURNOVER.into(), scene: EVERYTHING_SCENE.into(), replay });

    let originals = twins.len();
    let changed: usize = std::env::var("NOIRA_TWINS").map_or(40, |n| n.parse().unwrap());
    let seed: u64 = std::env::var("NOIRA_SEED").map_or(1, |n| n.parse().unwrap());
    let mut state = seed;
    let mut random = |below: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % below
    };
    let mut lengths: Vec<u32> = twins.iter().map(|t| frames(t).expect("the examples are right")).collect();
    while twins.len() < originals + changed {
        // The last three use the most of the language, so they get more turns.
        let from = &twins[if random(2) == 0 { originals - 1 - random(3) } else { random(originals) }];
        let source = change(&from.source, &mut random);
        let twin = Twin { source, scene: from.scene.clone(), replay: from.replay.clone() };
        if let Some(length) = frames(&twin)
            && twin.source != from.source
        {
            twins.push(twin);
            lengths.push(length);
        }
    }

    // One program with every game in it builds much faster than one for each.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("twins");
    fs::create_dir_all(folder.join("src")).unwrap();
    let (mut mods, mut arms) = (String::new(), String::new());
    for (i, twin) in twins.iter().enumerate() {
        let scene = read_scene(&twin.scene).unwrap();
        let rules = check(&twin.source, &scene).unwrap();
        for (path, text) in compile(&rules, &scene, "twins", "main.noira").unwrap() {
            let path = if path == "src/game.rs" { format!("src/g{i}.rs") } else { path.into() };
            fs::write(folder.join(path), text).unwrap();
        }
        mods += &format!("mod g{i};\n");
        arms += &format!("        \"{i}\" => g{i}::main_of_game(\"main.noira\"),\n");
        let own = folder.join(i.to_string());
        fs::create_dir_all(&own).unwrap();
        for (name, text) in [("main.noira", &twin.source), ("main.scene", &twin.scene), ("exam.replay", &twin.replay)] {
            fs::write(own.join(name), text).unwrap();
        }
    }
    let main = format!(
        "#![allow(warnings)]\nmod lanes;\nmod shared;\n{mods}\nfn main() -> std::process::ExitCode {{
    std::process::ExitCode::from(match &*std::env::var(\"TWIN\").unwrap() {{\n{arms}        _ => 99,\n    }})\n}}\n"
    );
    fs::write(folder.join("src/main.rs"), main).unwrap();
    let cargo = Command::new(env!("CARGO"))
        .args(["build", "--release", "--quiet", "--manifest-path"])
        .arg(folder.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(folder.join("target"))
        // The same code, built much faster than for a real game.
        .env("CARGO_PROFILE_RELEASE_LTO", "off")
        .env("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "16")
        .status();
    assert!(cargo.unwrap().success(), "the compiled games don't build");

    let program = folder.join("target/release/twins").with_extension(std::env::consts::EXE_EXTENSION);
    let (mut stopped, mut all) = (0, 0xcbf2_9ce4_8422_2325u64);
    for (i, length) in lengths.iter().enumerate() {
        let own = folder.join(i.to_string());
        let play = |command: &mut Command| {
            let options = ["--replay", "exam.replay", "--frames", &length.to_string()];
            let out = command.args(options).current_dir(&own).output().unwrap();
            let text = |bytes| String::from_utf8(bytes).unwrap();
            // Only `noira run` reads the scene, so only it can say what it skipped there.
            let errors: Vec<String> =
                text(out.stderr).lines().filter(|l| !l.starts_with("note: ")).map(String::from).collect();
            (out.status.code(), text(out.stdout), errors)
        };
        let run = play(Command::new(env!("CARGO_BIN_EXE_noira")).arg("run"));
        let compiled = play(Command::new(&program).env("TWIN", i.to_string()));
        stopped += usize::from(run.0 == Some(1));
        for b in run.1.bytes().chain(run.2.concat().bytes()).filter(|b| *b != b'\r') {
            all = (all ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        let first = run.1.lines().zip(compiled.1.lines()).find(|(a, b)| a != b);
        assert!(run == compiled, "{}: {first:?}\n{:?}\n{:?}", own.display(), run.2, compiled.2);
        assert_eq!(run.1.is_empty(), *length == 0 || run.0 == Some(1) && *length == 1, "{}", own.display());
    }
    println!("{} games, {stopped} of them stopped by a mistake", twins.len());
    // Other systems must get the same. GitHub's machines compare these lines.
    println!("same everywhere: seed {seed}, {changed} changed, {all:016x}");
}
