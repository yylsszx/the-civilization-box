//! Emergent language: 24 innate concepts, each with a fixed 4-d neural
//! embedding. Tribes coin CV-syllable words, children inherit them with
//! genetic mutation, strangers borrow them on contact, and dialect distance
//! between two lexicons is a real vector/edit-distance metric that later
//! drives tribe association and war.

use crate::rng::Rng;

pub const CONCEPT_COUNT: usize = 24;

pub const CONCEPTS: [&str; CONCEPT_COUNT] = [
    "water", "food", "fire", "danger", "home", "person", "child", "group", "help", "go", "come",
    "good", "bad", "big", "small", "cold", "hot", "tool", "give", "take", "sleep", "god", "death",
    "friend",
];

const CONSONANTS: [char; 14] = [
    'b', 'd', 'g', 'h', 'k', 'l', 'm', 'n', 'p', 'r', 's', 't', 'v', 'z',
];
const VOWELS: [char; 5] = ['a', 'e', 'i', 'o', 'u'];

/// Deterministic 4-d embedding for concept `i`, normalised to unit length.
pub fn concept_embedding(i: usize) -> [f32; 4] {
    let mut r = Rng::new(0x5EED_0000 + i as u64);
    let mut v = [0.0f32; 4];
    for k in 0..4 {
        v[k] = r.next_sym_f32();
    }
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] + v[3] * v[3]).sqrt().max(1e-6);
    for k in 0..4 {
        v[k] /= n;
    }
    v
}

/// A spoken word: 1-3 CV syllables plus a 4-d meaning vector that speakers
/// keep aligned (drifting slightly on transmission, like real sound change).
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub syllables: Vec<(u8, u8)>, // (consonant idx, vowel idx)
    pub vector: [f32; 4],
    pub births: u32, // tick coined
}

impl Word {
    pub fn render(&self) -> String {
        let mut s = String::with_capacity(self.syllables.len() * 2 + 1);
        for (c, v) in &self.syllables {
            s.push(CONSONANTS[(*c as usize) % CONSONANTS.len()]);
            s.push(VOWELS[(*v as usize) % VOWELS.len()]);
        }
        s.push(' ');
        s
    }

    pub fn text(&self) -> String {
        self.render().trim_end().to_string()
    }
}

/// What each speaker (or tribe) knows: one word slot per concept.
#[derive(Clone, Debug, Default)]
pub struct Lexicon {
    pub words: Vec<Option<Word>>, // CONCEPT_COUNT slots
}

impl Lexicon {
    pub fn empty() -> Self {
        Lexicon {
            words: vec![None; CONCEPT_COUNT],
        }
    }

    /// Coin a fresh word for a concept (first speaker ever to need it).
    pub fn coin(&mut self, rng: &mut Rng, concept: usize, tick: u32) {
        let nsyl = 1 + rng.below(3) as usize; // 1..3
        let mut syllables = Vec::with_capacity(nsyl);
        for _ in 0..nsyl {
            syllables.push((
                rng.below(CONSONANTS.len() as u32) as u8,
                rng.below(VOWELS.len() as u32) as u8,
            ));
        }
        self.words[concept] = Some(Word {
            syllables,
            vector: concept_embedding(concept),
            births: tick,
        });
    }

    /// Child inheritance: copy the parent lexicon, mutating words like genes.
    pub fn inherit_from(rng: &mut Rng, parent: &Lexicon) -> Lexicon {
        let mut child = Lexicon::empty();
        for (i, slot) in parent.words.iter().enumerate() {
            if let Some(w) = slot {
                let mut w = w.clone();
                if rng.next_f32() < 0.06 {
                    match rng.below(3) {
                        0 if !w.syllables.is_empty() => {
                            // substitute one syllable
                            let k = rng.below(w.syllables.len() as u32) as usize;
                            w.syllables[k] = (
                                rng.below(CONSONANTS.len() as u32) as u8,
                                rng.below(VOWELS.len() as u32) as u8,
                            );
                        }
                        1 if w.syllables.len() < 3 => {
                            // insert a syllable
                            let k = rng.below((w.syllables.len() + 1) as u32) as usize;
                            w.syllables.insert(
                                k,
                                (
                                    rng.below(CONSONANTS.len() as u32) as u8,
                                    rng.below(VOWELS.len() as u32) as u8,
                                ),
                            );
                        }
                        _ if w.syllables.len() > 1 => {
                            // drop a syllable
                            let k = rng.below(w.syllables.len() as u32) as usize;
                            w.syllables.remove(k);
                        }
                        _ => {}
                    }
                }
                // tiny semantic drift
                for d in 0..4 {
                    w.vector[d] = (w.vector[d] + rng.next_sym_f32() * 0.02).clamp(-1.0, 1.0);
                }
                child.words[i] = Some(w);
            }
        }
        child
    }

