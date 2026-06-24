//! Deterministic coherent noise (value noise + fractal Brownian motion).
//!
//! Used by the tectonics and climate systems to generate continents,
//! mountain ranges and rainfall patterns. Like everything else in MacroVerse
//! the output depends only on a 64-bit seed, so the same world regenerates
//! identically anywhere.
//!
//! We implement value noise (cheap, dependency-free) and stack several octaves
//! into fBm to obtain the self-similar, "natural looking" terrain that pure
//! white noise cannot give.

/// A hashed pseudo-random gradient value at integer lattice point `(xi, yi)`.
/// Returns a value in `[-1, 1]`.
#[inline]
fn lattice(seed: u64, xi: i32, yi: i32) -> f32 {
    let mut h = seed
        ^ (xi as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (yi as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    h ^= h >> 33;
    // Map to [-1, 1].
    (h as f32 / u64::MAX as f32) * 2.0 - 1.0
}

/// Smoothstep interpolation curve (3t² - 2t³).
#[inline]
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A seedable coherent-noise sampler.
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    seed: u64,
}

impl Noise {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// Sample single-octave value noise at `(x, y)`; result in `[-1, 1]`.
    pub fn sample(&self, x: f32, y: f32) -> f32 {
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let fx = smooth(x - x0 as f32);
        let fy = smooth(y - y0 as f32);

        let v00 = lattice(self.seed, x0, y0);
        let v10 = lattice(self.seed, x0 + 1, y0);
        let v01 = lattice(self.seed, x0, y0 + 1);
        let v11 = lattice(self.seed, x0 + 1, y0 + 1);

        let top = lerp(v00, v10, fx);
        let bottom = lerp(v01, v11, fx);
        lerp(top, bottom, fy)
    }

    /// Fractal Brownian motion: sum `octaves` layers of noise at increasing
    /// frequency (`lacunarity`) and decreasing amplitude (`gain`). Result is
    /// normalised back into roughly `[-1, 1]`.
    pub fn fbm(&self, x: f32, y: f32, octaves: u32, lacunarity: f32, gain: f32) -> f32 {
        let mut freq = 1.0;
        let mut amp = 1.0;
        let mut sum = 0.0;
        let mut norm = 0.0;
        for _ in 0..octaves {
            sum += amp * self.sample(x * freq, y * freq);
            norm += amp;
            freq *= lacunarity;
            amp *= gain;
        }
        if norm > 0.0 {
            sum / norm
        } else {
            0.0
        }
    }

    /// "Ridged" noise — good for sharp mountain ridges along plate boundaries.
    pub fn ridged(&self, x: f32, y: f32, octaves: u32, lacunarity: f32, gain: f32) -> f32 {
        let mut freq = 1.0;
        let mut amp = 1.0;
        let mut sum = 0.0;
        let mut norm = 0.0;
        for _ in 0..octaves {
            let n = 1.0 - self.sample(x * freq, y * freq).abs();
            sum += amp * n * n;
            norm += amp;
            freq *= lacunarity;
            amp *= gain;
        }
        if norm > 0.0 {
            (sum / norm) * 2.0 - 1.0
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic() {
        let n = Noise::new(2024);
        assert_eq!(n.sample(1.5, 2.5), n.sample(1.5, 2.5));
        assert_eq!(n.fbm(0.3, 0.7, 5, 2.0, 0.5), n.fbm(0.3, 0.7, 5, 2.0, 0.5));
    }

    #[test]
    fn within_bounds() {
        let n = Noise::new(7);
        for i in 0..200 {
            for j in 0..200 {
                let v = n.fbm(i as f32 * 0.1, j as f32 * 0.1, 6, 2.0, 0.5);
                assert!((-1.5..1.5).contains(&v), "fbm out of expected range: {v}");
            }
        }
    }

    #[test]
    fn continuity() {
        // Neighbouring samples should be close (coherent, not white noise).
        let n = Noise::new(11);
        let a = n.sample(3.0, 3.0);
        let b = n.sample(3.001, 3.0);
        assert!((a - b).abs() < 0.05);
    }
}
