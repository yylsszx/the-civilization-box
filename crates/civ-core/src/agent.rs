//! Layer 1 of the civilization network: the individual brain.
//!
//! A shared 16 -> 16 -> 12 tanh trunk with three heads:
//!   - policy  (12 -> 7)  softmax over actions
//!   - value   (12 -> 1)  state-value critic (actor-critic bootstrap)
//!   - world model (12 -> 16)  MSE regression of the NEXT observation
//!
//! `learn` performs one true gradient step on the combined actor-critic +
//! world-model loss. Nothing here is scripted: the engine only ever feeds the
//! brain observations and rewards; what it learns is up to backpropagation.

use crate::nn::{softmax, Activation, Dense};
use crate::rng::Rng;

pub const OBS: usize = 16;
pub const ACT: usize = 7;

/// Stay, Eat, Drink, MoveN, MoveS, MoveE, MoveW
pub const ACTION_NAMES: [&str; ACT] = [
    "rest", "eat", "drink", "move N", "move S", "move E", "move W",
];

pub const GAMMA: f32 = 0.97;
pub const LR: f32 = 0.012;
pub const ENTROPY_BETA: f32 = 0.004;
pub const WM_LOSS_SCALE: f32 = 0.2;

pub struct Brain {
    pub trunk1: Dense, // OBS -> 16, tanh
    pub trunk2: Dense, // 16 -> 12, tanh
    pub policy: Dense, // 12 -> ACT, identity
    pub value: Dense,  // 12 -> 1, identity
    pub wm: Dense,     // 12 -> OBS, identity (next-obs regression)
}

impl Clone for Brain {
    fn clone(&self) -> Self {
        Brain {
            trunk1: self.trunk1.clone(),
            trunk2: self.trunk2.clone(),
            policy: self.policy.clone(),
            value: self.value.clone(),
            wm: self.wm.clone(),
        }
    }
}

impl Brain {
    pub fn new(rng: &mut Rng) -> Brain {
        Brain {
            trunk1: Dense::new(OBS, 16, Activation::Tanh, rng),
            trunk2: Dense::new(16, 12, Activation::Tanh, rng),
            policy: Dense::new(12, ACT, Activation::Identity, rng),
            value: Dense::new(12, 1, Activation::Identity, rng),
            wm: Dense::new(12, OBS, Activation::Identity, rng),
        }
    }

    /// Sample an action from the current policy. Returns (action, value).
    pub fn act(&mut self, obs: &[f32; OBS], rng: &mut Rng) -> (usize, f32) {
        let h1 = self.trunk1.forward(obs);
        let h2 = self.trunk2.forward(&h1);
        let logits = self.policy.forward(&h2);
        let v = self.value.forward(&h2)[0];
        let probs = softmax(&logits);
        let u = rng.next_f32();
        let mut acc = 0.0f32;
        let mut chosen = ACT - 1;
        for (k, &p) in probs.iter().enumerate() {
            acc += p;
            if u <= acc {
                chosen = k;
                break;
            }
        }
        (chosen, v)
    }

    /// Value of a state without touching the learning caches the way a full
    /// `learn` forward does (callers must still expect cache churn; `learn`
    /// snapshots and restores what it needs).
    pub fn value_of(&mut self, obs: &[f32; OBS]) -> f32 {
        let h1 = self.trunk1.forward(obs);
        let h2 = self.trunk2.forward(&h1);
        self.value.forward(&h2)[0]
    }

