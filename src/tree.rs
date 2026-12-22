//! Shows what the parser made of a game, to compare it with `compiler/tree.noira`.

use crate::Pos;
use crate::ast::*;
use crate::game::Parts;
use crate::rules::{Checked, Kind, Value};
use crate::{SceneEntity, check};

/// `checked` is what the checker found out, once it has.
pub fn tree(game: &Program, checked: &Checked) -> String {
    let mut out = vec![];
    for c in &game.components {
        out.push(format!("component {} {}", place(c.pos), c.name));
        for f in &c.fields {
            let (kind, target, default) = match &f.default {
                Default::Number(n) => ("number", "", value("number", n.to_bits())),
                Default::Whole(n) => ("whole", "", value("whole", *n)),
                Default::Bool(b) => ("bool", "", value("bool", (*b).into())),
                Default::Text(t) => ("text", "", format!("(text@0:0 {})", escaped(t))),
                Default::Color(c) => ("color", "", value("color", u32::from_be_bytes(*c))),
                Default::Target(name) => ("target", name.as_str(), "-".into()),
            };
            out.push(format!("  field {} {} {kind} {target} {default}", place(f.pos), f.name));
        }
    }
    for h in &game.handlers {
        let name = match h.event {
            Event::Start => "start",
            Event::Tick => "tick",
            Event::Late => "late",
        };
        out.push(format!("on {} {name}", place(h.pos)));
        block(checked, &mut out, "  ", &h.body);
    }
    for f in &game.functions {
        let kinds = checked.functions.get(&f.name);
        let gives = kinds.map_or(String::new(), |k| format!(" {}", kind(&k.1)));
        out.push(format!("fn {} {} {}..{}{gives}", place(f.pos), f.name, f.calls.start, f.calls.end));
        for (i, (pos, name)) in f.params.iter().enumerate() {
            let of = kinds.map_or(String::new(), |k| format!(" {}", kind(&k.0[i])));
            out.push(format!("  param {} {name}{of}", place(*pos)));
        }
        block(checked, &mut out, "  ", &f.body);
    }
    out.extend(game.calls.iter().map(|(pos, name)| format!("call {} {name}", place(*pos))));
    out.join("\n") + "\n"
}

fn place(pos: Pos) -> String {
    format!("{}:{}", pos.line, pos.col)
}
fn value(kind: &str, bits: u32) -> String {
    format!("({kind}@0:0 {bits})")
}
fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn block(checked: &Checked, out: &mut Vec<String>, before: &str, body: &[Stmt]) {
    for s in body {
        let all = |args: &[&Expr]| args.iter().map(|e| format!(" {}", show(checked, e))).collect::<String>();
        let (line, inner) = match &s.kind {
            StmtKind::Let(name, value) => (("let", format!(" {name}{}", all(&[value]))), None),
            StmtKind::Assign(target, op, value) => {
                (("set", format!(" {}={}", op.map_or("", sign), all(&[target, value]))), None)
            }
            StmtKind::If(..) => (("if", String::new()), None),
            StmtKind::ForEach(name, list, None, body) => (("each", format!(" {name}{}", all(&[list]))), Some(body)),
            StmtKind::ForEach(name, list, Some(near), body) => {
                (("near", format!(" {name}{}", all(&[list, &near.thing, &near.within]))), Some(body))
            }
            StmtKind::ForRange(name, from, to, body) => (("range", format!(" {name}{}", all(&[from, to]))), Some(body)),
            StmtKind::Spawn(inits) => {
                let given = |(pos, name, value): &(Pos, String, Expr)| {
                    format!(" {name}@{}={}", place(*pos), show(checked, value))
                };
                let init = |i: &Init| {
                    let given: String = i.fields.iter().map(given).collect();
                    format!(" (new@{} {}{given})", place(i.pos), i.component)
                };
                (("spawn", inits.iter().map(init).collect()), None)
            }
            StmtKind::Call(call) => (("call", all(&[call])), None),
            StmtKind::Return(value) => (("return", value.as_ref().map_or(String::new(), |v| all(&[v]))), None),
            StmtKind::Break => (("break", String::new()), None),
            StmtKind::Continue => (("continue", String::new()), None),
        };
        let ((kind, rest), deeper) = (line, format!("{before}    "));
        out.push(format!("{before}{kind} {}{rest}", place(s.pos)));
        if let StmtKind::If(arms, otherwise) = &s.kind {
            for (condition, body) in arms {
                out.push(format!("{before}  arm {}", show(checked, condition)));
                block(checked, out, &deeper, body);
            }
            if let Some(body) = otherwise {
                out.push(format!("{before}  arm -"));
                block(checked, out, &deeper, body);
            }
        }
        if let Some(body) = inner {
            block(checked, out, &format!("{before}  "), body);
        }
    }
}

