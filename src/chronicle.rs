//! The Chronicle — a causal graph of historical events.
//!
//! Every notable thing that happens (a realm is founded, a war breaks out, a
//! famine triggers a collapse, a king dies and is succeeded) is recorded as an
//! [`Event`]. Events store the ids of the events that *caused* them, so the
//! chronicle is a directed acyclic graph: you can ask "why did this happen?"
//! and walk the causal chain backwards.
//!
//! A [`std::collections::BTreeMap`] keyed by tick gives an ordered timeline for
//! free — iterating it yields events in chronological order, and range queries
//! ("everything between tick 800 and 900") are `O(log n + k)`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type EventId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    Founding,
    War,
    Conquest,
    Collapse,
    Succession,
    Disaster,
    GoldenAge,
    Migration,
    Trade,
}

impl EventKind {
    pub fn tag(self) -> &'static str {
        match self {
            EventKind::Founding => "FOUND",
            EventKind::War => "WAR",
            EventKind::Conquest => "CONQUEST",
            EventKind::Collapse => "COLLAPSE",
            EventKind::Succession => "SUCCESSION",
            EventKind::Disaster => "DISASTER",
            EventKind::GoldenAge => "GOLDEN-AGE",
            EventKind::Migration => "MIGRATION",
            EventKind::Trade => "TRADE",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub tick: u64,
    pub kind: EventKind,
    /// Civilization this event primarily concerns, if any.
    pub civ: Option<u32>,
    pub text: String,
    /// Ids of events that directly caused this one (DAG edges).
    pub causes: Vec<EventId>,
}

/// The event store plus a chronological B-tree index.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Chronicle {
    events: Vec<Event>,
    by_tick: BTreeMap<u64, Vec<EventId>>,
}

impl Chronicle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn get(&self, id: EventId) -> &Event {
        &self.events[id as usize]
    }

    /// Record an event and return its id.
    pub fn record(
        &mut self,
        tick: u64,
        kind: EventKind,
        civ: Option<u32>,
        text: impl Into<String>,
        causes: Vec<EventId>,
    ) -> EventId {
        let id = self.events.len() as EventId;
        self.events.push(Event {
            id,
            tick,
            kind,
            civ,
            text: text.into(),
            causes,
        });
        self.by_tick.entry(tick).or_default().push(id);
        id
    }

    /// All events, newest last (storage order == chronological-ish order).
    pub fn all(&self) -> &[Event] {
        &self.events
    }

    /// Events within an inclusive tick range, in chronological order.
    pub fn between(&self, from: u64, to: u64) -> Vec<&Event> {
        self.by_tick
            .range(from..=to)
            .flat_map(|(_, ids)| ids.iter().map(|&i| &self.events[i as usize]))
            .collect()
    }

    /// The last `n` events in chronological order.
    pub fn tail(&self, n: usize) -> Vec<&Event> {
        let mut v: Vec<&Event> = self
            .by_tick
            .iter()
            .flat_map(|(_, ids)| ids.iter().map(|&i| &self.events[i as usize]))
            .collect();
        let start = v.len().saturating_sub(n);
        v.drain(..start);
        v
    }

    /// Events concerning a particular civilization.
    pub fn for_civ(&self, civ: u32) -> Vec<&Event> {
        self.events.iter().filter(|e| e.civ == Some(civ)).collect()
    }

    /// Walk the causal DAG backwards from `id`, returning every upstream cause
    /// (breadth-first, de-duplicated). Answers "what led to this?".
    pub fn causal_chain(&self, id: EventId) -> Vec<EventId> {
        let mut seen = vec![false; self.events.len()];
        let mut queue = std::collections::VecDeque::new();
        let mut out = Vec::new();
        for &c in &self.events[id as usize].causes {
            queue.push_back(c);
        }
        while let Some(c) = queue.pop_front() {
            if seen[c as usize] {
                continue;
            }
            seen[c as usize] = true;
            out.push(c);
            for &up in &self.events[c as usize].causes {
                queue.push_back(up);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_is_ordered() {
        let mut c = Chronicle::new();
        c.record(50, EventKind::Founding, Some(0), "A founded", vec![]);
        c.record(10, EventKind::Founding, Some(1), "B founded", vec![]);
        c.record(30, EventKind::War, Some(0), "war", vec![]);
        let ticks: Vec<u64> = c.between(0, 100).iter().map(|e| e.tick).collect();
        assert_eq!(ticks, vec![10, 30, 50]);
    }

    #[test]
    fn causal_chain_walks_dag() {
        let mut c = Chronicle::new();
        let drought = c.record(0, EventKind::Disaster, None, "drought", vec![]);
        let famine = c.record(5, EventKind::Disaster, Some(0), "famine", vec![drought]);
        let collapse = c.record(9, EventKind::Collapse, Some(0), "collapse", vec![famine]);
        let chain = c.causal_chain(collapse);
        assert!(chain.contains(&famine));
        assert!(chain.contains(&drought));
        assert_eq!(chain.len(), 2);
    }

    #[test]
    fn tail_and_civ_filter() {
        let mut c = Chronicle::new();
        for t in 0..10 {
            c.record(t, EventKind::Trade, Some((t % 2) as u32), "t", vec![]);
        }
        assert_eq!(c.tail(3).len(), 3);
        assert_eq!(c.for_civ(0).len(), 5);
    }
}
