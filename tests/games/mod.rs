//! The games that the tests play in more than one way, and random changes to them.

use std::fs;

use noira::{Game, check, read_replay, read_scene};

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
Text text=\"\"
Counter label=\"HITS \" end_at=9 end_text=ALL
[banner]
Text text=\"\"
[again]
Text text=\"\"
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
/// Things move, appear and vanish while other things look for them.
const HITS: &str = "noira 1
component Enemy hp=3 hits=0
component Shot life:whole=20
component Spark life=6
component Total sum=0
fn burst(at, n)
  for i in 0..n
    spawn
      Position x=at.x + i y=at.y
      Velocity x=random(-30, 30) y=9
      Spark
fn push(a)
  a.x += random(-3, 3)
  a.y -= 0.25
on start
  for i in 0..90
    spawn
      Position x=random(0, 180) y=random(0, 120)
      Velocity x=random(-20, 20) y=random(-20, 20)
      Enemy hp=random(1, 4)
on tick
  let t = pick(all Total)
  for i in 0..6
    spawn
      Position x=random(0, 180) y=i * 20
      Velocity
      Shot
  for shot in all Shot
    shot.x += 3
    shot.life -= 1
    for enemy in all Enemy near shot within 9
      enemy.hp -= 1
      t.sum = t.sum * 0.9 + enemy.x
      if enemy.hp <= 0
        burst(enemy, 2)
        destroy(enemy)
        if frame() % 3 == 0 and count(all Enemy) < 100
          spawn
            Position x=shot.x + 2 y=shot.y
            Velocity
            Enemy hp=1
      if shot.life < 9
        destroy(shot)
        break
    if shot and shot.life <= 0
      destroy(shot)
  for spark in all Spark
    spark.life -= 0.5
    if spark.life == 2 and count(all Enemy) < 100
      spawn
        Position x=spark.x y=spark.y
        Velocity
        Enemy
    if spark.life < 0
      destroy(spark)
on late
  let t = pick(all Total)
  let reach = frame() % 4 * 5
  for a in all Enemy
    let crowd = 0
    for b in all Enemy near a within 9
      crowd += 1
    let shots = 0.5
    for shot in all Shot near a within reach
      shots += -2
    a.hits += crowd
    a.vx += shots
    if crowd > 3
      a.vy = -a.vy
  for shot in all Shot
    let others = 0
    for b in all Enemy near shot within 20
      others += 1
    shot.vx = others
  for a in all Enemy
    let crowd = 0
    for b in all Enemy near a within 9
      b.hits += 1
      crowd += 1
      t.sum = t.sum * 0.9 + b.y
      if b.hits > 40
        b.hits = 0
        let old = pick(all Enemy)
        burst(b, 1)
        spawn
          Position x=a.x y=b.y
          Velocity
          Enemy hp=2
        destroy(old)
        if not a
          break
    if a and crowd > 2
      push(a)
  for a in all Enemy near player within 60
    for spark in all Spark near a within 20
      a.hp -= 0.125
      player.x += 0.125
      t.sum += spark.x
  if frame() % 9 == 0
    for b in all Enemy
      b.x += 0.5
  if count(all Enemy) < 70
    for i in 0..25
      spawn
        Position x=random(0, 180) y=random(0, 120)
        Velocity
        Enemy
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

pub struct Twin {
    pub source: String,
    pub scene: String,
    pub replay: String,
}

