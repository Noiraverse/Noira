//! Four or eight numbers at a time, for compiled games. Each operation gives exactly what it gives for one number.

use super::shared;
use std::ops::{Add, Div, Mul, Neg, Sub};

pub use lanes::{F, M};

/// How many numbers that is.
pub use lanes::LANES;

#[rustfmt::skip]
impl F {
    #[inline(always)] pub fn load(column: &[f32], row: usize) -> F {
        F::new(*column[row..].first_chunk().expect("the loop stops in time"))
    }
    #[inline(always)] pub fn store(self, column: &mut [f32], row: usize) { column[row..row + LANES].copy_from_slice(&self.get()); }
    #[inline(always)] pub fn gt(self, o: F) -> M { o.lt(self) }
    #[inline(always)] pub fn ge(self, o: F) -> M { o.le(self) }
    #[inline(always)] pub fn ne(self, o: F) -> M { M::all(true).but(self.eq(o)) }
    // These have no instruction that gives the same as `noira run`.
    #[inline(always)] pub fn each(self, f: impl Fn(f32) -> f32) -> F { F::new(self.get().map(f)) }
    #[inline(always)] pub fn sign(self) -> F { self.each(shared::sign) }
    #[inline(always)] pub fn sin(self) -> F { self.each(shared::sin) }
    #[inline(always)] pub fn cos(self) -> F { self.each(shared::cos) }
    #[inline(always)] pub fn rem(self, o: F) -> F {
        let (a, b) = (self.get(), o.get());
        F::new(std::array::from_fn(|i| a[i] % b[i]))
    }
    #[inline(always)] pub fn hypot(self, o: F) -> F { (self * self + o * o).sqrt() }
}
/// The places of the bits that are set in a number, one after the other.
pub static ORDER: [[u8; 8]; 256] = {
    let mut all = [[0; 8]; 256];
    let mut bits = 0;
    while bits < 256 {
        let (mut place, mut count) = (0, 0);
        while place < 8 {
            if bits >> place & 1 == 1 {
                all[bits][count] = place;
                count += 1;
            }
            place += 1;
        }
        bits += 1;
    }
    all
};
#[rustfmt::skip]
impl M {
    #[inline(always)] pub fn all(b: bool) -> M { M::new([b; LANES]) }
    #[inline(always)] pub fn load(column: &[bool], row: usize) -> M {
        M::new(*column[row..].first_chunk().expect("the loop stops in time"))
    }
    #[inline(always)] pub fn get(self) -> [bool; LANES] { std::array::from_fn(|i| self.bits() >> i & 1 == 1) }
    #[inline(always)] pub fn store(self, column: &mut [bool], row: usize) { column[row..row + LANES].copy_from_slice(&self.get()); }
    #[inline(always)] pub fn none(self) -> bool { self.bits() == 0 }
    #[inline(always)] pub fn not(self) -> M { M::all(true).but(self) }
    #[inline(always)] pub fn choose(self, a: M, b: M) -> M { self.and(a).or(b.but(self)) }
    #[inline(always)] pub fn same(self, o: M) -> M { self.and(o).or(self.not().but(o)) }
}
/// The bits of the rows that start at `row`, which is a multiple of `LANES`.
#[inline(always)]
pub fn lane_bits(bits: &[u64], row: usize) -> i32 {
    (bits[row / 64] >> (row % 64)) as i32 & ((1 << LANES) - 1)
}
/// How many bits are set, of the lowest eight.
#[inline(always)]
pub fn ones(bits: i32) -> u32 {
    if LANES == 8 {
        return bits.count_ones();
    }
    // Without its own instruction, looking it up is faster: this has the answer for every four bits.
    let four = |bits: i32| (0x4332_3221_3221_2110u64 >> ((bits & 15) * 4)) as u32 & 7;
    four(bits) + four(bits >> 4)
}
#[inline(always)]
#[allow(dead_code)]
fn pack(all: [f32; 4], bits: usize) -> [f32; 4] {
    let (order, mut out) = (ORDER[bits], [0.0; 4]);
    for i in 0..4 {
        out[i] = all[order[i] as usize % 4];
    }
    out
}
#[rustfmt::skip]
mod signs {
    use super::*;
    impl Add for F { type Output = F; #[inline(always)] fn add(self, o: F) -> F { self.add_(o) } }
    impl Sub for F { type Output = F; #[inline(always)] fn sub(self, o: F) -> F { self.sub_(o) } }
    impl Mul for F { type Output = F; #[inline(always)] fn mul(self, o: F) -> F { self.mul_(o) } }
    impl Div for F { type Output = F; #[inline(always)] fn div(self, o: F) -> F { self.div_(o) } }
    impl Neg for F { type Output = F; #[inline(always)] fn neg(self) -> F { self.neg_() } }
}

// The instructions. `lanes8.rs` has others for the same names.

/// x86 processors with 64 bits all have these instructions.
#[cfg(target_arch = "x86_64")]
mod lanes {
    use std::arch::x86_64::*;

