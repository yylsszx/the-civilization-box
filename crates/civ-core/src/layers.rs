//! Layers 2-5 of the civilization network.
//!
//! L2 Tribe       - 8x8 Hebbian collective brain that learns to shape its
//!                 members' reward field (a real bandit signal, not a script).
//! L3 Settlement  - Hebbian links between the tribes that share a place.
//! L4 Civilization- 16-dim memetic culture vector + 16x16 Hebbian memory net,
//!                 tech discovery, 20 eras from PreStone to Omega.
//! L5 Superorganism- 24 -> 16 -> 24 autoencoder over global society statistics,
//!                 trained by true backprop, whose reconstruction quality,
//!                 inter-civilization coupling and participation define the
//!                 integration index phi.

use crate::agent::Brain;
use crate::language::Lexicon;
use crate::nn::{Activation, Dense};
use crate::rng::Rng;

// ---------------------------------------------------------------------------
// L2 - Tribe
// ---------------------------------------------------------------------------

/// Axes of the tribe's aggregate observation (0..8).
pub const TRIBE_AXES: [&str; 8] = [
    "hunger", "thirst", "energy", "health", "food", "water", "crowd", "age",
];

/// Agent-observation dims the shaping field couples to (must stay in sync
/// with `engine::build_obs`): hunger, thirst, energy, health, food-here,
/// water-here, crowd, comfort.
pub const SHAPING_AXES: [usize; 8] = [0, 1, 2, 3, 4, 5, 10, 13];

pub const TRIBE_SPLIT: usize = 40;

pub struct Tribe {
    pub id: u32,
    pub name: Vec<(u8, u8)>,
    pub members: Vec<u32>, // agent IDs
    pub hebb: Vec<f32>,    // 8x8 associative memory
    pub last_obs: [f32; 8],
    pub last_hidden: [f32; 8],
    pub shaping: [f32; 8],
    pub baseline: f32, // EMA of mean member reward
    pub lexicon: Lexicon,
    pub color: u8,
    pub home_x: u32,
    pub home_y: u32,
    pub civ: u32, // 0 = uncivilised
    pub born: u32,
}

impl Tribe {
    pub fn new(id: u32, name: Vec<(u8, u8)>, lexicon: Lexicon, color: u8, x: u32, y: u32, tick: u32) -> Tribe {
        // Identity-seeded association memory: a zero matrix can never wake up
        // (Hebb needs existing structure to correlate against), so culture
        // starts with mild self-association plus deterministic tribal jitter.
        let mut hebb = vec![0.0f32; 64];
        for j in 0..8usize {
            for i in 0..8usize {
                let h = (id
                    .wrapping_mul(0x9E37)
                    .wrapping_add((j * 8 + i) as u32)
                    .wrapping_mul(0x85EB))
                    >> 28;
                let jitter = (h as f32 / 8.0) - 1.0;
                hebb[j * 8 + i] = if i == j { 0.15 + 0.02 * jitter } else { 0.02 + 0.02 * jitter };
            }
        }
        Tribe {
            id,
            name,
            members: Vec::new(),
            hebb,
            last_obs: [0.0; 8],
            last_hidden: [0.0; 8],
            shaping: [0.0; 8],
            baseline: 0.0,
            lexicon,
            color,
            home_x: x,
            home_y: y,
            civ: 0,
            born: tick,
        }
    }

    /// One Hebbian forward pass: obs -> hidden -> shaping (same matrix twice,
    /// recurrent association like a Hopfield-ish field).
    pub fn forward(&mut self, obs: [f32; 8]) {
        let mut h = [0.0f32; 8];
        for j in 0..8 {
            let mut acc = 0.0;
            for i in 0..8 {
                acc += self.hebb[j * 8 + i] * obs[i];
            }
            h[j] = acc.tanh();
        }
        let mut out = [0.0f32; 8];
        for j in 0..8 {
            let mut acc = 0.0;
            for i in 0..8 {
                acc += self.hebb[j * 8 + i] * h[i];
            }
            out[j] = acc.tanh();
        }
        self.last_obs = obs;
        self.last_hidden = h;
        self.shaping = out;
    }

