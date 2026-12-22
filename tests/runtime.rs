//! `compiler/game_runtime.noira` has to give the same results as what Rust puts into games.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[allow(dead_code)]
#[path = "../src/shared.rs"]
mod shared;
use shared::*;

/// Builds a program from `tests/runtime/` together with the runtime.
fn build(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("runtime").join(name);
    fs::create_dir_all(&folder).unwrap();
    for file in [&format!("tests/runtime/{name}.noira"), "tests/runtime/slow.noira", "compiler/game_runtime.noira"] {
        fs::copy(file, folder.join(Path::new(file).file_name().unwrap())).unwrap();
    }
    let program = folder.join(name).with_extension(std::env::consts::EXE_EXTENSION);
    let file = folder.join(format!("{name}.noira"));
    let out = Command::new(env!("CARGO_BIN_EXE_noira")).arg("build").arg(file).arg("--out").arg(&program).output();
    let out = out.unwrap();
    assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
    program
}
fn lines(program: &Path, words: &[&str]) -> Vec<String> {
    let out = Command::new(program).args(words).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().lines().map(String::from).collect()
}

/// The bits of a number, with the same ones for every NaN.
fn bits(n: f32) -> i64 {
    if n.is_nan() { 0x7fc0_0000 } else { n.to_bits().into() }
}

#[test]
fn numbers_chance_and_hashes_are_the_same() {
    let got = lines(&build("numbers"), &[]);
    let mut random = Random::new(7);
    let mut hash = Hash::new(0, &random, &[]);
    let odd = [0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1.0, -1.0, 8_388_608.0, -8_388_607.5];
    for i in 0..4000usize {
        let (mut a, mut b) = (f32::from_bits(random.next()), f32::from_bits(random.next()));
        if i % 2 == 0 {
            (a, b) = (random.between(-9.0, 9.0), random.between(-99_999.0, 99_999.0));
        }
        if i % 8 == 0 {
            (a, b) = (a.floor(), b.floor());
        }
        if i % 11 == 0 {
            a = odd[i / 11 % 9];
        }
        if i % 13 == 0 {
            b = odd[i / 13 % 9];
        }
        let numbers = [a, b, min(a, b), max(a, b), sign(a), a.abs(), a.floor(), a.sqrt(), b.sqrt(), hypot(a, b)];
        let mut out: Vec<i64> = numbers.map(bits).to_vec();
        out.extend([clamp(a, b, -5.0, 5.0), clamp(a, 60.0, b, b), random.between(a, b), a.next_down()].map(bits));
        out.push(random.below(1 + i) as i64);
        a.add_to(&mut hash);
        b.add_to(&mut hash);
        (bits(a) as u32).to_be_bytes().add_to(&mut hash);
        (a < b).add_to(&mut hash);
        std::rc::Rc::<str>::from(format!("{i}é")).add_to(&mut hash);
        random.0.add_to(&mut hash);
        let mut words: Vec<String> = out.iter().map(i64::to_string).collect();
        words.push((a.fract() == 0.0).to_string());
        words.push(overlap([a, b, 9.0, 9.0], [1.0, 1.0, b, a]).to_string());
        words.push(format!("{:016x}", hash.0));
        assert_eq!(got[i], words.join(" "), "line {i}: {a} {b}");
    }
    assert_eq!(got.len(), 4000);
}
