//! Serialisation: the compact per-tick view frame (CBF1), the bit-exact
//! save/load format, and the JSON detail/stats endpoints the frontend uses.
//!
//! Save/load roundtrips bit-identically: RNG state, every weight, every Adam
//! moment, every forward cache and every language syllable is persisted, so
//! `load(save(e))` then `tick` produces the exact same future as `e` itself.

use crate::agent::Brain;
use crate::chronicle::ChronicleEvent;
use crate::engine::*;
use crate::language::{Lexicon, Word, CONCEPT_COUNT};
use crate::layers::*;
use crate::nn::{Activation, Dense};
use crate::world::*;

// ---------------------------------------------------------------------------
// byte helpers
// ---------------------------------------------------------------------------

pub struct Wtr {
    pub buf: Vec<u8>,
}

impl Wtr {
    pub fn new() -> Wtr {
        Wtr { buf: Vec::new() }
    }
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    pub fn bytes(&mut self, v: &[u8]) {
        self.buf.extend_from_slice(v);
    }
    pub fn len(&self) -> usize {
        self.buf.len()
    }
}

pub struct Rdr<'a> {
    pub data: &'a [u8],
    pub pos: usize,
}

impl<'a> Rdr<'a> {
    pub fn new(data: &'a [u8]) -> Rdr<'a> {
        Rdr { data, pos: 0 }
    }
    pub fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.pos + n > self.data.len() {
            return None;
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Some(s)
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|s| u16::from_le_bytes([s[0], s[1]]))
    }
    pub fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.take(4)
            .map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    pub fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|s| {
            let mut a = [0u8; 8];
            a.copy_from_slice(s);
            u64::from_le_bytes(a)
        })
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
    pub fn vec_f32(&mut self, n: usize) -> Option<Vec<f32>> {
        let mut v = Vec::with_capacity(n);
        for _ in 0..n {
            v.push(self.f32()?);
        }
        Some(v)
    }
    pub fn done(&self) -> bool {
        self.pos == self.data.len()
    }
}

// ---------------------------------------------------------------------------
// Dense / Brain / Word persistence (bit-exact, Adam moments included)
// ---------------------------------------------------------------------------

fn save_dense(w: &mut Wtr, d: &Dense) {
    w.u8(match d.activation {
        Activation::Identity => 0,
        Activation::Tanh => 1,
    });
    w.u16(d.inputs as u16);
    w.u16(d.outputs as u16);
    for arr in [
        &d.w, &d.b, &d.g_w, &d.g_b, &d.m_w, &d.v_w, &d.m_b, &d.v_b, &d.last_input, &d.last_pre,
    ] {
        w.u32(arr.len() as u32);
        for v in arr.iter() {
            w.f32(*v);
        }
    }
    w.u64(d.t);
}

fn load_dense(r: &mut Rdr) -> Option<Dense> {
    let act = match r.u8()? {
        0 => Activation::Identity,
        _ => Activation::Tanh,
    };
    let inputs = r.u16()? as usize;
    let outputs = r.u16()? as usize;
    let mut d = Dense::new(inputs, outputs, act, &mut crate::rng::Rng::new(1));
    for arr in [
        &mut d.w, &mut d.b, &mut d.g_w, &mut d.g_b, &mut d.m_w, &mut d.v_w, &mut d.m_b, &mut d.v_b,
        &mut d.last_input, &mut d.last_pre,
    ] {
        let n = r.u32()? as usize;
        if arr.len() != n {
            // reallocate if shapes differ (should not happen between versions)
            arr.clear();
            arr.resize(n, 0.0);
        }
        for v in arr.iter_mut() {
            *v = r.f32()?;
        }
    }
    d.t = r.u64()?;
    Some(d)
}

fn save_word(w: &mut Wtr, word: &Word) {
    w.u8(word.syllables.len() as u8);
    for (c, v) in &word.syllables {
        w.u8(*c);
        w.u8(*v);
    }
    for d in 0..4 {
        w.f32(word.vector[d]);
    }
    w.u32(word.births);
}

fn load_word(r: &mut Rdr) -> Option<Word> {
    let n = r.u8()? as usize;
    let mut syllables = Vec::with_capacity(n);
    for _ in 0..n {
        syllables.push((r.u8()?, r.u8()?));
    }
    let mut vector = [0.0f32; 4];
    for d in 0..4 {
        vector[d] = r.f32()?;
    }
    let births = r.u32()?;
    Some(Word {
        syllables,
        vector,
        births,
    })
}

fn save_lexicon(w: &mut Wtr, l: &Lexicon) {
    for slot in &l.words {
        match slot {
            Some(word) => {
                w.u8(1);
                save_word(w, word);
            }
            None => w.u8(0),
        }
    }
}

fn load_lexicon(r: &mut Rdr) -> Option<Lexicon> {
    let mut l = Lexicon::empty();
    for i in 0..CONCEPT_COUNT {
        if r.u8()? == 1 {
            l.words[i] = Some(load_word(r)?);
        }
    }
    Some(l)
}

