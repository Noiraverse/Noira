// What every program needs. `emit.rs` copies this in front of what the program itself became.

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::rc::Rc;

/// The bytes of a text. Any bytes can be in one, but Noira files are UTF-8.
type T = Rc<[u8]>;
type L<A> = Rc<RefCell<Vec<A>>>;
/// A record, or nothing where it may be empty.
struct R<A>(Option<Rc<RefCell<A>>>);
impl<A> Clone for R<A> {
    fn clone(&self) -> R<A> {
        R(self.0.clone())
    }
}
/// A file, line and column.
type At = (usize, usize, usize);

#[cold]
fn stop(at: At, message: &str) -> ! {
    eprintln!("{}:{}:{}: {message}", FILES[at.0], at.1, at.2);
    std::process::exit(1)
}

/// How many calls can be inside each other.
const MAX_CALLS: usize = 10_000;
thread_local!(static CALLS: Cell<usize> = const { Cell::new(0) });
fn enter(at: At) {
    let calls = CALLS.get() + 1;
    if calls > MAX_CALLS {
        stop(at, "too many calls are inside each other here.");
    }
    CALLS.set(calls);
}
fn leave() {
    CALLS.set(CALLS.get() - 1);
}

fn new<A>(value: A) -> R<A> {
    R(Some(Rc::new(RefCell::new(value))))
}
impl<A> R<A> {
    fn it(&self) -> &RefCell<A> {
        self.0.as_ref().expect("the checker makes sure that it is there")
    }
}
fn list<A>(items: Vec<A>) -> L<A> {
    Rc::new(RefCell::new(items))
}
fn t(text: &str) -> T {
    text.as_bytes().into()
}
fn show(text: &T) -> String {
    String::from_utf8_lossy(text).into_owned()
}

trait Same {
    fn same(&self, other: &Self) -> bool;
}
macro_rules! same {
    ($($type:ty),*) => {$(impl Same for $type { fn same(&self, other: &Self) -> bool { self == other } })*};
}
same!(i64, f32, bool, T);
impl<A> Same for R<A> {
    fn same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}

fn add(a: T, b: T) -> T {
    [&*a, &*b].concat().into()
}
fn div(at: At, a: i64, b: i64) -> i64 {
    if b == 0 {
        stop(at, "this divides by 0.");
    }
    a.wrapping_div(b)
}
fn rem(at: At, a: i64, b: i64) -> i64 {
    if b == 0 {
        stop(at, "this divides by 0.");
    }
    a.wrapping_rem(b)
}

/// What texts and lists have in common.
trait Items: Sized {
    type Item;
    const WHAT: &'static str;
    fn size(&self) -> usize;
    fn get(&self, i: usize) -> Self::Item;
    fn part(&self, from: usize, to: usize) -> Self;
    /// `index` as a place in here.
    fn place(&self, at: At, index: i64) -> usize {
        let size = self.size();
        if index < 0 || index >= size as i64 {
            let s = if size == 1 { "" } else { "s" };
            let what = Self::WHAT;
            stop(at, &format!("this {what}{s}, counted from 0, and none at {index}.").replace("{}", &size.to_string()));
        }
        index as usize
    }
    fn item(&self, at: At, index: i64) -> Self::Item {
        self.get(self.place(at, index))
    }
    fn slice(&self, at: At, from: i64, to: i64) -> Self {
        let size = self.size() as i64;
        if from < 0 || to < from || to > size {
            stop(at, &format!("a slice from {from} to {to} doesn't fit in {size}."));
        }
        self.part(from as usize, to as usize)
    }
}
impl Items for T {
    type Item = i64;
    const WHAT: &'static str = "text has {} byte";
    fn size(&self) -> usize {
        self.len()
    }
    fn get(&self, i: usize) -> i64 {
        i64::from(self[i])
    }
    fn part(&self, from: usize, to: usize) -> T {
        self[from..to].into()
    }
}
impl<A: Clone> Items for L<A> {
    type Item = A;
    const WHAT: &'static str = "list has {} item";
    fn size(&self) -> usize {
        self.borrow().len()
    }
    fn get(&self, i: usize) -> A {
        self.borrow()[i].clone()
    }
    fn part(&self, from: usize, to: usize) -> L<A> {
        list(self.borrow()[from..to].to_vec())
    }
}
fn set_item<A: Clone>(at: At, items: &L<A>, index: i64, value: A) {
    let i = items.place(at, index);
    // The old item goes only once the list is free again.
    let _old = std::mem::replace(&mut items.borrow_mut()[i], value);
}
fn pop<A>(at: At, items: &L<A>) -> A {
    let last = items.borrow_mut().pop();
    last.unwrap_or_else(|| stop(at, "this list is empty, so nothing can be taken from it."))
}

