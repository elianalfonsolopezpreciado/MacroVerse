<div align="center">

# 🌌 MacroVerse

**Un simulador *headless* (sin interfaz gráfica) de físicas y sistemas complejos que hace crecer universos enteros a partir de una sola semilla.**

Tectónica de placas → clima → biomas → civilizaciones → economías → dinastías → una crónica causal de la historia — todo mantenido en memoria viva para iterar rápido y de forma *perfectamente reproducible*.

[![Rust](https://img.shields.io/badge/rust-1.74%2B-orange.svg)](https://www.rust-lang.org)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-blue.svg)](LICENSE)
[![Tests](https://img.shields.io/badge/tests-37%20pasando-brightgreen.svg)](#pruebas)

[English](README.md) · [Español](README.es.md) · [Arquitectura](docs/ARCHITECTURE.md) · [Modelo de simulación](docs/SIMULATION_MODEL.md) · [Referencia CLI](docs/CLI.md)

</div>

---

## ¿Qué es esto?

MacroVerse es un **motor de simulación puro para universos de ficción completos**. No tiene interfaz gráfica ni bucle de juego: es un motor determinista diseñado para una sola tarea: **generar y validar la coherencia narrativa de un mundo a escala macroscópica.**

Dale una semilla de 64 bits y:

1. **Forja un planeta** — divide la corteza en placas tectónicas que derivan, levanta montañas en los bordes convergentes y abre cuencas oceánicas en los divergentes, todo sobre un mapa de alturas fractal y orgánico.
2. **Ejecuta un clima** — deriva temperatura y precipitación a partir de la latitud, la altitud y la circulación atmosférica, y clasifica cada celda en un bioma de Whittaker. Un ciclo sinusoidal lento provoca eras glaciales y periodos cálidos.
3. **Hace crecer civilizaciones** — reinos basados en agentes surgen en tierra fértil, se expanden celda a celda como un autómata celular, crecen de forma logística hacia la capacidad de carga de su territorio, comercian en un mercado global vivo, hacen la guerra a sus vecinos, sufren plagas y hambrunas, y colapsan.
4. **Lo recuerda todo** — cada gobernante es un nodo de un árbol dinástico; cada guerra, sucesión, desastre y fundación se escribe en un **grafo causal**, de modo que puedes preguntar *«¿por qué cayó este imperio?»* y recorrer la cadena de acontecimientos hacia atrás.

Como el universo entero es una **función pura de su semilla**, el mismo mundo se regenera idéntico en cualquier máquina, y puedes **bifurcar líneas temporales alternativas** desde cualquier momento guardado.

> **El objetivo:** mantener el *lore* de una novela de ciencia ficción compleja o de un videojuego masivo *internamente consistente*. MacroVerse es un motor de coherencia para constructores de mundos.

---

## Por qué es interesante (la ingeniería)

Es, deliberadamente, un ejercicio de **estructuras de datos masivas y simulación paralela**:

| Reto | Cómo lo resuelve MacroVerse |
|---|---|
| **Millones de celdas en RAM** | El mundo entero — la «fotografía del universo» — vive en memoria como una rejilla *struct-of-arrays* amable con la caché. Es exactamente la carga de trabajo que *pide* una máquina con 32 GB y muchos núcleos. |
| **Físicas multihilo** | La tectónica y el clima se recalculan con paralelismo de datos vía **Rayon** sobre todos los núcleos: ~**250 millones de actualizaciones de celda por segundo**. |
| **Determinismo *bajo* paralelismo** | Un generador **xoshiro256\*\*** propio con derivación de flujos por celda hace que los resultados sean idénticos sin importar cómo se intercalen los hilos. Misma semilla ⇒ mismo universo, siempre. |
| **Grafos y árboles** | La historia es un **DAG causal**; las dinastías son **árboles en arena**; las líneas temporales ordenadas y la pertenencia dinástica usan **árboles B** (`BTreeMap`) para consultas `O(log n)`. |
| **Caos determinista** | Un demostrador del efecto mariposa ejecuta dos universos cuyas semillas difieren en **1** y mide cuánto divergen sus historias — del ~4% a más del 60% en pocos cientos de generaciones. |
| **Sin dependencias pesadas** | El RNG, el ruido coherente, el grafo del mundo y la exportación de imágenes están implementados desde cero. Las únicas dependencias son Rayon, Serde y Clap. |

---

## Inicio rápido

```bash
# Compilar (se recomienda --release: es ~50× más rápido)
cargo build --release

# Crear un universo 256×160, simular 2000 generaciones de historia y guardarlo
./target/release/macroverse new --seed 42 --ticks 2000 --out mundo.mvw.json

# Ver qué pasó
./target/release/macroverse inspect   mundo.mvw.json
./target/release/macroverse map        mundo.mvw.json --view political
./target/release/macroverse chronicle  mundo.mvw.json --tail 20
./target/release/macroverse dynasty    mundo.mvw.json --civ 1

# Demostrar caos determinista (dos semillas separadas por 1, divergiendo)
./target/release/macroverse chaos --seed 2024 --ticks 800
```

Como **biblioteca**:

```rust
use macroverse::prelude::*;

let mut engine = Engine::new(SimConfig::small(42));
engine.run(1000);

println!(
    "Tras {} generaciones: {} reinos vivos, {} personas, {} eventos.",
    engine.world.tick,
    engine.world.living_civs(),
    engine.world.total_population(),
    engine.world.chronicle.len(),
);
```

---

## Interfaz de línea de comandos

| Comando | Qué hace |
|---|---|
| `new` | Genera un universo nuevo (y opcionalmente lo simula) en un archivo de instantánea. |
| `run` | Continúa una instantánea existente — o genera una — durante N ticks más. |
| `inspect` | Imprime estadísticas: reinos, población, biomas, mercado, potencia dominante. |
| `map` | Dibuja un mapa ASCII: `biome`, `elevation`, `political` o `temperature`. |
| `chronicle` | Imprime la línea temporal de eventos; filtra por civ, muestra los últimos N, o traza las `--causes` de un evento. |
| `dynasty` | Imprime la casa gobernante de una civilización y el linaje de su soberano actual. |
| `export` | Exporta el mundo como imagen PPM en color. |
| `chaos` | Ejecuta el demostrador del efecto mariposa. |
| `bench` | Mide el rendimiento de generación y simulación. |

Referencia completa: **[docs/CLI.md](docs/CLI.md)**. Cada comando admite `--help`.

---

## Estructura del proyecto y documentación

- **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** — diseño general, módulos y flujo de datos.
- **[docs/SIMULATION_MODEL.md](docs/SIMULATION_MODEL.md)** — las reglas físicas, climáticas, sociales y económicas, con sus fórmulas.
- **[docs/DATA_STRUCTURES.md](docs/DATA_STRUCTURES.md)** — por qué SoA, arena trees, B-trees y DAGs.
- **[docs/CLI.md](docs/CLI.md)** — referencia de cada comando y bandera.

## Pruebas

```bash
cargo test     # 37 pruebas: determinismo, físicas, estructuras, snapshots y caos
```

## Licencia

[MIT](LICENSE) © Elian Alfonso Lopez Preciado
