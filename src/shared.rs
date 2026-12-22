//! What `noira run` and compiled games have in common. `noira build` copies this file into the program it makes,
//! so both ways of running use the same math, random numbers, hash and error messages.

use std::fmt;
use std::io::Write;

/// Where something starts in a file. Both count from 1; columns count characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

/// A mistake in a Noira file or a scene, worded so that whoever wrote it can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub pos: Pos,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}: {}", self.pos.line, self.pos.col, self.message)
    }
}

pub fn fail<T>(pos: Pos, message: impl Into<String>) -> Result<T, Error> {
    Err(Error { pos, message: message.into() })
}

/// A frame is always this long, in seconds, so that a game plays the same everywhere.
pub const DT: f32 = 1.0 / 60.0;

/// The largest number below which an f32 can hold every whole number.
pub const MAX_WHOLE: f32 = 16_777_216.0;

// Math. Nothing here may use a fused multiply-add or change the order of a sum: the last digit would change.

/// Not libm's `hypotf`: compiled loops can do this one for many things at once. It overflows above 1e19.
pub fn hypot(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}
/// When one is NaN, or they are 0 and -0, the second one comes out. So do x86's own instructions for this.
pub fn min(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
pub fn max(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}
pub fn sign(n: f32) -> f32 {
    f32::from(i8::from(n > 0.0) - i8::from(n < 0.0))
}
pub fn sin(n: f32) -> f32 {
    libm::sinf(n)
}
pub fn cos(n: f32) -> f32 {
    libm::cosf(n)
}
/// Whether two boxes touch. Each is x, y, width and height.
pub fn overlap([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    (ax - bx).abs() < (aw + bw) / 2.0 && (ay - by).abs() < (ah + bh) / 2.0
}
/// Where a clamped thing at `at` may go this frame, as a velocity.
pub fn clamp(at: f32, velocity: f32, low: f32, high: f32) -> f32 {
    ((at + velocity * DT).max(low).min(high) - at) / DT
}
/// What a counter holds after `n` more. Whole numbers are counted exactly, also where an `f32` can't. Any other sum
/// is that of two `f32`s, as everywhere else in the rules. NoirEngine counts the same way.
pub fn count(now: f64, n: f32) -> f64 {
    let whole = |n: f64| n.fract() == 0.0;
    if whole(now) && whole(n.into()) { now + f64::from(n) } else { (now as f32 + n).into() }
}
/// A counter's number as text.
pub fn count_text(n: f64) -> String {
    if n.fract() == 0.0 { n.to_string() } else { (n as f32).to_string() }
}
/// A counter's new value, and whether it now shows its end text. One that would pass `end` stops there.
pub fn counter(now: f64, to: f64, end: f64) -> (f64, bool) {
    let passed = now < end && to > end || now > end && to < end;
    let to = if end >= 0.0 && passed { end } else { to };
    (to, end >= 0.0 && to == end)
}
/// The next `ticks` of an `Again`, and whether the player asked for another round.
pub fn again(ticks: f32, wait: f32, pressed: bool) -> (f32, bool) {
    let asked = ticks >= wait && pressed;
    (if asked { 0.0 } else { (ticks + 1.0).min(wait) }, asked)
}

// Mistakes that only show while a game runs.

/// Whether a `whole` field can hold this.
pub fn is_whole_field(n: f32) -> bool {
    // Not `fract`, which older processors have no instruction for.
    n as u32 as f32 == n && n <= MAX_WHOLE
}
pub fn whole(pos: Pos, field: &str, n: f32) -> Result<(), Error> {
    if is_whole_field(n) {
        return Ok(());
    }
    fail(pos, format!("`{field}` holds a whole number from 0 to 16777216, and this is {n}."))
}
pub fn range(pos: Pos, from: f32, to: f32) -> Result<std::ops::Range<i32>, Error> {
    for end in [from, to] {
        if end.fract() != 0.0 || end.abs() > MAX_WHOLE {
            let message = "a range goes between whole numbers up to 16777216, and one of these is";
            return fail(pos, format!("{message} {end}. `floor` drops the part after the dot."));
        }
    }
    Ok(from as i32..to as i32)
}
pub fn every(pos: Pos, frame: u32, n: f32) -> Result<bool, Error> {
    if !is_whole_field(n) || n == 0.0 {
        return fail(pos, format!("`every` takes a whole number of frames from 1 up, and this is {n}."));
    }
    Ok(frame.is_multiple_of(n as u32))
}
pub fn item<T: Clone>(pos: Pos, list: &[T], index: f32) -> Result<T, Error> {
    if let Some(item) = list.get(index as usize)
        && index.fract() == 0.0
        && index >= 0.0
    {
        return Ok(item.clone());
    }
    let (size, s) = (list.len(), if list.len() == 1 { "" } else { "s" });
    fail(pos, format!("this list has {size} item{s}, counted from 0, and none at {index}."))
}
/// For `pick`, which needs at least one item.
pub fn some<T>(pos: Pos, items: &[T]) -> Result<(), Error> {
    if items.is_empty() {
        return fail(pos, "there is nothing to pick from. Check that `count(...)` is above 0 first.");
    }
    Ok(())
}
/// For a thing that lacks the component a rule asks for. `name` is its id in the scene.
pub fn missing(pos: Pos, name: Option<&str>, alive: bool, component: &str) -> Error {
    let who = name.map_or("this thing".into(), |name| format!("`{name}`"));
    let message = if alive {
        format!("{who} has no `{component}`.")
    } else {
        format!("{who} was destroyed, so it can't be used here. Check it first with `if`.")
    };
    Error { pos, message }
}

/// The same random numbers as NoirEngine's for the same seed (PCG32).
#[derive(Clone)]
pub struct Random(pub u64);

impl Random {
    pub const STEP: u64 = (0xda3e_39cb_94b9_5bdb << 1) | 1;

    pub fn new(seed: u64) -> Random {
        let mut r = Random(0);
        r.next();
        r.0 = r.0.wrapping_add(seed);
        r.next();
        r
    }
    pub fn next(&mut self) -> u32 {
        let old = self.0;
        self.0 = old.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(Self::STEP);
        let mixed = (((old >> 18) ^ old) >> 27) as u32;
        mixed.rotate_right((old >> 59) as u32)
    }
    /// Any whole number below `count`.
    pub fn below(&mut self, count: usize) -> usize {
        self.next() as usize % count
    }
    /// From `min` up to but not including `max`.
    pub fn between(&mut self, min: f32, max: f32) -> f32 {
        let part = (self.next() >> 8) as f32 / (1 << 24) as f32;
        let v = min + (max - min) * part;
        if v >= max && max > min { max.next_down() } else { v }
    }
}

/// FNV-1a, 64 bits.
pub struct Hash(pub u64);

impl Hash {
    /// Starts with what isn't in any entity. `free` are the places that new entities take, the last one first.
    pub fn new(frame: u32, random: &Random, free: &[u32]) -> Hash {
        let mut hash = Hash(0xcbf2_9ce4_8422_2325);
        hash.number(frame);
        hash.bytes(&random.0.to_le_bytes());
        hash.number(free.len() as u32);
        free.iter().for_each(|place| hash.number(*place));
        hash
    }
    pub fn bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    pub fn number(&mut self, n: u32) {
        self.bytes(&n.to_le_bytes());
    }
}

/// A field's value that goes into a hash.
pub trait Hashed {
    fn add_to(&self, hash: &mut Hash);
}
impl Hashed for f32 {
    fn add_to(&self, hash: &mut Hash) {
        // Which NaN a sum gives differs between machines, and no rule can tell them apart.
        hash.number(if self.is_nan() { f32::NAN.to_bits() } else { self.to_bits() });
    }
}
impl Hashed for bool {
    fn add_to(&self, hash: &mut Hash) {
        hash.number(u32::from(*self));
    }
}
impl Hashed for std::rc::Rc<str> {
    fn add_to(&self, hash: &mut Hash) {
        hash.number(self.len() as u32);
        hash.bytes(self.as_bytes());
    }
}
impl Hashed for [u8; 4] {
    fn add_to(&self, hash: &mut Hash) {
        hash.bytes(self);
    }
}
/// An entity: its place + 1 in the low half, and how often that place was used before in the high half.
/// 0 is an empty target.
impl Hashed for u64 {
    fn add_to(&self, hash: &mut Hash) {
        hash.bytes(&self.to_le_bytes());
    }
}

// Playing recorded input.

pub struct Replay {
    pub seed: u64,
    pub frames: u32,
    /// The frame and the action, such as `flap` or `flap:up`.
    pub inputs: Vec<(u32, String)>,
}

impl Replay {
    pub fn at(&self, frame: u32) -> Vec<&str> {
        self.inputs.iter().filter(|i| i.0 == frame).map(|i| i.1.as_str()).collect()
    }
}

/// Reads a replay. The engine's own checkpoints are left out, because Noira hashes its state in another way.
pub fn read_replay(text: &str) -> Result<Replay, String> {
    let (mut seed, mut frames, mut inputs, mut started) = (None, None, vec![], false);
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with('#')) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let bad = |_| format!("{}: `{line}` has a number that can't be read.", i + 1);
        match words[..] {
            [] => {}
            ["noir-replay", "1"] if !started => started = true,
            _ if !started => return Err(format!("{}: the first line must be `noir-replay 1`.", i + 1)),
            ["seed", n] => seed = Some(n.parse().map_err(bad)?),
            ["frames", n] => frames = Some(n.parse().map_err(bad)?),
            ["input", _, action] if action.starts_with("stick:") => {
                return Err(format!("{}: Noira can't play the input of a gamepad stick yet.", i + 1));
            }
            // No rule can ask where the pointer is.
            ["input", _, action] if action.starts_with("pointer:") => {}
            ["input", frame, action] => inputs.push((frame.parse().map_err(bad)?, action.to_string())),
            ["checkpoint_every" | "checkpoint", ..] => {}
            _ => return Err(format!("{}: Noira can't read `{line}` in a replay.", i + 1)),
        }
    }
    let missing = |what| format!("1: this replay has no `{what}` line.");
    Ok(Replay { seed: seed.ok_or_else(|| missing("seed"))?, frames: frames.ok_or_else(|| missing("frames"))?, inputs })
}