fn save_brain(w: &mut Wtr, b: &Brain) {
    save_dense(w, &b.trunk1);
    save_dense(w, &b.trunk2);
    save_dense(w, &b.policy);
    save_dense(w, &b.value);
    save_dense(w, &b.wm);
}

fn load_brain(r: &mut Rdr) -> Option<Brain> {
    Some(Brain {
        trunk1: load_dense(r)?,
        trunk2: load_dense(r)?,
        policy: load_dense(r)?,
        value: load_dense(r)?,
        wm: load_dense(r)?,
    })
}

// ---------------------------------------------------------------------------
// full save / load (bit-exact)
// ---------------------------------------------------------------------------

pub const SAVE_MAGIC: u32 = 0x53425631; // "SBV1"

pub fn save(e: &Engine) -> Vec<u8> {
    let mut w = Wtr::new();
    w.u32(SAVE_MAGIC);
    w.u64(e.seed);
    let rs = e.rng.state();
    w.u64(rs[0]);
    w.u64(rs[1]);
    w.u32(e.tick);
    w.u32(e.next_agent);
    w.u32(e.next_tribe);
    w.u32(e.next_settlement);
    w.u32(e.next_civ);
    // world
    w.bytes(&e.world.biome);
    w.bytes(&e.world.river);
    for arr in [
        &e.world.elev, &e.world.food, &e.world.fert, &e.world.water,
    ] {
        for v in arr.iter() {
            w.f32(*v);
        }
    }
    for arr in [&e.world.dw_x, &e.world.dw_y, &e.world.df_x, &e.world.df_y] {
        for v in arr.iter() {
            w.i32(*v as i32);
        }
    }
    w.u8(e.world.fields_dirty as u8);
    // zones
    w.u32(e.zones.len() as u32);
    for z in &e.zones {
        w.u32(z.x);
        w.u32(z.y);
        w.f32(z.r);
        w.f32(z.strength);
        w.u32(z.until);
    }
    // wars
    w.u32(e.wars.len() as u32);
    for war in &e.wars {
        w.u32(war.a);
        w.u32(war.b);
        w.u32(war.until);
        w.u32(war.casualties);
    }
    // agents
    w.u32(e.agents.len() as u32);
    for a in &e.agents {
        w.u32(a.id);
        w.u32(a.x);
        w.u32(a.y);
        w.u32(a.age);
        w.u32(a.max_age);
        w.f32(a.hunger);
        w.f32(a.thirst);
        w.f32(a.energy);
        w.f32(a.health);
        w.u32(a.tribe);
        w.u32(a.parent);
        w.u32(a.children);
        w.u32(a.gen);
        w.u32(a.last_act as u32);
        w.f32(a.pending_reward);
        w.u8(a.history as u8);
        w.u32(a.infected);
        w.u32(a.teacher);
        for v in a.last_obs {
            w.f32(v);
        }
        save_brain(&mut w, &a.brain);
        save_lexicon(&mut w, &a.lexicon);
    }
    // tribes
    w.u32(e.tribes.len() as u32);
    for t in &e.tribes {
        w.u32(t.id);
        w.u8(t.name.len() as u8);
        for (c, v) in &t.name {
            w.u8(*c);
            w.u8(*v);
        }
        w.u32(t.members.len() as u32);
        for m in &t.members {
            w.u32(*m);
        }
        for v in &t.hebb {
            w.f32(*v);
        }
        for v in t.last_obs {
            w.f32(v);
        }
        for v in t.last_hidden {
            w.f32(v);
        }
        for v in t.shaping {
            w.f32(v);
        }
        w.f32(t.baseline);
        save_lexicon(&mut w, &t.lexicon);
        w.u8(t.color);
        w.u32(t.home_x);
        w.u32(t.home_y);
        w.u32(t.civ);
        w.u32(t.born);
    }
    // settlements
    w.u32(e.settlements.len() as u32);
    for s in &e.settlements {
        w.u32(s.id);
        w.u32(s.x);
        w.u32(s.y);
        w.u32(s.population);
        w.f32(s.activity);
        w.u32(s.born);
        w.u32(s.links.len() as u32);
        for (tid, str_) in &s.links {
            w.u32(*tid);
            w.f32(*str_);
        }
    }
    // civilisations
    w.u32(e.civs.len() as u32);
    for c in &e.civs {
        w.u32(c.id);
        w.u8(c.name.len() as u8);
        for (cc, v) in &c.name {
            w.u8(*cc);
            w.u8(*v);
        }
        w.u32(c.tribe_ids.len() as u32);
        for t in &c.tribe_ids {
            w.u32(*t);
        }
        for v in &c.culture {
            w.f32(*v);
        }
        for v in &c.memetic {
            w.f32(*v);
        }
        w.u32(c.techs);
        w.u8(c.era);
        w.f32(c.research);
        w.u32(c.born);
        save_lexicon(&mut w, &c.lingua);
    }
    // superorganism
    save_dense(&mut w, &e.superorg.enc);
    save_dense(&mut w, &e.superorg.dec);
    w.f32(e.superorg.phi);
    for v in &e.superorg.coupling {
        w.f32(*v);
    }
    w.f32(e.superorg.recon_err);
    for v in &e.superorg.pred_target {
        w.f32(*v);
    }
    // chronicle
    w.u32(e.chronicle.events.len() as u32);
    for ev in &e.chronicle.events {
        w.u32(ev.tick);
        w.u8(ev.kind);
        w.u16(ev.x);
        w.u16(ev.y);
        w.u32(ev.subject);
        w.u32(ev.object);
    }
    w.u32(e.chronicle.births_recent);
    w.u32(e.chronicle.deaths_recent);
    w.u32(e.chronicle.total_births);
    w.u32(e.chronicle.total_deaths);
    w.u32(e.chronicle.wars_begun);
    w.u32(e.chronicle.words_borrowed);
    // stats history
    w.u32(e.hist.len() as u32);
    for hp in &e.hist {
        w.u32(hp.tick);
        w.u16(hp.pop);
        w.f32(hp.reward);
        w.f32(hp.wm);
        w.f32(hp.phi);
        w.u16(hp.tribes);
        w.u16(hp.civs);
        w.u16(hp.settlements);
        w.u8(hp.era_max);
    }
    // emas and windows
    w.f32(e.reward_ema);
    w.f32(e.wm_ema);
    w.f32(e.mean_reward_window);
    w.f32(e.mean_wm_window);
    w.f32(e.window_reward_acc);
    w.f32(e.window_wm_acc);
    w.u32(e.window_count);
    w.buf
}

