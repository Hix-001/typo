//! Lightweight deterministic/seeded xorshift64* PRNG with Box-Muller Gaussian sampling.
//! Zero external dependencies; instant compile and minimal binary footprint.

use std::f64::consts::TAU;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
    spare_gauss: Option<f64>,
}

impl Default for Rng {
    fn default() -> Self {
        Self::from_entropy()
    }
}

impl Rng {
    pub fn from_seed(seed: u64) -> Self {
        let s = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self {
            state: s,
            spare_gauss: None,
        }
    }

    pub fn from_entropy() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xCAFE_BABE_DEAD_BEEF);
        let addr = (&nanos as *const u64) as usize as u64;
        Self::from_seed(nanos ^ addr.rotate_left(17) ^ 0xA076_1D64_78BD_642F)
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform float in [0.0, 1.0).
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    /// Uniform float in [low, high].
    #[inline]
    pub fn range_f64(&mut self, low: f64, high: f64) -> f64 {
        low + self.next_f64() * (high - low)
    }

    /// Uniform integer in [low, high] (inclusive).
    #[inline]
    pub fn range_i32(&mut self, low: i32, high: i32) -> i32 {
        if low >= high {
            return low;
        }
        let span = (high as i64 - low as i64 + 1) as u64;
        (low as i64 + (self.next_u64() % span) as i64) as i32
    }

    /// Uniform index in [0, len).
    #[inline]
    pub fn index(&mut self, len: usize) -> usize {
        if len <= 1 {
            0
        } else {
            (self.next_u64() as usize) % len
        }
    }

    /// Normal distribution N(mean, std_dev) using Box-Muller transform.
    pub fn gauss(&mut self, mean: f64, std_dev: f64) -> f64 {
        if std_dev <= 0.0 {
            return mean;
        }
        if let Some(z) = self.spare_gauss.take() {
            return mean + z * std_dev;
        }
        let mut u1 = self.next_f64();
        if u1 < 1e-12 {
            u1 = 1e-12;
        }
        let u2 = self.next_f64();
        let mag = (-2.0 * u1.ln()).sqrt();
        let z0 = mag * (TAU * u2).cos();
        let z1 = mag * (TAU * u2).sin();
        self.spare_gauss = Some(z1);
        mean + z0 * std_dev
    }
}
