use std::fs;

use noira::{Game, SceneEntity, check, read_scene};

const SCENE: &str =
    "noir-scene 1\n[player]\nPosition x=1 y=1\nVelocity\n\n[score]\nCounter value=0\n\n[orc]\nPosition\nEnemy\n";
const COMPONENTS: &str = "noira 1
component Enemy speed=30 hp=100 name=\"orc\" target:Enemy
component Boss hp=900 every:whole=90 tint=#ff8800
component Shot damage=1
";

fn examples() -> Vec<(String, String, Vec<SceneEntity>)> {
    let dirs = fs::read_dir("examples").unwrap().map(|d| d.unwrap().path());
    let read = |p: std::path::PathBuf| fs::read_to_string(p).unwrap();
    dirs.map(|d| (d.display().to_string(), read(d.join("main.na")), read_scene(&read(d.join("main.scene"))).unwrap()))
        .collect()
}

/// Checks `body` under the components above, and gives back what was reported.
fn errors(body: &str) -> Vec<String> {
    let found = check(&format!("{COMPONENTS}{body}"), &read_scene(SCENE).unwrap());
    found.err().unwrap_or_default().iter().map(|e| e.to_string()).collect()
}

#[test]
fn examples_pass() {
    let examples = examples();
    assert_eq!(examples.len(), 6);
    for (name, source, scene) in examples {
        if let Err(e) = check(&source, &scene) {
            panic!("{name}: {e:?}");
        }
    }
}

#[test]
fn good_code_passes() {
    for body in [
        "on start\n  spawn\n    Position x=1 y=-2\n    Enemy target=orc\n    Boss tint=#112233\n",
        "on tick # a comment\n  let t = player # another\n  t = orc\n  if t == player and not t.x > 2\n    return\n",
        "on late\n  for e in all Enemy near player within 4 + 4\n    player.x += 1\n    e.hp -= 1\n    if e.hp <= 0\n      destroy(e)\n",
        "fn far(a, b)\n  if a.x > b.x\n    return true\n  else\n    return false\non tick\n  if far(player, orc)\n    orc.name = \"far\"\n",
        "on tick\n  let grid = [[1, 2], [3, 4]]\n  for row in grid\n    for i in 0..2\n      player.x = row[i] + grid[0][1]\n",
        "on tick\n  let e = pick(all Enemy)\n  e.target = pick(all Enemy)\n  e.Enemy.hp = 3\n  if e.target\n    e.target.x = e.Position.x\n",
        // A target is checked until something could have destroyed it or set it.
        "on tick\n  if orc.target and orc.target.hp > 0\n    for i in 0..3\n      orc.target.hp -= i\n",
        "on tick\n  if not orc.target or orc.target.hp > 0\n    return\n  orc.target.hp = 1\n",
        "on tick\n  let t = orc.target\n  if not t\n    return\n  t.hp = 1\n  destroy(player)\n  let u = orc.target\n  if u\n    u.hp = 2\n",
        "on tick\n  orc.target = orc\n  orc.target.hp = 1\n  destroy(orc.target)\n",
        "on tick\n  if orc.target == player or player\n    return\n",
        "fn hurt(e)\n  if not e\n    return\n  e.Enemy.hp -= 1\non tick\n  hurt(orc)\n",
        "on tick\n  let l = [orc.target, orc]\n  if count(l) > 0\n    pick(l).Enemy.hp = 1\n  for e in l near player within 9\n    e.Enemy.hp = 1\n  clear(l)\n",
        "fn aim(e, t)\n  e.Enemy.target = t\n  t.x = 1\non tick\n  aim(orc, orc)\n",
        "on tick\n  let n = 1\n  if true\n    let m = 2\n    n = m\n  let m = 3\n  n = m\n",
    ] {
        assert_eq!(errors(body), [""; 0], "{body}");
    }
}

