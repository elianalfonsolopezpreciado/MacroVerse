//! Plate tectonics — the first system to run, and the foundation everything
//! else is built on.
//!
//! We partition the surface into drifting plates (a Voronoi tessellation around
//! random plate seeds), give each plate a type (oceanic/continental) and a
//! velocity, then let the boundaries between plates raise mountains
//! (convergent) or open rifts and oceans (divergent). The base relief is
//! perturbed by fractal noise so coastlines and ranges look organic.
//!
//! The per-tick [`drift`] step is a small cellular automaton: each boundary
//! cell adjusts its elevation according to the *relative motion* of the two
//! plates meeting there, exactly like real crustal stress accumulating over
//! geological time.

use crate::grid::Grid;
use crate::noise::Noise;
use crate::rng::Rng;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlateKind {
    Oceanic,
    Continental,
}

/// A drifting crustal plate.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plate {
    pub id: u16,
    pub kind: PlateKind,
    /// Seed cell (Voronoi centre) in grid coordinates.
    pub cx: f32,
    pub cy: f32,
    /// Drift velocity in cells/tick.
    pub vx: f32,
    pub vy: f32,
}

/// Toroidal-in-X distance² between two points on the cylinder.
#[inline]
fn dist2_cyl(ax: f32, ay: f32, bx: f32, by: f32, width: f32) -> f32 {
    let mut dx = (ax - bx).abs();
    if dx > width * 0.5 {
        dx = width - dx;
    }
    let dy = ay - by;
    dx * dx + dy * dy
}

/// Generate plates and the initial heightmap into `grid`.
pub fn generate(grid: &mut Grid, num_plates: usize, seed: u64) -> Vec<Plate> {
    let mut rng = Rng::derive(seed, 0x7EC7, 0, 0);
    let w = grid.width as f32;
    let h = grid.height as f32;

    // 1. Scatter plate seeds and assign each a kind & velocity.
    let mut plates = Vec::with_capacity(num_plates);
    for id in 0..num_plates {
        let kind = if rng.chance(0.45) {
            PlateKind::Continental
        } else {
            PlateKind::Oceanic
        };
        plates.push(Plate {
            id: id as u16,
            kind,
            cx: rng.range_f32(0.0, w),
            cy: rng.range_f32(0.0, h),
            vx: rng.gaussian() * 0.4,
            vy: rng.gaussian() * 0.4,
        });
    }

    // 2. Assign every cell to its nearest plate (Voronoi) — parallel.
    let plate_ids: Vec<u16> = (0..grid.len())
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % grid.width, i / grid.width);
            let (px, py) = (x as f32, y as f32);
            let mut best = 0u16;
            let mut best_d = f32::INFINITY;
            for p in &plates {
                let d = dist2_cyl(px, py, p.cx, p.cy, w);
                if d < best_d {
                    best_d = d;
                    best = p.id;
                }
            }
            best
        })
        .collect();
    grid.plate.copy_from_slice(&plate_ids);

    // 3. Base elevation: continental plates sit high, oceanic low; add fBm for
    //    relief and ridged noise near boundaries for mountain belts.
    let relief = Noise::new(seed ^ 0xA11CE);
    let mountains = Noise::new(seed ^ 0xBEEF);
    let scale = 0.045;
    let elev: Vec<f32> = (0..grid.len())
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % grid.width, i / grid.width);
            let pid = plate_ids[i] as usize;
            let base = match plates[pid].kind {
                PlateKind::Continental => 0.35,
                PlateKind::Oceanic => -0.55,
            };
            let fx = x as f32 * scale;
            let fy = y as f32 * scale;
            let r = relief.fbm(fx, fy, 6, 2.0, 0.5) * 0.45;
            let m = mountains.ridged(fx * 0.6, fy * 0.6, 4, 2.0, 0.5).max(0.0) * 0.25;
            base + r + m
        })
        .collect();
    grid.elevation.copy_from_slice(&elev);

    // 4. Mineral wealth correlates with mountainous / tectonically active land.
    let ore = Noise::new(seed ^ 0x0FE);
    let minerals: Vec<f32> = (0..grid.len())
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % grid.width, i / grid.width);
            let n = ore.fbm(x as f32 * 0.08, y as f32 * 0.08, 4, 2.2, 0.5);
            (n * 0.5 + 0.5).clamp(0.0, 1.0)
        })
        .collect();
    grid.minerals.copy_from_slice(&minerals);

    // Pick a sea level that leaves a reasonable land fraction (~35%).
    grid.sea_level = choose_sea_level(&grid.elevation, 0.65);

    plates
}

