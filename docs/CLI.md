# CLI Reference

The `macroverse` binary is a thin, scriptable front-end over the engine. Build
it with `cargo build --release`; the binary lands at
`target/release/macroverse`. Every command supports `--help`.

```
macroverse <COMMAND> [OPTIONS]
```

## World-generation options (shared)

These flags are accepted by `new`, `run` (when generating), `chaos` and `bench`:

| Flag | Default | Meaning |
|---|---|---|
| `--width <N>` | `256` | World width in cells. The X axis wraps (cylinder). |
| `--height <N>` | `160` | World height in cells. Bounded by the poles. |
| `--seed <N>` | `12648430` (`0xC0FFEE`) | Master seed. The universe is a pure function of this. |
| `--plates <N>` | `14` | Number of tectonic plates. |

---

## `new` — generate a universe

Generates a fresh world and writes a snapshot. Optionally simulates it first.

```bash
macroverse new [GEN OPTIONS] [--ticks <N>] [--out <PATH>]
```

| Flag | Default | Meaning |
|---|---|---|
| `--ticks <N>` | `0` | Generations of history to simulate before saving. |
| `--out <PATH>` | `world.mvw.json` | Snapshot output path. |

```bash
# A 320×200 world, 3000 generations of history, saved to epic.mvw.json
macroverse new --width 320 --height 200 --seed 7 --ticks 3000 --out epic.mvw.json
```

---

## `run` — advance a world

Continues an existing snapshot, or generates a new world if `--input` is
omitted, for `--ticks` more generations.

```bash
macroverse run [--input <PATH>] [GEN OPTIONS] [--ticks <N>] [--out <PATH>]
```

| Flag | Default | Meaning |
|---|---|---|
| `--input <PATH>` | *(none)* | Snapshot to continue. If omitted, a new world is generated from the GEN options. |
| `--ticks <N>` | `1000` | Generations to simulate. |
| `--out <PATH>` | `world.mvw.json` | Where to write the result. |

```bash
# Continue an existing universe for another 1000 years of history
macroverse run --input epic.mvw.json --ticks 1000 --out epic.mvw.json
```

A live status line prints realms / population / events during long runs, plus a
throughput summary at the end.

---

## `inspect` — summary statistics

```bash
macroverse inspect <PATH>
```

Prints seed, size, age, land fraction, current warming, living vs total realms,
population, dynasty and people counts, history size, market prices, the dominant
power, and a biome histogram.

---

## `map` — ASCII map

```bash
macroverse map <PATH> [--view <VIEW>] [--width <N>] [--height <N>]
```

| Flag | Default | Meaning |
|---|---|---|
| `--view <VIEW>` | `biome` | One of `biome`, `elevation`, `political`, `temperature`. |
| `--width <N>` | `120` | Max characters wide (the map is downsampled to fit). |
| `--height <N>` | `48` | Max characters tall. |

- **biome** — `~` ocean, `*` ice, `.` tundra, `t` taiga, `,` grassland, `f`
  forest, `:` desert, `s` savanna, `#` rainforest, `^` mountain.
- **political** — `~` sea, `.` unclaimed land, letters/digits per realm.
- **elevation / temperature** — a ` .:-=+*#%@` ramp from low/cold to high/hot.

---

## `chronicle` — the timeline

```bash
macroverse chronicle <PATH> [--tail <N>] [--civ <ID>] [--causes <EVENT_ID>]
```

| Flag | Meaning |
|---|---|
| `--tail <N>` | Show only the last N events. |
| `--civ <ID>` | Show only events concerning civilization `ID`. |
| `--causes <EVENT_ID>` | Print the causal chain that led to a specific event (walks the DAG backwards). |

```bash
macroverse chronicle epic.mvw.json --tail 30
macroverse chronicle epic.mvw.json --civ 1
macroverse chronicle epic.mvw.json --causes 4096
```

---

## `dynasty` — a ruling house

```bash
macroverse dynasty <PATH> --civ <ID>
```

Prints the dynasty name, founding tick, member count, the current ruler, and the
ruler's lineage with birth/death and reign ticks.

---

## `export` — image output

```bash
macroverse export <PATH> [--out <PATH>]
```

Writes a colour **PPM** (`P6`) image of the world — biomes tinted by realm
ownership. PPM is a trivially simple raster format every image viewer and
converter reads. Default output: `world.ppm`.

```bash
macroverse export epic.mvw.json --out epic.ppm
# convert with ImageMagick if you like: magick epic.ppm epic.png
```

---

## `chaos` — the butterfly effect

```bash
macroverse chaos [GEN OPTIONS] [--ticks <N>] [--epsilon <N>] [--every <N>]
```

| Flag | Default | Meaning |
|---|---|---|
| `--ticks <N>` | `800` | Generations to run both universes. |
| `--epsilon <N>` | `1` | Seed difference applied to the second universe. |
| `--every <N>` | `50` | Sample divergence every N ticks. |

Runs two universes with seeds `seed` and `seed + epsilon` and prints how their
territory, population and realm counts diverge over time.

---

## `bench` — throughput

```bash
macroverse bench [GEN OPTIONS] [--ticks <N>]
```

Times world-generation and simulation and reports ticks/second and
cell-updates/second. Use it to size a world against your hardware:

```bash
macroverse bench --width 1024 --height 640 --ticks 200
```

---

## Exit codes

`0` on success; `1` on error (with a message on stderr — e.g. a missing snapshot
file or an unknown map view).