#[test]
fn each_mistake_says_how_to_fix_it() {
    // Lines count from the four lines of COMPONENTS, so `on tick` is line 5.
    for (body, expected) in [
        // Names.
        (
            "on tick\n  orc.sped = 1\n",
            "6:7: `orc` has no field `sped`. Did you mean `speed`? Its fields are hp, name, speed, target, x, y.",
        ),
        (
            "on tick\n  for e in all Enemy\n    e.sped = 1\n",
            "7:7: a thing with `Enemy` has no field `sped`. Did you mean `speed`? Its fields are hp, name, speed, target, x, y.",
        ),
        ("on tick\n  for e in all Enmy\n    destroy(e)\n", "6:12: there is no component `Enmy`. Did you mean `Enemy`?"),
        ("on tick\n  destroy(playr)\n", "6:11: there is no `playr` here or in the scene. Did you mean `player`?"),
        ("on tick\n  destory(player)\n", "6:3: there is no function `destory`. Did you mean `destroy`?"),
        ("on tick\n  total = 1\n", "6:3: there is no `total` yet. Write `let total = ...` to make it."),
        (
            "on tick\n  let a = 1\n  if true\n    let a = 2\n",
            "8:5: there is already a `a` here. Leave out `let` to change it, or pick another name.",
        ),
        ("on tick\n  let player = 1\n", "6:3: `player` is the id of an entity in the scene; pick another name."),
        ("fn hurt(a)\n  a.hp -= 1\n", "6:5: `.hp` could be `.Boss.hp` or `.Enemy.hp`. Write the one you mean."),
        ("on tick\n  player.Enemy.hp = 1\n", "6:10: `player` never has a `Enemy`."),
        (
            "on tick\n  player.Position = 1\n",
            "6:10: `Position` is a component; add the field you want, as in `.Position.field`.",
        ),
        ("fn sin(a)\n  destroy(a)\n", "5:1: `sin` is a built-in function; pick another name."),
        ("component Bad target:Enmy\n", "5:15: there is no component `Enmy`. Did you mean `Enemy`?"),
        ("component Enemy\n", "5:1: there is already a component `Enemy`."),
        // Types and numbers of values.
        ("on tick\n  player.x = \"1\"\n", "6:14: expected a number, but this is text."),
        ("on tick\n  if player.x\n    return\n", "6:13: expected true or false, but this is a number."),
        (
            "on tick\n  let e = pick(all Enemy)\n  e = pick(all Boss)\n",
            "7:7: expected a thing with `Enemy`, but this is a thing with `Boss`.",
        ),
        ("on tick\n  orc.target = player\n", "6:16: expected a thing with `Enemy`, but this is `player`."),
        ("on tick\n  let l = [1, true]\n", "6:15: expected a number, but this is true or false."),
        ("on tick\n  let l = []\n  l = [l]\n", "7:7: expected a list, but this is a list."),
        ("on tick\n  if player == 1\n    return\n", "6:16: can't compare `player` with a number."),
        ("on tick\n  random(1)\n", "6:3: `random` takes 2 values, but this gives it 1."),
        ("fn go(n)\n  player.x = n\non tick\n  go(true)\n", "8:6: expected a number, but this is true or false."),
        ("fn f(a)\n  if a\n    return\non tick\n  f(1)\n", "6:6: expected true or false, but this is a number."),
        ("on tick\n  let a = destroy(player)\n", "6:11: this function gives no value back."),
        ("fn f(a)\n  if a > 1\n    return 2\n", "5:1: `f` returns a value on some paths but can also end without one."),
        ("on tick\n  return 1\n", "6:3: only a function can return a value; write `return` alone."),
        ("on tick\n  break\n", "6:3: this only works inside a `for` loop."),
        // Loops that can't be allowed.
        (
            "fn a()\n  b()\nfn b()\n  a()\n",
            "8:3: `a` ends up calling itself here. Noira has no recursion; use a `for` loop.",
        ),
        (
            "on tick\n  for e in all Enemy near player within 8\n    e.x += 1\n",
            "7:5: this could move a thing the `near` loop is searching. Move it in a loop of its own.",
        ),
        (
            "fn push(e)\n  e.x += 1\non tick\n  for e in all Enemy near player within 8\n    push(e)\n",
            "9:5: this could move a thing the `near` loop is searching. Move it in a loop of its own.",
        ),
        (
            "on tick\n  for e in all Enemy near score within 8\n    destroy(e)\n",
            "6:27: `score` has no field `x`. It has none.",
        ),
        (
            "on tick\n  while true\n",
            "6:3: Noira has no `while`, so that every tick finishes. Use `for i in 0..10` and `break`.",
        ),
        // Layout and spelling.
        ("on tick\n", "5:1: this line needs an indented block under it."),
        ("on tick\n\treturn\n", "6:1: use spaces, not tabs. Indent with two spaces per level."),
        ("on tick\n   return\n", "6:4: indent with two spaces per level; this line has 3."),
        ("on tick\n    return\n", "6:5: this line is indented further than the block it is in."),
        ("  let a = 1\n", "5:3: this line is indented, but nothing above it takes a block."),
        ("on tik\n  return\n", "5:4: write `on start`, `on tick` or `on late`, not `tik`."),
        (
            "on tick\n  let a = 1 #note\n",
            "6:13: put a space after `#` to write a comment. A color has 6 or 8 digits, such as `#ff8800`.",
        ),
        // Targets that may be gone.
        (
            "on tick\n  orc.target.hp = 1\n",
            "6:7: this target may be empty or destroyed. Check it first with `if orc.target`.",
        ),
        (
            "on tick\n  if orc.target\n    destroy(player)\n    orc.target.hp = 1\n",
            "8:9: this target may be empty or destroyed. Check it first with `if orc.target`.",
        ),
        (
            "on tick\n  if orc.target\n    for i in 0..3\n      orc.target.hp = 1\n      kill(orc)\nfn kill(e)\n  destroy(e)\n",
            "8:11: this target may be empty or destroyed. Check it first with `if orc.target`.",
        ),
        (
            "on tick\n  if orc.target\n    orc.hp = 1\n  orc.target.hp = 1\n",
            "8:7: this target may be empty or destroyed. Check it first with `if orc.target`.",
        ),
        (
            "on tick\n  let e = orc\n  if e.target\n    e = pick(all Enemy)\n    e.target.hp = 1\n",
            "9:7: this target may be empty or destroyed. Check it first with `if e.target`.",
        ),
        (
            "on tick\n  if orc.target or player\n    orc.target.hp = 1\n",
            "7:9: this target may be empty or destroyed. Check it first with `if orc.target`.",
        ),
        (
            "on tick\n  pick(all Enemy).target.hp = 1\n",
            "6:19: this target may be empty or destroyed. Give it a name with `let` and check that with `if`.",
        ),
        (
            "on tick\n  if orc.target\n    let t = orc.target\n    t.hp = 1\n    a()\n    t.hp = 2\nfn a()\n  b()\nfn b()\n  clear(all Boss)\n",
            "10:5: this target may be empty or destroyed. Check it first with `if t`.",
        ),
        // Capital letters are for components.
        ("component Bad Hp=1\n", "5:15: field names start with a small letter: write `hp`, not `Hp`."),
        ("on tick\n  let Far = 1\n", "6:3: variable names start with a small letter: write `far`, not `Far`."),
        ("fn Go()\n  return\n", "5:1: function names start with a small letter: write `go`, not `Go`."),
        ("on tick\n  play(\"hit, 1)\n", "6:8: this text has no closing `\"` on its line."),
        ("on tick\n  let a = (1\n", "6:13: expected `)`, but the line ends here."),
        ("on tick\n  let for = 1\n", "6:7: `for` is a word Noira uses itself; pick another name."),
        ("on tick\n  player.x\n", "6:3: this line works out a value and then does nothing with it."),
        ("component A n:whole=1.5\n", "5:21: a `whole` field holds 0, 1, 2 and so on, up to 16777216."),
    ] {
        assert_eq!(errors(body), [expected], "{body}");
    }
    // A scene can make a rule unclear, so the error names the line that did.
    let scene = read_scene("[orc]\nEnemy\nBoss\n").unwrap();
    let found = check(&format!("{COMPONENTS}on tick\n  for e in all Enemy\n    e.hp = 1\n"), &scene).unwrap_err();
    assert_eq!(
        found[0].to_string(),
        "7:7: `.hp` could be `.Boss.hp` (line 3 of the scene) or `.Enemy.hp`. Write the one you mean."
    );
    let header = |source: &str| check(source, &[]).unwrap_err()[0].to_string();
    assert_eq!(header(""), "1:1: this file is empty. Its first line must be `noira 1`.");
    assert_eq!(header("on tick\n"), "1:1: the first line must be `noira 1`.");
    assert_eq!(header("noira 2\n"), "1:1: this file is for Noira 2, but this version only reads `noira 1`.");
}

