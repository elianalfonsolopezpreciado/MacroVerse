//! Civilizations — the agent layer that turns geography into history.
//!
//! Each [`Civ`] is an agent that claims territory on the grid, grows its
//! population toward the carrying capacity of the land it holds, produces and
//! trades commodities, wages war on its neighbours, suffers disasters, and is
//! ruled by a dynasty whose successions are recorded in the genealogy.
//!
//! The whole layer behaves as a cellular automaton at the macro scale: realms
//! expand cell by cell into the most fertile neighbouring land, and contract
//! when they collapse. Every consequential moment is written to the
//! [`Chronicle`] with its causes, so the resulting history is internally
//! consistent and explainable — which is the entire point of MacroVerse.

use crate::chronicle::{Chronicle, EventId, EventKind};
use crate::genealogy::{DynastyId, Genealogy, PersonId};
use crate::grid::Grid;
use crate::names;
use crate::rng::Rng;
use crate::world::World;
use serde::{Deserialize, Serialize};

/// People supported per unit of cell fertility at tech level 1.
const PEOPLE_PER_FERTILITY: f64 = 9000.0;

/// A nation/empire agent.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Civ {
    pub id: u32,
    pub name: String,
    pub alive: bool,
    pub founded_tick: u64,
    pub dead_tick: Option<u64>,

    /// Capital cell index.
    pub capital: usize,
    /// All grid cells this civ controls.
    pub cells: Vec<usize>,

    pub population: u64,
    pub wealth: f64,
    pub tech: f32,
    pub aggression: f32,
    /// Internal cohesion in `[0, 1]`; collapses when it hits zero.
    pub stability: f32,

    pub dynasty: DynastyId,
    pub ruler: PersonId,
    pub ruler_born: u64,
    /// Founding event id, root of this civ's causal history.
    pub founding_event: EventId,
}

impl Civ {
    /// Carrying capacity given the land it holds, its technology and the
    /// current climate stress.
    pub fn capacity(&self, grid: &Grid, warming: f32) -> f64 {
        let mut fert = 0.0f64;
        for &c in &self.cells {
            fert += grid.fertility[c] as f64;
        }
        // Climate stress: deviation from a temperate optimum hurts yields.
        let climate_penalty = (1.0 - warming.abs() as f64 * 1.5).clamp(0.3, 1.0);
        fert * PEOPLE_PER_FERTILITY * (0.6 + 0.4 * self.tech as f64) * climate_penalty
    }

    /// Military power for conflict resolution.
    pub fn power(&self) -> f64 {
        (self.population as f64).sqrt() * self.tech as f64 * (0.5 + self.aggression as f64)
    }
}