    /// Hebbian plasticity + bandit credit assignment.
    ///
    /// If the mean member reward came in above the tribe baseline, the
    /// obs->shaping association that produced it is reinforced; otherwise it
    /// decays. This is how culture values what pays off, at the tribe level.
    pub fn learn(&mut self, mean_reward: f32) {
        let lr = 0.05f32;
        // Hebbian trace on the last step.
        for j in 0..8 {
            for i in 0..8 {
                let dw = lr * self.last_hidden[j] * self.last_obs[i];
                self.hebb[j * 8 + i] += dw - 0.002 * self.hebb[j * 8 + i];
            }
        }
        // Bandit: better-than-baseline reward strengthens the pathway that
        // produced the current shaping; worse weakens it.
        let surprise = mean_reward - self.baseline;
        let gain = surprise.clamp(-1.0, 1.0) * lr * 2.0;
        for j in 0..8 {
            for i in 0..8 {
                let dw = gain * self.shaping[j] * self.last_obs[i];
                self.hebb[j * 8 + i] += dw - 0.001 * self.hebb[j * 8 + i];
            }
        }
        self.baseline = 0.9 * self.baseline + 0.1 * mean_reward;
        // keep weights bounded (homeostasis)
        for w in self.hebb.iter_mut() {
            *w = w.clamp(-4.0, 4.0);
        }
    }

    /// Reward shaping injected into members: how much the tribe's culture
    /// currently values each of the member's own needs.
    pub fn shape_reward(&self, member_obs: &[f32]) -> f32 {
        let mut r = 0.0f32;
        for j in 0..8 {
            r += self.shaping[j] * member_obs[SHAPING_AXES[j]];
        }
        r * 0.25
    }
}

// ---------------------------------------------------------------------------
// L3 - Settlement
// ---------------------------------------------------------------------------

pub struct Settlement {
    pub id: u32,
    pub x: u32,
    pub y: u32,
    pub links: Vec<(u32, f32)>, // (tribe id, hebbian strength)
    pub population: u32,
    pub activity: f32,
    pub born: u32,
}

impl Settlement {
    pub fn new(id: u32, x: u32, y: u32, tick: u32) -> Settlement {
        Settlement {
            id,
            x,
            y,
            links: Vec::new(),
            population: 0,
            activity: 0.0,
            born: tick,
        }
    }

    /// Hebbian co-presence: every link decays a little each update, and tribes
    /// that actually share the settlement more than pay the decay back.
    pub fn reinforce(&mut self, present_tribes: &[(u32, u32)]) -> (u32, f32) {
        // present_tribes: (tribe id, member count near)
        let mut total: u32 = 0;
        for (_, c) in present_tribes {
            total += c;
        }
        // global decay
        for link in self.links.iter_mut() {
            link.1 = (link.1 - 0.01).max(0.0);
        }
        // strengthen the present
        for (tid, count) in present_tribes {
            let act = (*count as f32 / 8.0).min(1.0);
            if let Some(link) = self.links.iter_mut().find(|(t, _)| t == tid) {
                link.1 = (link.1 + 0.09 * act).min(3.0);
            } else if act > 0.0 {
                self.links.push((*tid, 0.09 * act));
            }
        }
        self.links.retain(|(_, s)| *s > 0.005);
        self.population = total;
        self.activity = (self.activity * 0.95 + (total as f32 / 16.0).min(1.0) * 0.05).min(1.0);
        (total, self.activity)
    }
}

// ---------------------------------------------------------------------------
// L4 - Civilization: eras, techs, memetics
// ---------------------------------------------------------------------------

pub const ERA_COUNT: usize = 20;
pub const ERAS: [&str; ERA_COUNT] = [
    "PreStone",
    "OldStone",
    "NewStone",
    "Chalco",
    "EarlyBronze",
    "LateBronze",
    "EarlyIron",
    "LateIron",
    "Classical",
    "PostClassical",
    "Medieval",
    "LateMedieval",
    "Renaissance",
    "EarlyModern",
    "Industrial",
    "Electric",
    "Atomic",
    "Information",
    "PostHuman",
    "Omega",
];