    /// Borrow a single word from another lexicon and blend the meaning vector.
    pub fn borrow_word(&mut self, src: &Lexicon, concept: usize) -> bool {
        match (&self.words[concept], &src.words[concept]) {
            (None, Some(w)) => {
                self.words[concept] = Some(w.clone());
                true
            }
            (Some(mine), Some(theirs)) => {
                let mut w = mine.clone();
                w.syllables = theirs.syllables.clone();
                for d in 0..4 {
                    w.vector[d] = 0.5 * (mine.vector[d] + theirs.vector[d]);
                }
                self.words[concept] = Some(w);
                true
            }
            _ => false,
        }
    }

    pub fn known_count(&self) -> usize {
        self.words.iter().filter(|w| w.is_some()).count()
    }

    /// Dialect distance in [0, 1]: edit distance between syllable strings
    /// blended with meaning-vector divergence, averaged over shared concepts.
    pub fn distance(a: &Lexicon, b: &Lexicon) -> f32 {
        let mut acc = 0.0f32;
        let mut shared = 0usize;
        for i in 0..CONCEPT_COUNT {
            if let (Some(wa), Some(wb)) = (&a.words[i], &b.words[i]) {
                let ed = syllable_edit(&wa.syllables, &wb.syllables);
                let la = wa.syllables.len().max(1) as f32;
                let d1 = (ed as f32 / la).min(1.0);
                let mut d2 = 0.0f32;
                for d in 0..4 {
                    let diff = wa.vector[d] - wb.vector[d];
                    d2 += diff * diff;
                }
                d2 = (d2.sqrt() / 2.0).min(1.0); // max L2 over [-1,1]^4 is 4
                acc += 0.5 * d1 + 0.5 * d2;
                shared += 1;
            }
        }
        if shared == 0 {
            1.0
        } else {
            acc / shared as f32
        }
    }

    /// Language resonance = 1 - distance, used for tribe association decisions.
    pub fn resonance(a: &Lexicon, b: &Lexicon) -> f32 {
        1.0 - Self::distance(a, b)
    }
}

fn syllable_edit(a: &[(u8, u8)], b: &[(u8, u8)]) -> usize {
    let (n, m) = (a.len(), b.len());
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in 0..=n {
        dp[i][0] = i;
    }
    for j in 0..=m {
        dp[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }
    dp[n][m]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coining_and_rendering() {
        let mut rng = Rng::new(1);
        let mut lex = Lexicon::empty();
        lex.coin(&mut rng, 0, 10);
        let w = lex.words[0].as_ref().unwrap();
        let t = w.text();
        assert!(!t.is_empty());
        assert!(t.chars().count() >= 2 && t.chars().count() <= 6);
        assert!(t.chars().all(|c| CONSONANTS.contains(&c) || VOWELS.contains(&c)));
    }

    #[test]
    fn inheritance_mutates_sometimes_and_keeps_meaning() {
        let mut rng = Rng::new(2);
        let mut parent = Lexicon::empty();
        for c in 0..CONCEPT_COUNT {
            parent.coin(&mut rng, c, 1);
        }
        let mut diff = 0;
        for _ in 0..40 {
            let child = Lexicon::inherit_from(&mut rng, &parent);
            assert_eq!(child.known_count(), CONCEPT_COUNT);
            let same = child
                .words
                .iter()
                .zip(&parent.words)
                .filter(|(a, b)| a.is_some() && a == b)
                .count();
            if same < CONCEPT_COUNT {
                diff += 1;
            }
        }
        assert!(diff > 0, "inheritance never mutated in 40 children");
    }

    #[test]
    fn identical_lexicons_have_zero_distance() {
        let mut rng = Rng::new(3);
        let mut a = Lexicon::empty();
        for c in 0..CONCEPT_COUNT {
            a.coin(&mut rng, c, 1);
        }
        let b = a.clone();
        assert!(Lexicon::distance(&a, &b) < 1e-6);
        assert!(Lexicon::resonance(&a, &b) > 0.999);
    }

    #[test]
    fn distance_grows_with_drift_and_borrowing_pulls_it_back() {
        let mut rng = Rng::new(4);
        let mut a = Lexicon::empty();
        for c in 0..CONCEPT_COUNT {
            a.coin(&mut rng, c, 1);
        }
        let mut b = a.clone();
        // Force heavy drift.
        for _ in 0..200 {
            b = Lexicon::inherit_from(&mut rng, &b);
        }
        let d_far = Lexicon::distance(&a, &b);
        assert!(d_far > 0.15, "distance after 200 generations: {d_far}");
        // Borrow everything from a; distance must fall.
        for c in 0..CONCEPT_COUNT {
            b.borrow_word(&a, c);
        }
        let d_near = Lexicon::distance(&a, &b);
        assert!(d_near < d_far, "borrowing did not help: {d_near} vs {d_far}");
    }
}
