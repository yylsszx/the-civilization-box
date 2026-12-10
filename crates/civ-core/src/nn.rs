//! Hand-written dense layer with real backpropagation and Adam.
//!
//! No ML library is involved anywhere in this crate: gradients are derived and
//! accumulated by this file, and `tests::backward_matches_numerical_gradient`
//! is the standing mathematical proof that `backward` computes the true
//! derivative of whatever loss the caller feeds through it.

use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Activation {
    Identity,
    Tanh,
}

/// A fully-connected layer: `out = act(W * in + b)`.
///
/// Every field is `pub` because the frame serialiser must persist Adam moments
/// and forward caches verbatim for bit-exact save/load.
#[derive(Clone)]
pub struct Dense {
    pub inputs: usize,
    pub outputs: usize,
    pub activation: Activation,
    /// Row-major `[outputs][inputs]`.
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    /// Gradient accumulators, same layout as `w` / `b`.
    pub g_w: Vec<f32>,
    pub g_b: Vec<f32>,
    /// Adam first/second moments.
    pub m_w: Vec<f32>,
    pub v_w: Vec<f32>,
    pub m_b: Vec<f32>,
    pub v_b: Vec<f32>,
    /// Adam timestep.
    pub t: u64,
    /// Forward caches (kept so `backward` needs no extra allocations).
    pub last_input: Vec<f32>,
    pub last_pre: Vec<f32>,
}

impl Dense {
    pub fn new(inputs: usize, outputs: usize, activation: Activation, rng: &mut Rng) -> Self {
        let scale = 1.0 / (inputs as f32).sqrt();
        let mut w = Vec::with_capacity(inputs * outputs);
        for _ in 0..inputs * outputs {
            w.push(rng.range(-scale, scale));
        }
        Dense {
            inputs,
            outputs,
            activation,
            w,
            b: vec![0.0; outputs],
            g_w: vec![0.0; inputs * outputs],
            g_b: vec![0.0; outputs],
            m_w: vec![0.0; inputs * outputs],
            v_w: vec![0.0; inputs * outputs],
            m_b: vec![0.0; outputs],
            v_b: vec![0.0; outputs],
            t: 0,
            last_input: vec![0.0; inputs],
            last_pre: vec![0.0; outputs],
        }
    }

    pub fn forward(&mut self, x: &[f32]) -> Vec<f32> {
        debug_assert_eq!(x.len(), self.inputs);
        self.last_input.copy_from_slice(x);
        let mut out = vec![0.0; self.outputs];
        for o in 0..self.outputs {
            let mut acc = self.b[o];
            let row = o * self.inputs;
            for i in 0..self.inputs {
                acc += self.w[row + i] * x[i];
            }
            self.last_pre[o] = acc;
            out[o] = match self.activation {
                Activation::Identity => acc,
                Activation::Tanh => acc.tanh(),
            };
        }
        out
    }

    /// Backpropagate `d_loss/d_out` into weight grads and `d_loss/d_in`.
    pub fn backward(&mut self, d_out: &[f32]) -> Vec<f32> {
        debug_assert_eq!(d_out.len(), self.outputs);
        let mut d_pre = vec![0.0f32; self.outputs];
        for o in 0..self.outputs {
            let dz = match self.activation {
                Activation::Identity => 1.0,
                Activation::Tanh => {
                    let t = self.last_pre[o].tanh();
                    1.0 - t * t
                }
            };
            d_pre[o] = d_out[o] * dz;
        }
        let mut d_in = vec![0.0f32; self.inputs];
        for o in 0..self.outputs {
            let g = d_pre[o];
            if g == 0.0 {
                continue;
            }
            let row = o * self.inputs;
            for i in 0..self.inputs {
                self.g_w[row + i] += g * self.last_input[i];
                d_in[i] += self.w[row + i] * g;
            }
            self.g_b[o] += g;
        }
        d_in
    }

    /// One Adam step over the accumulated gradients, then clear them.
    pub fn step(&mut self, lr: f32) {
        const B1: f32 = 0.9;
        const B2: f32 = 0.999;
        const EPS: f32 = 1e-8;
        self.t += 1;
        let bc1 = 1.0 - B1.powi(self.t.min(64) as i32);
        let bc2 = 1.0 - B2.powi(self.t.min(64) as i32);
        for k in 0..self.w.len() {
            let g = self.g_w[k];
            self.m_w[k] = B1 * self.m_w[k] + (1.0 - B1) * g;
            self.v_w[k] = B2 * self.v_w[k] + (1.0 - B2) * g * g;
            let mhat = self.m_w[k] / bc1;
            let vhat = self.v_w[k] / bc2;
            self.w[k] -= lr * mhat / (vhat.sqrt() + EPS);
            self.g_w[k] = 0.0;
        }
        for o in 0..self.b.len() {
            let g = self.g_b[o];
            self.m_b[o] = B1 * self.m_b[o] + (1.0 - B1) * g;
            self.v_b[o] = B2 * self.v_b[o] + (1.0 - B2) * g * g;
            let mhat = self.m_b[o] / bc1;
            let vhat = self.v_b[o] / bc2;
            self.b[o] -= lr * mhat / (vhat.sqrt() + EPS);
            self.g_b[o] = 0.0;
        }
    }

