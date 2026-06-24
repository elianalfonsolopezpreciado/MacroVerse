# Architecture

MacroVerse is a deterministic, headless simulation engine. This document
describes how the pieces fit together. For the *rules* each system applies see
[SIMULATION_MODEL.md](SIMULATION_MODEL.md); for the data-structure rationale see
[DATA_STRUCTURES.md](DATA_STRUCTURES.md).

## Design goals

1. **Determinism above all.** A universe is a pure function of `(seed, config)`.
   The same inputs produce a byte-identical world on any machine, any OS, any
   number of threads. This is the non-negotiable property that makes MacroVerse
   useful for *validating* lore: a fact about the world is stable and citable.
2. **Everything resident in memory.** The complete state of the universe — the
   grid, every agent, the full genealogy, all of history — is a single
   serializable `World` value. No streaming, no database. This is what lets the
   engine iterate at hundreds of millions of cell-updates per second, and it is
   why the project is framed around large-RAM hardware.
3. **Headless and scriptable.** No GUI. The engine is a library; the `macroverse`
   binary is a thin CLI over it. Worlds are plain JSON snapshots you can diff,
   inspect and share.
4. **Composable systems at different cadences.** Geology, climate, politics and
   economics each advance on their own clock, mirroring how those processes
   operate at vastly different timescales in reality.

## The tick pipeline

`Engine::step` advances the whole universe by one tick:

```text
Engine::step(tick)
│
├─ 1. warming = geo_warming(tick)            // slow sinusoidal climate cycle
│
├─ 2. if tick % climate_interval == 0:       // slow cadence
│        tectonics::drift(grid, plates)       //   accumulate crustal stress
│        climate::update(grid, warming)       //   recompute temp/rain/biomes  (Rayon)
│
├─ 3. civilization::step(world)               // every tick
│        ├─ growth, technology, production, succession
│        ├─ economy.settle(supply, demand)    //   clear the global market
│        ├─ expansion (cellular-automaton spread)
│        ├─ war & conquest
│        ├─ disasters
│        ├─ collapse checks
│        └─ spontaneous genesis of new realms
│
└─ 4. tick += 1
```

The split in step 2 matters: the physical layers are the expensive,
embarrassingly-parallel passes, and they change slowly, so running them every
`climate_interval` ticks (default 25) keeps them off the hot path while the
cheap, inherently-sequential political layer runs every tick.

## Module map

| Module | Responsibility | Key types |
|---|---|---|
| `rng` | Deterministic, portable PRNG and per-stream derivation. | `Rng` |
| `noise` | Coherent value noise / fBm / ridged noise. | `Noise` |
| `grid` | The struct-of-arrays cellular-automaton substrate. | `Grid`, `Biome` |
| `tectonics` | Plate generation, drift, fractal relief, minerals. | `Plate`, `PlateKind` |
| `climate` | Temperature, precipitation, biome & fertility classification. | (functions) |
| `civilization` | The agent layer: realms grow, expand, trade, war, collapse. | `Civ` |
| `economy` | A single global supply/demand market. | `Economy`, `Commodity` |
| `genealogy` | Dynasties as arena trees with a B-tree membership index. | `Genealogy`, `Person`, `Dynasty` |
| `chronicle` | History as a causal DAG with a chronological B-tree. | `Chronicle`, `Event`, `EventKind` |
| `world` | The complete in-memory universe aggregate. | `World` |
| `engine` | World generation and the master tick scheduler. | `Engine` |
| `snapshot` | Freeze / thaw / fork universes (Serde JSON). | (functions) |
| `analysis` | Deterministic-chaos / butterfly-effect tooling. | `Divergence` |
| `render` | Headless ASCII maps and PPM image export. | `MapView` |
| `config` | Every tunable knob of a run. | `SimConfig` |

## Data flow & ownership

`World` owns everything and is the unit of serialization:

```text
World
├── config:    SimConfig          (the rules this universe was grown under)
├── tick:      u64
├── grid:      Grid               (SoA: elevation, plate, temp, biome, owner, …)
├── plates:    Vec<Plate>
├── civs:      Vec<Civ>           (each Civ owns a Vec<usize> of its cells)
├── genealogy: Genealogy          (arena of Person + BTreeMap index)
├── chronicle: Chronicle          (Vec<Event> DAG + BTreeMap<tick, …>)
├── economy:   Economy
└── warming:   f32
```

The civilization step needs simultaneous mutable access to several of these
sub-systems. Rather than fight the borrow checker with `Rc`/`RefCell`, it
**destructures `&mut World` once** into disjoint field borrows and passes those
to small free functions:

```rust
let World { grid, civs, genealogy, chronicle, economy, .. } = &mut *world;
```

This is idiomatic Rust: the borrow checker proves the field borrows don't
overlap, so the helpers run without runtime borrow bookkeeping.

## Determinism under parallelism

The subtle part of a parallel simulation is that thread interleaving is
non-deterministic — if workers share a mutable RNG, results vary run to run.
MacroVerse avoids this entirely: instead of sharing state, each parallel unit of
work **derives its own RNG stream** from the master seed and its coordinates:

```rust
let mut rng = Rng::derive(seed, system_id, tick, cell_index);
```

Because `derive` is a pure function, the stream a given cell sees is fixed no
matter which thread runs it or when. The same trick keeps the per-cell noise and
tectonic passes deterministic across any core count. See
[DATA_STRUCTURES.md](DATA_STRUCTURES.md#the-rng-and-parallel-determinism) for the
details.

## Snapshots & alternate timelines

`World: Serialize + Deserialize`, so the whole universe round-trips through JSON.
On top of that, `snapshot::fork` clones a world and swaps in a new master seed —
from that moment the two universes evolve independently. This is the mechanism
behind counterfactual history ("what if that war had gone the other way?") and
behind the chaos demonstrator.

## Extending the engine

The engine is intentionally modular. To add a new subsystem (say, religions or
trade routes):

1. Add its state to `World` (and derive `Serialize`/`Deserialize`).
2. Write a `your_system::step(world)` (or a parallel `update`) function.
3. Call it from `Engine::step` at the appropriate cadence.
4. Emit `Chronicle` events for anything narratively significant, linking causes.
5. Add tests asserting determinism and a sanity invariant.

Keeping every consequential change flowing through the `Chronicle` is what keeps
the resulting history explainable — the core promise of the project.
