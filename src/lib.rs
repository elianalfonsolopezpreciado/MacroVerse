//! # MacroVerse
//!
//! A headless physics & complex-systems simulator that grows whole universes
//! from a single 64-bit seed — plate tectonics, climate, biomes, civilizations,
//! economies, dynasties and a causal chronicle of history — and keeps the entire
//! "photograph" of the universe resident in memory for fast, reproducible
//! iteration.
//!
//! It is built for one job: **keeping the lore of an invented world coherent.**
//! Because every universe is a pure function of its seed and configuration, the
//! same world regenerates identically anywhere, alternate timelines can be
//! forked from any saved moment, and every historical event is recorded with
//! its causes so the resulting history is internally consistent and
//! explainable.
//!
//! ## Architecture at a glance
//!
//! ```text
//! seed ──▶ tectonics ──▶ climate ──▶ civilizations ──▶ chronicle / genealogy
//!         (plates,       (temp,       (agents on a       (causal DAG +
//!          relief)        biomes)      cellular grid)      dynasty trees)
//! ```
//!
//! * [`rng`] — deterministic, portable RNG (the source of all reproducibility).
//! * [`noise`] — coherent value noise / fBm for terrain & climate.
//! * [`grid`] — the struct-of-arrays cellular-automaton substrate.
//! * [`tectonics`] / [`climate`] — the physical systems.
//! * [`civilization`] / [`economy`] — the agent & market layers.
//! * [`genealogy`] — dynasties as arena trees with a B-tree index.
//! * [`chronicle`] — history as a causal DAG.
//! * [`engine`] — world generation and the master tick scheduler.
//! * [`snapshot`] — freeze / thaw / fork universes.
//! * [`analysis`] — deterministic-chaos (butterfly-effect) tooling.
//! * [`render`] — headless ASCII / PPM visualization.
//!
//! ## Quick start
//!
//! ```
//! use macroverse::config::SimConfig;
//! use macroverse::engine::Engine;
//!
//! let mut engine = Engine::new(SimConfig::small(42));
//! engine.run(500);
//! println!(
//!     "After {} generations: {} living realms, {} people, {} recorded events.",
//!     engine.world.tick,
//!     engine.world.living_civs(),
//!     engine.world.total_population(),
//!     engine.world.chronicle.len(),
//! );
//! ```

pub mod analysis;
pub mod chronicle;
pub mod civilization;
pub mod climate;
pub mod config;
pub mod economy;
pub mod engine;
pub mod genealogy;
pub mod grid;
pub mod names;
pub mod noise;
pub mod render;
pub mod rng;
pub mod snapshot;
pub mod tectonics;
pub mod world;

/// The global climate offset at a given tick: a slow sinusoidal swing between
/// ice ages and warm periods. Returned in the same units as the temperature
/// field. Shared by the engine and exposed for analysis/plotting.
#[inline]
pub fn geo_warming(tick: u64, swing: f32, period: f32) -> f32 {
    if period <= 0.0 {
        return 0.0;
    }
    let phase = (tick as f32 / period) * std::f32::consts::TAU;
    phase.sin() * swing
}

/// Convenience re-exports for the most common entry points.
pub mod prelude {
    pub use crate::config::SimConfig;
    pub use crate::engine::Engine;
    pub use crate::render::{ascii_map, MapView};
    pub use crate::snapshot;
    pub use crate::world::World;
}
