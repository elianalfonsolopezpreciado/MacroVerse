//! Headless visualization: ASCII maps and a PPM image exporter.
//!
//! MacroVerse has no GUI, but a worldbuilder still needs to *see* the universe.
//! This module renders the grid to a terminal-friendly ASCII map (biome,
//! elevation or political views) and can export a full-colour PPM image — a
//! trivially simple, dependency-free raster format any image viewer reads.

use crate::grid::Biome;
use crate::world::World;
use std::io::{self, Write};
use std::path::Path;

/// Which layer to visualize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapView {
    Biome,
    Elevation,
    Political,
    Temperature,
}

impl std::str::FromStr for MapView {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "biome" => Ok(MapView::Biome),
            "elevation" | "elev" => Ok(MapView::Elevation),
            "political" | "polit" | "pol" => Ok(MapView::Political),
            "temperature" | "temp" => Ok(MapView::Temperature),
            other => Err(format!("unknown map view '{other}'")),
        }
    }
}

const ELEV_RAMP: &[u8] = b" .:-=+*#%@";
const POL_GLYPHS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ0123456789";

/// Render a downsampled ASCII map of `world` to a `String`, at most
/// `max_w × max_h` characters.
pub fn ascii_map(world: &World, view: MapView, max_w: usize, max_h: usize) -> String {
    let g = &world.grid;
    let cols = max_w.min(g.width).max(1);
    let rows = max_h.min(g.height).max(1);
    let mut out = String::with_capacity((cols + 1) * rows);

    for ry in 0..rows {
        for rx in 0..cols {
            // Nearest-neighbour downsample.
            let x = rx * g.width / cols;
            let y = ry * g.height / rows;
            let i = g.idx(x, y);
            let ch = match view {
                MapView::Biome => g.biome[i].glyph(),
                MapView::Elevation => {
                    let e = ((g.elevation[i] + 1.5) / 3.5).clamp(0.0, 1.0);
                    ELEV_RAMP[(e * (ELEV_RAMP.len() - 1) as f32) as usize] as char
                }
                MapView::Temperature => {
                    let t = ((world.grid.temperature[i] + 1.5) / 2.0).clamp(0.0, 1.0);
                    ELEV_RAMP[(t * (ELEV_RAMP.len() - 1) as f32) as usize] as char
                }
                MapView::Political => {
                    let o = g.owner[i];
                    if o == 0 {
                        if g.is_water(i) {
                            '~'
                        } else {
                            '.'
                        }
                    } else {
                        POL_GLYPHS[(o as usize - 1) % POL_GLYPHS.len()] as char
                    }
                }
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out
}

/// Colour for a biome as `(r, g, b)`.
fn biome_color(b: Biome) -> (u8, u8, u8) {
    match b {
        Biome::Ocean => (30, 60, 130),
        Biome::Ice => (235, 240, 250),
        Biome::Tundra => (150, 160, 150),
        Biome::Taiga => (60, 100, 70),
        Biome::Grassland => (130, 180, 90),
        Biome::TemperateForest => (50, 130, 60),
        Biome::Desert => (210, 195, 130),
        Biome::Savanna => (180, 170, 80),
        Biome::TropicalRainforest => (20, 100, 40),
        Biome::Mountain => (110, 100, 95),
    }
}

/// Export the biome map as a binary PPM (P6) image at native resolution.
pub fn export_ppm(world: &World, path: impl AsRef<Path>) -> io::Result<()> {
    let g = &world.grid;
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    write!(file, "P6\n{} {}\n255\n", g.width, g.height)?;
    let mut buf = Vec::with_capacity(g.len() * 3);
    for i in 0..g.len() {
        let (mut r, mut gr, mut b) = biome_color(g.biome[i]);
        // Tint owned land toward a per-civ hue so empires are visible.
        let owner = g.owner[i];
        if owner != 0 {
            let h = (owner.wrapping_mul(2654435761) >> 8) as u8;
            r = ((r as u16 + h as u16) / 2) as u8;
            gr = ((gr as u16 + (h.wrapping_mul(3)) as u16) / 2) as u8;
            b = ((b as u16 + (h.wrapping_mul(7)) as u16) / 2) as u8;
        }
        buf.push(r);
        buf.push(gr);
        buf.push(b);
    }
    file.write_all(&buf)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SimConfig;
    use crate::engine::Engine;

    #[test]
    fn ascii_dimensions() {
        let eng = Engine::new(SimConfig::small(8));
        let s = ascii_map(&eng.world, MapView::Biome, 40, 20);
        let lines: Vec<&str> = s.lines().collect();
        assert_eq!(lines.len(), 20);
        assert!(lines.iter().all(|l| l.chars().count() == 40));
    }

    #[test]
    fn ppm_export_writes_header() {
        let eng = Engine::new(SimConfig::small(8));
        let path = std::env::temp_dir().join("macroverse_test.ppm");
        export_ppm(&eng.world, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], b"P6");
        let _ = std::fs::remove_file(&path);
    }
}
