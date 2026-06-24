//! End-to-end integration tests exercising the public API across systems.

use macroverse::analysis;
use macroverse::config::SimConfig;
use macroverse::engine::Engine;
use macroverse::render::{ascii_map, MapView};
use macroverse::snapshot;

/// A full run must be reproducible bit-for-bit from the same seed, including the
/// physical map, the political map and the complete chronicle.
#[test]
fn full_run_is_reproducible() {
    let cfg = SimConfig::small(31337);

    let mut a = Engine::new(cfg.clone());
    let mut b = Engine::new(cfg);
    a.run(500);
    b.run(500);

    assert_eq!(a.world.grid.biome, b.world.grid.biome);
    assert_eq!(a.world.grid.owner, b.world.grid.owner);
    assert_eq!(a.world.total_population(), b.world.total_population());
    assert_eq!(a.world.chronicle.len(), b.world.chronicle.len());
    assert_eq!(
        a.world.genealogy.people_count(),
        b.world.genealogy.people_count()
    );
}

/// Saving and reloading a universe must preserve it exactly, and a reloaded
/// world must continue to simulate identically to one that was never saved.
#[test]
fn snapshot_roundtrip_then_continue_matches() {
    let mut original = Engine::new(SimConfig::small(2024));
    original.run(300);

    let path = std::env::temp_dir().join("macroverse_it_roundtrip.mvw.json");
    snapshot::save(&original.world, &path).unwrap();
    let reloaded = snapshot::load(&path).unwrap();

    assert_eq!(reloaded.tick, original.world.tick);
    assert_eq!(reloaded.chronicle.len(), original.world.chronicle.len());

    // Continue both for another 200 ticks — they must stay in lock-step.
    let mut from_reload = Engine { world: reloaded };
    original.run(200);
    from_reload.run(200);
    assert_eq!(
        original.world.total_population(),
        from_reload.world.total_population()
    );
    assert_eq!(
        original.world.chronicle.len(),
        from_reload.world.chronicle.len()
    );

    let _ = std::fs::remove_file(&path);
}

/// A populated world should produce coherent, queryable history and maps.
#[test]
fn history_and_maps_are_coherent() {
    let mut engine = Engine::new(SimConfig::small(7));
    engine.run(600);
    let w = &engine.world;

    // History accumulated and every event's causes are valid earlier events.
    assert!(!w.chronicle.is_empty());
    for ev in w.chronicle.all() {
        for &cause in &ev.causes {
            assert!(cause < ev.id, "causes must point to earlier events");
            assert!(w.chronicle.get(cause).tick <= ev.tick);
        }
    }

    // Every owned cell maps to a real civ id.
    for i in 0..w.grid.len() {
        let o = w.grid.owner[i];
        if o != 0 {
            assert!(
                w.civs.iter().any(|c| c.id == o),
                "cell owned by unknown civ {o}"
            );
        }
    }

    // The political map renders at the requested size.
    let map = ascii_map(w, MapView::Political, 60, 20);
    assert_eq!(map.lines().count(), 20);
}

/// The butterfly effect must be observable: a one-unit seed change grows into a
/// substantially different world.
#[test]
fn chaos_is_demonstrable() {
    let samples = analysis::chaos_divergence(SimConfig::small(99), 1, 600, 100);
    let last = samples.last().unwrap();
    assert!(
        last.territory_diff > 0.1,
        "expected meaningful divergence, got {:.3}",
        last.territory_diff
    );
}
