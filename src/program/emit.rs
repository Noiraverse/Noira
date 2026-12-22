//! Writes a checked program as simple Rust. Speed doesn't matter much here: it only has to build Noira's own compiler.

use std::fmt::Write;

use super::*;

pub fn project(program: &Program, name: &str) -> Vec<(&'static str, String)> {
    let manifest = format!(
        "[package]
name = \"{name}\"
version = \"0.0.0\"
edition = \"2024\"
publish = false

# This program is a workspace of its own, also when its folder is inside another one.
[workspace]
"
    );
    let mut e = Emit { out: String::new() };
    e.line(0, "// Made by `noira build` from a Noira file. Change that file and build again; changes here are lost.");
    e.line(0, "#![allow(warnings)]");
    e.out += include_str!("runtime.rs");
    let folder = std::path::absolute(program.folder.join(".")).unwrap_or_default().join("");
    e.line(0, &format!("macro_rules! folder {{ () => {{ {:?} }} }}", folder.display().to_string()));
    e.line(0, &format!("\nconst FILES: &[&str] = &{:?};", program.files));
    for r in &program.records {
        let fields: String = r.fields.iter().map(|f| format!(" m_{}: {},", f.name, rust_type(&f.ty))).collect();
        e.line(0, &format!("struct R_{} {{{fields} }}", r.name));
    }
    for r in &program.records {
        // Starts as the record is declared.
        let fields: String = r.fields.iter().map(|f| format!(" m_{}: {},", f.name, start(f))).collect();
        e.line(0, &format!("fn new_{0}() -> R_{0} {{ R_{0} {{{fields} }} }}", r.name));
    }
    for f in &program.functions {
        let params: Vec<String> =
            f.params.iter().map(|(_, name, ty)| format!("mut v_{name}: {}", rust_type(ty))).collect();
        e.line(0, &format!("fn f_{}({}) -> {} {{", f.name, params.join(", "), rust_type(&f.gives)));
        e.body(1, &f.body);
        if f.gives != Type::Nothing {
            e.line(1, "unreachable!()");
        }
        e.line(0, "}");
    }
    vec![("Cargo.toml", manifest), ("src/main.rs", e.out)]
}

