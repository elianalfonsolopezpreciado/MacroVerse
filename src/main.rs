//! `macroverse` — the headless command-line driver for the simulator.
//!
//! Subcommands let you generate universes, advance them, and interrogate the
//! history they produce: inspect statistics, print the chronicle and dynasty
//! trees, render ASCII/PPM maps, demonstrate deterministic chaos, and benchmark
//! throughput. Run `macroverse --help` (or `macroverse <cmd> --help`).

use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use macroverse::analysis;
use macroverse::config::SimConfig;
use macroverse::engine::Engine;
use macroverse::render::{self, MapView};
use macroverse::snapshot;
use macroverse::world::World;

#[derive(Parser)]
#[command(
    name = "macroverse",
    version,
    about = "Grow whole universes from a single seed — tectonics, climate, civilizations, economies and timelines.",
    long_about = None,
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Shared world-generation options.
#[derive(clap::Args, Clone)]
struct GenOpts {
    /// World width in cells (X wraps around the planet).
    #[arg(long, default_value_t = 256)]
    width: usize,
    /// World height in cells (bounded by the poles).
    #[arg(long, default_value_t = 160)]
    height: usize,
    /// Master seed — the universe is a pure function of this value.
    #[arg(long, default_value_t = 0xC0FFEE)]
    seed: u64,
    /// Number of tectonic plates.
    #[arg(long, default_value_t = 14)]
    plates: usize,
}

impl GenOpts {
    fn config(&self) -> SimConfig {
        SimConfig::default()
            .with_size(self.width, self.height)
            .with_seed(self.seed)
            .tap_plates(self.plates)
    }
}

// Tiny extension so GenOpts can set plates fluently.
trait TapPlates {
    fn tap_plates(self, plates: usize) -> Self;
}
impl TapPlates for SimConfig {
    fn tap_plates(mut self, plates: usize) -> Self {
        self.plates = plates;
        self
    }
}