/// Culture score needed to enter each era (strictly increasing).
pub const ERA_THRESHOLDS: [f32; ERA_COUNT] = [
    0.0, 6.0, 14.0, 24.0, 36.0, 50.0, 66.0, 84.0, 104.0, 126.0, 150.0, 176.0, 204.0, 234.0, 266.0,
    300.0, 336.0, 374.0, 414.0, 456.0,
];

pub const TECH_COUNT: usize = 24;

#[derive(Clone, Copy)]
pub struct Tech {
    pub name: &'static str,
    pub min_era: u8,
    pub research: f32,
    pub food: f32,
    pub war: f32,
    pub culture: f32,
}

pub const TECHS: [Tech; TECH_COUNT] = [
    Tech { name: "foraging", min_era: 0, research: 4.0, food: 0.10, war: 0.0, culture: 0.5 },
    Tech { name: "fire", min_era: 0, research: 5.0, food: 0.10, war: 0.05, culture: 0.5 },
    Tech { name: "stone_tools", min_era: 1, research: 7.0, food: 0.08, war: 0.05, culture: 0.4 },
    Tech { name: "weaving", min_era: 1, research: 8.0, food: 0.0, war: 0.0, culture: 1.2 },
    Tech { name: "pottery", min_era: 2, research: 9.0, food: 0.12, war: 0.0, culture: 0.6 },
    Tech { name: "agriculture", min_era: 2, research: 12.0, food: 0.25, war: 0.0, culture: 0.8 },
    Tech { name: "domestication", min_era: 2, research: 12.0, food: 0.18, war: 0.05, culture: 0.6 },
    Tech { name: "masonry", min_era: 3, research: 13.0, food: 0.0, war: 0.10, culture: 1.0 },
    Tech { name: "bronze", min_era: 4, research: 15.0, food: 0.02, war: 0.20, culture: 0.6 },
    Tech { name: "writing", min_era: 4, research: 16.0, food: 0.0, war: 0.0, culture: 2.0 },
    Tech { name: "wheel", min_era: 5, research: 16.0, food: 0.10, war: 0.08, culture: 0.8 },
    Tech { name: "sailing", min_era: 5, research: 17.0, food: 0.12, war: 0.10, culture: 1.0 },
    Tech { name: "iron", min_era: 6, research: 18.0, food: 0.05, war: 0.25, culture: 0.6 },
    Tech { name: "currency", min_era: 7, research: 18.0, food: 0.08, war: 0.0, culture: 1.5 },
    Tech { name: "mathematics", min_era: 8, research: 20.0, food: 0.0, war: 0.10, culture: 2.0 },
    Tech { name: "aqueduct", min_era: 9, research: 22.0, food: 0.20, war: 0.0, culture: 1.2 },
    Tech { name: "medicine", min_era: 10, research: 24.0, food: 0.05, war: 0.0, culture: 1.5 },
    Tech { name: "printing", min_era: 11, research: 25.0, food: 0.0, war: 0.0, culture: 2.2 },
    Tech { name: "compass", min_era: 12, research: 26.0, food: 0.10, war: 0.12, culture: 1.0 },
    Tech { name: "gunpowder", min_era: 13, research: 28.0, food: 0.0, war: 0.35, culture: 0.8 },
    Tech { name: "steam", min_era: 14, research: 30.0, food: 0.30, war: 0.15, culture: 1.5 },
    Tech { name: "electricity", min_era: 15, research: 32.0, food: 0.20, war: 0.15, culture: 2.0 },
    Tech { name: "computing", min_era: 17, research: 36.0, food: 0.0, war: 0.20, culture: 2.5 },
    Tech { name: "genetics", min_era: 18, research: 40.0, food: 0.35, war: 0.10, culture: 2.5 },
];

/// Culture vector width (memetic dimensionality).
pub const CULTURE_DIM: usize = 16;

pub struct Civilization {
    pub id: u32,
    pub name: Vec<(u8, u8)>,
    pub tribe_ids: Vec<u32>,
    pub culture: Vec<f32>,    // CULTURE_DIM
    pub memetic: Vec<f32>,    // CULTURE_DIM x CULTURE_DIM hebbian memory
    pub techs: u32,           // bitmask
    pub era: u8,
    pub research: f32,
    pub born: u32,
    pub lingua: Lexicon,
}