pub fn load(data: &[u8]) -> Option<Engine> {
    let mut r = Rdr::new(data);
    if r.u32()? != SAVE_MAGIC {
        return None;
    }
    let seed = r.u64()?;
    let s0 = r.u64()?;
    let s1 = r.u64()?;
    let mut e = Engine::new_empty(seed);
    e.rng = crate::rng::Rng::from_state([s0, s1]);
    e.tick = r.u32()?;
    e.next_agent = r.u32()?;
    e.next_tribe = r.u32()?;
    e.next_settlement = r.u32()?;
    e.next_civ = r.u32()?;
    // world
    r.take(N).map(|s| e.world.biome.copy_from_slice(s))?;
    r.take(N).map(|s| e.world.river.copy_from_slice(s))?;
    for arr in [
        &mut e.world.elev, &mut e.world.food, &mut e.world.fert, &mut e.world.water,
    ] {
        for i in 0..N {
            arr[i] = r.f32()?;
        }
    }
    for arr in [&mut e.world.dw_x, &mut e.world.dw_y, &mut e.world.df_x, &mut e.world.df_y] {
        for i in 0..N {
            arr[i] = r.i32()? as i8;
        }
    }
    e.world.fields_dirty = r.u8()? != 0;
    // zones
    let nz = r.u32()? as usize;
    for _ in 0..nz {
        e.zones.push(RewardZone {
            x: r.u32()?,
            y: r.u32()?,
            r: r.f32()?,
            strength: r.f32()?,
            until: r.u32()?,
        });
    }
    let nw = r.u32()? as usize;
    for _ in 0..nw {
        e.wars.push(WarPair {
            a: r.u32()?,
            b: r.u32()?,
            until: r.u32()?,
            casualties: r.u32()?,
        });
    }
    // agents
    let na = r.u32()? as usize;
    for _ in 0..na {
        let id = r.u32()?;
        let x = r.u32()?;
        let y = r.u32()?;
        let age = r.u32()?;
        let max_age = r.u32()?;
        let hunger = r.f32()?;
        let thirst = r.f32()?;
        let energy = r.f32()?;
        let health = r.f32()?;
        let tribe = r.u32()?;
        let parent = r.u32()?;
        let children = r.u32()?;
        let gen = r.u32()?;
        let last_act = r.u32()? as usize;
        let pending_reward = r.f32()?;
        let history = r.u8()? != 0;
        let infected = r.u32()?;
        let teacher = r.u32()?;
        let mut last_obs = [0.0f32; crate::agent::OBS];
        for v in last_obs.iter_mut() {
            *v = r.f32()?;
        }
        let brain = load_brain(&mut r)?;
        let lexicon = load_lexicon(&mut r)?;
        e.agents.push(Agent {
            id,
            x,
            y,
            age,
            max_age,
            hunger,
            thirst,
            energy,
            health,
            tribe,
            parent,
            children,
            gen,
            brain,
            lexicon,
            last_obs,
            last_act,
            pending_reward,
            history,
            infected,
            teacher,
        });
    }
    // tribes
    let nt = r.u32()? as usize;
    for _ in 0..nt {
        let id = r.u32()?;
        let nn = r.u8()? as usize;
        let mut name = Vec::with_capacity(nn);
        for _ in 0..nn {
            name.push((r.u8()?, r.u8()?));
        }
        let nm = r.u32()? as usize;
        let mut members = Vec::with_capacity(nm);
        for _ in 0..nm {
            members.push(r.u32()?);
        }
        let mut hebb = vec![0.0f32; 64];
        for v in hebb.iter_mut() {
            *v = r.f32()?;
        }
        let mut last_obs = [0.0f32; 8];
        for v in last_obs.iter_mut() {
            *v = r.f32()?;
        }
        let mut last_hidden = [0.0f32; 8];
        for v in last_hidden.iter_mut() {
            *v = r.f32()?;
        }
        let mut shaping = [0.0f32; 8];
        for v in shaping.iter_mut() {
            *v = r.f32()?;
        }
        let baseline = r.f32()?;
        let lexicon = load_lexicon(&mut r)?;
        let color = r.u8()?;
        let home_x = r.u32()?;
        let home_y = r.u32()?;
        let civ = r.u32()?;
        let born = r.u32()?;
        e.tribes.push(Tribe {
            id,
            name,
            members,
            hebb,
            last_obs,
            last_hidden,
            shaping,
            baseline,
            lexicon,
            color,
            home_x,
            home_y,
            civ,
            born,
        });
    }
    // settlements
    let ns = r.u32()? as usize;
    for _ in 0..ns {
        let id = r.u32()?;
        let x = r.u32()?;
        let y = r.u32()?;
        let population = r.u32()?;
        let activity = r.f32()?;
        let born = r.u32()?;
        let nl = r.u32()? as usize;
        let mut links = Vec::with_capacity(nl);
        for _ in 0..nl {
            links.push((r.u32()?, r.f32()?));
        }
        e.settlements.push(Settlement {
            id,
            x,
            y,
            links,
            population,
            activity,
            born,
        });
    }
    // civilisations
    let nc = r.u32()? as usize;
    for _ in 0..nc {
        let id = r.u32()?;
        let nn = r.u8()? as usize;
        let mut name = Vec::with_capacity(nn);
        for _ in 0..nn {
            name.push((r.u8()?, r.u8()?));
        }
        let nti = r.u32()? as usize;
        let mut tribe_ids = Vec::with_capacity(nti);
        for _ in 0..nti {
            tribe_ids.push(r.u32()?);
        }
        let culture = r.vec_f32(CULTURE_DIM)?;
        let memetic = r.vec_f32(CULTURE_DIM * CULTURE_DIM)?;
        let techs = r.u32()?;
        let era = r.u8()?;
        let research = r.f32()?;
        let born = r.u32()?;
        let lingua = load_lexicon(&mut r)?;
        e.civs.push(Civilization {
            id,
            name,
            tribe_ids,
            culture,
            memetic,
            techs,
            era,
            research,
            born,
            lingua,
        });
    }
    // superorganism
    e.superorg.enc = load_dense(&mut r)?;
    e.superorg.dec = load_dense(&mut r)?;
    e.superorg.phi = r.f32()?;
    for v in e.superorg.coupling.iter_mut() {
        *v = r.f32()?;
    }
    e.superorg.recon_err = r.f32()?;
    for v in e.superorg.pred_target.iter_mut() {
        *v = r.f32()?;
    }
    // chronicle
    let nev = r.u32()? as usize;
    for _ in 0..nev {
        e.chronicle.events.push(ChronicleEvent {
            tick: r.u32()?,
            kind: r.u8()?,
            x: r.u16()?,
            y: r.u16()?,
            subject: r.u32()?,
            object: r.u32()?,
        });
    }
    e.chronicle.births_recent = r.u32()?;
    e.chronicle.deaths_recent = r.u32()?;
    e.chronicle.total_births = r.u32()?;
    e.chronicle.total_deaths = r.u32()?;
    e.chronicle.wars_begun = r.u32()?;
    e.chronicle.words_borrowed = r.u32()?;
    // stats
    let nh = r.u32()? as usize;
    for _ in 0..nh {
        e.hist.push(HistPoint {
            tick: r.u32()?,
            pop: r.u16()?,
            reward: r.f32()?,
            wm: r.f32()?,
            phi: r.f32()?,
            tribes: r.u16()?,
            civs: r.u16()?,
            settlements: r.u16()?,
            era_max: r.u8()?,
        });
    }
    e.reward_ema = r.f32()?;
    e.wm_ema = r.f32()?;
    e.mean_reward_window = r.f32()?;
    e.mean_wm_window = r.f32()?;
    e.window_reward_acc = r.f32()?;
    e.window_wm_acc = r.f32()?;
    e.window_count = r.u32()?;
    if !r.done() {
        return None; // trailing garbage: version mismatch
    }
    Some(e)
}

