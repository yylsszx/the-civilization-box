//! Deterministic xoroshiro128** RNG.
//!
//! Every stochastic decision in the engine flows through this struct, and the
//! full 128-bit state serialises into save files, which is what makes
//! `save -> load -> tick` produce bit-identical futures (`frame` roundtrip test).

/// xoroshiro128** generator (Blackman & Vigna, public domain reference).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng {
    pub s0: u64,
    pub s1: u64,
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Rng {
    /// Seed from a single u64 via SplitMix64 expansion.
    pub fn new(seed: u64) -> Self {
        let mut sm = seed;
        let s0 = splitmix64(&mut sm);
        let s1 = splitmix64(&mut sm);
        let mut r = Rng { s0, s1 };
        if s0 == 0 && s1 == 0 {
            r.s0 = 0x9E37_79B9_7F4A_7C15;
        }
        // Burn a few outputs so weak seeds (0, 1, ...) do not correlate visibly.
        for _ in 0..8 {
            r.next_u64();
        }
        r
    }

    pub fn next_u64(&mut self) -> u64 {
        let s0 = self.s0;
        let mut s1 = self.s1;
        let r = s0.wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        s1 ^= s0;
        self.s0 = s0.rotate_left(24) ^ s1 ^ (s1 << 16);
        self.s1 = s1.rotate_left(37);
        r
    }

    /// Uniform f32 in [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / 16_777_216.0)
    }

    /// Uniform f32 in [-1, 1).
    pub fn next_sym_f32(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    /// Uniform integer in [0, n) - rejection-sampled so the modulo bias is zero.
    pub fn below(&mut self, n: u32) -> u32 {
        debug_assert!(n > 0);
        if n == 0 {
            return 0;
        }
        if n & (n.wrapping_sub(1)) == 0 {
            return (self.next_u64() as u32) & (n - 1);
        }
        let zone = u32::MAX - (u32::MAX % n) - 1;
        loop {
            let v = self.next_u64() as u32;
            if v <= zone {
                return v % n;
            }
        }
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }

    pub fn state(&self) -> [u64; 2] {
        [self.s0, self.s1]
    }

    pub fn from_state(s: [u64; 2]) -> Self {
        let mut r = Rng { s0: s[0], s1: s[1] };
        if s[0] == 0 && s[1] == 0 {
            r.s0 = 1;
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_for_seed() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..64 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = Rng::new(8);
        assert_ne!(Rng::new(7).next_u64(), c.next_u64());
    }

    #[test]
    fn state_roundtrip_replays() {
        let mut a = Rng::new(42);
        for _ in 0..100 {
            a.next_u64();
        }
        let snap = a.state();
        let seq_a: Vec<u64> = (0..16).map(|_| a.next_u64()).collect();
        let mut b = Rng::from_state(snap);
        let seq_b: Vec<u64> = (0..16).map(|_| b.next_u64()).collect();
        assert_eq!(seq_a, seq_b);
    }

    #[test]
    fn uniform_covers_range() {
        let mut r = Rng::new(3);
        let mut hi = 0usize;
        let mut lo = 0usize;
        for _ in 0..4000 {
            let f = r.next_f32();
            assert!((0.0..1.0).contains(&f));
            if f > 0.5 {
                hi += 1;
            } else {
                lo += 1;
            }
        }
        // A fair coin for 4000 flips stays within +-10%.
        let ratio = hi as f32 / 4000.0;
        assert!((0.45..0.55).contains(&ratio), "ratio={ratio} lo={lo}");
    }
}
