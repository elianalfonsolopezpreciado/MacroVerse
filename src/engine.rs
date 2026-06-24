//! The engine: world generation plus the master tick scheduler.
//!
//! [`Engine::new`] grows a fresh universe from a [`SimConfig`] (tectonics →
//! climate → an empty political map). [`Engine::step`] then advances every
//! subsystem by one tick in the correct order, and [`Engine::run`] iterates.
//!
//! Subsystems run at different cadences: geology and climate change slowly and
//! are recomputed every `climate_interval` ticks, while the civilization layer
//! runs every tick. This mirrors reality — and keeps the expensive parallel
//! passes off the hot path.

use crate::chronicle::Chronicle;
use crate::climate;
use crate::config::SimConfig;
use crate::economy::Economy;
use crate::genealogy::Genealogy;
use crate::grid::Grid;
use crate::tectonics;
use crate::world::World;
use crate::{civilization, geo_warming};

pub struct Engine {
    pub world: World,
}

impl Engine {
    /// Generate a new universe from a configuration. This runs the one-off
    /// world-building pipeline: plates and relief, then the first climate pass.
    pub fn new(config: SimConfig) -> Self {
        let mut grid = Grid::new(config.width, config.height);
        let plates = tectonics::generate(&mut grid, config.plates, config.seed);
        climate::update(&mut grid, config.seed, 0.0);

        let world = World {
            config,
            tick: 0,
            grid,
            plates,
            civs: Vec::new(),
            genealogy: Genealogy::new(),
            chronicle: Chronicle::new(),
            economy: Economy::new(),
            warming: 0.0,
        };
        Self { world }
    }

    /// Advance the whole universe by one tick.
    pub fn step(&mut self) {
        let cfg = self.world.config.clone();

        // Long climate cycle (sinusoidal ice-age/warm-period swing).
        self.world.warming = geo_warming(self.world.tick, cfg.climate_swing, cfg.climate_period);

        // Geology & climate evolve on a slower cadence.
        if cfg.climate_interval > 0 && self.world.tick % cfg.climate_interval == 0 {
            tectonics::drift(
                &mut self.world.grid,
                &mut self.world.plates,
                cfg.tectonic_rate,
            );
            climate::update(&mut self.world.grid, cfg.seed, self.world.warming);
        }

        // The agent layer (and the economy it drives) runs every tick.
        civilization::step(&mut self.world);

        self.world.tick += 1;
    }

    /// Run for `ticks` ticks.
    pub fn run(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step();
        }
    }

    /// Run while invoking `progress(tick)` every `every` ticks — used by the
    /// CLI to render a live status line during long runs.
    pub fn run_with<F: FnMut(&World)>(&mut self, ticks: u64, every: u64, mut progress: F) {
        for _ in 0..ticks {
            self.step();
            if every > 0 && self.world.tick % every == 0 {
                progress(&self.world);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_generation_is_complete() {
        let eng = Engine::new(SimConfig::small(1));
        assert_eq!(eng.world.grid.len(), 96 * 64);
        assert!(eng.world.land_fraction() > 0.1);
        // Climate must have produced non-trivial temperature variation.
        let t = &eng.world.grid.temperature;
        let min = t.iter().cloned().fold(f32::INFINITY, f32::min);
        let max = t.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(max - min > 0.5);
    }

    #[test]
    fn ticks_advance() {
        let mut eng = Engine::new(SimConfig::small(2));
        eng.run(50);
        assert_eq!(eng.world.tick, 50);
    }
}
