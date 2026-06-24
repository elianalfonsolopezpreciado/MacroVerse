//! Climate & biomes.
//!
//! Given the heightmap produced by [`crate::tectonics`], this system derives
//! temperature and precipitation for every cell and classifies it into a biome
//! using a Whittaker-style temperature/moisture diagram. It also computes the
//! agricultural `fertility` layer the civilizations live off.
//!
//! Temperature follows latitude (warm equator, cold poles) minus an altitude
//! lapse rate. Precipitation combines latitudinal circulation bands (wet
//! equator and temperate zones, dry subtropics), coherent noise, and an
//! orographic bonus near water. The whole pass is data-parallel.

use crate::grid::{Biome, Grid};
use crate::noise::Noise;
use rayon::prelude::*;

/// Recompute temperature, precipitation, biome and fertility for every cell.
///
/// `warming` is a global temperature offset in the same units as the
/// temperature field (roughly °C/40). The engine nudges it over time to model
/// long climate swings — ice ages and warm periods — which in turn stress the
/// civilizations above.
pub fn update(grid: &mut Grid, seed: u64, warming: f32) {
    let width = grid.width;
    let height = grid.height;
    let sea = grid.sea_level;
    let rain_noise = Noise::new(seed ^ 0x9A1);
    let temp_noise = Noise::new(seed ^ 0x77E);

    // Borrow the elevation slice immutably for the parallel computation.
    let elevation = &grid.elevation;

    let computed: Vec<(f32, f32)> = (0..width * height)
        .into_par_iter()
        .map(|i| {
            let x = i % width;
            let y = i / width;
            let lat = 90.0 - (y as f32 / (height.max(2) - 1) as f32) * 180.0;
            let lat_rad = lat.to_radians();

            // Temperature: equator hot, poles cold; high ground colder.
            let elev = elevation[i];
            let altitude = (elev - sea).max(0.0);
            let base_temp = lat_rad.cos() * 1.0 - 0.5; // [-1.5, 0.5] roughly
            let lapse = altitude * 0.6;
            let jitter = temp_noise.fbm(x as f32 * 0.05, y as f32 * 0.05, 3, 2.0, 0.5) * 0.08;
            let temperature = base_temp - lapse + jitter + warming;

            // Precipitation: circulation bands by |latitude|.
            let alat = lat.abs();
            let band = if alat < 12.0 {
                0.95 // equatorial convergence — very wet
            } else if alat < 32.0 {
                0.30 // subtropical highs — deserts
            } else if alat < 58.0 {
                0.70 // temperate — moderately wet
            } else {
                0.35 // polar — dry & cold
            };
            let n = rain_noise.fbm(x as f32 * 0.06, y as f32 * 0.06, 5, 2.0, 0.5) * 0.5 + 0.5;
            let oro = if altitude > 0.0 {
                (-altitude * 0.4).exp() // less rain on high inland ground
            } else {
                1.1 // over water / coast: humid
            };
            let precipitation = (band * 0.6 + n * 0.4) * oro;

            (temperature, precipitation.clamp(0.0, 1.5))
        })
        .collect();

    for (i, (t, p)) in computed.into_iter().enumerate() {
        grid.temperature[i] = t;
        grid.precipitation[i] = p;
    }

    // Classify biomes and fertility from the freshly computed fields.
    let temps = grid.temperature.clone();
    let precs = grid.precipitation.clone();
    let elev = grid.elevation.clone();
    for i in 0..grid.len() {
        let b = classify(elev[i], sea, temps[i], precs[i]);
        grid.biome[i] = b;
        // Fertility = biome base, boosted by moisture, damped by cold.
        let moisture = (precs[i] / 1.2).clamp(0.0, 1.0);
        let warmth = ((temps[i] + 0.5) / 1.0).clamp(0.0, 1.0);
        grid.fertility[i] = b.base_fertility() * (0.5 + 0.5 * moisture) * (0.4 + 0.6 * warmth);
    }
}

/// Whittaker-style biome lookup.
fn classify(elev: f32, sea: f32, temp: f32, prec: f32) -> Biome {
    if elev <= sea {
        // Frozen ocean near the poles.
        return if temp < -0.85 {
            Biome::Ice
        } else {
            Biome::Ocean
        };
    }
    let altitude = elev - sea;
    if altitude > 0.85 {
        return Biome::Mountain;
    }
    // Cold regimes first.
    if temp < -0.75 {
        return Biome::Ice;
    }
    if temp < -0.45 {
        return Biome::Tundra;
    }
    if temp < -0.1 {
        return if prec > 0.5 {
            Biome::Taiga
        } else {
            Biome::Tundra
        };
    }
    // Temperate / warm regimes split by moisture.
    if temp < 0.25 {
        return if prec > 0.75 {
            Biome::TemperateForest
        } else if prec > 0.35 {
            Biome::Grassland
        } else {
            Biome::Desert
        };
    }
    // Hot.
    if prec > 0.85 {
        Biome::TropicalRainforest
    } else if prec > 0.4 {
        Biome::Savanna
    } else {
        Biome::Desert
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tectonics;

    #[test]
    fn deterministic() {
        let mut a = Grid::new(64, 48);
        let mut b = Grid::new(64, 48);
        tectonics::generate(&mut a, 8, 5);
        tectonics::generate(&mut b, 8, 5);
        update(&mut a, 5, 0.0);
        update(&mut b, 5, 0.0);
        assert_eq!(a.biome, b.biome);
        assert_eq!(a.fertility, b.fertility);
    }

    #[test]
    fn poles_colder_than_equator() {
        let mut g = Grid::new(80, 81);
        tectonics::generate(&mut g, 10, 3);
        update(&mut g, 3, 0.0);
        // Average temperature of polar rows vs equatorial row.
        let row_temp = |y: usize| {
            let mut s = 0.0;
            for x in 0..g.width {
                s += g.temperature[g.idx(x, y)];
            }
            s / g.width as f32
        };
        let equator = row_temp(40);
        let pole = row_temp(0);
        assert!(
            equator > pole,
            "equator {equator} should be warmer than pole {pole}"
        );
    }

    #[test]
    fn produces_varied_biomes() {
        let mut g = Grid::new(120, 90);
        tectonics::generate(&mut g, 12, 42);
        update(&mut g, 42, 0.0);
        let mut kinds = std::collections::HashSet::new();
        for &b in &g.biome {
            kinds.insert(b);
        }
        assert!(kinds.len() >= 4, "expected variety, got {kinds:?}");
    }
}