// ---------------------------------------------------------------------------
// view frame (CBF1)
// ---------------------------------------------------------------------------

pub const FRAME_MAGIC: u32 = 0x31464243; // "CBF1" little-endian
pub const FRAME_VERSION: u32 = 1;

/// Compact binary snapshot the renderer consumes every animation frame.
pub fn view_frame(e: &Engine) -> Vec<u8> {
    let mut w = Wtr::new();
    w.u32(FRAME_MAGIC);
    w.u32(FRAME_VERSION);
    w.u32(e.tick);

    let n_events = e.chronicle.events.len().min(64);
    let hist_tail_start = e.hist.len().saturating_sub(192);

    w.u16(e.agents.len() as u16);
    w.u16(e.tribes.len() as u16);
    w.u16(e.settlements.len() as u16);
    w.u16(e.civs.len() as u16);
    w.u16(n_events as u16);
    w.u16((e.hist.len() - hist_tail_start) as u16);

    // globals
    w.u16(e.agents.len() as u16);
    w.f32(e.mean_reward_window);
    w.f32(e.mean_wm_window);
    w.f32(e.reward_ema);
    w.f32(e.superorg.phi);
    w.u8(e.civs.iter().map(|c| c.era).max().unwrap_or(0));
    w.u8(e.wars.len() as u8);
    w.u32(e.chronicle.total_births);
    w.u32(e.chronicle.total_deaths);

    // agents (26 bytes each)
    for a in &e.agents {
        w.u32(a.id);
        w.u16(a.x as u16);
        w.u16(a.y as u16);
        let tribe_idx = e
            .tribes
            .iter()
            .position(|t| t.id == a.tribe)
            .map(|p| p as u8)
            .unwrap_or(255);
        w.u8(tribe_idx);
        let mut flags = 0u8;
        if a.infected > 0 {
            flags |= 1;
        }
        if a.teacher > 0 {
            flags |= 2;
        }
        w.u8(flags);
        w.f32(a.hunger);
        w.f32(a.thirst);
        w.f32(a.energy);
        w.f32(a.health);
    }

    // tribes
    for t in &e.tribes {
        w.u32(t.id);
        w.u16(t.home_x as u16);
        w.u16(t.home_y as u16);
        w.u16(t.members.len() as u16);
        w.u8(t.color);
        let civ_idx = e
            .civs
            .iter()
            .position(|c| c.id == t.civ)
            .map(|p| p as u8)
            .unwrap_or(255);
        w.u8(civ_idx);
        let shaping: f32 = t.shaping.iter().map(|s| s.abs()).sum::<f32>() / 8.0;
        w.f32(shaping);
        w.u8(t.lexicon.known_count() as u8);
        w.u8(t.name.len() as u8);
        for (c, v) in &t.name {
            w.u8(*c);
            w.u8(*v);
        }
    }

    // settlements
    for s in &e.settlements {
        w.u32(s.id);
        w.u16(s.x as u16);
        w.u16(s.y as u16);
        w.u16(s.population as u16);
        w.f32(s.activity);
        w.u8(s.links.len().min(8) as u8);
        for (tid, str_) in s.links.iter().take(8) {
            let tix = e
                .tribes
                .iter()
                .position(|t| t.id == *tid)
                .map(|p| p as u8)
                .unwrap_or(255);
            w.u8(tix);
            w.f32(*str_);
        }
    }

    // civilisations
    for c in &e.civs {
        w.u32(c.id);
        w.u8(c.era);
        w.u32(c.techs);
        w.f32(c.research);
        w.u16(c.tribe_ids.len() as u16);
        w.u8(c.name.len() as u8);
        for (cc, v) in &c.name {
            w.u8(*cc);
            w.u8(*v);
        }
        for v in &c.culture {
            w.f32(*v);
        }
    }

    // events tail (oldest first)
    for ev in &e.chronicle.events[e.chronicle.events.len() - n_events..] {
        w.u32(ev.tick);
        w.u8(ev.kind);
        w.u16(ev.x);
        w.u16(ev.y);
        w.u32(ev.subject);
        w.u32(ev.object);
    }

    // history tail for live charts
    for hp in &e.hist[hist_tail_start..] {
        w.u32(hp.tick);
        w.u16(hp.pop);
        w.f32(hp.reward);
        w.f32(hp.wm);
        w.f32(hp.phi);
    }
    w.buf
}