    /// One combined actor-critic + world-model gradient step.
    ///
    /// Loss = -adv * log pi(a) - BETA * H(pi) + 0.5 * (v - target)^2
    ///        + WM_SCALE * MSE(wm(h2), next_obs)
    ///
    /// The bootstrap `V(next)` forward overwrites the trunk caches that
    /// `backward` needs, so the main-forward caches are snapshotted and
    /// restored before backprop (a subtle bug we once shipped without).
    pub fn learn(
        &mut self,
        obs: &[f32; OBS],
        action: usize,
        reward: f32,
        next_obs: &[f32; OBS],
        alive: bool,
    ) -> (f32, f32) {
        // ---- main forward (caches stored) ----
        let h1 = self.trunk1.forward(obs);
        let h2 = self.trunk2.forward(&h1);
        let logits = self.policy.forward(&h2);
        let probs = softmax(&logits);
        let v = self.value.forward(&h2)[0];
        let wm_out = self.wm.forward(&h2);

        // ---- snapshot caches ----
        let s_t1i = self.trunk1.last_input.clone();
        let s_t1p = self.trunk1.last_pre.clone();
        let s_t2i = self.trunk2.last_input.clone();
        let s_t2p = self.trunk2.last_pre.clone();
        let s_pi_i = self.policy.last_input.clone();
        let s_pi_p = self.policy.last_pre.clone();
        let s_vi = self.value.last_input.clone();
        let s_vp = self.value.last_pre.clone();
        let s_wi = self.wm.last_input.clone();
        let s_wp = self.wm.last_pre.clone();

        // ---- bootstrap target ----
        let v_next = if alive { self.value_of(next_obs) } else { 0.0 };

        // ---- restore caches clobbered by value_of ----
        self.trunk1.last_input.copy_from_slice(&s_t1i);
        self.trunk1.last_pre.copy_from_slice(&s_t1p);
        self.trunk2.last_input.copy_from_slice(&s_t2i);
        self.trunk2.last_pre.copy_from_slice(&s_t2p);
        self.policy.last_input.copy_from_slice(&s_pi_i);
        self.policy.last_pre.copy_from_slice(&s_pi_p);
        self.value.last_input.copy_from_slice(&s_vi);
        self.value.last_pre.copy_from_slice(&s_vp);
        self.wm.last_input.copy_from_slice(&s_wi);
        self.wm.last_pre.copy_from_slice(&s_wp);

        let target = reward + GAMMA * if alive { v_next } else { 0.0 };
        let adv = target - v;

        // entropy + log pi(a)
        let mut entropy = 0.0f32;
        let mut logp_a = 0.0f32;
        for k in 0..ACT {
            let p = probs[k].max(1e-8);
            entropy -= p * p.ln();
            if k == action {
                logp_a = p.ln();
            }
        }

        // ---- gradients ----
        // policy: dL/dlogit = adv * (p - onehot a) - BETA * p * (log p + H)
        let mut d_logits = [0.0f32; ACT];
        for k in 0..ACT {
            let one = if k == action { 1.0 } else { 0.0 };
            d_logits[k] =
                adv * (probs[k] - one) - ENTROPY_BETA * probs[k] * (probs[k].max(1e-8).ln() + entropy);
        }
        // value: dL/dv = v - target
        let d_value = [v - target];
        // world model: mean-MSE gradient, scaled
        let mut d_wm = [0.0f32; OBS];
        let mut wm_err = 0.0f32;
        for d in 0..OBS {
            let e = wm_out[d] - next_obs[d];
            wm_err += e * e;
            d_wm[d] = 2.0 * e * WM_LOSS_SCALE / OBS as f32;
        }
        let wm_loss = wm_err / OBS as f32;

        // ---- backward ----
        let d_h2_pi = self.policy.backward(&d_logits);
        let d_h2_v = self.value.backward(&d_value);
        let d_h2_wm = self.wm.backward(&d_wm);
        let mut d_h2 = [0.0f32; 12];
        for k in 0..12 {
            d_h2[k] = d_h2_pi[k] + d_h2_v[k] + d_h2_wm[k];
        }
        let d_h1 = self.trunk2.backward(&d_h2);
        self.trunk1.backward(&d_h1);

        // ---- Adam steps ----
        self.trunk1.step(LR);
        self.trunk2.step(LR);
        self.policy.step(LR);
        self.value.step(LR);
        self.wm.step(LR);

        let _ = logp_a; // kept for clarity of the derivation above
        (adv, wm_loss)
    }

    /// The `teach` god tool: extra pure world-model regression steps on a
    /// demonstrated (obs -> next_obs) transition. Knowledge is distilled into
    /// the shared trunk and the WM head.
    pub fn distill_wm(&mut self, obs: &[f32; OBS], next_obs: &[f32; OBS], steps: usize) -> f32 {
        let mut last = 0.0f32;
        for _ in 0..steps {
            let h1 = self.trunk1.forward(obs);
            let h2 = self.trunk2.forward(&h1);
            let wm_out = self.wm.forward(&h2);
            let mut d_wm = [0.0f32; OBS];
            let mut err = 0.0f32;
            for d in 0..OBS {
                let e = wm_out[d] - next_obs[d];
                err += e * e;
                d_wm[d] = 2.0 * e * WM_LOSS_SCALE / OBS as f32;
            }
            last = err / OBS as f32;
            let d_h2 = self.wm.backward(&d_wm);
            let d_h1 = self.trunk2.backward(&d_h2);
            self.trunk1.backward(&d_h1);
            self.trunk1.step(LR);
            self.trunk2.step(LR);
            self.wm.step(LR);
        }
        last
    }

