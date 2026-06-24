//! The spatial substrate: a cylindrical cellular-automaton grid.
//!
//! The world is a `width × height` lattice. The X axis wraps (the planet is a
//! cylinder — east meets west) while the Y axis is bounded (poles). All
//! per-cell fields are stored as separate flat `Vec`s — a *struct of arrays*
//! (SoA) layout. SoA keeps each field contiguous in memory, which is both
//! cache-friendly for the per-field sweeps the simulation performs and trivial
//! to hand to Rayon for data-parallel updates.

use serde::{Deserialize, Serialize};

/// Whittaker-style biome classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Biome {
    Ocean,
    Ice,
    Tundra,
    Taiga,
    Grassland,
    TemperateForest,
    Desert,
    Savanna,
    TropicalRainforest,
    Mountain,
}

impl Biome {
    /// A single character used by the ASCII map renderer.
    pub fn glyph(self) -> char {
        match self {
            Biome::Ocean => '~',
            Biome::Ice => '*',
            Biome::Tundra => '.',
            Biome::Taiga => 't',
            Biome::Grassland => ',',
            Biome::TemperateForest => 'f',
            Biome::Desert => ':',
            Biome::Savanna => 's',
            Biome::TropicalRainforest => '#',
            Biome::Mountain => '^',
        }
    }

    /// Base agricultural carrying capacity of the biome (people-supporting
    /// potential per cell, before technology and climate modifiers).
    pub fn base_fertility(self) -> f32 {
        match self {
            Biome::Ocean => 0.0,
            Biome::Ice => 0.0,
            Biome::Tundra => 0.05,
            Biome::Taiga => 0.25,
            Biome::Grassland => 0.85,
            Biome::TemperateForest => 0.7,
            Biome::Desert => 0.05,
            Biome::Savanna => 0.55,
            Biome::TropicalRainforest => 0.6,
            Biome::Mountain => 0.1,
        }
    }

    /// Whether the biome can be settled by a civilization at all.
    pub fn habitable(self) -> bool {
        !matches!(self, Biome::Ocean | Biome::Ice)
    }
}

/// The full per-cell state of the world, stored column-major-free as flat
/// arrays indexed by `y * width + x`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
    /// Mean sea level; cells with `elevation <= sea_level` are underwater.
    pub sea_level: f32,

    // --- physical layers ---
    pub elevation: Vec<f32>,
    pub plate: Vec<u16>,
    pub temperature: Vec<f32>,
    pub precipitation: Vec<f32>,
    pub biome: Vec<Biome>,
    pub fertility: Vec<f32>,
    pub minerals: Vec<f32>,

    // --- political layer ---
    /// Owning civilization id, or 0 for unclaimed land/water.
    pub owner: Vec<u32>,
    pub population: Vec<u32>,
}

impl Grid {
    /// Allocate a blank grid. Physical layers are filled in by the tectonics
    /// and climate systems during world generation.
    pub fn new(width: usize, height: usize) -> Self {
        let n = width * height;
        Self {
            width,
            height,
            sea_level: 0.0,
            elevation: vec![0.0; n],
            plate: vec![0; n],
            temperature: vec![0.0; n],
            precipitation: vec![0.0; n],
            biome: vec![Biome::Ocean; n],
            fertility: vec![0.0; n],
            minerals: vec![0.0; n],
            owner: vec![0; n],
            population: vec![0; n],
        }
    }

    /// Number of cells.
    #[inline]
    pub fn len(&self) -> usize {
        self.width * self.height
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Flat index of cell `(x, y)`. The caller must keep `y` in bounds; `x`
    /// wraps around the cylinder.
    #[inline]
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.width + (x % self.width)
    }

    /// Recover `(x, y)` from a flat index.
    #[inline]
    pub fn xy(&self, i: usize) -> (usize, usize) {
        (i % self.width, i / self.width)
    }

    /// Latitude of row `y` in degrees, from +90 (north pole, y=0) to -90.
    #[inline]
    pub fn latitude(&self, y: usize) -> f32 {
        90.0 - (y as f32 / (self.height.max(1) - 1).max(1) as f32) * 180.0
    }

    /// The four von-Neumann neighbours of `i`, wrapping in X and clamping in Y.
    /// Returns indices; out-of-world (top/bottom) neighbours are omitted.
    pub fn neighbors4(&self, i: usize) -> Vec<usize> {
        let (x, y) = self.xy(i);
        let mut out = Vec::with_capacity(4);
        // East / West wrap around the cylinder.
        out.push(self.idx(x + 1, y));
        out.push(self.idx((x + self.width - 1) % self.width, y));
        if y > 0 {
            out.push(self.idx(x, y - 1));
        }
        if y + 1 < self.height {
            out.push(self.idx(x, y + 1));
        }
        out
    }

    /// True if the cell is below sea level.
    #[inline]
    pub fn is_water(&self, i: usize) -> bool {
        self.elevation[i] <= self.sea_level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_roundtrip() {
        let g = Grid::new(40, 30);
        for i in 0..g.len() {
            let (x, y) = g.xy(i);
            assert_eq!(g.idx(x, y), i);
        }
    }

    #[test]
    fn x_wraps_y_bounded() {
        let g = Grid::new(10, 10);
        // East of the last column wraps to column 0.
        assert_eq!(g.idx(10, 3), g.idx(0, 3));
        let top_row = g.neighbors4(g.idx(5, 0));
        // Top row has no northern neighbour: 3 neighbours.
        assert_eq!(top_row.len(), 3);
        let mid = g.neighbors4(g.idx(5, 5));
        assert_eq!(mid.len(), 4);
    }

    #[test]
    fn latitude_bounds() {
        let g = Grid::new(8, 11);
        assert!((g.latitude(0) - 90.0).abs() < 1e-3);
        assert!((g.latitude(10) + 90.0).abs() < 1e-3);
    }
}
