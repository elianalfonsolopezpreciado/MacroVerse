# The Simulation Model

This document describes the *rules* MacroVerse applies — the physics, climate,
social and economic models. They are deliberately **macroscopic abstractions**:
the goal is a history that is internally coherent and explainable, not a
physically exact Earth simulation. Every formula below is implemented in the
corresponding module and exercised by tests.

Units are abstract. "Elevation" is roughly `[-1.5, 2.0]` with sea level chosen
per-world; "temperature" is a normalized field where the equator sits near `0.5`
and deep cold near `-1.5`; a "tick" is one generation of history.

---

## 1. Tectonics (`tectonics.rs`)

**Plates.** `num_plates` seed points are scattered uniformly. Each plate is
randomly **Continental** (45%) or **Oceanic** (55%) and given a drift velocity
sampled from an approximately Gaussian distribution. Every cell is assigned to
its nearest plate seed — a **Voronoi tessellation** — using cylindrical
(wrap-in-X) distance.

**Base relief.** A cell's initial elevation is:

```
elevation = base(plate.kind) + 0.45 · fBm(x,y) + 0.25 · max(0, ridged(x,y))
base(Continental) = +0.35     base(Oceanic) = -0.55
```

fBm gives organic large-scale relief; ridged noise adds sharp mountain belts.

**Sea level** is chosen so that ~65% of cells start underwater (a configurable
target), giving a realistic ~35% land fraction.

**Drift (per slow tick).** Plate seeds move by their velocity. At every cell on
a plate **boundary**, the relative velocity of the two plates is projected onto
the line joining their centres to get a *closing speed*:

```
closing = -(v_other - v_me) · n̂           (n̂ points from my centre to theirs)
Δelevation = closing · tectonic_rate
```

Converging plates (`closing > 0`) **raise** the crust into mountains; diverging
plates **lower** it into rifts and ocean basins. Elevation is clamped to
`[-1.5, 2.0]`. Over a long run this slowly reshapes coastlines and ranges.

**Minerals.** A separate noise field assigns each cell a mineral wealth in
`[0,1]`, the basis for later ore production.

---

## 2. Climate (`climate.rs`)

Recomputed every `climate_interval` ticks. For each cell:

**Temperature** falls from equator to pole and with altitude, plus a small noise
jitter and the global `warming` offset:

```
temperature = cos(latitude) − 0.5 − 0.6·altitude + 0.08·fBm + warming
```

**Precipitation** combines latitudinal circulation bands with noise and an
orographic factor (rain shadows on high inland ground, humidity near water):

```
band(|lat|): <12° → 0.95 (equatorial, wet)   12–32° → 0.30 (subtropical deserts)
             32–58° → 0.70 (temperate)        >58° → 0.35 (polar, dry)
precip = (0.6·band + 0.4·noise) · orographic
```

**Biomes** are then a Whittaker-style lookup on `(elevation, temperature,
precipitation)`: Ocean/Ice below sea level, Mountain above a height threshold,
and otherwise Tundra → Taiga → Grassland/Temperate Forest/Desert →
Savanna/Tropical Rainforest as temperature and moisture rise.

**Fertility** (the agricultural carrying capacity the agents live off) is the
biome's base fertility modulated by local moisture and warmth:

```
fertility = base_fertility(biome) · (0.5 + 0.5·moisture) · (0.4 + 0.6·warmth)
```

**The long climate cycle.** `geo_warming(tick)` is a sine wave of amplitude
`climate_swing` and period `climate_period`, so the whole world slowly cycles
through ice ages and warm periods. Cold/hot extremes lower fertility and stress
the civilizations above — a quiet but real driver of collapses.

---

## 3. Civilizations (`civilization.rs`)

The agent layer. A `Civ` owns a set of grid cells, a population, wealth,
technology, aggression, stability, and a ruling dynasty.

**Carrying capacity** of a realm is the fertility of its land, scaled by
technology and damped by climate stress:

```
capacity = Σ fertility(cell) · 9000 · (0.6 + 0.4·tech) · climate_penalty
```

**Population growth** is logistic toward that capacity:

```
Δpop = growth_rate · pop · (1 − pop / capacity)
```

**Technology** advances slowly, faster for large populations, capped at 8.

**Stability** (cohesion in `[0,1]`) erodes under population pressure and recovers
when there is slack; it also takes hits from lost wars, disasters and
successions. A realm whose stability reaches zero collapses.

**Expansion** is a **cellular automaton**: a crowded, stable realm claims the
single most fertile unclaimed, habitable cell on its frontier each tick. Empires
therefore grow organically along the best land.

**War & conquest.** With probability `war_rate · aggression`, a realm attacks a
bordering rival. The outcome is probabilistic, weighted by military power:

```
power = √pop · tech · (0.5 + aggression)
P(attacker wins) = power_a / (power_a + power_d)
```

A win transfers a border cell and inflicts casualties and instability on the
loser; taking the enemy capital is recorded as a **Conquest**. A failed
offensive costs the attacker population and stability.

**Disasters.** With probability `disaster_rate`, a random realm suffers a plague,
famine, earthquake, flood or drought, losing 10–45% of its population and
stability.

**Collapse.** When population drops below `collapse_threshold` or stability hits
zero, the realm dies: its land is released back to the unclaimed pool and its
fall is recorded with a lifespan.

**Genesis.** With probability `spawn_rate`, a new realm is founded on a promising
unclaimed cell, with a fresh dynasty and founding monarch.

---

## 4. Dynasties & succession (`genealogy.rs`)

Every realm is led by a dynasty — a tree of people. Each tick a ruler may sire a
child (a future heir). Rulers age and die with a mortality that rises sharply
after ~45 ticks of life. On a ruler's death the throne passes to a living
dynasty member if one exists, otherwise a new heir is born; the succession
briefly dents stability and is recorded in the chronicle. Reigns store their
start and end ticks, so lineages read like real regnal lists.

---

## 5. Economy (`economy.rs`)

A single global market clears three commodities — **food**, **ore** and
**goods** — each tick. Supply and demand are expressed in comparable "people"
units so prices are meaningful:

```
food_prod  = Σ fertility · 9000 · (0.6 + 0.4·tech)      demand_food  = population
ore_prod   = Σ minerals · 1500 · (0.5 + 0.3·tech)       demand_ore   = industry + construction
goods_prod = min(food, 2·ore) · 0.08 · tech             demand_goods = 0.6 · population
```

Each price moves 20% of the way toward its supply/demand-implied level per tick
and is bounded to `[0.1, 10]` for stability. The result is a coherent signal:
food is typically cheap and abundant, manufactured goods scarce and expensive,
and a realm's wealth reflects the value of what its land produces at current
prices. Wealth feeds back into nothing fatal yet — it is the natural hook for
future trade-route and prosperity mechanics.

---

## 6. Determinism & chaos (`analysis.rs`)

All randomness flows from the master seed via derived streams (see
[DATA_STRUCTURES.md](DATA_STRUCTURES.md)). Two runs with the same `(seed,
config)` are identical. Yet the system is highly **non-linear**: the `chaos`
tooling runs two universes whose seeds differ by a single unit and measures the
fraction of land cells whose ownership differs over time. That fraction grows
from a few percent to well over half within a few hundred ticks — a clean
demonstration of *sensitive dependence on initial conditions* in a fully
deterministic system.
