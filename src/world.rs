//! The `World` — the complete in-memory "photograph" of a universe.
//!
//! This is the single aggregate that holds *everything*: the physical grid, the
//! tectonic plates, every civilization, the full genealogy of their rulers, the
//! causal chronicle of history and the global economy. Keeping the entire state
//! resident in RAM is the whole design premise — with tens of millions of cells
//! plus their agents this is exactly the workload that wants a large-memory
//! machine and many cores.
//!
//! `World` is `Serialize`/`Deserialize`, so the snapshot system can freeze it
//! to disk and thaw it (or *fork* it into an alternate timeline) byte for byte.

use crate::chronicle::Chronicle;
use crate::civilization::Civ;
use crate::config::SimConfig;
use crate::economy::Economy;
use crate::genealogy::Genealogy;
use crate::grid::Grid;
use crate::tectonics::Plate;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub config: SimConfig,
    /// Simulation age in ticks (each tick is a "generation" of history).
    pub tick: u64,
    pub grid: Grid,
    pub plates: Vec<Plate>,
    pub civs: Vec<Civ>,
    pub genealogy: Genealogy,
    pub chronicle: Chronicle,
    pub economy: Economy,
    /// Current global climate offset, driven by the long climate cycle.
    pub warming: f32,
}

impl World {
    /// Count of currently living civilizations.
    pub fn living_civs(&self) -> usize {
        self.civs.iter().filter(|c| c.alive).count()
    }

    /// Total population across all living civilizations.
    pub fn total_population(&self) -> u64 {
        self.civs
            .iter()
            .filter(|c| c.alive)
            .map(|c| c.population)
            .sum()
    }

    /// The most populous living civilization, if any.
    pub fn dominant_civ(&self) -> Option<&Civ> {
        self.civs
            .iter()
            .filter(|c| c.alive)
            .max_by_key(|c| c.population)
    }

    /// Fraction of the map that is land.
    pub fn land_fraction(&self) -> f32 {
        let land = self
            .grid
            .elevation
            .iter()
            .filter(|&&e| e > self.grid.sea_level)
            .count();
        land as f32 / self.grid.len() as f32
    }

    /// Distribution of biomes as `(count)` per variant index — used by reports.
    pub fn biome_histogram(&self) -> std::collections::BTreeMap<&'static str, usize> {
        use crate::grid::Biome::*;
        let mut h = std::collections::BTreeMap::new();
        for &b in &self.grid.biome {
            let name = match b {
                Ocean => "Ocean",
                Ice => "Ice",
                Tundra => "Tundra",
                Taiga => "Taiga",
                Grassland => "Grassland",
                TemperateForest => "TemperateForest",
                Desert => "Desert",
                Savanna => "Savanna",
                TropicalRainforest => "TropicalRainforest",
                Mountain => "Mountain",
            };
            *h.entry(name).or_insert(0) += 1;
        }
        h
    }
}