/// Advance the civilization layer (and the economy it drives) by one tick.
pub fn step(world: &mut World) {
    // Disjoint mutable borrows of each field so the helpers below can run
    // without the borrow checker seeing the whole `World` borrowed at once.
    let World {
        config,
        tick,
        grid,
        civs,
        genealogy,
        chronicle,
        economy,
        warming,
        ..
    } = &mut *world;
    let now = *tick;
    let warming = *warming;
    let mut rng = Rng::derive(config.seed, 0xC1F, now, 0);

    // --- 1. Growth, production, technology, succession --------------------
    let mut supply = [0.0f64; 3];
    let mut demand = [0.0f64; 3];

    for civ in civs.iter_mut() {
        if !civ.alive {
            continue;
        }
        let cap = civ.capacity(grid, warming);

        // Logistic population growth toward capacity.
        let pop = civ.population as f64;
        let growth = config.growth_rate as f64 * pop * (1.0 - pop / cap.max(1.0));
        let new_pop = (pop + growth).max(0.0);
        civ.population = new_pop as u64;

        // Technology slowly advances, faster when populous and wealthy.
        let tech_gain = 0.0008 * (1.0 + (civ.population as f32 / 1.0e6).min(5.0));
        civ.tech = (civ.tech + tech_gain).min(8.0);

        // Stability erodes when overpopulated, recovers when there's slack.
        let pressure = (pop / cap.max(1.0)) as f32;
        civ.stability = (civ.stability + (0.85 - pressure) * 0.05).clamp(0.0, 1.0);

        // Production & demand, expressed in the same "people" units so the
        // market clears at meaningful, fluctuating prices. Food output is the
        // land's capacity to feed people; population is the demand for it.
        let mut land_fert = 0.0;
        let mut land_ore = 0.0;
        for &c in &civ.cells {
            land_fert += grid.fertility[c] as f64;
            land_ore += grid.minerals[c] as f64;
        }
        let tech = civ.tech as f64;
        let food_prod = land_fert * PEOPLE_PER_FERTILITY * (0.6 + 0.4 * tech);
        let ore_prod = land_ore * 1_500.0 * (0.5 + 0.3 * tech);
        // Manufacturing turns food surplus + ore into goods, gated by tech.
        let goods_prod = food_prod.min(ore_prod * 2.0) * 0.08 * tech;
        let pop = civ.population as f64;

        supply[0] += food_prod;
        supply[1] += ore_prod;
        supply[2] += goods_prod;
        // People eat food, industry consumes ore, everyone wants goods.
        demand[0] += pop;
        demand[1] += ore_prod * 0.7 + pop * 0.05;
        demand[2] += pop * 0.6;

        // Wealth accrues from production valued at current prices (scaled down
        // to keep the numbers human-readable).
        let revenue = (food_prod * economy.price_food
            + ore_prod * economy.price_ore
            + goods_prod * economy.price_goods)
            * 1.0e-6;
        civ.wealth += revenue - pop * 0.5e-6;
        economy.total_wealth += revenue;

        // Ruler mortality & succession.
        succession(civ, genealogy, chronicle, now, &mut rng);
    }

    // --- 2. Settle the global market -------------------------------------
    economy.settle(supply, demand);

    // --- 3. Territorial expansion (cellular-automaton spread) -------------
    for i in 0..civs.len() {
        if !civs[i].alive {
            continue;
        }
        let cap = civs[i].capacity(grid, warming);
        let pressure = civs[i].population as f64 / cap.max(1.0);
        // Crowded, stable realms push outward.
        if pressure > 0.5 && civs[i].stability > 0.25 {
            expand(i, civs, grid, chronicle, now);
        }
    }

    // --- 4. War & conquest -----------------------------------------------
    for i in 0..civs.len() {
        if !civs[i].alive {
            continue;
        }
        if rng.chance(config.war_rate * civs[i].aggression) {
            wage_war(i, civs, grid, chronicle, now, &mut rng);
        }
    }

    // --- 5. Natural disasters --------------------------------------------
    if rng.chance(config.disaster_rate) && !civs.is_empty() {
        disaster(civs, chronicle, now, &mut rng);
    }

    // --- 6. Collapse checks ----------------------------------------------
    for i in 0..civs.len() {
        if civs[i].alive
            && (civs[i].population < config.collapse_threshold || civs[i].stability <= 0.001)
        {
            collapse(i, civs, grid, genealogy, chronicle, now);
        }
    }

    // --- 7. Spontaneous genesis of new civilizations ---------------------
    if rng.chance(config.spawn_rate) {
        try_spawn(civs, grid, genealogy, chronicle, now, &mut rng);
    }
}

/// Handle ruler death and the accession of an heir.
fn succession(civ: &mut Civ, gen: &mut Genealogy, chron: &mut Chronicle, now: u64, rng: &mut Rng) {
    // Occasionally the dynasty produces a new child (a future heir).
    if rng.chance(0.06) {
        let name = names::person_name(rng, 2);
        gen.add_child(civ.ruler, name, now);
    }

    let age = now.saturating_sub(civ.ruler_born);
    // Lifespan ~ 45–80 "ticks"; mortality rises sharply with age.
    let mortality = ((age as f32 - 45.0) / 35.0).clamp(0.0, 1.0) * 0.25 + 0.005;
    if rng.chance(mortality) {
        gen.record_death(civ.ruler, now);
        // Choose an heir among living dynasty members, else found a new line.
        let heir = gen
            .living_members(civ.dynasty)
            .into_iter()
            .find(|&p| p != civ.ruler);
        let new_ruler: PersonId = match heir {
            Some(p) => p,
            None => {
                let name = names::person_name(rng, 2);
                gen.add_child(civ.ruler, name, now)
            }
        };
        gen.record_accession(new_ruler, now);
        let ruler_name = gen.person(new_ruler).name.clone();
        civ.ruler = new_ruler;
        civ.ruler_born = now.saturating_sub(rng.range_u32(0, 30) as u64);
        // A succession briefly dents stability.
        civ.stability = (civ.stability - 0.1).max(0.0);
        chron.record(
            now,
            EventKind::Succession,
            Some(civ.id),
            format!("{} accedes to the throne of {}", ruler_name, civ.name),
            vec![civ.founding_event],
        );
    }
}

