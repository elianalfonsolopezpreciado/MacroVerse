//! Deterministic, portable pseudo-random number generation.
//!
//! MacroVerse is built around the idea that an entire universe is a *pure
//! function of a single 64-bit seed*. To make that true we cannot rely on the
//! platform's `rand` source — we need a generator that produces the exact same
//! stream of bytes on every machine, every OS and every run.
//!
//! This module implements two well-known, public-domain algorithms:
//!
//! * [`splitmix64`] — used to expand a single seed into a full generator state.
//! * **xoshiro256\*\*** — the actual stream generator ([`Rng`]).
//!
//! Crucially we also expose [`Rng::derive`], which deterministically forks a new
//! independent stream from a `(seed, a, b, c)` tuple. This is what lets the
//! engine run *in parallel* (one sub-stream per cell / per tick) while staying
//! perfectly reproducible regardless of thread scheduling.

/// The classic SplitMix64 mixing function. Advances `state` and returns a well
/// distributed 64-bit value. Used only for seeding.
#[inline]
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn rotl(x: u64, k: u32) -> u64 {
    x.rotate_left(k)
}

/// A small, fast, deterministic xoshiro256\*\* generator.
///
/// The state is 256 bits seeded from a single `u64` via SplitMix64, which is the
/// recommendation of the xoshiro authors.
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u64; 4],
}

impl Rng {
    /// Create a generator from a single seed.
    pub fn new(seed: u64) -> Self {
        let mut sm = seed;
        let s = [
            splitmix64(&mut sm),
            splitmix64(&mut sm),
            splitmix64(&mut sm),
            splitmix64(&mut sm),
        ];
        Self { s }
    }

    /// Deterministically fork an independent stream from a base seed and three
    /// coordinates. The coordinates can be anything — a tick number, a cell
    /// index, a system id — and the resulting stream is stable across threads.
    ///
    /// This is the key primitive that makes parallel simulation reproducible:
    /// instead of sharing one mutable generator between worker threads (whose
    /// interleaving is non-deterministic), each unit of work derives its own.
    #[inline]
    pub fn derive(seed: u64, a: u64, b: u64, c: u64) -> Self {
        // Mix the coordinates into the seed with distinct odd multipliers so
        // that nearby coordinates produce well-separated streams.
        let mixed = seed
            ^ a.wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ b.wrapping_mul(0xA076_1D64_78BD_642F_u64)
            ^ c.wrapping_mul(0xE703_7ED1_A0B4_28DB);
        Rng::new(mixed)
    }

    /// Raw 64-bit output, advancing the state.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let result = rotl(self.s[1].wrapping_mul(5), 7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = rotl(self.s[3], 45);
        result
    }

    /// Uniform `f64` in the half-open range `[0, 1)`.
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        // Use the top 53 bits — the full mantissa precision of f64.
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Uniform `f32` in the half-open range `[0, 1)`.
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / (1u32 << 24) as f32)
    }

    /// Uniform `f32` in `[lo, hi)`.
    #[inline]
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }

    /// Uniform integer in `[lo, hi)`. Returns `lo` if the range is empty.
    #[inline]
    pub fn range_u32(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u64() % (hi - lo) as u64) as u32
    }

    /// Uniform index in `[0, n)`. Returns 0 when `n == 0`.
    #[inline]
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % n as u64) as usize
    }

    /// Return `true` with probability `p` (clamped to `[0, 1]`).
    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p.clamp(0.0, 1.0)
    }

    /// Standard-normal-ish sample via the central limit theorem (sum of 6
    /// uniforms). Cheap and good enough for jittering simulation parameters.
    #[inline]
    pub fn gaussian(&mut self) -> f32 {
        let mut acc = 0.0f32;
        for _ in 0..6 {
            acc += self.next_f32();
        }
        (acc - 3.0) / 1.224_744_9 // normalise to ~unit variance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_stream() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seed_different_stream() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        let mut diffs = 0;
        for _ in 0..100 {
            if a.next_u64() != b.next_u64() {
                diffs += 1;
            }
        }
        assert!(diffs > 90, "streams should differ almost everywhere");
    }

    #[test]
    fn derive_is_order_independent() {
        // Deriving (5, 7, 9) must give the same stream no matter what else ran.
        let mut x = Rng::derive(123, 5, 7, 9);
        let mut y = Rng::derive(123, 5, 7, 9);
        assert_eq!(x.next_u64(), y.next_u64());
        // And differ from a neighbouring coordinate.
        let mut z = Rng::derive(123, 5, 7, 10);
        assert_ne!(Rng::derive(123, 5, 7, 9).next_u64(), z.next_u64());
    }

    #[test]
    fn floats_in_range() {
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            let f = r.next_f32();
            assert!((0.0..1.0).contains(&f));
            let g = r.next_f64();
            assert!((0.0..1.0).contains(&g));
        }
    }

    #[test]
    fn range_respects_bounds() {
        let mut r = Rng::new(99);
        for _ in 0..10_000 {
            let v = r.range_u32(10, 20);
            assert!((10..20).contains(&v));
        }
    }
}
