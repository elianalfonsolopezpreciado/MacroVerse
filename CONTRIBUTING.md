# Contributing to MacroVerse

Thanks for your interest! MacroVerse is a deterministic simulation engine, and
that property is sacred — most of the contribution guidelines exist to protect
it.

## Getting set up

```bash
git clone https://github.com/elianalfonsolopezpreciado/MacroVerse.git
cd MacroVerse
cargo build
cargo test
```

A recent stable Rust toolchain (1.74+) is all you need. The only dependencies
are Rayon, Serde and Clap.

## Before you open a pull request

Please run all three:

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

## The golden rule: keep it deterministic

A universe must remain a pure function of `(seed, config)`. Concretely:

- **Never** call `std::time`, the OS RNG, thread ids, or hash-map iteration order
  in simulation logic. All randomness must flow from `Rng` / `Rng::derive`.
- When adding parallel work, derive a per-unit RNG stream from
  `(seed, system_id, tick, index)` — do **not** share a mutable `Rng` across
  Rayon workers.
- Any new subsystem that adds state to `World` must derive `Serialize` and
  `Deserialize`, and should be covered by a determinism test of the form
  "two runs with the same seed produce identical results".

There is a determinism test per system already (`*::tests::*deterministic*`);
copy that pattern.

## Recording history

If your subsystem produces narratively significant events, record them in the
`Chronicle` with their `causes`. Keeping cause-and-effect explicit is the whole
point of the engine — a change that mutates the world silently is a bug.

## Style

- Match the surrounding code: small free functions, doc-comments (`//!` module,
  `///` item) that explain *why*, not just *what*.
- Prefer `BTreeMap` over `HashMap` anywhere iteration order could affect output.
- Keep dependencies minimal; implementing a small algorithm from scratch is
  usually preferable to pulling a crate.

## Reporting bugs

Open an issue with the **seed, config and command** that reproduces it — because
the engine is deterministic, that is always enough to reproduce exactly.