/// Claim the most fertile unowned habitable cell adjacent to the civ.
fn expand(i: usize, civs: &mut [Civ], grid: &mut Grid, chron: &mut Chronicle, now: u64) {
    let mut best: Option<usize> = None;
    let mut best_fert = 0.0f32;
    // Scan the frontier. (Cloned ids avoid borrowing civs while mutating grid.)
    for &cell in &civs[i].cells {
        for n in grid.neighbors4(cell) {
            if grid.owner[n] == 0 && grid.biome[n].habitable() {
                let f = grid.fertility[n];
                if f > best_fert {
                    best_fert = f;
                    best = Some(n);
                }
            }
        }
    }
    if let Some(cell) = best {
        let civ = &mut civs[i];
        grid.owner[cell] = civ.id;
        civ.cells.push(cell);
        // A migration is notable only when the realm is young & small.
        if civ.cells.len() == 6 {
            chron.record(
                now,
                EventKind::Migration,
                Some(civ.id),
                format!("{} expands beyond its heartland", civ.name),
                vec![civ.founding_event],
            );
        }
    }
}

/// Attempt to seize a border cell from a neighbouring civilization.
fn wage_war(
    i: usize,
    civs: &mut [Civ],
    grid: &mut Grid,
    chron: &mut Chronicle,
    now: u64,
    rng: &mut Rng,
) {
    // Find an enemy bordering us.
    let mut target_cell = None;
    let mut enemy_id = 0u32;
    'outer: for &cell in &civs[i].cells {
        for n in grid.neighbors4(cell) {
            let o = grid.owner[n];
            if o != 0 && o != civs[i].id {
                target_cell = Some(n);
                enemy_id = o;
                break 'outer;
            }
        }
    }
    let Some(cell) = target_cell else {
        return;
    };
    let enemy_idx = match civs.iter().position(|c| c.id == enemy_id && c.alive) {
        Some(x) => x,
        None => return,
    };

    let attacker_power = civs[i].power();
    let defender_power = civs[enemy_idx].power();
    // Probabilistic battle weighted by power.
    let p_win = (attacker_power / (attacker_power + defender_power + 1.0)) as f32;
    let founding = civs[i].founding_event;
    let attacker_name = civs[i].name.clone();
    let defender_name = civs[enemy_idx].name.clone();

    let war_event = chron.record(
        now,
        EventKind::War,
        Some(civs[i].id),
        format!("{attacker_name} wars upon {defender_name}"),
        vec![founding],
    );

    if rng.chance(p_win) {
        // Transfer the cell.
        grid.owner[cell] = civs[i].id;
        if let Some(pos) = civs[enemy_idx].cells.iter().position(|&c| c == cell) {
            civs[enemy_idx].cells.swap_remove(pos);
        }
        civs[i].cells.push(cell);
        // Casualties & instability for the loser.
        civs[enemy_idx].population = (civs[enemy_idx].population as f64 * 0.92) as u64;
        civs[enemy_idx].stability = (civs[enemy_idx].stability - 0.15).max(0.0);
        if civs[enemy_idx].cells.is_empty() || cell == civs[enemy_idx].capital {
            chron.record(
                now,
                EventKind::Conquest,
                Some(civs[i].id),
                format!("{attacker_name} conquers the capital of {defender_name}"),
                vec![war_event],
            );
        }
    } else {
        // Failed offensive costs the attacker.
        civs[i].population = (civs[i].population as f64 * 0.96) as u64;
        civs[i].stability = (civs[i].stability - 0.08).max(0.0);
    }
}

/// A localized catastrophe striking one civilization.
fn disaster(civs: &mut [Civ], chron: &mut Chronicle, now: u64, rng: &mut Rng) {
    let living: Vec<usize> = (0..civs.len()).filter(|&i| civs[i].alive).collect();
    if living.is_empty() {
        return;
    }
    let idx = living[rng.below(living.len())];
    let severity = rng.range_f32(0.1, 0.45);
    civs[idx].population = (civs[idx].population as f64 * (1.0 - severity as f64)) as u64;
    civs[idx].stability = (civs[idx].stability - severity * 0.4).max(0.0);
    let kinds = ["plague", "famine", "earthquake", "great flood", "drought"];
    let what = kinds[rng.below(kinds.len())];
    chron.record(
        now,
        EventKind::Disaster,
        Some(civs[idx].id),
        format!("A {what} ravages {}", civs[idx].name),
        vec![civs[idx].founding_event],
    );
}

