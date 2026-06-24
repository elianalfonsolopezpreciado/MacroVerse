//! Genealogy — dynasties, rulers and bloodlines.
//!
//! Every civilization is led by a dynasty, and every dynasty is a tree of
//! [`Person`]s. We store all people in a single arena (`Vec<Person>`) and refer
//! to them by integer id, the idiomatic Rust way to build trees and graphs
//! without fighting the borrow checker over `Rc`/`RefCell`.
//!
//! On top of the arena we keep a [`std::collections::BTreeMap`] index from
//! dynasty id to its members — a genuine B-tree — giving ordered iteration and
//! `O(log n)` lookup of "everyone in House X", which the chronicle and CLI use
//! to print lineages.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type PersonId = u32;
pub type DynastyId = u32;

/// A single individual in a bloodline.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub id: PersonId,
    pub name: String,
    pub dynasty: DynastyId,
    pub birth_tick: u64,
    pub death_tick: Option<u64>,
    pub parent: Option<PersonId>,
    pub children: Vec<PersonId>,
    /// `(start, end)` ticks of this person's reign, if they ever ruled.
    pub reign: Option<(u64, Option<u64>)>,
}

impl Person {
    pub fn is_alive(&self) -> bool {
        self.death_tick.is_none()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dynasty {
    pub id: DynastyId,
    pub name: String,
    pub founded_tick: u64,
    pub founder: PersonId,
}

/// Arena of all people plus a B-tree index by dynasty.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Genealogy {
    people: Vec<Person>,
    dynasties: Vec<Dynasty>,
    /// B-tree index: dynasty id -> member person ids (insertion order).
    by_dynasty: BTreeMap<DynastyId, Vec<PersonId>>,
}

impl Genealogy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn people_count(&self) -> usize {
        self.people.len()
    }

    pub fn dynasty_count(&self) -> usize {
        self.dynasties.len()
    }

    pub fn person(&self, id: PersonId) -> &Person {
        &self.people[id as usize]
    }

    pub fn dynasty(&self, id: DynastyId) -> &Dynasty {
        &self.dynasties[id as usize]
    }

    /// Found a new dynasty with an initial monarch born at `tick`.
    pub fn found_dynasty(
        &mut self,
        name: String,
        founder_name: String,
        tick: u64,
    ) -> (DynastyId, PersonId) {
        let did = self.dynasties.len() as DynastyId;
        let pid = self.people.len() as PersonId;
        self.people.push(Person {
            id: pid,
            name: founder_name,
            dynasty: did,
            birth_tick: tick,
            death_tick: None,
            parent: None,
            children: Vec::new(),
            reign: Some((tick, None)),
        });
        self.dynasties.push(Dynasty {
            id: did,
            name,
            founded_tick: tick,
            founder: pid,
        });
        self.by_dynasty.entry(did).or_default().push(pid);
        (did, pid)
    }

    /// Add a child of `parent` born at `tick`; returns the new person's id.
    pub fn add_child(&mut self, parent: PersonId, name: String, tick: u64) -> PersonId {
        let dynasty = self.people[parent as usize].dynasty;
        let pid = self.people.len() as PersonId;
        self.people.push(Person {
            id: pid,
            name,
            dynasty,
            birth_tick: tick,
            death_tick: None,
            parent: Some(parent),
            children: Vec::new(),
            reign: None,
        });
        self.people[parent as usize].children.push(pid);
        self.by_dynasty.entry(dynasty).or_default().push(pid);
        pid
    }

    /// Mark a person as deceased; closes their reign if they were ruling.
    pub fn record_death(&mut self, id: PersonId, tick: u64) {
        let p = &mut self.people[id as usize];
        p.death_tick = Some(tick);
        if let Some((start, None)) = p.reign {
            p.reign = Some((start, Some(tick)));
        }
    }

    /// Begin a reign for `id` at `tick`.
    pub fn record_accession(&mut self, id: PersonId, tick: u64) {
        self.people[id as usize].reign = Some((tick, None));
    }

    /// All members of a dynasty, in birth order (via the B-tree index).
    pub fn members(&self, dynasty: DynastyId) -> &[PersonId] {
        self.by_dynasty
            .get(&dynasty)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Walk from a person up to the dynasty founder, returning the ancestor
    /// chain (closest first).
    pub fn lineage(&self, id: PersonId) -> Vec<PersonId> {
        let mut chain = Vec::new();
        let mut cur = self.people[id as usize].parent;
        while let Some(p) = cur {
            chain.push(p);
            cur = self.people[p as usize].parent;
        }
        chain
    }

    /// Count all descendants of a person (depth-first over the arena).
    pub fn descendant_count(&self, id: PersonId) -> usize {
        let mut stack = self.people[id as usize].children.clone();
        let mut count = 0;
        while let Some(c) = stack.pop() {
            count += 1;
            stack.extend(self.people[c as usize].children.iter().copied());
        }
        count
    }

    /// Living members of a dynasty, oldest first — candidates for succession.
    pub fn living_members(&self, dynasty: DynastyId) -> Vec<PersonId> {
        self.members(dynasty)
            .iter()
            .copied()
            .filter(|&p| self.people[p as usize].is_alive())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineage_and_descendants() {
        let mut g = Genealogy::new();
        let (_d, founder) = g.found_dynasty("House Test".into(), "Aor".into(), 0);
        let child = g.add_child(founder, "Bryn".into(), 20);
        let grandchild = g.add_child(child, "Cael".into(), 40);

        assert_eq!(g.lineage(grandchild), vec![child, founder]);
        assert_eq!(g.descendant_count(founder), 2);
        assert_eq!(g.people_count(), 3);
        assert_eq!(g.members(0).len(), 3);
    }

    #[test]
    fn death_closes_reign() {
        let mut g = Genealogy::new();
        let (_d, founder) = g.found_dynasty("House X".into(), "Ruler".into(), 5);
        assert!(g.person(founder).is_alive());
        g.record_death(founder, 60);
        assert!(!g.person(founder).is_alive());
        assert_eq!(g.person(founder).reign, Some((5, Some(60))));
        assert!(g.living_members(0).is_empty());
    }
}
