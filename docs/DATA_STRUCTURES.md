# Data Structures

MacroVerse is, under the hood, a study in choosing the right data structure for
a large, in-memory, parallel simulation. This document explains each choice and
why it matters.

---

## The grid: struct-of-arrays (SoA)

The world is a `width × height` lattice. The naive layout is an **array of
structs** — `Vec<Cell>` where each `Cell` bundles elevation, temperature,
biome, owner and so on. MacroVerse instead uses a **struct of arrays**: one flat
`Vec` per field (`elevation: Vec<f32>`, `biome: Vec<Biome>`, `owner: Vec<u32>`,
…), all indexed by `y * width + x`.

Why:

- **Cache efficiency.** The simulation sweeps one field at a time (recompute all
  temperatures, then all biomes). With SoA each sweep touches a single
  contiguous array — every cache line is fully used. With AoS each sweep strides
  over unrelated fields, wasting most of every cache line.
- **Vectorization & parallelism.** A `Vec<f32>` of elevations is trivially
  handed to Rayon (`into_par_iter`) and is amenable to SIMD; an array of mixed
  structs is neither.
- **Cheap layers.** Adding a new world layer is just another `Vec`, with no
  churn to a central struct and no per-cell padding.

The grid is **cylindrical**: the X axis wraps (east meets west) and the Y axis
is bounded by the poles. `idx(x, y)` wraps X with a modulo; `neighbors4`
returns 4 neighbours in the interior and 3 along the poles.

```rust
pub struct Grid {
    pub width: usize, pub height: usize, pub sea_level: f32,
    pub elevation: Vec<f32>, pub plate: Vec<u16>,
    pub temperature: Vec<f32>, pub precipitation: Vec<f32>,
    pub biome: Vec<Biome>, pub fertility: Vec<f32>, pub minerals: Vec<f32>,
    pub owner: Vec<u32>, pub population: Vec<u32>,
}
```

---

## Dynasties: arena-allocated trees

A dynasty is a tree of people, and people reference their parent and children.
In many languages you'd reach for pointers or `Rc<RefCell<Person>>`; in Rust
that fights the borrow checker and fragments memory. MacroVerse uses the
idiomatic alternative: an **arena**.

All `Person`s live in one `Vec<Person>` and refer to each other by **integer
id** (`PersonId = u32`), which is just an index into the arena:

```rust
pub struct Person {
    pub id: PersonId,
    pub parent: Option<PersonId>,
    pub children: Vec<PersonId>,
    pub reign: Option<(u64, Option<u64>)>,
    // …
}
```

Benefits: contiguous storage (cache-friendly, one allocation that grows),
trivially `Clone`/`Serialize`, no reference-counting overhead, no borrow-checker
gymnastics. Walking a lineage is a simple loop following `parent` indices;
counting descendants is a depth-first traversal over the arena.

---

## Dynasty membership & timelines: B-trees

Two indices use `std::collections::BTreeMap` — a genuine B-tree:

- **`by_dynasty: BTreeMap<DynastyId, Vec<PersonId>>`** in `Genealogy` — "give me
  every member of House X" in `O(log n)`, with members in birth order.
- **`by_tick: BTreeMap<u64, Vec<EventId>>`** in `Chronicle` — gives a
  **chronologically ordered** timeline for free, and supports range queries like
  "every event between tick 800 and 900" (`events.between(800, 900)`) in
  `O(log n + k)`.

A B-tree (rather than a hash map) is the right tool here precisely because we
want **ordered iteration and range scans**, which a hash map cannot provide.

---

## History: a causal DAG

The `Chronicle` is more than a list — it is a **directed acyclic graph** of
cause and effect. Each `Event` stores the ids of the events that directly caused
it:

```rust
pub struct Event {
    pub id: EventId, pub tick: u64, pub kind: EventKind,
    pub civ: Option<u32>, pub text: String,
    pub causes: Vec<EventId>,   // ← DAG edges, pointing backwards in time
}
```

Edges always point to **earlier** events, so the graph is acyclic by
construction. `causal_chain(id)` runs a breadth-first traversal backwards over
these edges to answer *"what led to this?"* — the feature that makes the
generated history explainable rather than a flat log. The CLI exposes it as
`chronicle --causes <id>`.

---

## The RNG and parallel determinism

Reproducibility is the foundation of the whole project, and it must survive
multi-threading. The RNG is a custom **xoshiro256\*\*** generator seeded via
**SplitMix64** (`rng.rs`) — both public-domain, portable, and producing an
identical byte stream on every platform (unlike the system `rand` source).

The key primitive is `Rng::derive(seed, a, b, c)`: a *pure function* that forks
an independent stream from the master seed and three coordinates. Parallel work
never shares a mutable generator (whose interleaving across threads would be
non-deterministic); instead each unit derives its own:

```rust
// Deterministic regardless of which thread runs this cell, or when.
let mut rng = Rng::derive(seed, SYSTEM_ID, tick, cell_index);
```

This is what allows `tectonics` and `climate` to run as Rayon
`into_par_iter().map(...)` passes while still producing the exact same world on
1 core or 64.

---

## The world snapshot

`World` derives `Serialize`/`Deserialize`, so the entire universe — grid, civs,
genealogy arena, chronicle DAG, economy — serializes to a single JSON document.
JSON (over a binary format) is chosen deliberately: a worldbuilder's universe
file should be **inspectable, diff-able and shareable**. `snapshot::fork` then
clones a `World` and swaps its seed to spawn an independent alternate timeline.

---

## Complexity summary

| Operation | Structure | Cost |
|---|---|---|
| Per-field cell sweep | SoA `Vec` | `O(n)`, cache-optimal, parallel |
| Neighbour lookup | flat index arithmetic | `O(1)` |
| "Members of dynasty X" | `BTreeMap` index | `O(log d + k)` |
| "Events in tick range" | `BTreeMap` index | `O(log e + k)` |
| Walk a lineage | arena `parent` links | `O(depth)` |
| "What caused event E" | DAG BFS | `O(V + E)` over ancestors |
| Save / load / fork world | Serde + clone | `O(state size)` |
