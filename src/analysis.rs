//! Analysis tools — demonstrating sensitive dependence on initial conditions.
//!
//! Complex systems built from simple deterministic rules are the textbook home
//! of *deterministic chaos*: identical rules plus an imperceptibly different
//! starting point yield wildly different histories. [`chaos_divergence`] makes
//! that concrete — it runs two universes whose seeds differ by a single unit
//! and measures how fast their political maps and populations pull apart.

use crate::config::SimConfig;
use crate::engine::Engine;

/// One sample of how far two timelines have diverged at a given tick.
#[derive(Clone, Copy, Debug)]
pub struct Divergence {
    pub tick: u64,
    /// Fraction of land cells whose ownership differs between the two worlds.
    pub territory_diff: f32,
    /// Relative difference in total population.
    pub population_diff: f32,
    /// Difference in number of living civilizations.
    pub civ_count_diff: i64,
}

/// Run two worlds — one with `config`, one with its seed perturbed by
/// `epsilon` — for `ticks`, sampling their divergence every `sample_every`.
///
/// This is the "butterfly effect" demonstrator: the two configs are *almost*
/// identical, yet their histories separate exponentially.
pub fn chaos_divergence(
    config: SimConfig,
    epsilon: u64,
    ticks: u64,
    sample_every: u64,
) -> Vec<Divergence> {
    let mut a = Engine::new(config.clone());
    let mut b = Engine::new(config.clone().with_seed(config.seed.wrapping_add(epsilon)));

    let mut samples = Vec::new();
    let every = sample_every.max(1);
    for _ in 0..ticks {
        a.step();
        b.step();
        if a.world.tick % every == 0 {
            samples.push(measure(&a.world, &b.world));
        }
    }
    samples
}

fn measure(a: &crate::world::World, b: &crate::world::World) -> Divergence {
    let n = a.grid.len().min(b.grid.len());
    let mut land = 0usize;
    let mut diff = 0usize;
    for i in 0..n {
        let a_land = !a.grid.is_water(i);
        let b_land = !b.grid.is_water(i);
        if a_land || b_land {
            land += 1;
            if a.grid.owner[i] != b.grid.owner[i] {
                diff += 1;
            }
        }
    }
    let territory_diff = if land > 0 {
        diff as f32 / land as f32
    } else {
        0.0
    };

    let pa = a.total_population() as f32;
    let pb = b.total_population() as f32;
    let population_diff = if pa + pb > 0.0 {
        (pa - pb).abs() / (pa + pb)
    } else {
        0.0
    };

    Divergence {
        tick: a.tick,
        territory_diff,
        population_diff,
        civ_count_diff: a.living_civs() as i64 - b.living_civs() as i64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_perturbation_grows() {
        let cfg = SimConfig::small(2024);
        let samples = chaos_divergence(cfg, 1, 400, 50);
        assert!(!samples.is_empty());
        let first = samples.first().unwrap().territory_diff;
        let last = samples.last().unwrap().territory_diff;
        // Histories should be more different at the end than near the start.
        assert!(last >= first, "divergence should not shrink overall");
        assert!(last > 0.0, "the two timelines must differ at all");
    }
}