    pub const LANES: usize = 4;
    /// Four numbers.
    #[derive(Clone, Copy)]
    pub struct F(__m128);
    /// Four yes-or-nos. All bits of one are the same.
    #[derive(Clone, Copy)]
    pub struct M(__m128);

    #[rustfmt::skip]
    impl F {
        #[inline(always)] pub fn all(n: f32) -> F { F(unsafe { _mm_set1_ps(n) }) }
        #[inline(always)] pub fn new(n: [f32; LANES]) -> F { F(unsafe { _mm_loadu_ps(n.as_ptr()) }) }
        #[inline(always)] pub fn get(self) -> [f32; 4] { unsafe { std::mem::transmute(self.0) } }
        #[inline(always)] pub fn add_(self, o: F) -> F { F(unsafe { _mm_add_ps(self.0, o.0) }) }
        #[inline(always)] pub fn sub_(self, o: F) -> F { F(unsafe { _mm_sub_ps(self.0, o.0) }) }
        #[inline(always)] pub fn mul_(self, o: F) -> F { F(unsafe { _mm_mul_ps(self.0, o.0) }) }
        #[inline(always)] pub fn div_(self, o: F) -> F { F(unsafe { _mm_div_ps(self.0, o.0) }) }
        #[inline(always)] pub fn neg_(self) -> F { F(unsafe { _mm_xor_ps(self.0, _mm_set1_ps(-0.0)) }) }
        #[inline(always)] pub fn abs(self) -> F { F(unsafe { _mm_andnot_ps(_mm_set1_ps(-0.0), self.0) }) }
        #[inline(always)] pub fn sqrt(self) -> F { F(unsafe { _mm_sqrt_ps(self.0) }) }
        #[inline(always)] pub fn floor(self) -> F { F::new(self.get().map(f32::floor)) }
        /// Those that the bits are set for, moved to the front. What follows them can be anything.
        #[inline(always)] pub fn pack(self, bits: usize) -> F { F::new(super::pack(self.get(), bits)) }
        #[inline(always)] pub fn min(self, o: F) -> F { F(unsafe { _mm_min_ps(self.0, o.0) }) }
        #[inline(always)] pub fn max(self, o: F) -> F { F(unsafe { _mm_max_ps(self.0, o.0) }) }
        #[inline(always)] pub fn lt(self, o: F) -> M { M(unsafe { _mm_cmplt_ps(self.0, o.0) }) }
        #[inline(always)] pub fn le(self, o: F) -> M { M(unsafe { _mm_cmple_ps(self.0, o.0) }) }
        #[inline(always)] pub fn eq(self, o: F) -> M { M(unsafe { _mm_cmpeq_ps(self.0, o.0) }) }
        /// These across and `down` as the numbers of squares, in a grid this `wide`. Only for 0 to 32,767.
        #[inline(always)] pub fn squares(self, down: F, wide: usize) -> [i32; LANES] {
            unsafe {
                let wide = _mm_set1_epi32(wide as i32);
                let lines = _mm_madd_epi16(_mm_cvttps_epi32(down.0), wide);
                std::mem::transmute(_mm_add_epi32(_mm_cvttps_epi32(self.0), lines))
            }
        }
        /// Which ones have no fraction. Only right below 2^31.
        #[inline(always)] pub fn round(self) -> M {
            M(unsafe { _mm_cmpeq_ps(_mm_cvtepi32_ps(_mm_cvttps_epi32(self.0)), self.0) })
        }
    }
    #[rustfmt::skip]
    impl M {
        #[inline(always)] pub fn new(m: [bool; 4]) -> M {
            // Spreads the four bytes out, and turns each 1 into all ones.
            unsafe {
                let (bytes, zero) = (_mm_cvtsi32_si128(i32::from_ne_bytes(m.map(u8::from))), _mm_setzero_si128());
                let wide = _mm_unpacklo_epi16(_mm_unpacklo_epi8(bytes, zero), zero);
                M(_mm_castsi128_ps(_mm_cmpgt_epi32(wide, zero)))
            }
        }
        /// One for each of the lowest bits.
        #[inline(always)] pub fn of(bits: i32) -> M {
            unsafe {
                let each = _mm_setr_epi32(1, 2, 4, 8);
                M(_mm_castsi128_ps(_mm_cmpeq_epi32(_mm_and_si128(_mm_set1_epi32(bits), each), each)))
            }
        }
        #[inline(always)] pub fn bits(self) -> i32 { unsafe { _mm_movemask_ps(self.0) } }
        #[inline(always)] pub fn and(self, o: M) -> M { M(unsafe { _mm_and_ps(self.0, o.0) }) }
        #[inline(always)] pub fn or(self, o: M) -> M { M(unsafe { _mm_or_ps(self.0, o.0) }) }
        /// Those of these that aren't in `o`.
        #[inline(always)] pub fn but(self, o: M) -> M { M(unsafe { _mm_andnot_ps(o.0, self.0) }) }
        /// `a` where this is true and `b` elsewhere.
        #[inline(always)] pub fn pick(self, a: F, b: F) -> F {
            F(unsafe { _mm_or_ps(_mm_and_ps(self.0, a.0), _mm_andnot_ps(self.0, b.0)) })
        }
    }
}