/// Changes a few lines at random. Most results still pass the checker; the others are left out.
pub fn change(source: &str, random: &mut impl FnMut(usize) -> usize) -> String {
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

/// Searches that go from square to square: crowds, a wide world, places that aren't numbers, and near searches next to
/// far ones in the same frame.
const SQUARES: &str = "noira 1
component Bee hits=0 speed=3 seen=false
component Dart life=9
component Far sum=0
on start
  for i in 0..150
    spawn
      Position x=random(0, 60) y=random(0, 40)
      Velocity
      Bee speed=random(1, 5)
  for i in 0..40
    spawn
      Position x=random(-900000, 900000) y=random(-3, 3)
      Velocity
      Bee
on tick
  if frame() == 60
    spawn
      Position x=1 / 0 y=5
      Velocity
      Bee
    spawn
      Position x=0 / 0 y=5
      Velocity
      Bee
  let wide = frame() % 5 * 25
  for bee in all Bee
    let crowd = 0
    for other in all Bee near bee within 4
      crowd += 1
    let speed = bee.speed / (crowd + 1)
    if bee.x > 30
      bee.vx = -speed
      bee.vy = speed
    else
      bee.vx = speed
      bee.vy = 0
  for bee in all Bee
    let crowd = 0
    for other in all Bee near bee within wide
      crowd += 2
    if crowd > 20
      bee.vy = crowd
  for i in 0..9
    spawn
      Position x=random(0, 60) y=random(0, 40)
      Velocity x=random(-90, 90) y=9
      Dart
  let sums = pick(all Far)
  for dart in all Dart
    let found = 0
    let hit = false
    for bee in all Bee near dart within 2 + frame() % 3 * 40
      bee.hits += 1
      bee.seen = bee.x > dart.x
      found += 1
      hit = true
    dart.life -= 1
    sums.sum += found
    if hit and found < 9 or dart.life < 0
      destroy(dart)
  for bee in all Bee near player within -30
    bee.speed = max(1, bee.speed * 0.5)
  for bee in all Bee
    if bee.hits > 400
      bee.hits = 0
      bee.x = random(0, 60)
      for other in all Bee near bee within 6
        other.hits -= 1
        if other.seen
          other.speed += 0.25
";
/// Loops of different lengths that search around each thing, with everything on the borders of squares or exactly as far
/// away as the search goes. Some rounds change what the next ones find.
const EDGES: &str = "noira 1
component Rock hits=0
component Ball life=0
component Dust
component Log sum=0
fn note(n)
  for log in all Log
    log.sum = log.sum * 0.75 + n
on tick
  let count = [0, 1, 7, 8, 9, 63, 64, 65, 500][frame() % 9]
  clear(all Rock)
  clear(all Ball)
  for i in 0..[500, 64, 9, 200, 0][frame() % 5]
    spawn
      Position x=i % 20 * 8 y=floor(i / 20) * 8
      Rock
    if i % 3 == 0
      spawn
        Dust
  for i in 0..count
    spawn
      Position x=i % 25 * 8 - 8 y=floor(i / 25) * 4
      Velocity x=60
      Ball life=1 + i % 3
  for ball in all Ball
    let hit = 0
    for rock in all Rock near ball within 8
      rock.hits += 1
      hit += 1
    ball.life -= 1
    if ball.x == 16 and frame() % 2 == 0
      for rock in all Rock near ball within 8.000001
        rock.hits += 0.5
        hit = 9
    note(hit)
    if ball.life <= 0
      destroy(ball)
    else if hit == 1 and frame() % 4 == 1
      spawn
        Position x=ball.x y=ball.y
        Rock
      destroy(pick(all Ball))
    else if hit == 2 and frame() % 4 == 2
      destroy(pick(all Rock))
      if count(all Dust) > 0
        destroy(pick(all Dust))
  for rock in all Rock
    note(rock.hits)
  for ball in all Ball
    let hit = false
    for rock in all Rock near ball within 0.5
      hit = true
    if hit
      ball.x += 0.25
      note(ball.x)
    for other in all Ball near ball within 4
      other.life -= 0.125
  if count(all Dust) > 300
    clear(all Dust)
";
/// Has too many entities after its first frame, which still has to be played.
const FULL: &str = "noira 1
on tick
  for i in 0..1600
    spawn
      Position x=i
";

/// How many frames to play, or `None` when the checker refuses the program. A change can make a game grow
/// without end, so this stops before its frames get slow. It counts entities and not time, so that
/// every machine plays the same frames. It is never 0, because then nothing would be compared.
fn frames(twin: &Twin) -> Option<u32> {
    let scene = read_scene(&twin.scene).unwrap();
    let replay = read_replay(&twin.replay).unwrap();
    let mut game = Game::new(check(&twin.source, &scene).ok()?, scene, replay.seed).ok()?;
    for frame in 0..replay.frames.min(300) {
        if game.step(&replay.at(frame)).is_err() {
            return Some(frame + 1);
        }
        if game.entities() > 1500 {
            return Some(frame.max(1));
        }
    }
    Some(replay.frames)
}

/// `NOIRA_TWINS` and `NOIRA_SEED`: how many changed games to try, and which ones.
pub fn asked() -> (usize, u64) {
    let changed = std::env::var("NOIRA_TWINS").map_or(40, |n| n.parse().unwrap());
    (changed, std::env::var("NOIRA_SEED").map_or(1, |n| n.parse().unwrap()))
}

/// Numbers below what it is given, the same ones for the same seed.
pub fn dice(seed: u64) -> impl FnMut(usize) -> usize {
    let mut state = seed;
    move |below| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % below
    }
}

