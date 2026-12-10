//! The engine: one `tick` advances the whole five-layer civilization network.
//!
//! Every agent observes, acts, and receives one combined actor-critic +
//! world-model gradient step (real learning, no scripted behaviour). Tribes
//! shape their members' reward fields through a Hebbian collective brain,
//! settlements link tribes, civilisations accumulate research and eras, and
//! the superorganism integrates everything into phi. God tools inject real
//! signals into these loops: reward fields, distillation, terrain rewrites.
//!
//! Transition timing: at tick t an agent first *learns* on the transition
//! (s_{t-1}, a_{t-1}, r_{t-1} -> s_t) and then *acts*. Rewards earned during
//! tick t are stored in `pending_reward` and used by the tick t+1 update, so
//! the value function has to learn the delayed structure honestly.

use crate::agent::{Brain, OBS};
use crate::chronicle::*;
use crate::language::{Lexicon, CONCEPT_COUNT};
use crate::layers::*;
use crate::rng::Rng;
use crate::world::*;
use std::collections::HashMap;

pub const POP_CAP: usize = 420;
pub const GENESIS_POP: usize = 48;
pub const HUNGER_RATE: f32 = 0.00055;
pub const THIRST_RATE: f32 = 0.00090;
pub const STAT_WINDOW: u32 = 10;
pub const HIST_CAP: usize = 1024;

// God tools (12)
pub const GOD_BLESS: u8 = 0;
pub const GOD_CURSE: u8 = 1;
pub const GOD_TEACH: u8 = 2;
pub const GOD_METEOR: u8 = 3;
pub const GOD_RAIN: u8 = 4;
pub const GOD_FOOD: u8 = 5;
pub const GOD_TERRAFORM: u8 = 6;
pub const GOD_FOREST: u8 = 7;
pub const GOD_ERASE: u8 = 8;
pub const GOD_PLAGUE: u8 = 9;
pub const GOD_SPAWN: u8 = 10;
pub const GOD_GENESIS: u8 = 11;
pub const GOD_COUNT: u8 = 12;

pub const GOD_NAMES: [&str; 12] = [
    "bless", "curse", "teach", "meteor", "rain", "food", "terraform", "forest", "erase", "plague",
    "spawn", "genesis",
];

pub struct Agent {
    pub id: u32,
    pub x: u32,
    pub y: u32,
    pub age: u32,
    pub max_age: u32,
    pub hunger: f32,
    pub thirst: f32,
    pub energy: f32,
    pub health: f32,
    pub tribe: u32,
    pub parent: u32,
    pub children: u32,
    pub gen: u32,
    pub brain: Brain,
    pub lexicon: Lexicon,
    pub last_obs: [f32; OBS],
    pub last_act: usize,
    pub pending_reward: f32,
    pub history: bool, // has at least one completed transition
    pub infected: u32, // plague ticks remaining
    pub teacher: u32, // accelerated-learning ticks remaining
}

pub struct RewardZone {
    pub x: u32,
    pub y: u32,
    pub r: f32,
    pub strength: f32,
    pub until: u32,
}

pub struct WarPair {
    pub a: u32,
    pub b: u32,
    pub until: u32,
    pub casualties: u32,
}

#[derive(Clone)]
pub struct HistPoint {
    pub tick: u32,
    pub pop: u16,
    pub reward: f32,
    pub wm: f32,
    pub phi: f32,
    pub tribes: u16,
    pub civs: u16,
    pub settlements: u16,
    pub era_max: u8,
}

fn biome_comfort(b: u8) -> f32 {
    match b {
        B_GRASS => 1.0,
        B_FOREST => 0.9,
        B_BEACH => 0.8,
        B_SAVANNA => 0.7,
        B_WETLAND => 0.6,
        B_TAIGA => 0.5,
        B_TUNDRA => 0.3,
        B_DESERT | B_MOUNTAIN => 0.22,
        B_SNOW => 0.15,
        _ => 0.4,
    }
}

pub struct Engine {
    pub seed: u64,
    pub rng: Rng,
    pub world: World,
    pub agents: Vec<Agent>,
    pub next_agent: u32,
    pub next_tribe: u32,
    pub next_settlement: u32,
    pub next_civ: u32,
    pub tribes: Vec<Tribe>,
    pub settlements: Vec<Settlement>,
    pub civs: Vec<Civilization>,
    pub superorg: Superorganism,
    pub chronicle: Chronicle,
    pub zones: Vec<RewardZone>,
    pub wars: Vec<WarPair>,
    pub tick: u32,
    pub hist: Vec<HistPoint>,
    pub reward_ema: f32,
    pub wm_ema: f32,
    pub mean_reward_window: f32,
    pub mean_wm_window: f32,
    pub window_reward_acc: f32,
    pub window_wm_acc: f32,
    pub window_count: u32,
    grid: HashMap<(u16, u16), Vec<u32>>,
}

impl Engine {
    /// A structurally-valid engine with no agents and a blank world, used
    /// as the deserialisation target for `frame::load`.
    pub fn new_empty(seed: u64) -> Engine {
        Engine {
            seed,
            rng: Rng::new(seed),
            world: World::empty(),
            agents: Vec::new(),
            next_agent: 1,
            next_tribe: 1,
            next_settlement: 1,
            next_civ: 1,
            tribes: Vec::new(),
            settlements: Vec::new(),
            civs: Vec::new(),
            superorg: Superorganism::new(&mut Rng::new(seed ^ 0x5EED_F00D)),
            chronicle: Chronicle::new(),
            zones: Vec::new(),
            wars: Vec::new(),
            tick: 0,
            hist: Vec::new(),
            reward_ema: 0.0,
            wm_ema: 0.5,
            mean_reward_window: 0.0,
            mean_wm_window: 0.5,
            window_reward_acc: 0.0,
            window_wm_acc: 0.0,
            window_count: 0,
            grid: HashMap::new(),
        }
    }

    pub fn new(seed: u64) -> Engine {
        let world = World::generate(seed);
        let mut e = Engine {
            seed,
            rng: Rng::new(seed),
            world,
            agents: Vec::with_capacity(POP_CAP + 32),
            next_agent: 1,
            next_tribe: 1,
            next_settlement: 1,
            next_civ: 1,
            tribes: Vec::new(),
            settlements: Vec::new(),
            civs: Vec::new(),
            superorg: Superorganism::new(&mut Rng::new(seed ^ 0x5EED_F00D)),
            chronicle: Chronicle::new(),
            zones: Vec::new(),
            wars: Vec::new(),
            tick: 0,
            hist: Vec::with_capacity(HIST_CAP),
            reward_ema: 0.0,
            wm_ema: 0.5,
            mean_reward_window: 0.0,
            mean_wm_window: 0.5,
            window_reward_acc: 0.0,
            window_wm_acc: 0.0,
            window_count: 0,
            grid: HashMap::new(),
        };
        // Genesis population on fertile walkable land.
        let mut placed = 0;
        let mut guard = 0;
        while placed < GENESIS_POP && guard < 40000 {
            guard += 1;
            let x = (e.rng.below(W as u32 - 16) + 8) as usize;
            let y = (e.rng.below(H as u32 - 16) + 8) as usize;
            let i = e.world.idx(x, y);
            if walkable(e.world.biome[i]) && e.world.fert[i] > 0.25 {
                e.spawn_agent(x as u32, y as u32, 0, 0, true);
                placed += 1;
            }
        }
        e.world.recompute_fields();
        e
    }