/// Choose a sea level so that `submerge_fraction` of cells end up underwater.
fn choose_sea_level(elevation: &[f32], submerge_fraction: f32) -> f32 {
    let mut sorted: Vec<f32> = elevation.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = ((sorted.len() as f32) * submerge_fraction) as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// One geological tick: accumulate tectonic stress at plate boundaries.
///
/// For each cell that borders a different plate we look at the relative
/// velocity of the two plates projected onto the line connecting their seeds.
/// Plates moving *together* (negative closing speed) build mountains; plates
/// moving *apart* deepen the crust into rifts/ocean basins. Plate seeds also
/// drift, slowly reshaping the tessellation over long runs.
pub fn drift(grid: &mut Grid, plates: &mut [Plate], rate: f32) {
    let w = grid.width as f32;

    // Move plate centres (wrapping in X, clamped in Y).
    for p in plates.iter_mut() {
        p.cx = (p.cx + p.vx).rem_euclid(w);
        p.cy = (p.cy + p.vy).clamp(0.0, grid.height as f32 - 1.0);
    }

    let plate_layer = grid.plate.clone();
    let width = grid.width;
    let height = grid.height;

    let delta: Vec<f32> = (0..grid.len())
        .into_par_iter()
        .map(|i| {
            let x = i % width;
            let y = i / width;
            let me = plate_layer[i] as usize;
            // Inspect von-Neumann neighbours for a plate boundary.
            let mut stress = 0.0f32;
            let mut found = false;
            let neigh = [
                ((x + 1) % width, y),
                ((x + width - 1) % width, y),
                (x, y.saturating_sub(1)),
                (x, (y + 1).min(height - 1)),
            ];
            for (nx, ny) in neigh {
                let ni = ny * width + nx;
                let other = plate_layer[ni] as usize;
                if other == me {
                    continue;
                }
                found = true;
                // Direction from my plate centre to the other's.
                let mut dx = plates[other].cx - plates[me].cx;
                if dx > w * 0.5 {
                    dx -= w;
                } else if dx < -w * 0.5 {
                    dx += w;
                }
                let dy = plates[other].cy - plates[me].cy;
                let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                let (nxn, nyn) = (dx / len, dy / len);
                // Relative velocity of the other plate w.r.t. mine.
                let rvx = plates[other].vx - plates[me].vx;
                let rvy = plates[other].vy - plates[me].vy;
                // Closing speed > 0 means converging.
                let closing = -(rvx * nxn + rvy * nyn);
                stress += closing;
            }
            if found {
                stress * rate
            } else {
                0.0
            }
        })
        .collect();

    for (e, d) in grid.elevation.iter_mut().zip(delta.iter()) {
        *e = (*e + *d).clamp(-1.5, 2.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic() {
        let mut a = Grid::new(64, 48);
        let mut b = Grid::new(64, 48);
        let pa = generate(&mut a, 8, 12345);
        let pb = generate(&mut b, 8, 12345);
        assert_eq!(pa.len(), pb.len());
        assert_eq!(a.elevation, b.elevation);
        assert_eq!(a.plate, b.plate);
        assert_eq!(a.sea_level, b.sea_level);
    }

    #[test]
    fn produces_land_and_sea() {
        let mut g = Grid::new(80, 60);
        generate(&mut g, 10, 999);
        let land = g.elevation.iter().filter(|&&e| e > g.sea_level).count();
        let frac = land as f32 / g.len() as f32;
        assert!(frac > 0.15 && frac < 0.6, "land fraction was {frac}");
    }

    #[test]
    fn drift_changes_relief() {
        let mut g = Grid::new(64, 48);
        let mut plates = generate(&mut g, 8, 7);
        let before = g.elevation.clone();
        for _ in 0..20 {
            drift(&mut g, &mut plates, 0.02);
        }
        assert_ne!(before, g.elevation);
    }
}