fn sign(op: Op) -> &'static str {
    match op {
        Op::And => "and",
        Op::Or => "or",
        op => op.sign(),
    }
}

fn show(checked: &Checked, e: &Expr) -> String {
    let all = |args: &[Expr]| args.iter().map(|e| format!(" {}", show(checked, e))).collect::<String>();
    let (kind, rest) = match &e.kind {
        ExprKind::Number(n) => ("number", format!(" {}", n.to_bits())),
        ExprKind::Bool(b) => ("bool", format!(" {}", u32::from(*b))),
        ExprKind::Text(t) => ("text", format!(" {}", escaped(t))),
        ExprKind::Color(c) => ("color", format!(" {}", u32::from_be_bytes(*c))),
        ExprKind::Name(name) => ("name", format!(" {name}")),
        ExprKind::List(items) => ("list", all(items)),
        ExprKind::All(name) => ("all", format!(" {name}")),
        ExprKind::Call(name, args) => ("call", format!(" {name}{}", all(args))),
        ExprKind::Field(inner, name) => ("field", format!(" {name} {}", show(checked, inner))),
        ExprKind::Index(a, b) => ("index", format!(" {} {}", show(checked, a), show(checked, b))),
        ExprKind::Neg(a) => ("neg", format!(" {}", show(checked, a))),
        ExprKind::Not(a) => ("not", format!(" {}", show(checked, a))),
        ExprKind::Binary(op, a, b) => (sign(*op), format!(" {} {}", show(checked, a), show(checked, b))),
    };
    let more = match &e.kind {
        ExprKind::Field(..) => checked.meanings.get(&e.pos).map(|(component, field)| format!("={component}.{field}")),
        ExprKind::List(_) => checked.lists.get(&e.pos).map(|item| format!(":{}", self::kind(item))),
        _ => None,
    };
    format!("({kind}@{}{}{rest})", place(e.pos), more.unwrap_or_default())
}

fn kind(kind: &Kind) -> String {
    match kind {
        Kind::Nothing => "none".into(),
        Kind::Number => "number".into(),
        Kind::Bool => "bool".into(),
        Kind::Text => "text".into(),
        Kind::Color => "color".into(),
        Kind::Thing => "thing".into(),
        Kind::List(item) => format!("[{}]", self::kind(item)),
    }
}

/// What everything in a scene starts with.
pub fn starts(scene: &[SceneEntity], parts: &[Parts], components: &[Component]) -> String {
    let mut out = String::new();
    for (e, parts) in scene.iter().zip(parts) {
        out += &format!("start {}\n", e.id);
        // In the order of the scene's lines.
        for c in &e.components {
            let Some(index) = components.iter().position(|known| known.name == c.name) else { continue };
            let Some(values) = &parts[index] else { continue };
            out += &format!("  {index}");
            for value in values {
                out += &match value {
                    Value::Number(n) => format!(" number {}", n.to_bits()),
                    Value::Bool(b) => format!(" bool {}", u8::from(*b)),
                    Value::Text(t) => format!(" text {}0", escaped(&t.replace('\n', "\u{0}")).replace('\u{0}', "\\n")),
                    Value::Color(c) => format!(" color {}", u32::from_be_bytes(*c)),
                    Value::Thing(id) => format!(" thing {id}"),
                    Value::Nothing | Value::List(_) => unreachable!("fields don't hold these"),
                };
            }
            out.push('\n');
        }
    }
    out
}

/// A game with what everything in it means, or every mistake in it.
pub fn typed(game: &Program, engine: &[Component], scene: &[SceneEntity]) -> Result<String, Vec<crate::Error>> {
    Ok(tree(game, &check::check(game, engine, scene, &[])?))
}