    pub fn param_count(&self) -> usize {
        self.trunk1.param_count()
            + self.trunk2.param_count()
            + self.policy.param_count()
            + self.value.param_count()
            + self.wm.param_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The actor really learns: with eating worth +5 in a hungry state and
    /// everything else worth 0.05, the policy must concentrate on `eat`.
    #[test]
    fn actor_critic_learns_to_eat() {
        let mut rng = Rng::new(31);
        let mut brain = Brain::new(&mut rng);
        let obs = {
            let mut o = [0.0f32; OBS];
            o[0] = 1.0; // starving
            o[15] = 1.0; // bias
            o
        };
        let mut last_adv = 0.0;
        for step in 0..900 {
            let (a, _v) = brain.act(&obs, &mut rng);
            // reward table: eat = +5.0, everything else = +0.05
            let r = if a == 1 { 5.0 } else { 0.05 };
            // one-step episodes: the terminal formulation makes V(s) == E[r],
            // so the value assert below can be exact.
            let (adv, _wm) = brain.learn(&obs, a, r, &obs, false);
            last_adv = adv;
            if step % 150 == 0 && step > 0 {
                // check greedy policy so far
                let h1 = brain.trunk1.forward(&obs);
                let h2 = brain.trunk2.forward(&h1);
                let probs = softmax(&brain.policy.forward(&h2));
                assert!(
                    probs[1] > probs.iter().cloned().fold(0.0, f32::max) * 0.05,
                    "eat still hopeless at step {step}: {:?}",
                    probs
                );
            }
        }
        // Final check: eat must dominate the learned policy.
        let h1 = brain.trunk1.forward(&obs);
        let h2 = brain.trunk2.forward(&h1);
        let probs = softmax(&brain.policy.forward(&h2));
        assert!(
            probs[1] > 0.5,
            "policy did not learn to eat: probs = {:?}",
            probs
        );
        // And the critic must have tracked the value of this state.
        let v = brain.value_of(&obs);
        assert!(
            (4.0..=6.0).contains(&v),
            "value of the eat-state drifted to {v} (expected ~5)"
        );
        assert!(last_adv.abs() < 2.5, "advantage never settled: {last_adv}");
    }

    /// The world model really regresses: a fixed obs -> next-obs transition
    /// must become predictable (loss falls by more than an order of magnitude).
    #[test]
    fn world_model_regresses_transition() {
        let mut rng = Rng::new(77);
        let mut brain = Brain::new(&mut rng);
        let obs = {
            let mut o = [0.0f32; OBS];
            for k in 0..OBS {
                o[k] = rng.range(-1.0, 1.0);
            }
            o
        };
        let mut next = obs;
        for k in 0..OBS {
            next[k] = 0.5 * obs[k] + 0.25 * obs[(k + 3) % OBS];
        }
        // Initial WM loss on this transition.
        let (_, wm0) = brain.learn(&obs, 0, 0.0, &next, true);
        for _ in 0..400 {
            brain.learn(&obs, 0, 0.0, &next, true);
        }
        let (_, wm1) = brain.learn(&obs, 0, 0.0, &next, true);
        assert!(
            wm1 < wm0 * 0.1,
            "world-model loss only fell {wm0} -> {wm1}; that is not regression"
        );
    }

    /// `teach` distillation drives the WM loss down further and fast.
    #[test]
    fn distill_wm_sharpens_predictions() {
        let mut rng = Rng::new(5);
        let mut brain = Brain::new(&mut rng);
        let obs = [0.3f32, -0.7, 0.1, 0.9, -0.2, 0.5, -0.4, 0.8, 0.0, -1.0, 0.6, 0.2, -0.9, 0.4, 1.0, -0.5];
        let mut next = [0.0f32; OBS];
        for k in 0..OBS {
            next[k] = -0.3 * obs[k] + 0.1 * obs[(k + 5) % OBS];
        }
        let loss0 = brain.distill_wm(&obs, &next, 1);
        let loss1 = brain.distill_wm(&obs, &next, 400);
        assert!(loss1 < loss0 * 0.1, "distill {loss0} -> {loss1}");
    }
}
