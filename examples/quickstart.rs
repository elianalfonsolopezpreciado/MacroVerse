//! A runnable tour of the MacroVerse library API.
//!
//! Run it with:
//!
//! ```bash
//! cargo run --release --example quickstart
//! ```

use macroverse::analysis;
use macroverse::prelude::*;
use macroverse::snapshot;

fn main() {
    // 1. Grow a universe from a seed and simulate a millennium of history.
    let mut engine = Engine::new(SimConfig::small(2026));
    println!("Growing a universe (seed 2026)…");
    engine.run(1000);
    let w = &engine.world;

    println!(
        "\nAfter {} generations:\n  {} living realms (of {} ever founded)\n  {} people\n  {} dynasties, {} tracked individuals\n  {} recorded historical events",
        w.tick,
        w.living_civs(),
        w.civs.len(),
        w.total_population(),
        w.genealogy.dynasty_count(),
        w.genealogy.people_count(),
        w.chronicle.len(),
    );

    if let Some(top) = w.dominant_civ() {
        println!(
            "\nThe dominant power is {} — {} people across {} provinces.",
            top.name,
            top.population,
            top.cells.len()
        );
        let dynasty = w.genealogy.dynasty(top.dynasty);
        println!(
            "It is ruled by {}, whose current monarch is {}.",
            dynasty.name,
            w.genealogy.person(top.ruler).name
        );
    }

    // 2. Print the last few events of history.
    println!("\nThe most recent chapters of history:");
    for ev in w.chronicle.tail(6) {
        println!("  [{}] tick {} — {}", ev.kind.tag(), ev.tick, ev.text);
    }

    // 3. Render a small ASCII biome map.
    println!("\nA glimpse of the world (biomes):\n");
    print!("{}", ascii_map(w, MapView::Biome, 72, 24));

    // 4. Freeze the universe to disk.
    let path = std::env::temp_dir().join("macroverse_quickstart.mvw.json");
    snapshot::save(w, &path).expect("failed to save snapshot");
    println!("\nFroze the universe to {}", path.display());

    // 5. Demonstrate deterministic chaos.
    println!("\nDeterministic chaos — two seeds, one apart, diverging:");
    let samples = analysis::chaos_divergence(SimConfig::small(2026), 1, 500, 100);
    for s in samples {
        println!(
            "  tick {:>4}: {:>5.1}% of the map under different rule",
            s.tick,
            s.territory_diff * 100.0
        );
    }

    let _ = std::fs::remove_file(&path);
}