trait ToInt {
    fn to_int(self, at: At) -> i64;
    fn to_number(self) -> f32;
}
impl ToInt for i64 {
    fn to_int(self, _: At) -> i64 {
        self
    }
    fn to_number(self) -> f32 {
        self as f32
    }
}
impl ToInt for f32 {
    fn to_int(self, at: At) -> i64 {
        // -2^63 is the smallest int, and 2^63 is just too large.
        if !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&self) {
            stop(at, "this number is too large for an int.");
        }
        self as i64
    }
    fn to_number(self) -> f32 {
        self
    }
}
fn shift(at: At, by: i64) -> u32 {
    if !(0..64).contains(&by) {
        stop(at, &format!("a shift goes from 0 to 63 places, and this is {by}."));
    }
    by as u32
}
fn join(texts: &L<T>, between: &T) -> T {
    texts.borrow().join(&between[..]).into()
}
fn bytes(at: At, items: &L<i64>) -> Vec<u8> {
    let byte = |n: &i64| u8::try_from(*n).unwrap_or_else(|_| stop(at, &format!("a byte goes from 0 to 255, and this is {n}.")));
    items.borrow().iter().map(byte).collect()
}

fn args() -> L<T> {
    list(std::env::args_os().skip(1).map(|a| t(&a.to_string_lossy())).collect())
}
fn print(text: &T) {
    let mut out = std::io::stdout().lock();
    // This fails when whatever reads the output has had enough, as `head` does.
    let _ = out.write_all(&[&**text, b"\n"].concat()).and_then(|()| out.flush());
}
fn print_error(text: &T) {
    let _ = std::io::stderr().write_all(&[&**text, b"\n"].concat());
}
fn read_file(at: At, path: &T) -> T {
    let path = show(path);
    std::fs::read(&path).unwrap_or_else(|_| stop(at, &format!("can't read `{path}`."))).into()
}
fn write_file(at: At, path: &T, bytes: &[u8]) {
    let path = show(path);
    if std::fs::write(&path, bytes).is_err() {
        stop(at, &format!("can't write `{path}`."));
    }
}
fn run(at: At, program: &T, args: &L<T>) -> i64 {
    let program = show(program);
    let args: Vec<String> = args.borrow().iter().map(show).collect();
    let status = std::process::Command::new(&program).args(args).status();
    status.map_or_else(|_| stop(at, &format!("can't run `{program}`.")), |s| i64::from(s.code().unwrap_or(-1)))
}

// The programs that `start` started. The first one is 1.
// shortcut: they go on when this program is stopped from outside. The ones that Noira's own compiler builds don't.
thread_local!(static STARTED: RefCell<Vec<std::process::Child>> = const { RefCell::new(vec![]) });
fn start(at: At, program: &T, args: &L<T>, folder: &T, output: &T) -> i64 {
    let (name, folder, output) = (show(program), show(folder), show(output));
    let mut path = std::path::PathBuf::from(&name);
    // It is meant from here, not from its new folder.
    if path.components().count() > 1 {
        path = std::path::absolute(&path).unwrap_or(path);
    }
    let mut run = std::process::Command::new(path);
    run.args(args.borrow().iter().map(show));
    if !folder.is_empty() {
        run.current_dir(folder);
    }
    if !output.is_empty() {
        let file = std::fs::File::create(&output).and_then(|f| Ok((f.try_clone()?, f)));
        let (a, b) = file.unwrap_or_else(|_| stop(at, &format!("can't write `{output}`.")));
        run.stdout(a).stderr(b);
    }
    let child = run.spawn().unwrap_or_else(|_| stop(at, &format!("can't run `{name}`.")));
    STARTED.with_borrow_mut(|all| {
        all.push(child);
        all.len() as i64
    })
}
fn started<A>(at: At, which: i64, then: impl FnOnce(&mut std::process::Child) -> A) -> A {
    STARTED.with_borrow_mut(|all| match usize::try_from(which - 1).ok().and_then(|i| all.get_mut(i)) {
        Some(child) => then(child),
        None => stop(at, &format!("no started program has the number {which}.")),
    })
}
fn finished(at: At, which: i64) -> bool {
    started(at, which, |c| !matches!(c.try_wait(), Ok(None)))
}
fn exit_code(at: At, which: i64) -> i64 {
    started(at, which, |c| c.wait().ok().and_then(|s| s.code()).map_or(-1, i64::from))
}
fn kill(at: At, which: i64) {
    started(at, which, |c| {
        let _ = c.kill();
        let _ = c.wait();
    });
}
fn changed_at(path: &T) -> i64 {
    let time = std::fs::metadata(show(path)).and_then(|m| m.modified()).ok();
    let time = time.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    time.map_or(-1, |t| t.as_nanos() as i64)
}
fn can_read(path: &T) -> bool {
    // Linux opens a folder, and only says no when it is read.
    std::fs::File::open(show(path)).is_ok_and(|mut f| std::io::Read::read(&mut f, &mut []).is_ok())
}
fn clock() -> i64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_micros() as i64
}

fn main() {
    // As much as the deepest calls need.
    let program = std::thread::Builder::new().stack_size(1 << 30).spawn(f_main);
    if program.expect("can start a thread").join().is_err() {
        std::process::exit(101);
    }
}