/// Used when no replay gives one.
pub const SEED: u64 = 42;

/// Something that plays frame by frame.
pub trait Play {
    fn step(&mut self, input: &[&str]) -> Result<(), Error>;
    fn hash(&self) -> u64;
    /// The scene's entities that show a text, and what it says now.
    fn texts(&self) -> Vec<(&str, &str)>;
}

/// How a game is asked to play.
#[derive(Default)]
pub struct Options<'a> {
    pub file: Option<&'a str>,
    pub frames: Option<u32>,
    pub replay: Option<&'a str>,
    /// Whether to print a hash after each frame, instead of only the last one.
    pub hashes: bool,
}

/// Reads `[file] [--frames N] [--replay FILE] [--hashes]`.
pub fn read_options<'a>(words: &[&'a str]) -> Option<Options<'a>> {
    let mut options = Options::default();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match *word {
            "--frames" if options.frames.is_none() => options.frames = Some(words.next()?.parse().ok()?),
            "--replay" if options.replay.is_none() => options.replay = Some(*words.next()?),
            "--hashes" if !options.hashes => options.hashes = true,
            name if options.file.is_none() && !name.starts_with('-') => options.file = Some(name),
            _ => return None,
        }
    }
    // A game that plays on until it is stopped has no frames to print one for.
    (!options.hashes || options.frames.is_some() || options.replay.is_some()).then_some(options)
}