fn rust_type(ty: &Type) -> String {
    match ty {
        Type::Int => "i64".into(),
        Type::Number => "f32".into(),
        Type::Bool => "bool".into(),
        Type::Text => "T".into(),
        Type::List(item) => format!("L<{}>", rust_type(item)),
        Type::Record(name) | Type::Maybe(name) => format!("R<R_{name}>"),
        Type::Nothing => "()".into(),
        Type::Empty => unreachable!("the checker lets nothing have this type"),
    }
}
fn start(field: &Field) -> String {
    match (&field.default, &field.ty) {
        (Some(default), _) => expr(default),
        (None, Type::List(_)) => "list(vec![])".into(),
        (None, _) => "R(None)".into(),
    }
}
fn place(at: At) -> String {
    format!("({}, {}, {})", at.file, at.line, at.col)
}
/// Works out `values` in the order they are written, as `a0`, `a1` and so on, before `then` uses them.
fn after(values: &[&Expr], then: &str) -> String {
    let lets: String = values.iter().enumerate().map(|(i, v)| format!("let a{i} = {}; ", expr(v))).collect();
    format!("{{ {lets}{then} }}")
}
fn truth(e: &Expr) -> String {
    match e.ty {
        Type::Bool => expr(e),
        _ => format!("{}.0.is_some()", expr(e)),
    }
}
/// `a0 op a1`. `at` is where the second one is.
fn operation(op: Op, ty: &Type, at: At) -> String {
    let at = place(at);
    match (op, ty) {
        (Op::Add, Type::Text) => "add(a0, a1)".into(),
        (Op::Add, Type::Int) => "a0.wrapping_add(a1)".into(),
        (Op::Sub, Type::Int) => "a0.wrapping_sub(a1)".into(),
        (Op::Mul, Type::Int) => "a0.wrapping_mul(a1)".into(),
        (Op::Div, Type::Int) => format!("div({at}, a0, a1)"),
        (Op::Rem, Type::Int) => format!("rem({at}, a0, a1)"),
        (Op::Eq, _) => "a0.same(&a1)".into(),
        (Op::Ne, _) => "!a0.same(&a1)".into(),
        _ => format!("a0 {} a1", op.sign()),
    }
}
fn expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Int(n) => format!("{n}i64"),
        ExprKind::Number(n) => format!("{n:?}f32"),
        ExprKind::Bool(b) => format!("{b}"),
        ExprKind::Text(text) => format!("t({text:?})"),
        ExprKind::None => "R(None)".into(),
        ExprKind::Name(name) => format!("v_{name}.clone()"),
        ExprKind::List(items) => {
            let items: Vec<String> = items.iter().map(expr).collect();
            format!("list::<{}>(vec![{}])", item_type(&e.ty), items.join(", "))
        }
        ExprKind::New(name, given) => {
            let sets: String =
                given.iter().map(|(_, field, value)| format!("r.m_{field} = {}; ", expr(value))).collect();
            format!("{{ let mut r = new_{name}(); {sets}new(r) }}")
        }
        ExprKind::Field(inner, name) => {
            format!("{{ let a = {}; let v = a.it().borrow().m_{name}.clone(); v }}", expr(inner))
        }
        ExprKind::Index(items, index) => after(&[items, index], &format!("a0.item({}, a1)", place(index.at))),
        ExprKind::Neg(inner) if inner.ty == Type::Int => format!("{}.wrapping_neg()", expr(inner)),
        ExprKind::Neg(inner) => format!("(-{})", expr(inner)),
        ExprKind::Not(inner) => format!("(!{})", truth(inner)),
        ExprKind::Binary(op @ (Op::And | Op::Or), a, b) => format!("({} {} {})", truth(a), op.sign(), truth(b)),
        ExprKind::Binary(op, a, b) => after(&[a, b], &operation(*op, &a.ty, b.at)),
        ExprKind::Call(name, args) if name == "embed" => {
            let ExprKind::Text(file) = &args[0].kind else { unreachable!("the checker lets nothing else through") };
            format!("T::from(&include_bytes!(concat!(folder!(), {file:?}))[..])")
        }
        ExprKind::Call(name, args) => {
            let args: Vec<&Expr> = args.iter().collect();
            let at = place(e.at);
            let then = match name.as_str() {
                "args" => "args()".into(),
                "bit_and" => "a0 & a1".into(),
                "bit_or" => "a0 | a1".into(),
                "can_read" | "changed_at" => format!("{name}(&a0)"),
                "clock" => "clock()".into(),
                "exists" => "std::path::Path::new(&show(&a0)).exists()".into(),
                "exit" => "std::process::exit(a0 as i32)".into(),
                "exit_code" | "finished" | "kill" => format!("{name}({at}, a0)"),
                "from_bytes" => format!("T::from(bytes({at}, &a0))"),
                "int" => format!("a0.to_int({at})"),
                "join" => "join(&a0, &a1)".into(),
                "length" => "a0.size() as i64".into(),
                "number" => "a0.to_number()".into(),
                "own_path" => "t(&std::env::current_exe().unwrap_or_default().to_string_lossy())".into(),
                "pop" => format!("pop({at}, &a0)"),
                "print" | "print_error" => format!("{name}(&a0)"),
                "push" => "a0.borrow_mut().push(a1)".into(),
                "read_file" => format!("read_file({at}, &a0)"),
                "run" => format!("run({at}, &a0, &a1)"),
                "shift_left" => format!("a0 << shift({at}, a1)"),
                "shift_right" => format!("a0 >> shift({at}, a1)"),
                "sleep" => "std::thread::sleep(std::time::Duration::from_micros(a0.max(0) as u64))".into(),
                "slice" => format!("a0.slice({at}, a1, a2)"),
                "start" => format!("start({at}, &a0, &a1, &a2, &a3)"),
                "text" => "t(&a0.to_string())".into(),
                "write_bytes" => format!("write_file({at}, &a0, &bytes({at}, &a1))"),
                "write_file" => format!("write_file({at}, &a0, &a1)"),
                _ => {
                    let names: Vec<String> = (0..args.len()).map(|i| format!("a{i}")).collect();
                    format!("enter({at}); let r = f_{name}({}); leave(); r", names.join(", "))
                }
            };
            after(&args, &then)
        }
    }
}
fn item_type(list: &Type) -> String {
    if let Type::List(item) = list { rust_type(item) } else { unreachable!("the checker gives every list its type") }
}

