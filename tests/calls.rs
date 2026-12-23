// Calls the functions of tests/library/calls.na from Rust. Their code is inside of this program, from the text that
// `noira build calls.na --library --out calls.s` writes. compiler/exported.na says what the table is.
use std::arch::global_asm;

#[cfg(not(target_arch = "wasm32"))]
global_asm!(include_str!("calls.s"), options(raw));

type Function = unsafe extern "C" fn(*mut i64) -> i32;

unsafe extern "C" {
    fn calls_find(table: *mut i64) -> i32;
    fn calls_half(table: *mut i64) -> i32;
    fn calls_sum(table: *mut i64) -> i32;
    fn calls_double(table: *mut i64) -> i32;
    fn calls_deep(table: *mut i64) -> i32;
    fn calls_grow(table: *mut i64) -> i32;
}

/// What the library works in. It has to be 0 before the first call. Only one call can run at a time.
struct Noira {
    memory: Vec<u64>,
    stack: Vec<u64>,
}

enum Given<'a> {
    Int(i64),
    Number(f32),
    Read(&'a [u8]),
    Write(&'a mut [u8]),
}
use Given::*;

impl Noira {
    fn new() -> Noira {
        // Windows wants to know about every stack, so only the others get one. Without it, deep calls use the one of
        // this program.
        let stack = if cfg!(windows) { 0 } else { 2 << 20 };
        Noira { memory: vec![0; 1 << 17], stack: vec![0; stack] }
    }

    fn call(&mut self, function: Function, given: &mut [Given]) -> Result<i64, String> {
        let memory = self.memory.as_mut_ptr_range();
        let stack = if self.stack.is_empty() { 0 } else { (self.stack.as_mut_ptr_range().end as i64) & -16 };
        let mut table = vec![memory.start as i64, memory.end as i64, stack, 0, 0, 0];
        for value in given {
            match value {
                Int(n) => table.push(*n),
                Number(x) => table.push(x.to_bits() as i64),
                // The function can't write to these.
                Read(b) => table.extend([b.as_ptr() as i64, !(b.len() as i64)]),
                Write(b) => table.extend([b.as_mut_ptr() as i64, b.len() as i64]),
            }
        }
        // SAFETY: the table has what this function takes, and nobody else uses its memory while it runs.
        unsafe {
            if function(table.as_mut_ptr()) == 0 {
                return Ok(table[3]);
            }
            let said = table[5] as *const u8;
            if said.is_null() {
                return Err("it ended without a message".into());
            }
            let size = *(said as *const i64) as usize;
            Err(String::from_utf8_lossy(std::slice::from_raw_parts(said.add(8), size)).into_owned())
        }
    }
}

fn main() {
    let mut noira = Noira::new();
    let walls = b"\0\0\0\0\0\x01\x01\x01\x01\0\0\0\0\0\0\0\x01\x01\x01\x01\0\0\0\0\0";
    let mut path = [0; 100];
    let far = noira.call(calls_find, &mut [Read(walls), Int(5), Int(0), Int(24), Write(&mut path)]);
    println!("{far:?} {:?}", path.chunks(4).map(|p| p[0]).take(13).collect::<Vec<_>>());
    println!("{:?}", noira.call(calls_find, &mut [Read(walls), Int(5), Int(0), Int(24), Write(&mut [0; 8])]));
    println!("{:?}", noira.call(calls_half, &mut [Number(5.0), Int(-3)]).map(|x| f32::from_bits(x as u32)));
    println!("{:?}", noira.call(calls_sum, &mut [Read(b"\x01\x02"), Read(b"")]));
    println!("{:?}", noira.call(calls_double, &mut [Read(b"\x01\x02"), Read(b"\x03")]));
    println!("{:?}", noira.call(calls_deep, &mut [Int(0)]));
    println!("{:?} {:?}", noira.call(calls_grow, &mut [Int(1000000)]), noira.call(calls_grow, &mut [Int(1000)]));
}
