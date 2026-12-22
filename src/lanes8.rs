// Goes in place of the instructions in `lanes.rs`, in the half of a compiled game that needs AVX2.

/// Eight at a time, for x86 processors since about 2013 (AVX2).
mod lanes {
    use std::arch::x86_64::*;

    pub const LANES: usize = 8;
    /// Eight numbers.
    #[derive(Clone, Copy)]
    pub struct F(__m256);
    /// Eight yes-or-nos. All bits of one are the same.
    #[derive(Clone, Copy)]
    pub struct M(__m256);

    #[rustfmt::skip]
    impl F {
        #[inline(always)] pub fn all(n: f32) -> F { F(unsafe { _mm256_set1_ps(n) }) }
        #[inline(always)] pub fn new(n: [f32; LANES]) -> F { F(unsafe { _mm256_loadu_ps(n.as_ptr()) }) }
        #[inline(always)] pub fn get(self) -> [f32; LANES] { unsafe { std::mem::transmute(self.0) } }
        #[inline(always)] pub fn add_(self, o: F) -> F { F(unsafe { _mm256_add_ps(self.0, o.0) }) }
        #[inline(always)] pub fn sub_(self, o: F) -> F { F(unsafe { _mm256_sub_ps(self.0, o.0) }) }
        #[inline(always)] pub fn mul_(self, o: F) -> F { F(unsafe { _mm256_mul_ps(self.0, o.0) }) }
        #[inline(always)] pub fn div_(self, o: F) -> F { F(unsafe { _mm256_div_ps(self.0, o.0) }) }
        #[inline(always)] pub fn neg_(self) -> F { F(unsafe { _mm256_xor_ps(self.0, _mm256_set1_ps(-0.0)) }) }
        #[inline(always)] pub fn abs(self) -> F { F(unsafe { _mm256_andnot_ps(_mm256_set1_ps(-0.0), self.0) }) }
        #[inline(always)] pub fn sqrt(self) -> F { F(unsafe { _mm256_sqrt_ps(self.0) }) }
        #[inline(always)] pub fn floor(self) -> F { F(unsafe { _mm256_floor_ps(self.0) }) }
        /// Those that the bits are set for, moved to the front. What follows them can be anything.
        #[inline(always)] pub fn pack(self, bits: usize) -> F {
            unsafe {
                let order = _mm256_cvtepu8_epi32(_mm_loadl_epi64(super::ORDER[bits].as_ptr().cast()));
                F(_mm256_permutevar8x32_ps(self.0, order))
            }
        }
        #[inline(always)] pub fn min(self, o: F) -> F { F(unsafe { _mm256_min_ps(self.0, o.0) }) }
        #[inline(always)] pub fn max(self, o: F) -> F { F(unsafe { _mm256_max_ps(self.0, o.0) }) }
        #[inline(always)] pub fn lt(self, o: F) -> M { M(unsafe { _mm256_cmp_ps::<_CMP_LT_OQ>(self.0, o.0) }) }
        #[inline(always)] pub fn le(self, o: F) -> M { M(unsafe { _mm256_cmp_ps::<_CMP_LE_OQ>(self.0, o.0) }) }
        #[inline(always)] pub fn eq(self, o: F) -> M { M(unsafe { _mm256_cmp_ps::<_CMP_EQ_OQ>(self.0, o.0) }) }
        /// These across and `down` as the numbers of squares, in a grid this `wide`. Only for 0 to 32,767.
        #[inline(always)] pub fn squares(self, down: F, wide: usize) -> [i32; LANES] {
            unsafe {
                let wide = _mm256_set1_epi32(wide as i32);
                let lines = _mm256_madd_epi16(_mm256_cvttps_epi32(down.0), wide);
                std::mem::transmute(_mm256_add_epi32(_mm256_cvttps_epi32(self.0), lines))
            }
        }
        /// Which ones have no fraction. Only right below 2^31.
        #[inline(always)] pub fn round(self) -> M {
            F(unsafe { _mm256_cvtepi32_ps(_mm256_cvttps_epi32(self.0)) }).eq(self)
        }
    }
    #[rustfmt::skip]
    impl M {
        #[inline(always)] pub fn new(m: [bool; LANES]) -> M {
            // Spreads the bytes out, and turns each 1 into all ones.
            unsafe {
                let bytes = _mm_cvtsi64_si128(i64::from_ne_bytes(m.map(u8::from)));
                M(_mm256_castsi256_ps(_mm256_cmpgt_epi32(_mm256_cvtepu8_epi32(bytes), _mm256_setzero_si256())))
            }
        }
        /// One for each of the lowest bits.
        #[inline(always)] pub fn of(bits: i32) -> M {
            unsafe {
                let each = _mm256_setr_epi32(1, 2, 4, 8, 16, 32, 64, 128);
                M(_mm256_castsi256_ps(_mm256_cmpeq_epi32(_mm256_and_si256(_mm256_set1_epi32(bits), each), each)))
            }
        }
        #[inline(always)] pub fn bits(self) -> i32 { unsafe { _mm256_movemask_ps(self.0) } }
        #[inline(always)] pub fn and(self, o: M) -> M { M(unsafe { _mm256_and_ps(self.0, o.0) }) }
        #[inline(always)] pub fn or(self, o: M) -> M { M(unsafe { _mm256_or_ps(self.0, o.0) }) }
        /// Those of these that aren't in `o`.
        #[inline(always)] pub fn but(self, o: M) -> M { M(unsafe { _mm256_andnot_ps(o.0, self.0) }) }
        /// `a` where this is true and `b` elsewhere.
        #[inline(always)] pub fn pick(self, a: F, b: F) -> F { F(unsafe { _mm256_blendv_ps(b.0, a.0, self.0) }) }
    }
}