/// terrain bytes for the frontend: biome | river<<4 | water<<5 per tile.
pub fn terrain_bytes(e: &Engine) -> Vec<u8> {
    let mut out = Vec::with_capacity(N + 8);
    out.extend_from_slice(&(W as u32).to_le_bytes());
    out.extend_from_slice(&(H as u32).to_le_bytes());
    for i in 0..N {
        out.push(e.world.biome[i] | ((e.world.river[i] & 1) << 4) | (if e.world.water[i] > 0.5 { 1 << 5 } else { 0 }));
    }
    out
}

// ---------------------------------------------------------------------------
// JSON endpoints
// ---------------------------------------------------------------------------

pub fn detail_json(e: &Engine, agent_id: u32) -> String {
    let a = match e.agents.iter().find(|a| a.id == agent_id) {
        Some(a) => a,
        None => return String::from("{\"error\":\"no such agent\"}"),
    };
    let mut s = String::with_capacity(8192);
    s.push_str("{\"id\":");
    s.push_str(&a.id.to_string());
    s.push_str(",\"x\":");
    s.push_str(&a.x.to_string());
    s.push_str(",\"y\":");
    s.push_str(&a.y.to_string());
    s.push_str(",\"age\":");
    s.push_str(&a.age.to_string());
    s.push_str(",\"maxAge\":");
    s.push_str(&a.max_age.to_string());
    s.push_str(",\"gen\":");
    s.push_str(&a.gen.to_string());
    s.push_str(",\"parent\":");
    s.push_str(&a.parent.to_string());
    s.push_str(",\"children\":");
    s.push_str(&a.children.to_string());
    s.push_str(",\"infected\":");
    s.push_str(&(a.infected > 0).to_string());
    s.push_str(",\"teacher\":");
    s.push_str(&(a.teacher > 0).to_string());
    for (k, v) in [
        ("hunger", a.hunger),
        ("thirst", a.thirst),
        ("energy", a.energy),
        ("health", a.health),
    ] {
        s.push_str(",\"");
        s.push_str(k);
        s.push_str("\":");
        s.push_str(&format!("{:.4}", v));
    }
    // tribe
    if a.tribe != 0 {
        if let Some(t) = e.tribes.iter().find(|t| t.id == a.tribe) {
            s.push_str(",\"tribe\":{\"id\":");
            s.push_str(&t.id.to_string());
            s.push_str(",\"members\":");
            s.push_str(&t.members.len().to_string());
            s.push_str(",\"name\":\"");
            s.push_str(&crate::language::Lexicon::empty().render_syllables(&t.name));
            s.push_str("\"}");
        }
    } else {
        s.push_str(",\"tribe\":null");
    }
    // brain readout from a private clone (does not disturb live caches)
    let mut probe = a.brain.clone();
    let h1 = probe.trunk1.forward(&a.last_obs);
    let h2 = probe.trunk2.forward(&h1);
    let logits = probe.policy.forward(&h2);
    let value = probe.value.forward(&h2)[0];
    let wm_out = probe.wm.forward(&h2);
    let probs = crate::nn::softmax(&logits);
    let mut wm_err = 0.0f32;
    for d in 0..crate::agent::OBS {
        let err = wm_out[d] - a.last_obs[d];
        wm_err += err * err;
    }
    wm_err /= crate::agent::OBS as f32;
    s.push_str(",\"obs\":[");
    for (i, v) in a.last_obs.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!("{:.3}", v));
    }
    s.push_str("],\"act\":");
    s.push_str(&a.last_act.to_string());
    s.push_str(",\"probs\":[");
    for (i, p) in probs.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!("{:.3}", p));
    }
    s.push_str("],\"value\":");
    s.push_str(&format!("{:.3}", value));
    s.push_str(",\"wmErr\":");
    s.push_str(&format!("{:.4}", wm_err));
    s.push_str(",\"policyW\":[");
    for o in 0..crate::agent::ACT {
        if o > 0 {
            s.push(',');
        }
        s.push('[');
        for i in 0..12 {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{:.3}", a.brain.policy.w[o * 12 + i]));
        }
        s.push(']');
    }
    s.push_str("],\"words\":[");
    let mut first = true;
    for (i, slot) in a.lexicon.words.iter().enumerate() {
        if let Some(word) = slot {
            if !first {
                s.push(',');
            }
            first = false;
            s.push_str("{\"c\":\"");
            s.push_str(crate::language::CONCEPTS[i]);
            s.push_str("\",\"w\":\"");
            s.push_str(&word.text());
            s.push_str("\",\"born\":");
            s.push_str(&word.births.to_string());
            s.push_str("}");
        }
    }
    s.push_str("]}");
    s
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn stats_json(e: &Engine) -> String {
    let mut s = String::with_capacity(16384);
    s.push_str("{\"tick\":");
    s.push_str(&e.tick.to_string());
    s.push_str(",\"pop\":");
    s.push_str(&e.agents.len().to_string());
    s.push_str(",\"meanReward\":");
    s.push_str(&format!("{:.4}", e.mean_reward_window));
    s.push_str(",\"rewardEma\":");
    s.push_str(&format!("{:.4}", e.reward_ema));
    s.push_str(",\"meanWm\":");
    s.push_str(&format!("{:.4}", e.mean_wm_window));
    s.push_str(",\"wmEma\":");
    s.push_str(&format!("{:.4}", e.wm_ema));
    s.push_str(",\"phi\":");
    s.push_str(&format!("{:.4}", e.superorg.phi));
    s.push_str(",\"reconErr\":");
    s.push_str(&format!("{:.5}", e.superorg.recon_err));
    s.push_str(",\"tribes\":");
    s.push_str(&e.tribes.len().to_string());
    s.push_str(",\"settlements\":");
    s.push_str(&e.settlements.len().to_string());
    s.push_str(",\"civs\":");
    s.push_str(&e.civs.len().to_string());
    s.push_str(",\"wars\":");
    s.push_str(&e.wars.len().to_string());
    s.push_str(",\"births\":");
    s.push_str(&e.chronicle.total_births.to_string());
    s.push_str(",\"deaths\":");
    s.push_str(&e.chronicle.total_deaths.to_string());
    s.push_str(",\"wordsBorrowed\":");
    s.push_str(&e.chronicle.words_borrowed.to_string());
    // mean vitals
    let pop = e.agents.len().max(1);
    let mh: f32 = e.agents.iter().map(|a| a.hunger).sum::<f32>() / pop as f32;
    let mt: f32 = e.agents.iter().map(|a| a.thirst).sum::<f32>() / pop as f32;
    let me: f32 = e.agents.iter().map(|a| a.energy).sum::<f32>() / pop as f32;
    let mhe: f32 = e.agents.iter().map(|a| a.health).sum::<f32>() / pop as f32;
    let mg: f32 = e.agents.iter().map(|a| a.gen as f32).sum::<f32>() / pop as f32;
    let mk: f32 = e.agents.iter().map(|a| a.lexicon.known_count() as f32).sum::<f32>() / pop as f32;
    s.push_str(",\"meanHunger\":");
    s.push_str(&format!("{:.4}", mh));
    s.push_str(",\"meanThirst\":");
    s.push_str(&format!("{:.4}", mt));
    s.push_str(",\"meanEnergy\":");
    s.push_str(&format!("{:.4}", me));
    s.push_str(",\"meanHealth\":");
    s.push_str(&format!("{:.4}", mhe));
    s.push_str(",\"meanGen\":");
    s.push_str(&format!("{:.2}", mg));
    s.push_str(",\"meanKnownWords\":");
    s.push_str(&format!("{:.2}", mk));
    // global vector + coupling
    let g = e.global_vector();
    s.push_str(",\"global\":[");
    for (i, v) in g.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!("{:.4}", v));
    }
    s.push_str("],\"coupling\":[");
    let nc = e.civs.len().min(6);
    for a in 0..nc {
        if a > 0 {
            s.push(',');
        }
        s.push('[');
        for b in 0..nc {
            if b > 0 {
                s.push(',');
            }
            if a == b {
                s.push('1');
            } else {
                s.push_str(&format!("{:.3}", e.superorg.coupling[a.min(b) * 6 + a.max(b)]));
            }
        }
        s.push(']');
    }
    s.push_str("]");
    // civs detail (count keeps the "civs" key)
    s.push_str(",\"civList\":[");
    for (ci, c) in e.civs.iter().enumerate() {
        if ci > 0 {
            s.push(',');
        }
        let name = crate::language::Lexicon::empty().render_syllables(&c.name);
        s.push_str("{\"id\":");
        s.push_str(&c.id.to_string());
        s.push_str(",\"name\":\"");
        s.push_str(&json_escape(name.trim()));
        s.push_str("\",\"era\":");
        s.push_str(&c.era.to_string());
        s.push_str(",\"eraName\":\"");
        s.push_str(ERAS[c.era as usize]);
        s.push_str("\",\"techs\":");
        s.push_str(&c.tech_count().to_string());
        s.push_str(",\"research\":");
        s.push_str(&format!("{:.2}", c.research));
        s.push_str(",\"tribes\":");
        s.push_str(&c.tribe_ids.len().to_string());
        s.push_str(",\"techNames\":[");
        let mut first = true;
        for (ti, t) in crate::layers::TECHS.iter().enumerate() {
            if c.has_tech(ti) {
                if !first {
                    s.push(',');
                }
                first = false;
                s.push('"');
                s.push_str(t.name);
                s.push('"');
            }
        }
        s.push_str("]}");
    }
    s.push_str("]");
    // tribes detail (count keeps the "tribes" key)
    s.push_str(",\"tribeList\":[");
    for (ti, t) in e.tribes.iter().enumerate() {
        if ti > 0 {
            s.push(',');
        }
        let name = crate::language::Lexicon::empty().render_syllables(&t.name);
        s.push_str("{\"id\":");
        s.push_str(&t.id.to_string());
        s.push_str(",\"name\":\"");
        s.push_str(&json_escape(name.trim()));
        s.push_str("\",\"members\":");
        s.push_str(&t.members.len().to_string());
        s.push_str(",\"home\":{\"x\":");
        s.push_str(&t.home_x.to_string());
        s.push_str(",\"y\":");
        s.push_str(&t.home_y.to_string());
        s.push_str("},\"civ\":");
        s.push_str(&t.civ.to_string());
        s.push_str(",\"words\":");
        s.push_str(&t.lexicon.known_count().to_string());
        s.push_str(",\"color\":");
        s.push_str(&t.color.to_string());
        s.push_str(",\"lex\":[");
        let mut first = true;
        for (ci, slot) in t.lexicon.words.iter().enumerate() {
            if let Some(word) = slot {
                if !first {
                    s.push(',');
                }
                first = false;
                s.push_str("{\"c\":\"");
                s.push_str(crate::language::CONCEPTS[ci]);
                s.push_str("\",\"w\":\"");
                s.push_str(&word.text());
                s.push_str("\"}");
            }
        }
        s.push_str("],\"obs\":[");
        for (oi, v) in t.last_obs.iter().enumerate() {
            if oi > 0 {
                s.push(',');
            }
            s.push_str(&format!("{:.3}", v));
        }
        s.push_str("],\"shaping\":[");
        for (si, v) in t.shaping.iter().enumerate() {
            if si > 0 {
                s.push(',');
            }
            s.push_str(&format!("{:.3}", v));
        }
        s.push_str("]}");
    }
    s.push_str("]");
    // dialect distance matrix between the first 8 tribes
    let n8 = e.tribes.len().min(8);
    s.push_str(",\"dist\":[");
    for a in 0..n8 {
        if a > 0 {
            s.push(',');
        }
        s.push('[');
        for b in 0..n8 {
            if b > 0 {
                s.push(',');
            }
            if a == b {
                s.push('0');
            } else {
                s.push_str(&format!(
                    "{:.3}",
                    Lexicon::distance(&e.tribes[a].lexicon, &e.tribes[b].lexicon)
                ));
            }
        }
        s.push(']');
    }
    s.push_str("]");
    // history series
    s.push_str(",\"hist\":[");
    for (i, hp) in e.hist.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "[{},{},{:.4},{:.4},{:.4},{},{},{},{}]",
            hp.tick,
            hp.pop,
            hp.reward,
            hp.wm,
            hp.phi,
            hp.tribes,
            hp.civs,
            hp.settlements,
            hp.era_max
        ));
    }
    s.push_str("]}");
    s
}