    pub fn param_count(&self) -> usize {
        self.w.len() + self.b.len()
    }
}

pub fn softmax(logits: &[f32]) -> Vec<f32> {
    let mut m = f32::NEG_INFINITY;
    for &l in logits {
        if l > m {
            m = l;
        }
    }
    let mut p = Vec::with_capacity(logits.len());
    let mut z = 0.0f32;
    for &l in logits {
        let e = (l - m).exp();
        p.push(e);
        z += e;
    }
    let inv = 1.0 / z.max(1e-20);
    for v in p.iter_mut() {
        *v *= inv;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Central-difference check of `backward` for a random loss direction.
    /// This is the mathematical proof that the hand-derived gradients are the
    /// true derivatives (within f32 arithmetic noise).
    #[test]
    fn backward_matches_numerical_gradient() {
        let mut rng = Rng::new(2026);
        for &act in &[Activation::Identity, Activation::Tanh] {
            let mut layer = Dense::new(5, 4, act, &mut rng);
            let x: Vec<f32> = (0..5).map(|_| rng.range(-1.0, 1.0)).collect();
            let k: Vec<f32> = (0..4).map(|_| rng.range(-1.0, 1.0)).collect();

            // Analytic: dL/dout = k
            let _ = layer.forward(&x);
            let d_in_analytic = layer.backward(&k);

            let f = |layer: &Dense| -> f32 {
                let mut l = layer.clone();
                let out = l.forward(&x);
                out.iter().zip(&k).map(|(o, ki)| o * ki).sum()
            };
            let h = 1e-3f32;
            let mut max_rel = 0.0f32;
            for idx in 0..layer.w.len() {
                let mut probe = layer.clone();
                probe.w[idx] += h;
                let fp = f(&probe);
                probe.w[idx] -= 2.0 * h;
                let fm = f(&probe);
                let num = (fp - fm) / (2.0 * h);
                let ana = layer.g_w[idx];
                let denom = num.abs().max(ana.abs()).max(1e-6);
                max_rel = max_rel.max((num - ana).abs() / denom);
            }
            for o in 0..layer.b.len() {
                let mut probe = layer.clone();
                probe.b[o] += h;
                let fp = f(&probe);
                probe.b[o] -= 2.0 * h;
                let fm = f(&probe);
                let num = (fp - fm) / (2.0 * h);
                let ana = layer.g_b[o];
                let denom = num.abs().max(ana.abs()).max(1e-6);
                max_rel = max_rel.max((num - ana).abs() / denom);
            }
            assert!(
                max_rel < 2e-2,
                "activation {act:?} max relative error {max_rel}"
            );

            // d_in check: perturb x directly and re-measure the same loss.
            let base_x = x.clone();
            let mut din_err = 0.0f32;
            for i in 0..5 {
                let mut xp = base_x.clone();
                xp[i] += h;
                let fp = {
                    let mut l = layer.clone();
                    l.forward(&xp).iter().zip(&k).map(|(o, ki)| o * ki).sum::<f32>()
                };
                let mut xm = base_x.clone();
                xm[i] -= h;
                let fm = {
                    let mut l = layer.clone();
                    l.forward(&xm).iter().zip(&k).map(|(o, ki)| o * ki).sum::<f32>()
                };
                let num = (fp - fm) / (2.0 * h);
                let denom = num.abs().max(d_in_analytic[i].abs()).max(1e-6);
                din_err = din_err.max((num - d_in_analytic[i]).abs() / denom);
            }
            assert!(
                din_err < 2e-2,
                "activation {act:?} d_in max relative error {din_err}"
            );
        }
    }

    #[test]
    fn adam_reduces_convex_loss() {
        // Fit a single layer to a fixed linear target; loss must fall hard.
        let mut rng = Rng::new(11);
        let mut l = Dense::new(3, 2, Activation::Identity, &mut rng);
        let x = [0.6, -0.4, 0.9];
        let target = [1.0, -1.0];
        let loss0 = {
            let out = l.forward(&x);
            out.iter().zip(target).map(|(o, t)| (o - t) * (o - t)).sum::<f32>()
        };
        for _ in 0..200 {
            let out = l.forward(&x);
            let d: Vec<f32> = out.iter().zip(target).map(|(o, t)| 2.0 * (o - t)).collect();
            l.backward(&d);
            l.step(0.05);
        }
        let loss1 = {
            let out = l.forward(&x);
            out.iter().zip(target).map(|(o, t)| (o - t) * (o - t)).sum::<f32>()
        };
        assert!(loss1 < loss0 * 0.01, "loss0={loss0} loss1={loss1}");
    }
}
