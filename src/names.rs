//! Procedural name generation for civilizations, dynasties and people.
//!
//! Names are produced from syllable tables driven entirely by the deterministic
//! [`Rng`], so a given seed always yields the same cast of characters — a small
//! but important detail for keeping narrative "lore" reproducible.

use crate::rng::Rng;

const ONSETS: &[&str] = &[
    "b", "br", "d", "dr", "f", "g", "gr", "h", "k", "kr", "l", "m", "n", "p", "r", "s", "st", "t",
    "th", "v", "z", "sh", "kh", "tz", "vr", "y",
];

const VOWELS: &[&str] = &[
    "a", "e", "i", "o", "u", "ae", "ia", "ou", "ei", "yo", "au", "ee",
];

const CODAS: &[&str] = &[
    "n", "r", "s", "th", "l", "k", "m", "x", "rn", "sk", "ld", "nt", "", "", "",
];

const REALM_SUFFIX: &[&str] = &[
    "ia", "or", "and", "mark", "gard", "heim", "asia", "ова", "stan", "ros", "dor", "wyn", "vale",
    "reach",
];

/// Generate a single capitalised given-name of `syllables` syllables.
pub fn person_name(rng: &mut Rng, syllables: usize) -> String {
    let mut s = String::new();
    let n = syllables.max(1);
    for _ in 0..n {
        s.push_str(ONSETS[rng.below(ONSETS.len())]);
        s.push_str(VOWELS[rng.below(VOWELS.len())]);
        s.push_str(CODAS[rng.below(CODAS.len())]);
    }
    capitalise(&s)
}

/// Generate the name of a realm / civilization, e.g. "Thandor", "Velheim".
pub fn realm_name(rng: &mut Rng) -> String {
    let mut s = String::new();
    let syl = rng.range_u32(1, 3) as usize;
    for _ in 0..syl {
        s.push_str(ONSETS[rng.below(ONSETS.len())]);
        s.push_str(VOWELS[rng.below(VOWELS.len())]);
    }
    s.push_str(REALM_SUFFIX[rng.below(REALM_SUFFIX.len())]);
    capitalise(&s)
}

/// Generate a dynasty / house name, e.g. "House Brakor".
pub fn dynasty_name(rng: &mut Rng) -> String {
    format!("House {}", person_name(rng, 2))
}

fn capitalise(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_names() {
        let mut a = Rng::new(5);
        let mut b = Rng::new(5);
        assert_eq!(realm_name(&mut a), realm_name(&mut b));
        assert_eq!(person_name(&mut a, 2), person_name(&mut b, 2));
    }

    #[test]
    fn non_empty_and_capitalised() {
        let mut r = Rng::new(1);
        for _ in 0..100 {
            let n = realm_name(&mut r);
            assert!(!n.is_empty());
            assert!(n.chars().next().unwrap().is_uppercase());
        }
    }
}