#[derive(Subcommand)]
enum Command {
    /// Generate a fresh universe and save it to a snapshot file.
    New {
        #[command(flatten)]
        gen: GenOpts,
        /// Output snapshot path.
        #[arg(long, default_value = "world.mvw.json")]
        out: String,
        /// Optionally advance the world this many ticks before saving.
        #[arg(long, default_value_t = 0)]
        ticks: u64,
    },
    /// Advance an existing snapshot (or a freshly generated world) by N ticks.
    Run {
        /// Input snapshot to continue. If omitted, a new world is generated.
        #[arg(long)]
        input: Option<String>,
        #[command(flatten)]
        gen: GenOpts,
        /// Number of ticks (generations of history) to simulate.
        #[arg(long, default_value_t = 1000)]
        ticks: u64,
        /// Where to write the resulting snapshot.
        #[arg(long, default_value = "world.mvw.json")]
        out: String,
    },
    /// Print summary statistics about a snapshot.
    Inspect {
        /// Snapshot to inspect.
        input: String,
    },
    /// Print the chronicle (causal timeline of events).
    Chronicle {
        /// Snapshot to read.
        input: String,
        /// Show only the last N events.
        #[arg(long)]
        tail: Option<usize>,
        /// Filter to a single civilization id.
        #[arg(long)]
        civ: Option<u32>,
        /// Show the causal chain leading to a specific event id.
        #[arg(long)]
        causes: Option<u32>,
    },
    /// Print the ruling dynasty of a civilization.
    Dynasty {
        /// Snapshot to read.
        input: String,
        /// Civilization id whose dynasty to print.
        #[arg(long)]
        civ: u32,
    },
    /// Render an ASCII map of a snapshot to the terminal.
    Map {
        /// Snapshot to read.
        input: String,
        /// View: biome | elevation | political | temperature.
        #[arg(long, default_value = "biome")]
        view: String,
        /// Max map width in characters.
        #[arg(long, default_value_t = 120)]
        width: usize,
        /// Max map height in characters.
        #[arg(long, default_value_t = 48)]
        height: usize,
    },
    /// Export a snapshot's biome/political map as a PPM image.
    Export {
        /// Snapshot to read.
        input: String,
        /// Output PPM path.
        #[arg(long, default_value = "world.ppm")]
        out: String,
    },
    /// Demonstrate deterministic chaos: two near-identical seeds diverging.
    Chaos {
        #[command(flatten)]
        gen: GenOpts,
        /// Ticks to run.
        #[arg(long, default_value_t = 800)]
        ticks: u64,
        /// Seed perturbation applied to the second universe.
        #[arg(long, default_value_t = 1)]
        epsilon: u64,
        /// Sample divergence every N ticks.
        #[arg(long, default_value_t = 50)]
        every: u64,
    },
    /// Benchmark generation and simulation throughput.
    Bench {
        #[command(flatten)]
        gen: GenOpts,
        /// Ticks to time.
        #[arg(long, default_value_t = 500)]
        ticks: u64,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::New { gen, out, ticks } => cmd_new(gen, &out, ticks),
        Command::Run {
            input,
            gen,
            ticks,
            out,
        } => cmd_run(input, gen, ticks, &out),
        Command::Inspect { input } => cmd_inspect(&input),
        Command::Chronicle {
            input,
            tail,
            civ,
            causes,
        } => cmd_chronicle(&input, tail, civ, causes),
        Command::Dynasty { input, civ } => cmd_dynasty(&input, civ),
        Command::Map {
            input,
            view,
            width,
            height,
        } => cmd_map(&input, &view, width, height),
        Command::Export { input, out } => cmd_export(&input, &out),
        Command::Chaos {
            gen,
            ticks,
            epsilon,
            every,
        } => cmd_chaos(gen, ticks, epsilon, every),
        Command::Bench { gen, ticks } => cmd_bench(gen, ticks),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

type CmdResult = Result<(), String>;

fn cmd_new(gen: GenOpts, out: &str, ticks: u64) -> CmdResult {
    let cfg = gen.config();
    eprintln!(
        "Generating {}×{} universe (seed {}, {} plates)…",
        cfg.width, cfg.height, cfg.seed, cfg.plates
    );
    let t0 = Instant::now();
    let mut engine = Engine::new(cfg);
    eprintln!("  worldgen: {:.2?}", t0.elapsed());
    if ticks > 0 {
        run_with_progress(&mut engine, ticks);
    }
    snapshot::save(&engine.world, out).map_err(|e| e.to_string())?;
    eprintln!("Saved snapshot to {out}");
    print_summary(&engine.world);
    Ok(())
}

fn cmd_run(input: Option<String>, gen: GenOpts, ticks: u64, out: &str) -> CmdResult {
    let mut engine = match input {
        Some(path) => {
            eprintln!("Loading {path}…");
            let world = snapshot::load(&path).map_err(|e| e.to_string())?;
            Engine { world }
        }
        None => {
            let cfg = gen.config();
            eprintln!(
                "Generating {}×{} universe (seed {})…",
                cfg.width, cfg.height, cfg.seed
            );
            Engine::new(cfg)
        }
    };
    run_with_progress(&mut engine, ticks);
    snapshot::save(&engine.world, out).map_err(|e| e.to_string())?;
    eprintln!("Saved snapshot to {out}");
    print_summary(&engine.world);
    Ok(())
}

fn run_with_progress(engine: &mut Engine, ticks: u64) {
    let t0 = Instant::now();
    let every = (ticks / 20).max(1);
    engine.run_with(ticks, every, |w| {
        eprint!(
            "\r  tick {:>7}  | realms {:>4} | pop {:>12} | events {:>7}",
            w.tick,
            w.living_civs(),
            w.total_population(),
            w.chronicle.len()
        );
        let _ = std::io::Write::flush(&mut std::io::stderr());
    });
    eprintln!();
    let secs = t0.elapsed().as_secs_f64();
    let cells = engine.world.grid.len() as f64;
    eprintln!(
        "  simulated {ticks} ticks in {:.2}s ({:.1} ticks/s, {:.1}M cell-updates/s)",
        secs,
        ticks as f64 / secs,
        (ticks as f64 * cells) / secs / 1.0e6
    );
}

fn cmd_inspect(input: &str) -> CmdResult {
    let world = snapshot::load(input).map_err(|e| e.to_string())?;
    print_summary(&world);
    Ok(())
}

fn print_summary(world: &World) {
    println!("\n══════════════════════ MacroVerse ══════════════════════");
    println!("  seed           {}", world.config.seed);
    println!(
        "  size           {}×{} ({} cells)",
        world.grid.width,
        world.grid.height,
        world.grid.len()
    );
    println!("  age            {} generations", world.tick);
    println!("  land fraction  {:.1}%", world.land_fraction() * 100.0);
    println!("  warming        {:+.3}", world.warming);
    println!(
        "  living realms  {} (of {} ever founded)",
        world.living_civs(),
        world.civs.len()
    );
    println!("  population     {}", world.total_population());
    println!("  dynasties      {}", world.genealogy.dynasty_count());
    println!("  people tracked {}", world.genealogy.people_count());
    println!("  history events {}", world.chronicle.len());
    println!(
        "  market         food {:.2} | ore {:.2} | goods {:.2}",
        world.economy.price_food, world.economy.price_ore, world.economy.price_goods
    );
    if let Some(top) = world.dominant_civ() {
        println!(
            "  dominant       {} — {} people across {} provinces (tech {:.1})",
            top.name,
            top.population,
            top.cells.len(),
            top.tech
        );
    }
    println!("\n  Biome distribution:");
    let total = world.grid.len() as f32;
    for (name, count) in world.biome_histogram() {
        let pct = count as f32 / total * 100.0;
        let bar = "█".repeat((pct / 2.0) as usize);
        println!("    {name:<18} {pct:>5.1}%  {bar}");
    }
    println!("═════════════════════════════════════════════════════════");
}

fn cmd_chronicle(
    input: &str,
    tail: Option<usize>,
    civ: Option<u32>,
    causes: Option<u32>,
) -> CmdResult {
    let world = snapshot::load(input).map_err(|e| e.to_string())?;
    let chron = &world.chronicle;

    if let Some(eid) = causes {
        if eid as usize >= chron.len() {
            return Err(format!("no event with id {eid}"));
        }
        let ev = chron.get(eid);
        println!(
            "Event #{}: [{}] tick {} — {}",
            ev.id,
            ev.kind.tag(),
            ev.tick,
            ev.text
        );
        println!("Causal chain (what led to it):");
        for c in chron.causal_chain(eid) {
            let e = chron.get(c);
            println!(
                "  ← #{} [{}] tick {} — {}",
                e.id,
                e.kind.tag(),
                e.tick,
                e.text
            );
        }
        return Ok(());
    }

    let events: Vec<_> = match civ {
        Some(id) => chron.for_civ(id),
        None => chron.all().iter().collect(),
    };
    let events: Vec<_> = match tail {
        Some(n) => events
            .iter()
            .skip(events.len().saturating_sub(n))
            .copied()
            .collect(),
        None => events,
    };

    println!("Chronicle — {} event(s):", events.len());
    for e in events {
        println!(
            "  [{:>10}] tick {:>6}  #{:<5} {}",
            e.kind.tag(),
            e.tick,
            e.id,
            e.text
        );
    }
    Ok(())
}

fn cmd_dynasty(input: &str, civ_id: u32) -> CmdResult {
    let world = snapshot::load(input).map_err(|e| e.to_string())?;
    let civ = world
        .civs
        .iter()
        .find(|c| c.id == civ_id)
        .ok_or_else(|| format!("no civilization with id {civ_id}"))?;
    let gen = &world.genealogy;
    let dyn_id = civ.dynasty;
    let dynasty = gen.dynasty(dyn_id);

    println!("{} — ruling house of {}", dynasty.name, civ.name);
    println!("  founded tick {}", dynasty.founded_tick);
    println!("  members: {}", gen.members(dyn_id).len());
    println!("  current ruler: {}", gen.person(civ.ruler).name);
    println!("\n  Lineage of the current ruler (most recent first):");
    println!("    {}  (reigning)", gen.person(civ.ruler).name);
    for ancestor in gen.lineage(civ.ruler) {
        let p = gen.person(ancestor);
        let reign = match p.reign {
            Some((s, Some(e))) => format!("reigned {s}–{e}"),
            Some((s, None)) => format!("reigned from {s}"),
            None => "never reigned".to_string(),
        };
        println!(
            "    {} (b.{} {}) — {}",
            p.name,
            p.birth_tick,
            life_status(p),
            reign
        );
    }
    Ok(())
}

fn life_status(p: &macroverse::genealogy::Person) -> String {
    match p.death_tick {
        Some(d) => format!("d.{d}"),
        None => "living".to_string(),
    }
}

fn cmd_map(input: &str, view: &str, width: usize, height: usize) -> CmdResult {
    let world = snapshot::load(input).map_err(|e| e.to_string())?;
    let view: MapView = view.parse()?;
    print!("{}", render::ascii_map(&world, view, width, height));
    if view == MapView::Political {
        println!("\nLegend: '~' sea  '.' unclaimed land  letters/digits = realms");
    }
    Ok(())
}

fn cmd_export(input: &str, out: &str) -> CmdResult {
    let world = snapshot::load(input).map_err(|e| e.to_string())?;
    render::export_ppm(&world, out).map_err(|e| e.to_string())?;
    println!(
        "Exported {}×{} image to {out}",
        world.grid.width, world.grid.height
    );
    Ok(())
}

fn cmd_chaos(gen: GenOpts, ticks: u64, epsilon: u64, every: u64) -> CmdResult {
    let cfg = gen.config();
    println!(
        "Butterfly effect: seed {} vs seed {} (Δ={epsilon}), {ticks} ticks\n",
        cfg.seed,
        cfg.seed.wrapping_add(epsilon)
    );
    let samples = analysis::chaos_divergence(cfg, epsilon, ticks, every);
    println!("  tick   | territory Δ | population Δ | realm count Δ");
    println!("  -------+-------------+--------------+--------------");
    for s in &samples {
        let bar = "▓".repeat((s.territory_diff * 30.0) as usize);
        println!(
            "  {:>6} |   {:>6.1}%   |   {:>6.1}%    |   {:>+3}        {}",
            s.tick,
            s.territory_diff * 100.0,
            s.population_diff * 100.0,
            s.civ_count_diff,
            bar
        );
    }
    println!("\nTwo universes, identical rules, seeds one apart — diverging into\nentirely different histories. That is deterministic chaos.");
    Ok(())
}

fn cmd_bench(gen: GenOpts, ticks: u64) -> CmdResult {
    let cfg = gen.config();
    println!(
        "Benchmark: {}×{} ({} cells), {} plates, {ticks} ticks",
        cfg.width,
        cfg.height,
        cfg.width * cfg.height,
        cfg.plates
    );

    let t0 = Instant::now();
    let mut engine = Engine::new(cfg);
    let gen_time = t0.elapsed();
    println!("  worldgen:   {:.3?}", gen_time);

    let t1 = Instant::now();
    engine.run(ticks);
    let sim_time = t1.elapsed();
    let cells = engine.world.grid.len() as f64;
    let secs = sim_time.as_secs_f64();
    println!("  simulation: {:.3?}", sim_time);
    println!("  throughput: {:.1} ticks/s", ticks as f64 / secs);
    println!(
        "  cell-updates: {:.1}M/s",
        (ticks as f64 * cells) / secs / 1.0e6
    );
    println!(
        "  result: {} realms, {} people, {} events",
        engine.world.living_civs(),
        engine.world.total_population(),
        engine.world.chronicle.len()
    );
    Ok(())
}