// small helper attached to Lexicon so JSON builders can render name syllables
impl Lexicon {
    pub fn render_syllables(&self, syl: &[(u8, u8)]) -> String {
        const C: [char; 14] = [
            'b', 'd', 'g', 'h', 'k', 'l', 'm', 'n', 'p', 'r', 's', 't', 'v', 'z',
        ];
        const V: [char; 5] = ['a', 'e', 'i', 'o', 'u'];
        let mut out = String::new();
        for (c, v) in syl {
            out.push(C[(*c as usize) % 14]);
            out.push(V[(*v as usize) % 5]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    /// The flagship determinism proof: save -> load -> tick yields the exact
    /// same future as ticking the original.
    #[test]
    fn save_load_roundtrip_is_bit_exact() {
        let mut a = Engine::new(21);
        a.tick_n(500);
        let bytes = save(&a);
        let mut b = load(&bytes).expect("save file failed to load");
        let fp_a = a.fingerprint();
        let fp_b = b.fingerprint();
        assert_eq!(fp_a, fp_b, "loaded engine differs immediately after load");
        a.tick_n(200);
        b.tick_n(200);
        assert_eq!(
            a.fingerprint(),
            b.fingerprint(),
            "futures diverged after 200 ticks"
        );
    }

    #[test]
    fn view_frame_layout_is_stable() {
        let mut e = Engine::new(3);
        e.tick_n(120);
        let f = view_frame(&e);
        let mut r = Rdr::new(&f);
        assert_eq!(r.u32().unwrap(), FRAME_MAGIC);
        assert_eq!(r.u32().unwrap(), FRAME_VERSION);
        let tick = r.u32().unwrap();
        assert_eq!(tick, e.tick);
        // counts
        let na = r.u16().unwrap();
        let nt = r.u16().unwrap();
        let ns = r.u16().unwrap();
        let nc = r.u16().unwrap();
        let ne = r.u16().unwrap();
        let nh = r.u16().unwrap();
        assert_eq!(na as usize, e.agents.len());
        assert_eq!(nt as usize, e.tribes.len());
        assert_eq!(ns as usize, e.settlements.len());
        assert_eq!(nc as usize, e.civs.len());
        assert_eq!(ne, e.chronicle.events.len().min(64) as u16);
        assert!(nh <= 192);
    }

    #[test]
    fn json_endpoints_return_valid_json() {
        let mut e = Engine::new(4);
        e.tick_n(300);
        let id = e.agents[0].id;
        let d = detail_json(&e, id);
        assert!(d.starts_with('{') && d.ends_with('}'));
        assert!(d.contains("\"probs\""));
        let s = stats_json(&e);
        assert!(s.starts_with('{') && s.ends_with('}'));
        assert!(s.contains("\"phi\""));
    }

    #[test]
    fn dense_roundtrip_keeps_adam_state() {
        let mut rng = Rng::new(66);
        let mut d = Dense::new(4, 3, Activation::Tanh, &mut rng);
        d.forward(&[0.1, 0.2, 0.3, 0.4]);
        d.backward(&[0.5, -0.5, 0.25]);
        d.step(0.01);
        d.backward(&[0.1, 0.2, 0.1]);
        let mut w = Wtr::new();
        save_dense(&mut w, &d);
        let mut r = Rdr::new(&w.buf);
        let d2 = load_dense(&mut r).unwrap();
        assert_eq!(d.w, d2.w);
        assert_eq!(d.m_w, d2.m_w);
        assert_eq!(d.v_w, d2.v_w);
        assert_eq!(d.g_w, d2.g_w);
        assert_eq!(d.t, d2.t);
        assert_eq!(d.last_input, d2.last_input);
    }

    #[test]
    fn corrupted_save_is_rejected() {
        let e = Engine::new(9);
        let mut bytes = save(&e);
        bytes[7] ^= 0xFF; // corrupt the rng state area
        let ok = load(&bytes).is_some();
        // corruption inside a value stream may still parse (it is valid
        // structure), so only structural corruption must fail:
        let truncated = &save(&e)[..100];
        assert!(load(truncated).is_none(), "truncated save must not load");
        let _ = ok;
        let mut bad_magic = save(&e);
        bad_magic[0] = 0x77;
        assert!(load(&bad_magic).is_none(), "bad magic must not load");
    }

}
