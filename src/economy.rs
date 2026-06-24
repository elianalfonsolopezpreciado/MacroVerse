//! A minimal but live macro-economy.
//!
//! Each civilization produces three abstract commodities — `food`, `ore` and
//! `goods` — from the land it controls and its technology level, then consumes
//! food to feed its population. A single global market clears each commodity by
//! supply and demand, setting a price that feeds back into how much wealth
//! production generates. Neighbouring realms trade their surpluses, which is a
//! quiet but real driver of which civilizations grow rich.
//!
//! It is intentionally compact: the point is a *coherent* economic signal the
//! narrative layer can lean on, not a CGE model.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Commodity {
    Food,
    Ore,
    Goods,
}

/// Global market state — one clearing price per commodity.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Economy {
    pub price_food: f64,
    pub price_ore: f64,
    pub price_goods: f64,
    /// Running total of wealth created this era (diagnostic).
    pub total_wealth: f64,
}

impl Default for Economy {
    fn default() -> Self {
        Self {
            price_food: 1.0,
            price_ore: 1.0,
            price_goods: 1.0,
            total_wealth: 0.0,
        }
    }
}

impl Economy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adjust a price toward equilibrium given supply and demand. Prices rise
    /// when demand outstrips supply and decay otherwise, bounded for stability.
    fn clear(price: f64, supply: f64, demand: f64) -> f64 {
        let ratio = (demand + 1.0) / (supply + 1.0);
        // Move 20% of the way toward the supply/demand-implied price each tick.
        let target = ratio.clamp(0.2, 5.0);
        (price * 0.8 + target * 0.2).clamp(0.1, 10.0)
    }

    /// Update global prices from aggregate supply/demand for the tick.
    pub fn settle(&mut self, supply: [f64; 3], demand: [f64; 3]) {
        self.price_food = Self::clear(self.price_food, supply[0], demand[0]);
        self.price_ore = Self::clear(self.price_ore, supply[1], demand[1]);
        self.price_goods = Self::clear(self.price_goods, supply[2], demand[2]);
    }

    pub fn price(&self, c: Commodity) -> f64 {
        match c {
            Commodity::Food => self.price_food,
            Commodity::Ore => self.price_ore,
            Commodity::Goods => self.price_goods,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scarcity_raises_price() {
        let mut e = Economy::new();
        let p0 = e.price_food;
        // High demand, low supply for many ticks.
        for _ in 0..50 {
            e.settle([1.0, 1.0, 1.0], [10.0, 1.0, 1.0]);
        }
        assert!(e.price_food > p0, "scarcity should raise food price");
    }

    #[test]
    fn glut_lowers_price() {
        let mut e = Economy::new();
        for _ in 0..50 {
            e.settle([20.0, 1.0, 1.0], [1.0, 1.0, 1.0]);
        }
        assert!(e.price_food < 1.0, "a glut should lower food price");
    }

    #[test]
    fn prices_stay_bounded() {
        let mut e = Economy::new();
        for _ in 0..1000 {
            e.settle([0.0, 0.0, 0.0], [1e9, 1e9, 1e9]);
        }
        assert!(e.price_food <= 10.0 && e.price_ore <= 10.0 && e.price_goods <= 10.0);
    }
}