struct Emit {
    out: String,
}

impl Emit {
    fn line(&mut self, indent: usize, text: &str) {
        _ = writeln!(self.out, "{}{text}", "    ".repeat(indent));
    }
    fn body(&mut self, indent: usize, body: &[Stmt]) {
        body.iter().for_each(|s| self.stmt(indent, s));
    }
    fn stmt(&mut self, indent: usize, s: &Stmt) {
        match &s.kind {
            StmtKind::Let(name, ty, value) => {
                self.line(indent, &format!("let mut v_{name}: {} = {};", rust_type(ty), expr(value)));
            }
            StmtKind::Assign(target, op, value) => {
                // First the record or list, then the index, then the new value, and only then the old one.
                let new = |old: &str| match op {
                    Some(op) => format!("{{ let a0 = {old}; let a1 = new; {} }}", operation(*op, &target.ty, value.at)),
                    None => "new".into(),
                };
                let value = expr(value);
                let line = match &target.kind {
                    ExprKind::Name(name) => {
                        format!("{{ let new = {value}; v_{name} = {}; }}", new(&format!("v_{name}.clone()")))
                    }
                    ExprKind::Field(inner, name) => {
                        let new = new(&format!("record.it().borrow().m_{name}.clone()"));
                        // The old value goes only once the record is free again.
                        let set = format!("std::mem::replace(&mut record.it().borrow_mut().m_{name}, new)");
                        format!(
                            "{{ let record = {}; let new = {value}; let new = {new}; let _old = {set}; }}",
                            expr(inner)
                        )
                    }
                    ExprKind::Index(items, index) => {
                        let at = place(index.at);
                        let new = new(&format!("items.item({at}, index)"));
                        let (items, index) = (expr(items), expr(index));
                        let lets = format!("let items = {items}; let index = {index}; let new = {value};");
                        format!("{{ {lets} let new = {new}; set_item({at}, &items, index, new); }}")
                    }
                    _ => unreachable!("the parser allows only these"),
                };
                self.line(indent, &line);
            }
            StmtKind::If(arms, otherwise) => {
                for (i, (condition, body)) in arms.iter().enumerate() {
                    self.line(indent, &format!("{}if {} {{", if i == 0 { "" } else { "} else " }, truth(condition)));
                    self.body(indent + 1, body);
                }
                self.line(indent, "} else {");
                self.body(indent + 1, otherwise);
                self.line(indent, "}");
            }
            StmtKind::While(condition, body) => {
                self.line(indent, "loop {");
                self.line(indent + 1, &format!("if !({}) {{ break; }}", truth(condition)));
                self.body(indent + 1, body);
                self.line(indent, "}");
            }
            StmtKind::ForEach(name, items, body) => {
                self.line(indent, &format!("{{ let items = {}; let mut next = 0;", expr(items)));
                self.line(indent, "while next < items.size() {");
                self.line(indent + 1, &format!("let mut v_{name} = items.get(next); next += 1;"));
                self.body(indent + 1, body);
                self.line(indent, "} }");
            }
            StmtKind::ForRange(name, from, to, body) => {
                self.line(indent, &format!("for i in {} {{", after(&[from, to], "a0..a1")));
                self.line(indent + 1, &format!("let mut v_{name} = i;"));
                self.body(indent + 1, body);
                self.line(indent, "}");
            }
            StmtKind::Call(call) => self.line(indent, &format!("let _ = {};", expr(call))),
            StmtKind::Return(value) => {
                let value = value.as_ref().map_or("()".into(), expr);
                self.line(indent, &format!("return {value};"));
            }
            StmtKind::Break => self.line(indent, "break;"),
            StmtKind::Continue => self.line(indent, "continue;"),
        }
    }
}