    pub fn spawn_agent(&mut self, x: u32, y: u32, parent: u32, gen: u32, genesis: bool) -> u32 {
        let id = self.next_agent;
        self.next_agent += 1;
        let (brain, lexicon) = if !genesis && parent > 0 {
            if let Some(p) = self.agents.iter().find(|a| a.id == parent) {
                (p.brain.clone(), Lexicon::inherit_from(&mut self.rng, &p.lexicon))
            } else {
                (Brain::new(&mut self.rng), Lexicon::empty())
            }
        } else {
            (Brain::new(&mut self.rng), Lexicon::empty())
        };
        let max_age = 3800 + self.rng.below(2400);
        self.agents.push(Agent {
            id,
            x,
            y,
            age: 0,
            max_age,
            hunger: self.rng.range(0.0, 0.25),
            thirst: self.rng.range(0.0, 0.25),
            energy: self.rng.range(0.5, 0.9),
            health: 1.0,
            tribe: 0,
            parent,
            children: 0,
            gen,
            brain,
            lexicon,
            last_obs: [0.0; OBS],
            last_act: 0,
            pending_reward: 0.0,
            history: false,
            infected: 0,
            teacher: 0,
        });
        if !genesis && parent > 0 {
            self.chronicle.push(self.tick, EV_BIRTH, x as u16, y as u16, id, parent);
        }
        id
    }

    fn cell_of(&self, x: u32, y: u32) -> (u16, u16) {
        ((x / 4) as u16, (y / 4) as u16)
    }

    fn rebuild_grid(&mut self) {
        self.grid.clear();
        for a in &self.agents {
            self.grid
                .entry(self.cell_of(a.x, a.y))
                .or_default()
                .push(a.id);
        }
    }

    pub fn agent_by_id(&self, id: u32) -> Option<&Agent> {
        self.agents.iter().find(|a| a.id == id)
    }

