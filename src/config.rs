//! Simulation configuration — every tunable knob of a MacroVerse run.
//!
//! A [`SimConfig`] plus its `seed` fully determines a universe. Configs
//! serialize with the world snapshot so a saved universe always remembers the
//! rules it was grown under.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimConfig {
    /// World width in cells (X wraps — the planet is a cylinder).
    pub width: usize,
    /// World height in cells (Y is bounded by the poles).
    pub height: usize,
    /// Master seed: the entire universe is a pure function of this value.
    pub seed: u64,
    /// Number of tectonic plates.
    pub plates: usize,

    /// How fast tectonic stress reshapes relief per tick.
    pub tectonic_rate: f32,
    /// Recompute climate every `climate_interval` ticks (it is expensive and
    /// changes slowly relative to politics).
    pub climate_interval: u64,
    /// Amplitude of the long climate cycle (ice ages ↔ warm periods).
    pub climate_swing: f32,
    /// Period (in ticks) of that climate cycle.
    pub climate_period: f32,

    /// Per-tick probability that a brand-new civilization spontaneously arises
    /// on a suitable unclaimed cell.
    pub spawn_rate: f32,
    /// Logistic growth rate of population toward carrying capacity.
    pub growth_rate: f32,
    /// Per-tick probability a border civ attempts military expansion.
    pub war_rate: f32,
    /// Per-tick probability of a localized natural disaster.
    pub disaster_rate: f32,
    /// Population threshold below which a civilization collapses.
    pub collapse_threshold: u64,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            width: 256,
            height: 160,
            seed: 0xC0FFEE,
            plates: 14,

            tectonic_rate: 0.006,
            climate_interval: 25,
            climate_swing: 0.12,
            climate_period: 2000.0,

            spawn_rate: 0.35,
            growth_rate: 0.08,
            war_rate: 0.15,
            disaster_rate: 0.05,
            collapse_threshold: 500,
        }
    }
}

impl SimConfig {
    /// A small, fast world — handy for tests, examples and quick experiments.
    pub fn small(seed: u64) -> Self {
        Self {
            width: 96,
            height: 64,
            seed,
            plates: 8,
            ..Self::default()
        }
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    pub fn with_size(mut self, width: usize, height: usize) -> Self {
        self.width = width;
        self.height = height;
        self
    }
}
