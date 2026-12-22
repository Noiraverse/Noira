//! Random versions of a game, for tests that change it while it plays.

use std::fmt::Write;

pub struct Dice(pub u64);
impl Dice {
    pub fn roll(&mut self, count: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % count
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.roll(100) < percent
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.roll(items.len())]
    }
}

/// A random version of a game that changes, adds and destroys most of what it has.
pub fn version(dice: &mut Dice) -> (String, String) {
    let mut source = String::from("noira 1\n");
    let mut start = String::from("on start\n");
    // Some A is always there to pick.
    let mut tick = String::from("on tick\n  spawn\n    A\n");
    let mut scene = String::from("noir-scene 1\n");
    let mut all: Vec<(&str, Vec<(&str, &str)>)> = vec![];
    for component in ["A", "B", "C"] {
        if component != "A" && dice.chance(20) {
            continue;
        }
        let mut fields = vec![];
        for field in ["p", "q", "r", "s"] {
            if dice.chance(75) {
                // A field mostly has the same type in every version.
                let usual = ["number", "text", "target", "bool"][(field.as_bytes()[0] - b'p') as usize];
                let any = dice.pick(&["number", "whole", "bool", "text", "color", "target"]);
                fields.push((field, if dice.chance(80) { usual } else { any }));
            }
        }
        all.push((component, fields));
    }
    let value = |dice: &mut Dice, kind: &str| match kind {
        "number" => dice.pick(&["0", "-0", "1", "2.5", "-7"]),
        "whole" => dice.pick(&["0", "1", "3"]),
        "bool" => dice.pick(&["true", "false"]),
        "text" => dice.pick(&["\"\"", "\"a b\"", "\"x\"", "\"é = 1\""]),
        "color" => dice.pick(&["#ffffff", "#10203040"]),
        _ => "",
    };
    for (component, fields) in &all {
        source += &format!("component {component}");
        for (field, kind) in fields {
            source += &match *kind {
                "target" => format!(" {field}:A"),
                "whole" => format!(" {field}:whole={}", value(dice, kind)),
                kind => format!(" {field}={}", value(dice, kind)),
            };
        }
        source += "\n";
        let _ = write!(start, "  for i in 0..{}\n    spawn\n      {component}\n", dice.roll(4));
        let _ = write!(tick, "  if random(0, 1) < 0.6\n    spawn\n      {component}\n");
        let _ = write!(tick, "  for thing in all {component}\n    if random(0, 1) < 0.15\n      destroy(thing)\n");
        for (field, kind) in fields {
            let to = match *kind {
                "target" => "pick(all A)",
                "number" => dice.pick(&["0 / 0", "random(0, 9)", "-0", "1"]),
                kind => value(dice, kind),
            };
            let _ = write!(tick, "    else if random(0, 1) < 0.2\n      thing.{component}.{field} = {to}\n");
        }
    }
    let start = start + "  spawn\n    A\n";
    let mut ids = vec!["e0", "e1", "e2", "e3", "e4", "e5"];
    for _ in 0..dice.roll(6) {
        let id = ids.remove(dice.roll(ids.len()));
        scene += &format!("[{id}]\n");
        if dice.chance(30) {
            scene += &format!("Position x={}\n", dice.roll(3));
        }
        for (component, fields) in &all {
            if dice.chance(60) {
                scene += component;
                for (field, kind) in fields.iter().filter(|(_, kind)| *kind != "target") {
                    if dice.chance(50) {
                        scene += &format!(" {field}={}", value(dice, kind));
                    }
                }
                scene += "\n";
            }
        }
    }
    // Targets can only be what the scene has an A for.
    let with_a: Vec<String> = scene
        .split("\n[")
        .skip(1)
        .filter(|e| e.lines().any(|l| l == "A" || l.starts_with("A ")))
        .map(|e| e.split(']').next().unwrap().to_string())
        .collect();
    let mut placed = String::new();
    for line in scene.lines() {
        placed += line;
        let component = line.split(' ').next().unwrap();
        for (field, _) in all.iter().filter(|a| a.0 == component).flat_map(|a| &a.1).filter(|f| f.1 == "target") {
            if !with_a.is_empty() && dice.chance(60) {
                placed += &format!(" {field}={}", with_a[dice.roll(with_a.len())]);
            }
        }
        placed += "\n";
    }
    (source + &start + &tick, placed)
}