    fn build_obs(&self, idx: usize) -> [f32; OBS] {
        let a = &self.agents[idx];
        let i = self.world.idx(a.x as usize, a.y as usize);
        let mut water_here = self.world.water[i];
        let mut crowd = 0.0f32;
        let mut danger = 0.0f32;
        if water_here < 0.5 {
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let nx = a.x as i32 + dx;
                let ny = a.y as i32 + dy;
                if nx >= 0 && ny >= 0 && (nx as usize) < W && (ny as usize) < H {
                    if self.world.water[self.world.idx(nx as usize, ny as usize)] > 0.5 {
                        water_here = 0.5;
                        break;
                    }
                }
            }
        }
        let cell = self.cell_of(a.x, a.y);
        if let Some(mates) = self.grid.get(&cell) {
            for &oid in mates {
                if oid == a.id {
                    continue;
                }
                if let Some(o) = self.agent_by_id(oid) {
                    let d = (o.x as i32 - a.x as i32).abs() + (o.y as i32 - a.y as i32).abs();
                    if d <= 3 {
                        crowd += 1.0;
                        if a.tribe != 0 && o.tribe != 0 && o.tribe != a.tribe {
                            danger = 1.0;
                        }
                    }
                }
            }
        }
        let mut tribe_signal = 0.0f32;
        if a.tribe != 0 {
            if let Some(t) = self.tribes.iter().find(|t| t.id == a.tribe) {
                let mag: f32 = t.shaping.iter().map(|s| s.abs()).sum();
                tribe_signal = (mag / 8.0).min(1.0);
            }
        }
        if a.infected > 0 {
            danger = 1.0;
        }
        let mut o = [0.0f32; OBS];
        o[0] = a.hunger;
        o[1] = a.thirst;
        o[2] = a.energy;
        o[3] = a.health;
        o[4] = self.world.food[i].min(1.0);
        o[5] = water_here;
        o[6] = self.world.dw_x[i] as f32 * 0.7;
        o[7] = self.world.dw_y[i] as f32 * 0.7;
        o[8] = self.world.df_x[i] as f32 * 0.7;
        o[9] = self.world.df_y[i] as f32 * 0.7;
        o[10] = (crowd / 6.0).min(1.0);
        o[11] = biome_comfort(self.world.biome[i]);
        o[12] = a.age as f32 / a.max_age as f32;
        o[13] = tribe_signal;
        o[14] = danger;
        o[15] = 1.0;
        o
    }

    pub fn tick(&mut self) {
        self.tick_n(1);
    }

    pub fn tick_n(&mut self, n: u32) {
        for _ in 0..n {
            self.step();
        }
    }

    fn step(&mut self) {
        self.tick += 1;
        if self.world.fields_dirty {
            self.world.recompute_fields();
        }
        if self.tick % 4 == 0 {
            self.world.regrow(4.0);
        }
        self.zones.retain(|z| z.until > self.tick);
        self.rebuild_grid();

        let mut deaths: Vec<(u32, u8)> = Vec::new(); // (id, cause) 1=health 2=age
        let mut births: Vec<(u32, u32, u32, u32)> = Vec::new(); // x, y, parent, gen

        let mut idx = 0usize;
        while idx < self.agents.len() {
            let obs = self.build_obs(idx);

            // ---- learn the previous transition (real backprop) ----
            if self.agents[idx].history {
                let (prev_obs, prev_act, prev_reward) = {
                    let a = &self.agents[idx];
                    (a.last_obs, a.last_act, a.pending_reward)
                };
                let (adv, wm_loss) = {
                    let a = &mut self.agents[idx];
                    let (_, w) = a.brain.learn(&prev_obs, prev_act, prev_reward, &obs, true);
                    if a.teacher > 0 {
                        a.brain.distill_wm(&prev_obs, &obs, 2);
                    }
                    (0.0, w)
                };
                let _ = adv;
                self.window_wm_acc += wm_loss;
                self.window_count += 1;
            }

            // ---- act ----
            let action = {
                let a = &mut self.agents[idx];
                let (act, _v) = a.brain.act(&obs, &mut self.rng);
                act
            };
            {
                let a = &mut self.agents[idx];
                a.last_obs = obs;
                a.last_act = action;
                a.history = true;
            }

            // ---- apply the action; compute this transition's reward ----
            let mut reward = -0.01f32;
            {
                let a = &mut self.agents[idx];
                let (ax, ay) = (a.x, a.y);
                let ti = self.world.idx(ax as usize, ay as usize);
                match action {
                    1 => {
                        // eat
                        let f = self.world.food[ti];
                        if f >= 0.15 {
                            let bite = 0.5 * f;
                            self.world.food[ti] = (f - bite).max(0.0);
                            reward += 0.6 + 2.2 * a.hunger;
                            a.hunger = (a.hunger - 0.45 * f).max(0.0);
                            a.energy = (a.energy + 0.25 * f).min(1.0);
                        } else {
                            reward -= 0.05;
                        }
                    }
                    2 => {
                        // drink (water at or adjacent to this tile -> obs[5] > 0.4)
                        if obs[5] > 0.4 {
                            reward += 0.5 + 1.8 * a.thirst;
                            a.thirst = (a.thirst - 0.92).max(0.0);
                            a.energy = (a.energy + 0.02).min(1.0);
                        } else {
                            reward -= 0.05;
                        }
                    }
                    3 | 4 | 5 | 6 => {
                        let (dx, dy) = match action {
                            3 => (0i32, -1i32),
                            4 => (0, 1),
                            5 => (1, 0),
                            _ => (-1, 0),
                        };
                        let nx = ax as i32 + dx;
                        let ny = ay as i32 + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < W && (ny as usize) < H {
                            let np = ny as usize * W + nx as usize;
                            if walkable(self.world.biome[np]) {
                                a.x = nx as u32;
                                a.y = ny as u32;
                                a.energy = (a.energy - 0.015).max(0.0);
                                reward -= 0.01;
                            } else {
                                reward -= 0.08;
                            }
                        }
                    }
                    _ => {
                        // rest
                        a.energy = (a.energy + 0.04).min(1.0);
                        if a.energy < 0.5 {
                            reward += 0.05;
                        }
                    }
                }
            }

            // ---- vitals ----
            let mut terminal = false;
            {
                let a = &mut self.agents[idx];
                a.hunger = (a.hunger + HUNGER_RATE).min(1.0);
                a.thirst = (a.thirst + THIRST_RATE).min(1.0);
                a.age += 1;
                if a.teacher > 0 {
                    a.teacher -= 1;
                }
                if a.infected > 0 {
                    a.infected -= 1;
                    a.health = (a.health - 0.0006).max(0.0);
                    reward -= 0.05;
                }
                let starving = a.hunger > 0.85 || a.thirst > 0.85 || a.energy < 0.05;
                if starving {
                    a.health = (a.health - 0.0008).max(0.0);
                } else {
                    a.health = (a.health + 0.0004).min(1.0);
                }
                if a.hunger < 0.7 && a.thirst < 0.7 && a.health > 0.5 {
                    reward += 0.04;
                }
                // god-tool reward zones
                for z in &self.zones {
                    let d =
                        ((z.x as i32 - a.x as i32).pow(2) + (z.y as i32 - a.y as i32).pow(2)) as f32;
                    let rr = z.r * z.r;
                    if d <= rr {
                        reward += z.strength * (1.0 - d / rr);
                    }
                }
                // tribe reward shaping (L2 collective brain)
                if a.tribe != 0 {
                    let shaping = self
                        .tribes
                        .iter()
                        .find(|t| t.id == a.tribe)
                        .map(|t| t.shape_reward(&a.last_obs))
                        .unwrap_or(0.0);
                    reward += shaping;
                }
                if a.health <= 0.0 || a.age >= a.max_age {
                    terminal = true;
                }
            }

            if terminal {
                // terminal learning step, then death
                {
                    let a = &mut self.agents[idx];
                    let (prev_obs, prev_act, prev_reward) = (a.last_obs, a.last_act, a.pending_reward);
                    a.brain.learn(&prev_obs, prev_act, prev_reward - 1.0, &obs, false);
                }
                let id = self.agents[idx].id;
                let cause: u8 = if self.agents[idx].health <= 0.0 { 1 } else { 2 };
                deaths.push((id, cause));
            } else {
                // ---- reproduction ----
                let a = &self.agents[idx];
                if a.energy > 0.75
                    && a.hunger < 0.35
                    && a.thirst < 0.35
                    && a.age > 400
                    && (a.age as f32) < a.max_age as f32 * 0.7
                    && self.agents.len() + births.len() < POP_CAP
                    && self.rng.next_f32() < 0.0022
                {
                    births.push((a.x, a.y, a.id, a.gen + 1));
                    let a = &mut self.agents[idx];
                    a.energy -= 0.3;
                    a.children += 1;
                }
                let a = &mut self.agents[idx];
                a.pending_reward = reward;
                self.window_reward_acc += reward;
            }
            idx += 1;
        }

        for (x, y, parent, gen) in births {
            self.spawn_agent(x, y, parent, gen, false);
        }
        for (id, cause) in &deaths {
            self.chronicle.push(self.tick, EV_DEATH, 0, 0, *id, *cause as u32);
        }
        if !deaths.is_empty() {
            let dead: std::collections::HashSet<u32> = deaths.iter().map(|(i, _)| *i).collect();
            self.agents.retain(|a| !dead.contains(&a.id));
        }

        if self.tick % 45 == 0 {
            self.language_pass();
        }
        if self.tick % 30 == 0 {
            self.tribe_pass();
        }
        if self.tick % 90 == 0 {
            self.settlement_pass();
        }
        if self.tick % 120 == 0 {
            self.civ_pass();
            self.war_pass();
        }
        if self.tick % 60 == 0 {
            let g = self.global_vector();
            self.superorg.integrate(&g, 0.02);
            self.superorg.couple(&self.civs);
        }
        if self.tick % STAT_WINDOW == 0 {
            self.stats_pass();
        }
    }

    // ---- language contact ------------------------------------------------------

    fn language_pass(&mut self) {
        let mut coins: Vec<(u32, usize)> = Vec::new();
        for a in &self.agents {
            if a.hunger > 0.5 && a.lexicon.words[1].is_none() && self.rng.next_f32() < 0.30 {
                coins.push((a.id, 1));
            }
            if a.thirst > 0.5 && a.lexicon.words[0].is_none() && self.rng.next_f32() < 0.30 {
                coins.push((a.id, 0));
            }
            if a.lexicon.known_count() < 3 && self.rng.next_f32() < 0.05 {
                coins.push((a.id, 2 + (self.rng.below(CONCEPT_COUNT as u32 - 2) as usize)));
            }
        }
        for (id, concept) in coins {
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == id) {
                if a.lexicon.words[concept].is_none() {
                    a.lexicon.coin(&mut self.rng, concept, self.tick);
                }
            }
        }

        // contact borrowing through the spatial grid
        let cells: Vec<(u16, u16, u32)> = self
            .agents
            .iter()
            .map(|a| {
                let (cx, cy) = self.cell_of(a.x, a.y);
                (cx, cy, a.id)
            })
            .collect();
        let mut borrows: Vec<(u32, u32, usize)> = Vec::new();
        for i in 0..self.agents.len() {
            let (ai, ta, cx, cy) = {
                let a = &self.agents[i];
                (a.id, a.tribe, cells[i].0, cells[i].1)
            };
            for j in 0..self.agents.len() {
                if i == j {
                    continue;
                }
                let (oi, tb) = {
                    let o = &self.agents[j];
                    (o.id, o.tribe)
                };
                if ta != 0 && tb != 0 && ta == tb {
                    continue;
                }
                if (cells[j].0 as i32 - cx as i32).abs() > 1
                    || (cells[j].1 as i32 - cy as i32).abs() > 1
                {
                    continue;
                }
                if self.rng.next_f32() > 0.03 {
                    continue;
                }
                let concept = self.rng.below(CONCEPT_COUNT as u32) as usize;
                borrows.push((ai, oi, concept));
                if borrows.len() > 64 {
                    break;
                }
            }
            if borrows.len() > 64 {
                break;
            }
        }
        for (dst, src, concept) in borrows.into_iter().take(24) {
            let worth = match (self.agent_by_id(dst), self.agent_by_id(src)) {
                (Some(d), Some(s)) => {
                    d.lexicon.words[concept].is_none() && s.lexicon.words[concept].is_some()
                }
                _ => false,
            };
            if !worth {
                continue;
            }
            let (x, y) = match self.agent_by_id(dst) {
                Some(a) => (a.x, a.y),
                None => continue,
            };
            let src_word = match self.agent_by_id(src) {
                Some(s) => s.lexicon.words[concept].clone(),
                None => continue,
            };
            if let (Some(word), Some(a)) = (src_word, self.agents.iter_mut().find(|a| a.id == dst)) {
                a.lexicon.words[concept] = Some(word);
                self.chronicle.push(self.tick, EV_BORROW, x as u16, y as u16, dst, src);
            }
        }
    }

    // ---- L2 tribes ---------------------------------------------------------------

    fn tribe_pass(&mut self) {
        for t in self.tribes.iter_mut() {
            t.members.clear();
        }
        for a in &self.agents {
            if a.tribe != 0 {
                if let Some(t) = self.tribes.iter_mut().find(|t| t.id == a.tribe) {
                    t.members.push(a.id);
                }
            }
        }
        // dissolve empty tribes
        let fell: Vec<u32> = self
            .tribes
            .iter()
            .filter(|t| t.members.len() < 2)
            .map(|t| t.id)
            .collect();
        if !fell.is_empty() {
            self.tribes.retain(|t| !fell.contains(&t.id));
            for a in self.agents.iter_mut() {
                if a.tribe != 0 && fell.contains(&a.tribe) {
                    a.tribe = 0;
                }
            }
        }

        // collective-brain update per tribe
        for ti in 0..self.tribes.len() {
            let (obs, member_reward, cx, cy, n) = {
                let t = &self.tribes[ti];
                let mut obs = [0.0f32; 8];
                let mut n = 0.0f32;
                let mut hx = 0f64;
                let mut hy = 0f64;
                for &mid in &t.members {
                    if let Some(a) = self.agent_by_id(mid) {
                        obs[0] += a.hunger;
                        obs[1] += a.thirst;
                        obs[2] += a.energy;
                        obs[3] += a.health;
                        let i = self.world.idx(a.x as usize, a.y as usize);
                        obs[4] += self.world.food[i].min(1.0);
                        obs[5] += self.world.water[i];
                        obs[7] += a.age as f32 / a.max_age as f32;
                        hx += a.x as f64;
                        hy += a.y as f64;
                        n += 1.0;
                    }
                }
                if n == 0.0 {
                    ([0.0f32; 8], 0.0f32, 0.0f64, 0.0f64, 0.0f32)
                } else {
                    for v in obs.iter_mut() {
                        *v /= n;
                    }
                    obs[6] = (n / TRIBE_SPLIT as f32).min(1.0); // group size axis
                    let member_reward = 1.0 - obs[0].max(obs[1]) * 0.5 - (1.0 - obs[3]) * 0.3;
                    (obs, member_reward, hx / n as f64, hy / n as f64, n)
                }
            };
            if n == 0.0 {
                continue;
            }
            let t = &mut self.tribes[ti];
            // keep home near the live centroid
            t.home_x = (t.home_x as f64 * 0.9 + cx * 0.1).round() as u32;
            t.home_y = (t.home_y as f64 * 0.9 + cy * 0.1).round() as u32;
            t.forward(obs);
            t.learn(member_reward);
        }

        // association: unaffiliated agents join compatible nearby tribes
        let mut joins: Vec<(u32, u32)> = Vec::new();
        for a in &self.agents {
            if a.tribe != 0 || a.lexicon.known_count() < 2 {
                continue;
            }
            for t in &self.tribes {
                if t.members.len() >= TRIBE_SPLIT {
                    continue;
                }
                let d = (t.home_x as i32 - a.x as i32).abs() + (t.home_y as i32 - a.y as i32).abs();
                if d < 12 {
                    let resonance = Lexicon::resonance(&a.lexicon, &t.lexicon);
                    if resonance > 0.35
                        || (d < 5 && a.lexicon.known_count() >= t.lexicon.known_count())
                    {
                        joins.push((a.id, t.id));
                        break;
                    }
                }
            }
        }
        for (aid, tid) in joins {
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == aid) {
                if a.tribe == 0 {
                    a.tribe = tid;
                    if let Some(t) = self.tribes.iter_mut().find(|t| t.id == tid) {
                        t.members.push(aid);
                    }
                    self.chronicle.push(self.tick, EV_TRIBE_JOINED, 0, 0, aid, tid);
                }
            }
        }

        if self.agents.iter().filter(|a| a.tribe == 0).count() >= 3 {
            self.form_tribes();
        }

        let splits: Vec<u32> = self
            .tribes
            .iter()
            .filter(|t| t.members.len() > TRIBE_SPLIT)
            .map(|t| t.id)
            .collect();
        for tid in splits {
            self.split_tribe(tid);
        }
    }

    fn coin_name(&mut self) -> Vec<(u8, u8)> {
        let mut ns = Vec::new();
        let n = 1 + self.rng.below(3);
        for _ in 0..n {
            ns.push((self.rng.below(14) as u8, self.rng.below(5) as u8));
        }
        ns
    }

    fn form_tribes(&mut self) {
        let free: Vec<u32> = self
            .agents
            .iter()
            .filter(|a| a.tribe == 0)
            .map(|a| a.id)
            .collect();
        if free.is_empty() {
            return;
        }
        let mut formed = 0;
        for seed in free.iter().take(24) {
            if formed >= 2 {
                break;
            }
            let (sx, sy) = match self.agent_by_id(*seed) {
                Some(a) => (a.x, a.y),
                None => continue,
            };
            let too_close = self.agents.iter().any(|a| {
                a.tribe != 0
                    && (a.x as i32 - sx as i32).abs() + (a.y as i32 - sy as i32).abs() < 8
            });
            if too_close {
                continue;
            }
            let mut members: Vec<u32> = Vec::new();
            for &fid in &free {
                if let Some(a) = self.agent_by_id(fid) {
                    let d = (a.x as i32 - sx as i32).abs() + (a.y as i32 - sy as i32).abs();
                    if d <= 6 {
                        members.push(fid);
                    }
                }
            }
            if members.len() < 3 {
                continue;
            }
            // richest member lexicon seeds the tribe dialect
            let mut lex = Lexicon::empty();
            for &mid in &members {
                if let Some(a) = self.agent_by_id(mid) {
                    if a.lexicon.known_count() > lex.known_count() {
                        lex = a.lexicon.clone();
                    }
                }
            }
            for c in 0..CONCEPT_COUNT {
                if lex.words[c].is_none() {
                    for &mid in &members {
                        if let Some(a) = self.agent_by_id(mid) {
                            if let Some(w) = &a.lexicon.words[c] {
                                lex.words[c] = Some(w.clone());
                                break;
                            }
                        }
                    }
                }
            }
            let id = self.next_tribe;
            self.next_tribe += 1;
            let name = self.coin_name();
            let color = (id % 12) as u8;
            self.tribes
                .push(Tribe::new(id, name, lex, color, sx, sy, self.tick));
            let member_ids = members;
            for mid in member_ids {
                if let Some(a) = self.agents.iter_mut().find(|a| a.id == mid) {
                    a.tribe = id;
                }
            }
            if let Some(t) = self.tribes.iter_mut().find(|t| t.id == id) {
                t.members = self
                    .agents
                    .iter()
                    .filter(|a| a.tribe == id)
                    .map(|a| a.id)
                    .collect();
            }
            self.chronicle
                .push(self.tick, EV_TRIBE_FORMED, sx as u16, sy as u16, id, 0);
            formed += 1;
        }
    }

    fn split_tribe(&mut self, tid: u32) {
        let members: Vec<u32> = match self.tribes.iter().find(|t| t.id == tid) {
            Some(t) => t.members.clone(),
            None => return,
        };
        if members.len() < TRIBE_SPLIT * 2 {
            return;
        }
        let (hx, hy) = {
            let t = self.tribes.iter().find(|t| t.id == tid).unwrap();
            (t.home_x as i32, t.home_y as i32)
        };
        let mut sorted: Vec<(i32, u32)> = members
            .iter()
            .filter_map(|m| {
                self.agent_by_id(*m).map(|a| {
                    ((a.x as i32 - hx).abs() + (a.y as i32 - hy).abs(), *m)
                })
            })
            .collect();
        sorted.sort_by_key(|(d, _)| *d);
        let migrating: Vec<u32> = sorted[sorted.len() / 2..].iter().map(|(_, m)| *m).collect();
        if migrating.len() < 3 {
            return;
        }
        let id = self.next_tribe;
        self.next_tribe += 1;
        let (mut nx, mut ny) = (0i64, 0i64);
        for &m in &migrating {
            if let Some(a) = self.agent_by_id(m) {
                nx += a.x as i64;
                ny += a.y as i64;
            }
        }
        let (nx, ny) = (
            (nx / migrating.len() as i64) as u32,
            (ny / migrating.len() as i64) as u32,
        );
        let lex = match self.tribes.iter().find(|t| t.id == tid) {
            Some(t) => Lexicon::inherit_from(&mut self.rng, &t.lexicon),
            None => Lexicon::empty(),
        };
        let name = self.coin_name();
        let color = (id % 12) as u8;
        let mut t = Tribe::new(id, name, lex, color, nx, ny, self.tick);
        t.members = migrating.clone();
        self.tribes.push(t);
        for m in migrating {
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == m) {
                a.tribe = id;
            }
        }
        self.chronicle
            .push(self.tick, EV_TRIBE_FORMED, nx as u16, ny as u16, id, tid);
    }

    // ---- L3 settlements ------------------------------------------------------------

    fn settlement_pass(&mut self) {
        let mut found: Vec<(u32, u32, u32)> = Vec::new();
        for t in &self.tribes {
            if t.members.len() < 12 {
                continue;
            }
            let too_close = self.settlements.iter().any(|s| {
                (s.x as i32 - t.home_x as i32).abs() + (s.y as i32 - t.home_y as i32).abs() < 12
            });
            if too_close {
                continue;
            }
            found.push((t.home_x, t.home_y, t.id));
        }
        for (x, y, tid) in found {
            let id = self.next_settlement;
            self.next_settlement += 1;
            let mut s = Settlement::new(id, x, y, self.tick);
            s.links.push((tid, 0.5));
            self.settlements.push(s);
            self.chronicle
                .push(self.tick, EV_SETTLEMENT, x as u16, y as u16, id, tid);
        }
        for si in 0..self.settlements.len() {
            let (x, y) = (self.settlements[si].x, self.settlements[si].y);
            let mut present: Vec<(u32, u32)> = Vec::new();
            for t in self.tribes.iter() {
                let mut count = 0u32;
                for &mid in &t.members {
                    if let Some(a) = self.agent_by_id(mid) {
                        if (a.x as i32 - x as i32).abs() + (a.y as i32 - y as i32).abs() < 10 {
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    present.push((t.id, count));
                }
            }
            let _ = self.settlements[si].reinforce(&present);
        }
        // ghost settlements dissolve
        self.settlements.retain(|s| {
            s.links
                .iter()
                .any(|(tid, str_)| *str_ > 0.05 && self.tribes.iter().any(|t| t.id == *tid))
        });
    }

    // ---- L4 civilizations ------------------------------------------------------------

    fn civ_pass(&mut self) {
        // Found new civilisations from tightly-linked settlement tribes.
        let mut born: Vec<(Vec<u32>, u32, u32)> = Vec::new();
        'outer: for si in 0..self.settlements.len() {
            let linked: Vec<u32> = self.settlements[si]
                .links
                .iter()
                .filter(|(_, s)| *s > 0.25)
                .map(|(t, _)| *t)
                .collect();
            if linked.len() < 2 {
                continue;
            }
            let already = linked.iter().any(|tid| {
                self.tribes
                    .iter()
                    .find(|t| t.id == *tid)
                    .map(|t| t.civ != 0)
                    .unwrap_or(true)
            });
            if already {
                continue;
            }
            for i in 0..linked.len() {
                for j in (i + 1)..linked.len() {
                    let (la, lb) = (
                        self.tribes.iter().find(|t| t.id == linked[i]),
                        self.tribes.iter().find(|t| t.id == linked[j]),
                    );
                    if let (Some(a), Some(b)) = (la, lb) {
                        if Lexicon::resonance(&a.lexicon, &b.lexicon) > 0.45 {
                            let mut set = linked.clone();
                            set.dedup();
                            let (x, y) = (self.settlements[si].x, self.settlements[si].y);
                            born.push((set, x, y));
                            continue 'outer;
                        }
                    }
                }
            }
        }
        for (tribe_ids, x, y) in born {
            let id = self.next_civ;
            self.next_civ += 1;
            let name = self.coin_name();
            let mut civ = Civilization::new(id, name, self.tick);
            civ.tribe_ids = tribe_ids.clone();
            for &tid in &tribe_ids {
                if let Some(t) = self.tribes.iter().find(|t| t.id == tid) {
                    for c in 0..CONCEPT_COUNT {
                        if civ.lingua.words[c].is_none() {
                            civ.lingua.words[c] = t.lexicon.words[c].clone();
                        }
                    }
                }
            }
            civ.culture[0] = 0.2;
            self.civs.push(civ);
            for &tid in &tribe_ids {
                if let Some(t) = self.tribes.iter_mut().find(|t| t.id == tid) {
                    t.civ = id;
                }
            }
            self.chronicle
                .push(self.tick, EV_CIV_BORN, x as u16, y as u16, id, 0);
        }

        let mut discoveries: Vec<(usize, usize)> = Vec::new();
        let mut era_up: Vec<(usize, u8)> = Vec::new();
        let mut fell: Vec<u32> = Vec::new();
        for ci in 0..self.civs.len() {
            self.civs[ci]
                .tribe_ids
                .retain(|tid| self.tribes.iter().any(|t| t.id == *tid));
            if self.civs[ci].tribe_ids.is_empty() {
                fell.push(self.civs[ci].id);
                continue;
            }
            let (pop, my_settlements, teach) = {
                let civ = &self.civs[ci];
                let pop: u32 = civ
                    .tribe_ids
                    .iter()
                    .filter_map(|tid| self.tribes.iter().find(|t| t.id == *tid))
                    .map(|t| t.members.len() as u32)
                    .sum();
                let my_settlements = self
                    .settlements
                    .iter()
                    .filter(|s| {
                        s.links
                            .iter()
                            .any(|(tid, _)| civ.tribe_ids.contains(tid))
                    })
                    .count();
                let teach = self
                    .agents
                    .iter()
                    .filter(|a| a.teacher > 0 && civ.tribe_ids.contains(&a.tribe))
                    .count() as f32
                    * 0.02;
                (pop, my_settlements, teach)
            };
            if let Some(tech) = self.civs[ci].tick_research(pop, my_settlements as f32 * 0.05, teach)
            {
                discoveries.push((ci, tech));
            }
            self.civs[ci].consolidate();
            // culture drift: each member tribe strengthens its own memetic axis
            let axes: Vec<usize> = self.civs[ci]
                .tribe_ids
                .iter()
                .map(|tid| (*tid as usize) % CULTURE_DIM)
                .collect();
            for k in axes {
                self.civs[ci].culture[k] += 0.05 / self.civs[ci].tribe_ids.len() as f32;
            }
            let score = self.civs[ci].culture_score(my_settlements, pop);
            let new_era = Civilization::era_for_score(score);
            if new_era > self.civs[ci].era {
                era_up.push((ci, new_era));
            }
            self.civs[ci].era = new_era;
        }
        for (ci, tech) in discoveries {
            let cid = self.civs[ci].id;
            let (x, y) = self.civ_home(cid);
            self.chronicle.push(self.tick, EV_TECH, x, y, cid, tech as u32 + 1);
        }
        for (ci, era) in era_up {
            let cid = self.civs[ci].id;
            let (x, y) = self.civ_home(cid);
            self.chronicle.push(self.tick, EV_ERA, x, y, cid, era as u32);
        }
        if !fell.is_empty() {
            self.civs.retain(|c| !fell.contains(&c.id));
            for t in self.tribes.iter_mut() {
                if fell.contains(&t.civ) {
                    t.civ = 0;
                }
            }
            for id in &fell {
                let (x, y) = self.civ_home(*id);
                self.chronicle.push(self.tick, EV_CIV_FELL, x, y, *id, 0);
            }
        }
    }

    fn civ_home(&self, cid: u32) -> (u16, u16) {
        for s in &self.settlements {
            if s.links.iter().any(|(tid, _)| {
                self.tribes
                    .iter()
                    .find(|t| t.id == *tid)
                    .map(|t| t.civ == cid)
                    .unwrap_or(false)
            }) {
                return (s.x as u16, s.y as u16);
            }
        }
        (W as u16 / 2, H as u16 / 2)
    }

    // ---- war --------------------------------------------------------------------

    fn war_pass(&mut self) {
        self.wars.retain(|w| {
            w.until > self.tick
                && self.tribes.iter().any(|t| t.id == w.a)
                && self.tribes.iter().any(|t| t.id == w.b)
        });
        // combat inside ongoing wars
        for wi in 0..self.wars.len() {
            let (ta, tb) = (self.wars[wi].a, self.wars[wi].b);
            let mut casualties = 0u32;
            let mut hits: Vec<(u32, f32)> = Vec::new();
            for a in &self.agents {
                if a.tribe != ta && a.tribe != tb {
                    continue;
                }
                let enemy_tribe = if a.tribe == ta { tb } else { ta };
                let cell = self.cell_of(a.x, a.y);
                'e: for dx in -1i16..=1 {
                    for dy in -1i16..=1 {
                        let gx = cell.0 as i16 + dx;
                        let gy = cell.1 as i16 + dy;
                        if gx < 0 || gy < 0 {
                            continue;
                        }
                        if let Some(ids) = self.grid.get(&(gx as u16, gy as u16)) {
                            for &oid in ids {
                                if let Some(o) = self.agent_by_id(oid) {
                                    if o.tribe == enemy_tribe {
                                        let d = (o.x as i32 - a.x as i32).abs()
                                            + (o.y as i32 - a.y as i32).abs();
                                        if d <= 2 {
                                            hits.push((a.id, 0.05));
                                            casualties += 1;
                                            break 'e;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (id, dmg) in hits {
                if let Some(a) = self.agents.iter_mut().find(|a| a.id == id) {
                    a.health = (a.health - dmg).max(0.0);
                }
            }
            self.wars[wi].casualties += casualties;
        }
        // new wars between mutually unintelligible neighbours
        let mut new_wars: Vec<(u32, u32)> = Vec::new();
        for i in 0..self.tribes.len() {
            for j in (i + 1)..self.tribes.len() {
                let (a, b) = (&self.tribes[i], &self.tribes[j]);
                if a.civ != 0 && a.civ == b.civ {
                    continue;
                }
                if self.wars.iter().any(|w| {
                    (w.a == a.id && w.b == b.id) || (w.a == b.id && w.b == a.id)
                }) {
                    continue;
                }
                let d = (a.home_x as i32 - b.home_x as i32).abs()
                    + (a.home_y as i32 - b.home_y as i32).abs();
                if d > 46 {
                    continue;
                }
                if Lexicon::distance(&a.lexicon, &b.lexicon) > 0.62 && self.rng.next_f32() < 0.25 {
                    new_wars.push((a.id, b.id));
                }
            }
        }
        for (a, b) in new_wars {
            let (x, y) = match self.tribes.iter().find(|t| t.id == a) {
                Some(t) => (t.home_x as u16, t.home_y as u16),
                None => (0, 0),
            };
            self.wars.push(WarPair {
                a,
                b,
                until: self.tick + 800,
                casualties: 0,
            });
            self.chronicle.push(self.tick, EV_WAR_BEGIN, x, y, a, b);
        }
        // end expired wars
        let ended: Vec<(u32, u32)> = self
            .wars
            .iter()
            .filter(|w| w.until <= self.tick)
            .map(|w| (w.a, w.b))
            .collect();
        for (a, b) in ended {
            self.chronicle.push(self.tick, EV_WAR_END, 0, 0, a, b);
        }
        self.wars.retain(|w| w.until > self.tick);
        // plague contagion
        let mut infections: Vec<u32> = Vec::new();
        for a in &self.agents {
            if a.infected == 0 {
                continue;
            }
            let cell = self.cell_of(a.x, a.y);
            for oid in self.grid.get(&cell).into_iter().flatten() {
                if *oid == a.id {
                    continue;
                }
                if let Some(o) = self.agent_by_id(*oid) {
                    if o.infected == 0 && self.rng.next_f32() < 0.04 {
                        infections.push(*oid);
                    }
                }
            }
        }
        for id in infections {
            if let Some(a) = self.agents.iter_mut().find(|a| a.id == id) {
                a.infected = 900;
            }
        }
    }

    // ---- L5 global vector ---------------------------------------------------------

    pub fn global_vector(&self) -> [f32; GLOBAL_DIM] {
        let pop = self.agents.len() as f32;
        let mut g = [0.0f32; GLOBAL_DIM];
        if pop == 0.0 {
            return g;
        }
        let (mut h, mut t, mut e, mut he, mut age, mut infected, mut teachers) =
            (0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        for a in &self.agents {
            h += a.hunger;
            t += a.thirst;
            e += a.energy;
            he += a.health;
            age += a.age as f32 / a.max_age as f32;
            if a.infected > 0 {
                infected += 1.0;
            }
            if a.teacher > 0 {
                teachers += 1.0;
            }
        }
        let known: f32 = self
            .agents
            .iter()
            .map(|a| a.lexicon.known_count() as f32)
            .sum::<f32>()
            / pop;
        let era_max = self.civs.iter().map(|c| c.era).max().unwrap_or(0);
        let techs_max = self.civs.iter().map(|c| c.tech_count()).max().unwrap_or(0);
        g[0] = (pop / POP_CAP as f32).min(1.0);
        g[1] = self.reward_ema.clamp(-1.0, 1.0);
        g[2] = self.wm_ema.clamp(0.0, 1.0);
        g[3] = (h / pop).clamp(0.0, 1.0);
        g[4] = (t / pop).clamp(0.0, 1.0);
        g[5] = (e / pop).clamp(0.0, 1.0);
        g[6] = (he / pop).clamp(0.0, 1.0);
        g[7] = ((age / pop) * 2.0).min(1.0);
        g[8] = (self.tribes.len() as f32 / 8.0).min(1.0);
        g[9] = (self.settlements.len() as f32 / 6.0).min(1.0);
        g[10] = (self.civs.len() as f32 / 4.0).min(1.0);
        g[11] = (self.wars.len() as f32 / 4.0).min(1.0);
        g[12] = (known / 24.0).min(1.0);
        g[13] = (techs_max as f32 / 24.0).min(1.0);
        g[14] = (era_max as f32 / 19.0).min(1.0);
        g[15] = (infected / pop).min(1.0);
        g[16] = (teachers / pop).min(1.0);
        g[17] = (self.chronicle.births_recent as f32 / 20.0).min(1.0);
        g[18] = (self.chronicle.deaths_recent as f32 / 20.0).min(1.0);
        g[19] = self.superorg.phi;
        let mut fs = 0.0;
        let mut fn_ = 0.0;
        for i in (0..N).step_by(977) {
            fs += self.world.food[i];
            fn_ += self.world.fert[i];
        }
        g[20] = (fs / 60.0).clamp(0.0, 1.0);
        g[21] = (fn_ / 60.0).clamp(0.0, 1.0);
        g[22] = (self.chronicle.total_births as f32 / 5000.0).min(1.0);
        g[23] = (self.chronicle.total_deaths as f32 / 5000.0).min(1.0);
        g
    }

    fn stats_pass(&mut self) {
        if self.window_count > 0 {
            self.mean_reward_window = self.window_reward_acc / self.window_count as f32;
            self.mean_wm_window = self.window_wm_acc / self.window_count as f32;
            self.reward_ema = 0.98 * self.reward_ema + 0.02 * self.mean_reward_window;
            self.wm_ema = 0.98 * self.wm_ema + 0.02 * self.mean_wm_window;
            self.window_reward_acc = 0.0;
            self.window_wm_acc = 0.0;
            self.window_count = 0;
        }
        let era_max = self.civs.iter().map(|c| c.era).max().unwrap_or(0);
        self.hist.push(HistPoint {
            tick: self.tick,
            pop: self.agents.len() as u16,
            reward: self.mean_reward_window,
            wm: self.mean_wm_window,
            phi: self.superorg.phi,
            tribes: self.tribes.len() as u16,
            civs: self.civs.len() as u16,
            settlements: self.settlements.len() as u16,
            era_max,
        });
        if self.hist.len() > HIST_CAP {
            self.hist.remove(0);
        }
        self.chronicle.roll_window();
    }

    // ---- god tools -------------------------------------------------------------------

    pub fn god(&mut self, tool: u8, x: u32, y: u32, r: u32, arg: f32) {
        let r = r.max(1);
        let rr = r as i32;
        match tool {
            GOD_BLESS => {
                self.zones.push(RewardZone {
                    x,
                    y,
                    r: r as f32,
                    strength: 1.2,
                    until: self.tick + 600,
                });
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, 0);
            }
            GOD_CURSE => {
                self.zones.push(RewardZone {
                    x,
                    y,
                    r: r as f32,
                    strength: -0.8,
                    until: self.tick + 600,
                });
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, 0);
            }
            GOD_TEACH => {
                for a in self.agents.iter_mut() {
                    let d2 = (a.x as i32 - x as i32).pow(2) + (a.y as i32 - y as i32).pow(2);
                    if d2 <= rr * rr {
                        a.teacher = 600;
                    }
                }
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, 0);
            }
            GOD_METEOR => {
                let mut killed = 0u32;
                self.agents.retain(|a| {
                    let hit = (a.x as i32 - x as i32).pow(2) + (a.y as i32 - y as i32).pow(2)
                        <= rr * rr;
                    if hit {
                        killed += 1;
                    }
                    !hit
                });
                self.scar(x, y, rr, B_DESERT);
                self.chronicle.push(self.tick, EV_METEOR, x as u16, y as u16, killed, 0);
            }
            GOD_RAIN => {
                let (cx, cy) = (x as i32, y as i32);
                for dy in -rr..=rr {
                    for dx in -rr..=rr {
                        let nx = cx + dx;
                        let ny = cy + dy;
                        if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                            continue;
                        }
                        if dx * dx + dy * dy > rr * rr {
                            continue;
                        }
                        let i = ny as usize * W + nx as usize;
                        if walkable(self.world.biome[i]) {
                            if self.world.biome[i] == B_DESERT {
                                self.world.biome[i] = B_SAVANNA;
                                self.world.fert[i] = 0.3;
                            }
                            self.world.food[i] =
                                (self.world.food[i] + 0.4).min(self.world.fert[i].max(0.4));
                            self.world.river[i] = 1;
                            self.world.water[i] = 1.0;
                        }
                    }
                }
                self.world.fields_dirty = true;
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, 0);
            }
            GOD_FOOD => {
                let (cx, cy) = (x as i32, y as i32);
                for dy in -rr..=rr {
                    for dx in -rr..=rr {
                        let nx = cx + dx;
                        let ny = cy + dy;
                        if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                            continue;
                        }
                        if dx * dx + dy * dy > rr * rr {
                            continue;
                        }
                        let i = ny as usize * W + nx as usize;
                        if walkable(self.world.biome[i]) {
                            self.world.food[i] = self.world.fert[i].max(0.5);
                        }
                    }
                }
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, 0);
            }
            GOD_TERRAFORM => {
                self.scar(x, y, rr, B_GRASS);
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, 0);
            }
            GOD_FOREST => {
                self.scar(x, y, rr, B_FOREST);
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, 0);
            }
            GOD_ERASE => {
                let before = self.agents.len();
                self.agents.retain(|a| {
                    (a.x as i32 - x as i32).pow(2) + (a.y as i32 - y as i32).pow(2) > rr * rr
                });
                let gone = (before - self.agents.len()) as u32;
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, gone);
            }
            GOD_PLAGUE => {
                let mut infected = 0u32;
                for a in self.agents.iter_mut() {
                    if (a.x as i32 - x as i32).pow(2) + (a.y as i32 - y as i32).pow(2) <= rr * rr
                        && a.infected == 0
                    {
                        a.infected = 900;
                        infected += 1;
                    }
                }
                self.chronicle
                    .push(self.tick, EV_PLAGUE, x as u16, y as u16, infected, 0);
            }
            GOD_SPAWN => {
                let n = arg.max(1.0).min(24.0) as u32;
                let mut spawned = 0;
                let mut guard = 0;
                while spawned < n && guard < 400 && self.agents.len() < POP_CAP {
                    guard += 1;
                    let dx = self.rng.below(r * 2 + 1) as i32 - r as i32;
                    let dy = self.rng.below(r * 2 + 1) as i32 - r as i32;
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 1 || ny < 1 || nx >= W as i32 - 1 || ny >= H as i32 - 1 {
                        continue;
                    }
                    let i = ny as usize * W + nx as usize;
                    if walkable(self.world.biome[i]) {
                        self.spawn_agent(nx as u32, ny as u32, 0, 0, true);
                        spawned += 1;
                    }
                }
                self.chronicle.push(self.tick, EV_DIVINE, x as u16, y as u16, tool as u32, spawned);
            }
            GOD_GENESIS => {
                let mut ids = Vec::new();
                for _ in 0..5 {
                    if self.agents.len() >= POP_CAP {
                        break;
                    }
                    let (sx, sy) = self.find_walkable_near(x, y, 4);
                    let id = self.spawn_agent(sx, sy, 0, 0, true);
                    ids.push(id);
                }
                for a in self.agents.iter() {
                    if a.tribe == 0
                        && (a.x as i32 - x as i32).abs() + (a.y as i32 - y as i32).abs() < 10
                    {
                        ids.push(a.id);
                    }
                }
                ids.dedup();
                if !ids.is_empty() {
                    let id = self.next_tribe;
                    self.next_tribe += 1;
                    let mut lex = Lexicon::empty();
                    for &aid in &ids {
                        if let Some(a) = self.agent_by_id(aid) {
                            if a.lexicon.known_count() > lex.known_count() {
                                lex = a.lexicon.clone();
                            }
                        }
                    }
                    let name = self.coin_name();
                    let mut t = Tribe::new(id, name, lex, (id % 12) as u8, x, y, self.tick);
                    t.members = ids.clone();
                    self.tribes.push(t);
                    for aid in ids {
                        if let Some(a) = self.agents.iter_mut().find(|a| a.id == aid) {
                            a.tribe = id;
                        }
                    }
                    self.chronicle
                        .push(self.tick, EV_TRIBE_FORMED, x as u16, y as u16, id, 0);
                }
            }
            _ => {}
        }
    }

    fn scar(&mut self, x: u32, y: u32, rr: i32, to: u8) {
        let (cx, cy) = (x as i32, y as i32);
        for dy in -rr..=rr {
            for dx in -rr..=rr {
                let nx = cx + dx;
                let ny = cy + dy;
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                if dx * dx + dy * dy > rr * rr {
                    continue;
                }
                let i = ny as usize * W + nx as usize;
                if to == B_GRASS || to == B_FOREST {
                    // terraform only touches land that is walkable or shallow
                    if self.world.biome[i] != B_DEEP {
                        self.world.biome[i] = to;
                        self.world.fert[i] = if to == B_FOREST { 0.72 } else { 0.55 };
                        self.world.food[i] = self.world.food[i].max(0.3);
                        if to == B_GRASS {
                            self.world.river[i] = 0;
                            self.world.water[i] = 0.0;
                        }
                    }
                } else if walkable(self.world.biome[i]) {
                    // meteor: burn everything to desert
                    self.world.biome[i] = to;
                    self.world.food[i] = 0.0;
                    self.world.fert[i] = 0.02;
                    self.world.water[i] = 0.0;
                    self.world.river[i] = 0;
                }
            }
        }
        self.world.fields_dirty = true;
    }

    fn find_walkable_near(&self, x: u32, y: u32, radius: i32) -> (u32, u32) {
        let i = self
            .world
            .idx(x.min(W as u32 - 1) as usize, y.min(H as u32 - 1) as usize);
        if walkable(self.world.biome[i]) {
            return (x, y);
        }
        for d in 1..=radius {
            for dy in -d..=d {
                for dx in -d..=d {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                        continue;
                    }
                    let ni = ny as usize * W + nx as usize;
                    if walkable(self.world.biome[ni]) {
                        return (nx as u32, ny as u32);
                    }
                }
            }
        }
        (x.min(W as u32 - 1), y.min(H as u32 - 1))
    }

    // ---- fingerprint -----------------------------------------------------------------

    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        fn mix(h: &mut u64, bytes: &[u8]) {
            for &b in bytes {
                *h ^= b as u64;
                *h = h.wrapping_mul(0x100000001b3);
            }
        }
        mix(&mut h, &self.tick.to_le_bytes());
        mix(&mut h, &self.rng.state()[0].to_le_bytes());
        mix(&mut h, &self.rng.state()[1].to_le_bytes());
        for a in &self.agents {
            mix(&mut h, &a.id.to_le_bytes());
            mix(&mut h, &[a.x as u8, a.y as u8, a.tribe as u8, a.last_act as u8]);
            for v in [a.hunger, a.thirst, a.energy, a.health, a.pending_reward] {
                mix(&mut h, &v.to_bits().to_le_bytes());
            }
            mix(&mut h, &a.age.to_le_bytes());
            mix(&mut h, &a.infected.to_le_bytes());
            mix(&mut h, &a.teacher.to_le_bytes());
            for w in &a.brain.trunk1.w {
                mix(&mut h, &w.to_bits().to_le_bytes());
            }
            for w in &a.brain.trunk2.w {
                mix(&mut h, &w.to_bits().to_le_bytes());
            }
            for w in &a.brain.policy.w {
                mix(&mut h, &w.to_bits().to_le_bytes());
            }
            for w in &a.brain.value.w {
                mix(&mut h, &w.to_bits().to_le_bytes());
            }
            for w in &a.brain.wm.w {
                mix(&mut h, &w.to_bits().to_le_bytes());
            }
            for slot in &a.lexicon.words {
                if let Some(w) = slot {
                    for s in &w.syllables {
                        mix(&mut h, &[s.0, s.1]);
                    }
                    for d in 0..4 {
                        mix(&mut h, &w.vector[d].to_bits().to_le_bytes());
                    }
                }
            }
        }
        for t in &self.tribes {
            mix(&mut h, &t.id.to_le_bytes());
            mix(&mut h, &t.civ.to_le_bytes());
            for w in &t.hebb {
                mix(&mut h, &w.to_bits().to_le_bytes());
            }
            for &m in &t.members {
                mix(&mut h, &m.to_le_bytes());
            }
        }
        for s in &self.settlements {
            mix(&mut h, &s.id.to_le_bytes());
            for (t, l) in &s.links {
                mix(&mut h, &t.to_le_bytes());
                mix(&mut h, &l.to_bits().to_le_bytes());
            }
        }
        for c in &self.civs {
            mix(&mut h, &c.id.to_le_bytes());
            mix(&mut h, &c.techs.to_le_bytes());
            mix(&mut h, &c.era.to_le_bytes());
            for v in &c.culture {
                mix(&mut h, &v.to_bits().to_le_bytes());
            }
        }
        for w in &self.superorg.enc.w {
            mix(&mut h, &w.to_bits().to_le_bytes());
        }
        for w in &self.superorg.dec.w {
            mix(&mut h, &w.to_bits().to_le_bytes());
        }
        for i in (0..N).step_by(11) {
            mix(&mut h, &self.world.biome[i].to_le_bytes());
            mix(&mut h, &self.world.food[i].to_bits().to_le_bytes());
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn god_tools_do_real_things() {
        let mut e = Engine::new(101);
        let (aid, x, y) = {
            let a = &e.agents[0];
            (a.id, a.x, a.y)
        };
        let pop0 = e.agents.len();
        e.god(GOD_SPAWN, x, y, 3, 5.0);
        assert!(e.agents.len() >= pop0 + 1, "spawn tool did nothing");

        e.god(GOD_METEOR, x, y, 6, 0.0);
        assert!(
            !e.agents.iter().any(|a| a.id == aid),
            "meteor left the target agent alive"
        );
        let i = e.world.idx(x as usize, y as usize);
        assert_eq!(e.world.biome[i], B_DESERT, "meteor did not scar the land");
        assert!(e.world.fields_dirty, "meteor did not flag dirty fields");

        e.god(GOD_BLESS, x, y, 4, 0.0);
        assert_eq!(e.zones.len(), 1, "bless did not open a reward zone");
        assert!(e.zones[0].strength > 0.0);
        e.god(GOD_CURSE, x, y, 4, 0.0);
        assert_eq!(e.zones.len(), 2);

        e.god(GOD_PLAGUE, 160, 90, 200, 0.0);
        assert!(
            e.agents.iter().any(|a| a.infected > 0),
            "plague infected nobody"
        );

        let pop_b = e.agents.len();
        e.god(GOD_ERASE, W as u32 / 2, H as u32 / 2, 300, 0.0);
        assert!(e.agents.len() < pop_b, "erase tool spared everyone");
    }

    #[test]
    fn population_stays_bounded_on_long_run() {
        let mut e = Engine::new(7);
        e.tick_n(6000);
        assert!(!e.agents.is_empty(), "population died out entirely");
        assert!(e.agents.len() <= POP_CAP, "population exceeded the cap");
    }

    #[test]
    fn learning_metrics_are_real() {
        let mut e = Engine::new(13);
        e.tick_n(600);
        let wm_early = e.wm_ema;
        e.tick_n(6000);
        assert!(!e.agents.is_empty());
        assert!(
            e.wm_ema < wm_early,
            "world-model loss did not fall: {} -> {}",
            wm_early,
            e.wm_ema
        );
    }

    #[test]
    fn engine_is_deterministic_for_a_seed() {
        let mut a = Engine::new(55);
        let mut b = Engine::new(55);
        a.tick_n(300);
        b.tick_n(300);
        assert_eq!(a.fingerprint(), b.fingerprint());
        let mut c = Engine::new(56);
        c.tick_n(300);
        assert_ne!(a.fingerprint(), c.fingerprint());
    }

    #[test]
    fn society_structures_emerge() {
        let mut e = Engine::new(7);
        e.tick_n(20000);
        assert!(
            !e.tribes.is_empty(),
            "no tribe ever formed; language association is broken"
        );
        assert!(e.chronicle.total_births > 0);
        assert!(!e.chronicle.events.is_empty());
    }
}