#[test]
fn all_mistakes_are_reported_at_once_in_order() {
    let found = errors("on tick\n  let a = nope\n  a += 1\n  player.x = true\nfn f()\n  oops()\n");
    let lines: Vec<&str> = found.iter().map(|e| e.split(':').next().unwrap()).collect();
    assert_eq!(lines, ["6", "8", "10"]);
}

/// One syntax error must not hide another, and must not cause others either.
#[test]
fn all_syntax_errors_are_reported_at_once() {
    for (body, expected) in [
        // In one block, in blocks inside each other and in different ones.
        ("on tick\n  let a 1\n  let b = 2\n  let c = (3\non late\n  let = 4\n", &["6:9", "8:13", "10:7"][..]),
        ("on tick\n  if a = 1\n    let b 1\n  else if c\n    let d 1\n  let e 1\n", &["6:8", "7:11", "9:11", "10:9"]),
        ("fn f(a\n  let b 1\nfn g()\n  let c 1\n", &["5:7", "6:9", "8:9"]),
        ("on tick\n  while true\n    let a 1\n", &["6:3", "7:11"]),
        ("component A b\ncomponent C d=\non tick\n  let a 1\n", &["5:14", "6:15", "8:9"]),
        // A line that can't even be split into words, next to other mistakes.
        ("on tick\n  let a = $\n  let b = \"\n  if $\n    let c 1\n  let d 1\n", &["6:11", "7:11", "8:6", "10:9"]),
        ("fn $\n  let a 1\ncomponent ?\n", &["5:4", "7:11"]),
        // What follows from a mistake isn't one.
        ("on tick\n  if a =\n    f()\n  else\n    f()\n", &["6:8"]),
        ("on tick\n  if a\n  f()\n  else\n    let b 1\n", &["6:3", "9:11"]),
        ("on tick\n  spwan\n    Position x=1 y=2\n    Velocity x=1\n", &["6:3"]),
        ("on tick\n  spawn\n    Position x 1 y=2\n    Velocity x=1\n  let a 1\n", &["7:16", "9:9"]),
        ("on tick\nlet a = 1\nif a\n  f()\nelse\n  f()\non late\n  let b 1\n", &["5:1", "12:9"]),
        ("on tick\n      f()\n      f()\n  let a 1\n", &["6:7", "8:9"]),
        // Wrong indents are often everywhere.
        ("on tick\n\tif a\n\t\tf()\n\tf()\non late\n\tf()\n", &["6:1"]),
        ("on tick\n   if a\n      f()\n   f()\non late\n   f()\n", &["6:4"]),
        ("on tick\n if a\n  f()\n f()\non late\n f()\n", &["6:2"]),
        // Types are only checked once everything can be read.
        ("on tick\n  player.x = true\n  let a 1\n", &["7:9"]),
    ] {
        let found = errors(body);
        let places: Vec<_> = found.iter().map(|e| e.splitn(3, ':').take(2).collect::<Vec<_>>().join(":")).collect();
        assert_eq!(places, expected, "{body}\n{found:#?}");
    }
}