/// Reads a replay file. Prints what is wrong with it.
pub fn load_replay(path: Option<&str>) -> Result<Option<Replay>, u8> {
    let Some(path) = path else { return Ok(None) };
    let text = std::fs::read_to_string(path).map_err(|e| format!(" {e}"));
    text.and_then(|text| read_replay(&text)).map(Some).map_err(|e| {
        eprintln!("{path}:{e}");
        2
    })
}

/// Plays as fast as possible. At the end it prints a hash and what the scene's texts say. With `hashes`, it prints a
/// hash after each frame instead. Gives back the exit code.
pub fn play(game: &mut impl Play, file: &str, frames: u32, replay: Option<&Replay>, hashes: bool) -> u8 {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut print = || -> std::io::Result<Result<(), (u32, Error)>> {
        for frame in 0..frames {
            let input = replay.map_or(vec![], |r| r.at(frame));
            if let Err(e) = game.step(&input) {
                out.flush()?;
                return Ok(Err((frame, e)));
            }
            if hashes {
                writeln!(out, "{frame} {:016x}", game.hash())?;
            }
        }
        if !hashes {
            let s = if frames == 1 { "" } else { "s" };
            writeln!(out, "{frames} frame{s}, hash {:016x}", game.hash())?;
        }
        for (id, text) in game.texts() {
            writeln!(out, "{id}: {text}")?;
        }
        out.flush()?;
        Ok(Ok(()))
    };
    match print() {
        Ok(Err((frame, e))) => {
            eprintln!("the game stopped in frame {frame}:\n{file}:{e}");
            1
        }
        // Printing fails when whatever reads the output has had enough, as `head` does.
        Ok(Ok(())) | Err(_) => 0,
    }
}
