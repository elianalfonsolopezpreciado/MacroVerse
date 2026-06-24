# Changelog

All notable changes to MacroVerse are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/), and the project aims to follow
[Semantic Versioning](https://semver.org/).

## [0.1.0] — 2026-06-23

The first public release: a complete, deterministic, headless universe engine.

### Added

- **Deterministic core** — portable xoshiro256\*\* RNG with per-stream
  derivation (`Rng::derive`) for reproducible parallel simulation, and coherent
  value/fBm/ridged noise.
- **Physical systems** — plate tectonics (Voronoi plates, drift, convergent
  uplift / divergent rifting, fractal relief, minerals) and a climate model
  (latitude + altitude temperature, circulation-band precipitation, Whittaker
  biomes, fertility) running as Rayon data-parallel passes.
- **Agent layer** — civilizations that arise, expand cell-by-cell as a cellular
  automaton, grow logistically, advance in technology, trade on a global market,
  wage war, suffer disasters, and collapse.
- **Economy** — a global supply/demand market clearing food, ore and goods.
- **Genealogy** — dynasties as arena trees with a `BTreeMap` membership index,
  ruler mortality and succession.
- **Chronicle** — history as a causal DAG with a chronological `BTreeMap` index
  and backward causal-chain queries.
- **World & engine** — a single in-memory `World` aggregate and a tick scheduler
  running each subsystem at its natural cadence.
- **Snapshots** — JSON freeze/thaw plus alternate-timeline `fork`.
- **Analysis** — a deterministic-chaos / butterfly-effect demonstrator.
- **Headless visualization** — ASCII maps (biome / elevation / political /
  temperature) and PPM image export.
- **CLI** — `new`, `run`, `inspect`, `map`, `chronicle`, `dynasty`, `export`,
  `chaos`, `bench`.
- **Documentation** — architecture, simulation model, data-structures and CLI
  references, in English and Spanish.
- **37 tests** covering determinism, the physical systems, the data structures,
  snapshots and chaos.

[0.1.0]: https://github.com/elianalfonsolopezpreciado/MacroVerse/releases/tag/v0.1.0