// shortcut: other processors go through plain arrays, which Rust may or may not turn into their own four-at-a-time
// instructions. Write this with NEON once games run on phones or Macs.
#[cfg(not(target_arch = "x86_64"))]
mod lanes {
    use std::array::from_fn;

    pub const LANES: usize = 4;
    #[derive(Clone, Copy)]
    pub struct F([f32; 4]);
    #[derive(Clone, Copy)]
    pub struct M([bool; 4]);

    #[rustfmt::skip]
    impl F {
        #[inline(always)] pub fn all(n: f32) -> F { F([n; LANES]) }
        #[inline(always)] pub fn new(n: [f32; 4]) -> F { F(n) }
        #[inline(always)] pub fn get(self) -> [f32; 4] { self.0 }
        #[inline(always)] pub fn add_(self, o: F) -> F { F(from_fn(|i| self.0[i] + o.0[i])) }
        #[inline(always)] pub fn sub_(self, o: F) -> F { F(from_fn(|i| self.0[i] - o.0[i])) }
        #[inline(always)] pub fn mul_(self, o: F) -> F { F(from_fn(|i| self.0[i] * o.0[i])) }
        #[inline(always)] pub fn div_(self, o: F) -> F { F(from_fn(|i| self.0[i] / o.0[i])) }
        #[inline(always)] pub fn neg_(self) -> F { F(self.0.map(|n| -n)) }
        #[inline(always)] pub fn abs(self) -> F { F(self.0.map(f32::abs)) }
        #[inline(always)] pub fn sqrt(self) -> F { F(self.0.map(f32::sqrt)) }
        #[inline(always)] pub fn squares(self, down: F, wide: usize) -> [i32; LANES] {
            from_fn(|i| down.0[i] as i32 * wide as i32 + self.0[i] as i32)
        }
        #[inline(always)] pub fn floor(self) -> F { F(self.0.map(f32::floor)) }
        #[inline(always)] pub fn pack(self, bits: usize) -> F { F(super::pack(self.0, bits)) }
        #[inline(always)] pub fn min(self, o: F) -> F { F(from_fn(|i| super::shared::min(self.0[i], o.0[i]))) }
        #[inline(always)] pub fn max(self, o: F) -> F { F(from_fn(|i| super::shared::max(self.0[i], o.0[i]))) }
        #[inline(always)] pub fn lt(self, o: F) -> M { M(from_fn(|i| self.0[i] < o.0[i])) }
        #[inline(always)] pub fn le(self, o: F) -> M { M(from_fn(|i| self.0[i] <= o.0[i])) }
        #[inline(always)] pub fn eq(self, o: F) -> M { M(from_fn(|i| self.0[i] == o.0[i])) }
        #[inline(always)] pub fn round(self) -> M { M(self.0.map(|n| n as i32 as f32 == n)) }
    }
    #[rustfmt::skip]
    impl M {
        #[inline(always)] pub fn new(m: [bool; 4]) -> M { M(m) }
        #[inline(always)] pub fn of(bits: i32) -> M { M(from_fn(|i| bits >> i & 1 == 1)) }
        #[inline(always)] pub fn bits(self) -> i32 { (0..4).map(|i| i32::from(self.0[i]) << i).sum() }
        #[inline(always)] pub fn and(self, o: M) -> M { M(from_fn(|i| self.0[i] && o.0[i])) }
        #[inline(always)] pub fn or(self, o: M) -> M { M(from_fn(|i| self.0[i] || o.0[i])) }
        #[inline(always)] pub fn but(self, o: M) -> M { M(from_fn(|i| self.0[i] && !o.0[i])) }
        #[inline(always)] pub fn pick(self, a: F, b: F) -> F {
            F(from_fn(|i| if self.0[i] { a.get()[i] } else { b.get()[i] }))
        }
    }
}
