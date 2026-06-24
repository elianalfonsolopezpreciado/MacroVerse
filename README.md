<div align="center">

# 🌌 MacroVerse

**A headless physics & complex-systems simulator that grows whole universes from a single seed.**

Plate tectonics → climate → biomes → civilizations → economies → dynasties → a causal chronicle of history — all kept resident in memory for fast, *perfectly reproducible* iteration.

[![Rust](https://img.shields.io/badge/rust-1.74%2B-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-37%20passing-brightgreen.svg)](#testing)
[![Headless](https://img.shields.io/badge/interface-headless%20CLI-555.svg)](#command-line-interface)

[English](README.md) · [Español](README.es.md) · [Architecture](docs/ARCHITECTURE.md) · [Simulation model](docs/SIMULATION_MODEL.md) · [CLI reference](docs/CLI.md)

</div>

---

## What is this?

MacroVerse is a **pure simulation engine for entire fictional universes**. There is no graphical interface and no game loop — it is a deterministic engine designed for one job: **generating and validating the narrative coherence of a world at macroscopic scale.**

Give it a 64-bit seed and it will:

1. **Forge a planet** — partition the crust into drifting tectonic plates, raise mountains at convergent boundaries and open ocean basins at divergent ones, all over an organic fractal heightmap.
2. **Run a climate** — derive temperature and rainfall from latitude, altitude and atmospheric circulation, and classify every cell into a Whittaker biome. A slow sinusoidal cycle drives ice ages and warm periods.
3. **Grow civilizations** — agent-based realms arise on fertile land, expand cell-by-cell like a cellular automaton, grow logistically toward the carrying capacity of the land they hold, trade on a live global market, wage war on their neighbours, suffer plagues and famines, and collapse.
4. **Remember everything** — every ruler is a node in a dynasty tree; every war, succession, disaster and founding is written into a **causal graph** so you can ask *"why did this empire fall?"* and walk the chain of events backwards.

Because the entire universe is a **pure function of its seed**, the same world regenerates byte-for-byte on any machine, and you can **fork alternate timelines** from any saved moment.

> **The point:** keeping the "lore" of a complex science-fiction novel or a massive video game *internally consistent*. MacroVerse is a coherence engine for worldbuilders.

---

## Why it's interesting (the engineering)

This is, deliberately, a workout in **massive data structures and parallel simulation**:

| Concern | How MacroVerse handles it |
|---|---|
| **Millions of cells in RAM** | The whole world — the "photograph of the universe" — lives in memory as a cache-friendly **struct-of-arrays** grid. This is the workload that *wants* a 32 GB, many-core machine. |
| **Multi-threaded physics** | Tectonics and climate are recomputed with **Rayon** data-parallelism across all cores: ~**250 million cell-updates per second** on a desktop CPU. |
| **Deterministic *under* parallelism** | A custom **xoshiro256\*\*** generator with per-cell stream derivation means results are identical no matter how threads interleave. Same seed ⇒ same universe, always. |
| **Graphs & trees** | History is a **causal DAG**; dynasties are **arena-allocated trees**; ordered timelines and dynasty membership use **B-trees** (`BTreeMap`) for `O(log n)` queries. |
| **Deterministic chaos** | A built-in butterfly-effect demonstrator runs two universes whose seeds differ by **1** and measures how their histories diverge — from ~4% to >60% different within a few hundred generations. |
| **Zero heavy dependencies** | The RNG, coherent noise, world graph and image export are all implemented from scratch. The only deps are Rayon, Serde and Clap. |

---

## Quick start

```bash
# Build (release is strongly recommended — it is ~50× faster)
cargo build --release

# Grow a 256×160 universe, simulate 2000 generations of history, save it
./target/release/macroverse new --seed 42 --ticks 2000 --out world.mvw.json

# Look at what happened
./target/release/macroverse inspect  world.mvw.json
./target/release/macroverse map       world.mvw.json --view political
./target/release/macroverse chronicle world.mvw.json --tail 20
./target/release/macroverse dynasty   world.mvw.json --civ 1

# Demonstrate deterministic chaos (two seeds, one apart, diverging)
./target/release/macroverse chaos --seed 2024 --ticks 800
```

Or use it as a **library**:

```rust
use macroverse::prelude::*;

let mut engine = Engine::new(SimConfig::small(42));
engine.run(1000);

println!(
    "After {} generations: {} living realms, {} people, {} recorded events.",
    engine.world.tick,
    engine.world.living_civs(),
    engine.world.total_population(),
    engine.world.chronicle.len(),
);

// Freeze the universe, then fork an alternate timeline.
snapshot::save(&engine.world, "main.mvw.json").unwrap();
let mut what_if = Engine { world: snapshot::fork(&engine.world, 777) };
what_if.run(500); // diverges independently from here on
```

---

## What it looks like (it's headless, but you can still *see* it)

A political map of a simulated world (`map --view political`) — `~` is ocean, `.` is unclaimed land, each letter/digit is a different realm spreading across the continents:

```
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~LLLL...........YYYYYY......~~~~~~~~~~~~~~~~~~~~~~~~
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~.LLLLLLL......WWWWWYYYYYY..~~~~~~~~~~~~~~~~~~~~~~~~
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~LLLL4000WWWWWW.WWWW4WWWW..~~~~~~~~~~~~~~~~~~~~~~~~~
~33333333......PF..FJ~~~~~~~~F~......EE.~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~DD7DD.....
~33..........P.PPPPF.FFFFFFF~~~...~EEEEE.~~~~~~~~~~~~~~~~~~~~~~~~~8VVDDDDDLLC...
```

The chronicle — every event tagged and timestamped:

```
[       WAR] tick   1499  #8900  Youvale wars upon Lomark
[SUCCESSION] tick   1498  #8897  Dialdbald accedes to the throne of Liazovale
[     FOUND] tick   1499  #8904  The realm of Briathoreach is founded
```

A dynasty tree (`dynasty --civ 1`) with real reigns and lifespans:

```
House Tzamtzou — ruling house of Briaasia
  current ruler: Dreelshaur
  Lineage of the current ruler (most recent first):
    Dreelshaur  (reigning)
    Vrosvrau   (b.76 d.153) — reigned 106–153
    Sousbrunt  (b.53 d.106) — reigned 71–106
    Braulhaesk (b.4  d.71 ) — reigned 4–71
```

The butterfly effect (`chaos`) — two universes, identical rules, seeds one apart:

```
  tick   | territory Δ | population Δ | realm count Δ
  -------+-------------+--------------+--------------
      75 |      4.2%   |      3.6%    |    -1   ▓
     225 |     63.0%   |     17.9%    |   +12   ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
     600 |     63.4%   |     18.4%    |    +5   ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
```

---

## How it works

```text
        seed (u64)
           │
           ▼
   ┌───────────────┐   plates, drift, fractal relief, mineral wealth
   │   TECTONICS   │──────────────────────────────────────────────────┐
   └───────────────┘                                                   │
           │ heightmap                                                 │
           ▼                                                           │
   ┌───────────────┐   temperature, rainfall, biomes, fertility        │  (Rayon
   │    CLIMATE    │──────────────────────────────────────────────────┤   data-
   └───────────────┘                                                   │ parallel)
           │ habitable land                                            │
           ▼                                                           │
   ┌───────────────┐   agents expand (cellular automaton), grow,       │
   │ CIVILIZATIONS │   trade, war, collapse, are ruled by dynasties ───┘
   └───────────────┘
           │ events
           ▼
   ┌───────────────┐   ┌───────────────┐   ┌───────────────┐
   │   ECONOMY     │   │   GENEALOGY   │   │   CHRONICLE   │
   │ global market │   │ dynasty trees │   │  causal DAG   │
   └───────────────┘   └───────────────┘   └───────────────┘
```

Each system runs at its natural cadence — geology and climate are recomputed every `climate_interval` ticks (they change slowly); the civilization layer runs every tick. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and [docs/SIMULATION_MODEL.md](docs/SIMULATION_MODEL.md) for the full design, and [docs/DATA_STRUCTURES.md](docs/DATA_STRUCTURES.md) for the data-structure choices.

---

## Command-line interface

| Command | What it does |
|---|---|
| `new` | Generate a fresh universe (and optionally simulate it) into a snapshot file. |
| `run` | Continue an existing snapshot — or generate one — for N more ticks. |
| `inspect` | Print summary statistics: realms, population, biomes, market, dominant power. |
| `map` | Render an ASCII map: `biome`, `elevation`, `political` or `temperature`. |
| `chronicle` | Print the timeline of events; filter by civ, tail the last N, or trace an event's `--causes`. |
| `dynasty` | Print a civilization's ruling house and the lineage of its current ruler. |
| `export` | Write the world out as a colour PPM image. |
| `chaos` | Run the butterfly-effect demonstrator (two near-identical seeds diverging). |
| `bench` | Benchmark world-generation and simulation throughput. |

Full reference with every flag: **[docs/CLI.md](docs/CLI.md)**. Every command also has `--help`.

---

## Performance

On a typical desktop CPU (release build), a 256×160 world (~41k cells):

```
worldgen:    ~7 ms
simulation:  ~6000 ticks/second
throughput:  ~250M cell-updates/second
```

The design scales with cores (Rayon) and with RAM: the entire world state is held live, so larger worlds and longer histories are bounded mainly by memory — exactly the use case for a large-memory workstation. Run `macroverse bench --width 1024 --height 640 --ticks 200` to see it on your own hardware.

---

## Testing

37 unit, integration and doc-tests cover determinism, the physical systems, the data structures, snapshots and the chaos analysis:

```bash
cargo test
```

Key guarantees under test:

- **Determinism** — the same seed produces an identical universe (`civilization::tests::determinism_two_runs_match`).
- **Reproducibility across save/load** — a thawed snapshot equals the frozen one.
- **Physical sanity** — the equator is warmer than the poles; worlds have both land and sea.
- **Chaos** — a one-unit seed perturbation provably grows over time.

---

## Project layout

```
src/
├── rng.rs           Deterministic xoshiro256** RNG + per-stream derivation
├── noise.rs         Coherent value noise / fBm for terrain & climate
├── grid.rs          Struct-of-arrays cellular-automaton substrate
├── tectonics.rs     Plates, drift, fractal relief
├── climate.rs       Temperature, rainfall, Whittaker biomes
├── civilization.rs  The agent layer: growth, expansion, war, collapse
├── economy.rs       Global supply/demand market
├── genealogy.rs     Dynasties as arena trees + B-tree index
├── chronicle.rs     History as a causal DAG + chronological B-tree
├── world.rs         The complete in-memory universe aggregate
├── engine.rs        World generation + master tick scheduler
├── snapshot.rs      Freeze / thaw / fork universes
├── analysis.rs      Deterministic-chaos (butterfly-effect) tooling
├── render.rs        Headless ASCII maps + PPM image export
├── config.rs        Every tunable knob of a run
├── lib.rs           Library crate root
└── main.rs          The `macroverse` CLI
```

---

## Contributing

Issues and pull requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Run `cargo fmt`, `cargo clippy` and `cargo test` before submitting.

## License

[MIT](LICENSE) © Elian Alfonso Lopez Preciado