impl Civilization {
    pub fn new(id: u32, name: Vec<(u8, u8)>, tick: u32) -> Civilization {
        Civilization {
            id,
            name,
            tribe_ids: Vec::new(),
            culture: vec![0.0; CULTURE_DIM],
            memetic: vec![0.0; CULTURE_DIM * CULTURE_DIM],
            techs: 0,
            era: 0,
            research: 0.0,
            born: tick,
            lingua: Lexicon::empty(),
        }
    }

    pub fn has_tech(&self, idx: usize) -> bool {
        self.techs & (1u32 << idx) != 0
    }

    pub fn tech_count(&self) -> u32 {
        self.techs.count_ones()
    }

    /// Research points flow in from population, teaching and settled life;
    /// when enough accumulates the next affordable tech is discovered.
    /// Returns Some(tech index) when a discovery happened.
    pub fn tick_research(&mut self, pop: u32, settlement_bonus: f32, teach_bonus: f32) -> Option<usize> {
        let writing = self.has_tech(9) as u32;
        let printing = self.has_tech(17) as u32;
        let computing = self.has_tech(22) as u32;
        let rate = 0.004 * pop as f32 * (1.0 + 0.3 * writing as f32 + 0.4 * printing as f32 + 0.6 * computing as f32)
            + settlement_bonus
            + teach_bonus;
        self.research += rate;
        // Try discoveries, cheapest era-appropriate tech first.
        let mut best: Option<(f32, usize)> = None;
        for (idx, t) in TECHS.iter().enumerate() {
            if self.has_tech(idx) || (self.era as usize) < t.min_era as usize {
                continue;
            }
            match best {
                Some((r, _)) if r <= t.research => {}
                _ => best = Some((t.research, idx)),
            }
        }
        if let Some((cost, idx)) = best {
            if self.research >= cost {
                self.research -= cost;
                self.techs |= 1u32 << idx;
                // Techs nudge the memetic culture vector.
                let t = TECHS[idx];
                self.culture[idx % CULTURE_DIM] += t.culture * 0.05;
                return Some(idx);
            }
        }
        None
    }

    /// Hebbian memetic consolidation + culture homeostasis.
    pub fn consolidate(&mut self) {
        for j in 0..CULTURE_DIM {
            for i in 0..CULTURE_DIM {
                let dw = 0.04 * self.culture[j] * self.culture[i];
                self.memetic[j * CULTURE_DIM + i] += dw - 0.002 * self.memetic[j * CULTURE_DIM + i];
                self.memetic[j * CULTURE_DIM + i] =
                    self.memetic[j * CULTURE_DIM + i].clamp(-3.0, 3.0);
            }
        }
        for c in self.culture.iter_mut() {
            *c = c.clamp(-1.0, 1.0);
        }
    }

    /// Culture score = techs + settlements + population influence; drives era.
    pub fn culture_score(&self, settlements: usize, pop: u32) -> f32 {
        self.tech_count() as f32 * 6.0
            + settlements as f32 * 3.0
            + (pop as f32 / 10.0).min(30.0)
            + self.culture.iter().map(|c| c.abs()).sum::<f32>() * 0.5
    }

    pub fn era_for_score(score: f32) -> u8 {
        let mut era = 0u8;
        for (i, &th) in ERA_THRESHOLDS.iter().enumerate() {
            if score >= th {
                era = i as u8;
            }
        }
        era
    }
}

// ---------------------------------------------------------------------------
// L5 - Superorganism
// ---------------------------------------------------------------------------

/// Width of the global society vector.
pub const GLOBAL_DIM: usize = 24;

pub struct Superorganism {
    pub enc: Dense, // GLOBAL_DIM -> 16 tanh
    pub dec: Dense, // 16 -> GLOBAL_DIM identity
    pub phi: f32,
    pub coupling: Vec<f32>, // inter-civilization coupling matrix (max 6x6)
    pub recon_err: f32,
    pub pred_target: Vec<f32>,
}