#[test]
fn huge_input_is_an_error_and_not_a_crash() {
    let n = 100_000;
    let line = |expr: String| format!("on tick\n  let a = {expr}\n");
    let mut blocks = String::from("on tick\n");
    for i in 1..500 {
        blocks += &format!("{}if true\n", "  ".repeat(i));
    }
    let mut calls = String::new();
    for i in 0..5_000 {
        calls += &format!("fn f{i}()\n  f{}()\n", i + 1);
    }
    for body in [
        line("(".repeat(n)),
        line("-".repeat(n)),
        line("not ".repeat(n)),
        line("[".repeat(n)),
        line(format!("1{}", " + 1".repeat(n))),
        line(format!("player{}", ".x".repeat(n))),
        line("9".repeat(n)),
        blocks,
        calls,
    ] {
        assert!(!errors(&body).is_empty());
    }
    // Deep but allowed: each level must be checked once, or this never ends.
    assert_eq!(errors(&line(format!("player{}", ".target".repeat(60)))).len(), 1);
}

/// Breaks the examples in many small ways. Noira may say anything about them, but must not crash.
#[test]
fn broken_files_never_crash() {
    for (_, source, scene) in examples() {
        let words: Vec<&str> = source.split_inclusive([' ', '\n', '(', '.', ',']).collect();
        for i in 0..words.len() {
            let without = [&words[..i], &words[i + 1..]].concat().concat();
            let swapped = [&words[..i], &[words[(i * 7 + 3) % words.len()]], &words[i + 1..]].concat().concat();
            for broken in [without, swapped, words[..i].concat()] {
                // What passes the checker must also run, or stop with an error.
                let Ok(rules) = check(&broken, &scene) else { continue };
                let Ok(mut game) = Game::new(rules, scene.clone(), 1) else { continue };
                for frame in 0..100 {
                    if game.step(if frame % 50 == 5 { &["flap", "fire"] } else { &[] }).is_err() {
                        break;
                    }
                }
            }
        }
    }
}
