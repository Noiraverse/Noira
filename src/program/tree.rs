//! Shows what the parser made of a file, to compare it with `compiler/tree.noira`.

use super::check::written;
use super::*;

pub fn tree(program: &Program) -> String {
    let mut out = vec![];
    for (at, name) in &program.uses {
        out.push(format!("use {} {name}", place(*at)));
    }
    for r in &program.records {
        out.push(format!("record {} {}", place(r.at), r.name));
        for f in &r.fields {
            let default = f.default.as_ref().map_or("-".into(), show);
            out.push(format!("  field {} {} {} {default}", place(f.at), f.name, written(&f.ty)));
        }
    }
    for f in &program.functions {
        out.push(format!("fn {} {} {}", place(f.at), f.name, written(&f.gives)));
        for (at, name, ty) in &f.params {
            out.push(format!("  param {} {name} {}", place(*at), written(ty)));
        }
        block(&mut out, "  ", &f.body);
    }
    out.join("\n") + "\n"
}

fn place(at: At) -> String {
    format!("{}:{}", at.line, at.col)
}

fn block(out: &mut Vec<String>, before: &str, body: &[Stmt]) {
    for s in body {
        let (kind, rest, inner) = match &s.kind {
            StmtKind::Let(name, ty, value) => ("let", format!(" {name} {} {}", written(ty), show(value)), None),
            StmtKind::Assign(target, op, value) => {
                let op = op.map_or("", Op::sign);
                ("set", format!(" {op}= {} {}", show(target), show(value)), None)
            }
            StmtKind::If(..) => ("if", String::new(), None),
            StmtKind::While(condition, body) => ("while", format!(" {}", show(condition)), Some(body)),
            StmtKind::ForEach(name, list, body) => ("each", format!(" {name} {}", show(list)), Some(body)),
            StmtKind::ForRange(name, from, to, body) => {
                ("range", format!(" {name} {} {}", show(from), show(to)), Some(body))
            }
            StmtKind::Call(call) => ("call", format!(" {}", show(call)), None),
            StmtKind::Return(value) => {
                ("return", value.as_ref().map_or(String::new(), |v| format!(" {}", show(v))), None)
            }
            StmtKind::Break => ("break", String::new(), None),
            StmtKind::Continue => ("continue", String::new(), None),
        };
        out.push(format!("{before}{kind} {}{rest}", place(s.at)));
        if let StmtKind::If(arms, otherwise) = &s.kind {
            for (condition, body) in arms {
                out.push(format!("{before}  arm {}", show(condition)));
                block(out, &format!("{before}    "), body);
            }
            if !otherwise.is_empty() {
                out.push(format!("{before}  arm -"));
                block(out, &format!("{before}    "), otherwise);
            }
        }
        if let Some(body) = inner {
            block(out, &format!("{before}  "), body);
        }
    }
}

fn show(e: &Expr) -> String {
    let all = |args: &[Expr]| args.iter().map(|a| format!(" {}", show(a))).collect::<String>();
    let (kind, rest) = match &e.kind {
        ExprKind::Int(n) => ("int", format!(" {n}")),
        ExprKind::Number(n) => ("number", format!(" {}", n.to_bits())),
        ExprKind::Bool(b) => ("bool", format!(" {}", u8::from(*b))),
        ExprKind::Text(t) => ("text", format!(" {}", escaped(t))),
        ExprKind::None => ("none", String::new()),
        ExprKind::Name(name) => ("name", format!(" {name}")),
        ExprKind::List(items) => ("list", all(items)),
        ExprKind::New(name, given) => {
            let given = given.iter().map(|(at, name, value)| format!(" {name}@{}={}", place(*at), show(value)));
            ("new", format!(" {name}{}", given.collect::<String>()))
        }
        ExprKind::Call(name, args) => ("call", format!(" {name}{}", all(args))),
        ExprKind::Field(inner, name) => ("field", format!(" {name} {}", show(inner))),
        ExprKind::Index(list, index) => ("index", format!(" {} {}", show(list), show(index))),
        ExprKind::Neg(inner) => ("neg", format!(" {}", show(inner))),
        ExprKind::Not(inner) => ("not", format!(" {}", show(inner))),
        ExprKind::Binary(op, a, b) => {
            let sign = match op {
                Op::And => "and",
                Op::Or => "or",
                op => op.sign(),
            };
            (sign, format!(" {} {}", show(a), show(b)))
        }
    };
    // Only after the checker.
    let ty = if e.ty == Type::Nothing { String::new() } else { format!(":{}", written(&e.ty)) };
    format!("({kind}@{}{ty}{rest})", place(e.at))
}

/// A text as it is written between quotes.
pub fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}