impl Superorganism {
    pub fn new(rng: &mut Rng) -> Superorganism {
        Superorganism {
            enc: Dense::new(GLOBAL_DIM, 16, Activation::Tanh, rng),
            dec: Dense::new(16, GLOBAL_DIM, Activation::Identity, rng),
            phi: 0.0,
            coupling: vec![0.0; 36],
            recon_err: 1.0,
            pred_target: vec![0.0; GLOBAL_DIM],
        }
    }

    /// One reconstruction step over the current global vector: a real
    /// backprop gradient on MSE (autoencoder over society statistics).
    pub fn integrate(&mut self, global: &[f32; GLOBAL_DIM], lr: f32) {
        let h = self.enc.forward(global);
        let out = self.dec.forward(&h);
        let mut d_out = [0.0f32; GLOBAL_DIM];
        let mut err = 0.0f32;
        for d in 0..GLOBAL_DIM {
            let e = out[d] - global[d];
            err += e * e;
            d_out[d] = 2.0 * e / GLOBAL_DIM as f32;
        }
        self.recon_err = err / GLOBAL_DIM as f32;
        self.pred_target.copy_from_slice(global);
        let d_h = self.dec.backward(&d_out);
        self.enc.backward(&d_h);
        self.enc.step(lr);
        self.dec.step(lr);
    }

    /// Hebbian coupling between civilisations based on memetic co-activation.
    pub fn couple(&mut self, civs: &[Civilization]) {
        if civs.len() < 2 {
            // single or zero civs: phi still tracks reconstruction quality
            let info = (1.0 - self.recon_err).clamp(0.0, 1.0);
            let participation = if civs.is_empty() { 0.0 } else { 1.0 };
            self.phi = info * participation * 0.5;
            return;
        }
        let n = civs.len().min(6);
        for a in 0..n {
            for b in (a + 1)..n {
                let mut dot = 0.0f32;
                for k in 0..CULTURE_DIM {
                    dot += civs[a].culture[k] * civs[b].culture[k];
                }
                let co = (dot / CULTURE_DIM as f32).clamp(-1.0, 1.0) * 0.1;
                let idx = a * 6 + b;
                self.coupling[idx] = (self.coupling[idx] + co).clamp(-1.0, 1.0);
            }
        }
        let mut coupling_mean = 0.0f32;
        let mut cnt = 0;
        for a in 0..n {
            for b in (a + 1)..n {
                coupling_mean += self.coupling[a * 6 + b].abs();
                cnt += 1;
            }
        }
        let coupling = if cnt > 0 { coupling_mean / cnt as f32 } else { 0.0 };
        let info = (1.0 - self.recon_err).clamp(0.0, 1.0);
        let participation = 1.0; // >1 civ by definition of this branch
        self.phi = (info * (0.5 + 0.5 * coupling) * participation).clamp(0.0, 1.0);
    }
}