/// The examples, the games above and `changed` changed versions of them, each with how many frames to play.
pub fn games(changed: usize, random: &mut impl FnMut(usize) -> usize) -> (Vec<Twin>, Vec<u32>) {
    let example = |name: &str| {
        let read = |file: &str| fs::read_to_string(format!("examples/{name}/{file}"));
        let replay = read("exam.replay").unwrap_or("noir-replay 1\nseed 1\nframes 300\n".into());
        Twin { source: read("main.na").unwrap(), scene: read("main.scene").unwrap(), replay }
    };
    let mut twins: Vec<Twin> = ["asteroids", "chase", "flappy", "follow", "hits", "swarm"].map(example).into();
    let scene = EVERYTHING_SCENE.to_string();
    twins.push(Twin { source: EVERYTHING.into(), scene, replay: EVERYTHING_REPLAY.into() });

    let replay = "noir-replay 1\nseed 3\nframes 200\ninput 9 right\n".to_string();
    twins.push(Twin { source: CROWD.into(), scene: EVERYTHING_SCENE.into(), replay });

    let replay = "noir-replay 1\nseed 5\nframes 300\n".to_string();
    twins.push(Twin { source: TURNOVER.into(), scene: EVERYTHING_SCENE.into(), replay });
    let replay = "noir-replay 1\nseed 7\nframes 60\ninput 3 right\n".to_string();
    twins.push(Twin { source: HITS.into(), scene: EVERYTHING_SCENE.into(), replay });

    let replay = "noir-replay 1\nseed 9\nframes 120\ninput 5 right\n".to_string();
    twins.push(Twin { source: SQUARES.into(), scene: format!("{EVERYTHING_SCENE}[far]\nFar\n"), replay });

    let replay = "noir-replay 1\nseed 11\nframes 90\n".to_string();
    let scene = format!("{EVERYTHING_SCENE}[sums]\nLog\n");
    twins.push(Twin { source: EDGES.into(), scene, replay });

    let originals = twins.len();
    let mut lengths: Vec<u32> = twins.iter().map(|t| frames(t).expect("the examples are right")).collect();
    while twins.len() < originals + changed {
        // The last five use the most of the language, so they get more turns.
        let from = &twins[if random(2) == 0 { originals - 1 - random(5) } else { random(originals) }];
        let source = change(&from.source, random);
        let twin = Twin { source, scene: from.scene.clone(), replay: from.replay.clone() };
        if let Some(length) = frames(&twin)
            && twin.source != from.source
        {
            twins.push(twin);
            lengths.push(length);
        }
    }
    let full = Twin {
        source: FULL.into(),
        scene: EVERYTHING_SCENE.into(),
        replay: "noir-replay 1\nseed 1\nframes 60\n".into(),
    };
    lengths.push(frames(&full).expect("it is right"));
    twins.push(full);
    (twins, lengths)
}
