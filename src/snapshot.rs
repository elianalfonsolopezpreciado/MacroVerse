//! Snapshots — freezing, thawing and *forking* universes.
//!
//! Because [`World`] is fully serializable, the entire "photograph" of a
//! universe can be written to disk and read back identically. This is what lets
//! a worldbuilder save a run, branch alternate timelines from a saved moment
//! (the "what if this war had gone the other way?" feature), and share worlds.
//!
//! Snapshots are stored as JSON for portability and inspectability. A binary
//! format would be smaller, but a readable universe file is more useful for the
//! lore-keeping use case MacroVerse is built for.

use crate::world::World;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::Path;

/// Serialize a world to a JSON snapshot at `path`.
pub fn save(world: &World, path: impl AsRef<Path>) -> io::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);
    serde_json::to_writer(&mut writer, world).map_err(io::Error::other)?;
    writer.flush()
}

/// Serialize a world as pretty (human-readable, larger) JSON.
pub fn save_pretty(world: &World, path: impl AsRef<Path>) -> io::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);
    serde_json::to_writer_pretty(&mut writer, world).map_err(io::Error::other)?;
    writer.flush()
}

/// Load a world from a JSON snapshot.
pub fn load(path: impl AsRef<Path>) -> io::Result<World> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    serde_json::from_reader(reader).map_err(io::Error::other)
}

/// Fork a world into a new alternate timeline.
///
/// The clone keeps all accumulated history but adopts a new master seed, so
/// from this moment on the two universes diverge independently — the core
/// mechanic for exploring counterfactual histories.
pub fn fork(world: &World, new_seed: u64) -> World {
    let mut forked = world.clone();
    forked.config.seed = new_seed;
    forked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SimConfig;
    use crate::engine::Engine;

    #[test]
    fn roundtrip_preserves_world() {
        let mut eng = Engine::new(SimConfig::small(3));
        eng.run(120);
        let dir = std::env::temp_dir();
        let path = dir.join("macroverse_test_snapshot.mvw.json");
        save(&eng.world, &path).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.tick, eng.world.tick);
        assert_eq!(loaded.civs.len(), eng.world.civs.len());
        assert_eq!(loaded.chronicle.len(), eng.world.chronicle.len());
        assert_eq!(loaded.total_population(), eng.world.total_population());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fork_diverges() {
        let mut base = Engine::new(SimConfig::small(4));
        base.run(150);
        // Two forks with different seeds should diverge once advanced.
        let mut a = Engine {
            world: fork(&base.world, 1000),
        };
        let mut b = Engine {
            world: fork(&base.world, 2000),
        };
        a.run(150);
        b.run(150);
        // Extremely unlikely to match across all of these.
        let same = a.world.total_population() == b.world.total_population()
            && a.world.chronicle.len() == b.world.chronicle.len();
        assert!(!same, "alternate timelines should diverge");
    }
}