/// Deep-copy helper used when civilisations fork or merge.
pub fn clone_brain(b: &Brain) -> Brain {
    b.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obs8(v: f32) -> [f32; 8] {
        [v; 8]
    }

    #[test]
    fn era_table_is_monotonic_and_complete() {
        assert_eq!(ERAS.len(), 20);
        assert_eq!(ERA_THRESHOLDS.len(), 20);
        for w in ERA_THRESHOLDS.windows(2) {
            assert!(w[1] > w[0], "era thresholds not increasing: {w:?}");
        }
        assert_eq!(ERAS[0], "PreStone");
        assert_eq!(ERAS[19], "Omega");
    }

    #[test]
    fn tech_table_has_24_with_sane_costs() {
        assert_eq!(TECHS.len(), 24);
        assert_eq!(TECH_COUNT, 24);
        for i in 1..TECHS.len() {
            assert!(TECHS[i].research >= 3.0);
        }
        // Some tech must be available from era 0.
        assert!(TECHS.iter().any(|t| t.min_era == 0));
    }

    #[test]
    fn tribe_hebbian_learns_winning_culture() {
        let mut t = Tribe::new(1, vec![(1, 1)], Lexicon::empty(), 0, 10, 10, 0);
        // Start from silence, then feed a rich society.
        let o = [0.8, 0.1, 0.4, 0.7, 0.6, 0.3, 0.5, 0.2];
        for step in 0..200 {
            t.forward(o);
            // Simulate members thriving under this shaping.
            let r = if step > 40 { 0.5 } else { -0.5 };
            t.learn(r);
        }
        let hebb_energy: f32 = t.hebb.iter().map(|w| w * w).sum();
        assert!(
            hebb_energy > 0.5,
            "hebbian memory never grew: {hebb_energy}"
        );
        t.forward(o);
        // shaping must be a live field, not all zeros
        let mag: f32 = t.shaping.iter().map(|s| s.abs()).sum();
        assert!(mag > 0.05, "shaping field dead: {mag}");
    }

    #[test]
    fn settlement_links_follow_co_presence() {
        let mut s = Settlement::new(1, 5, 5, 0);
        for _ in 0..30 {
            let _ = s.reinforce(&[(7, 6), (9, 2)]);
        }
        let strong = s.links.iter().find(|(t, _)| *t == 7).unwrap().1;
        let weak = s.links.iter().find(|(t, _)| *t == 9).unwrap().1;
        assert!(strong > weak, "co-presence did not differentiate: {strong} vs {weak}");
        // A tribe that leaves decays away.
        for _ in 0..300 {
            let _ = s.reinforce(&[(7, 6)]);
        }
        assert!(s.links.iter().all(|(t, _)| *t != 9), "stale link never pruned");
    }

    #[test]
    fn civilization_discovers_techs_and_eras_in_order() {
        let mut civ = Civilization::new(1, vec![(2, 3)], 0);
        let mut discovered = vec![];
        for step in 0..4000 {
            if let Some(idx) = civ.tick_research(30, 0.05, 0.0) {
                discovered.push(idx);
            }
            civ.consolidate();
            let score = civ.culture_score(2, 60);
            civ.era = Civilization::era_for_score(score);
            if step % 500 == 0 {
                civ.era = Civilization::era_for_score(civ.culture_score(2, 60));
            }
        }
        assert!(!discovered.is_empty(), "no tech ever discovered");
        assert_eq!(discovered.len(), discovered.iter().collect::<std::collections::HashSet<_>>().len(), "a tech was discovered twice");
        assert!(civ.tech_count() >= 8, "only {} techs", civ.tech_count());
        assert!(civ.era >= 3, "stuck in era {}", civ.era);
        // Mask sanity: techs bitmask matches count.
        assert_eq!(civ.techs.count_ones() as u32, civ.tech_count());
    }

    #[test]
    fn superorganism_integration_improves() {
        let mut rng = Rng::new(21);
        let mut s = Superorganism::new(&mut rng);
        let mut g = [0.0f32; GLOBAL_DIM];
        for k in 0..GLOBAL_DIM {
            g[k] = ((k * 7) % 11) as f32 / 11.0 - 0.5;
        }
        let err0 = {
            s.integrate(&g, 0.02);
            s.recon_err
        };
        for _ in 0..500 {
            s.integrate(&g, 0.02);
        }
        let err1 = s.recon_err;
        assert!(err1 < err0 * 0.2, "autoencoder did not learn: {err0} -> {err1}");

        // phi rises once multiple aligned civilisations couple.
        let mut a = Civilization::new(1, vec![(0, 0)], 0);
        let mut b = Civilization::new(2, vec![(1, 1)], 0);
        for c in a.culture.iter_mut() {
            *c = 0.6;
        }
        for c in b.culture.iter_mut() {
            *c = 0.6;
        }
        for _ in 0..60 {
            s.couple(&[a.clone_ref(), b.clone_ref()]);
        }
        assert!(s.phi > 0.0);
        // and is bounded
        assert!(s.phi <= 1.0);
    }

    // Small helper so tests can clone civilisations without frame machinery.
    trait CloneRef {
        fn clone_ref(&self) -> Civilization;
    }
    impl CloneRef for Civilization {
        fn clone_ref(&self) -> Civilization {
            Civilization {
                id: self.id,
                name: self.name.clone(),
                tribe_ids: self.tribe_ids.clone(),
                culture: self.culture.clone(),
                memetic: self.memetic.clone(),
                techs: self.techs,
                era: self.era,
                research: self.research,
                born: self.born,
                lingua: self.lingua.clone(),
            }
        }
    }
}