/// Collapse a civilization: release its land and record the fall.
fn collapse(
    i: usize,
    civs: &mut [Civ],
    grid: &mut Grid,
    gen: &mut Genealogy,
    chron: &mut Chronicle,
    now: u64,
) {
    let id = civs[i].id;
    for &c in &civs[i].cells {
        if grid.owner[c] == id {
            grid.owner[c] = 0;
            grid.population[c] = 0;
        }
    }
    let founding = civs[i].founding_event;
    let lifespan = now.saturating_sub(civs[i].founded_tick);
    let name = civs[i].name.clone();
    gen.record_death(civs[i].ruler, now);
    civs[i].alive = false;
    civs[i].dead_tick = Some(now);
    civs[i].cells.clear();
    civs[i].population = 0;
    chron.record(
        now,
        EventKind::Collapse,
        Some(id),
        format!("{name} collapses after {lifespan} generations"),
        vec![founding],
    );
}

/// Try to found a brand-new civilization on a promising unclaimed cell.
fn try_spawn(
    civs: &mut Vec<Civ>,
    grid: &mut Grid,
    gen: &mut Genealogy,
    chron: &mut Chronicle,
    now: u64,
    rng: &mut Rng,
) {
    // Sample a handful of random cells and settle the best habitable one.
    let mut best: Option<usize> = None;
    let mut best_fert = 0.25f32; // require a minimum viability
    for _ in 0..24 {
        let c = rng.below(grid.len());
        if grid.owner[c] == 0 && grid.biome[c].habitable() && grid.fertility[c] > best_fert {
            best_fert = grid.fertility[c];
            best = Some(c);
        }
    }
    let Some(cell) = best else {
        return;
    };

    let id = civs.len() as u32 + 1; // ids start at 1 (0 == unclaimed)
    let realm = names::realm_name(rng);
    let dynasty_name = names::dynasty_name(rng);
    let founder_name = names::person_name(rng, 2);
    let (dynasty, founder) = gen.found_dynasty(dynasty_name, founder_name, now);

    let founding = chron.record(
        now,
        EventKind::Founding,
        Some(id),
        format!("The realm of {realm} is founded"),
        vec![],
    );

    grid.owner[cell] = id;
    civs.push(Civ {
        id,
        name: realm,
        alive: true,
        founded_tick: now,
        dead_tick: None,
        capital: cell,
        cells: vec![cell],
        population: 1_000,
        wealth: 0.0,
        tech: 1.0,
        aggression: rng.range_f32(0.1, 0.9),
        stability: rng.range_f32(0.6, 0.95),
        dynasty,
        ruler: founder,
        ruler_born: now.saturating_sub(rng.range_u32(20, 40) as u64),
        founding_event: founding,
    });
}

#[cfg(test)]
mod tests {
    use crate::engine::Engine;

    #[test]
    fn civilizations_emerge_and_history_accumulates() {
        let mut eng = Engine::new(crate::config::SimConfig::small(7));
        eng.run(400);
        // Some civilizations should have arisen and some history recorded.
        assert!(!eng.world.civs.is_empty(), "no civilizations ever spawned");
        assert!(!eng.world.chronicle.is_empty(), "no events recorded");
        // Every owned cell must point back to a real civ id.
        for i in 0..eng.world.grid.len() {
            let o = eng.world.grid.owner[i];
            if o != 0 {
                assert!(eng.world.civs.iter().any(|c| c.id == o));
            }
        }
    }

    #[test]
    fn determinism_two_runs_match() {
        let mut a = Engine::new(crate::config::SimConfig::small(99));
        let mut b = Engine::new(crate::config::SimConfig::small(99));
        a.run(300);
        b.run(300);
        assert_eq!(a.world.tick, b.world.tick);
        assert_eq!(a.world.civs.len(), b.world.civs.len());
        assert_eq!(a.world.chronicle.len(), b.world.chronicle.len());
        assert_eq!(a.world.total_population(), b.world.total_population());
    }
}
