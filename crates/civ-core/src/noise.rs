//! Hash-based value noise + fractal Brownian motion. Zero dependencies.

fn hash01(seed: u64, x: i32, y: i32) -> f32 {
    let mut h = (seed as u32 as u64).wrapping_mul(0x9E37_79B9);
    h ^= (x as u32 as u64).wrapping_mul(0x85EB_CA6B);
    h ^= (y as u32 as u64).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 33;
    h = h.wrapping_mul(0x2545_F491_4F6C_DD1D);
    h ^= h >> 33;
    (h >> 40) as f32 * (1.0 / 16_777_216.0)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Smoothed value noise at (x, y) with grid scale `scale` (cells).
pub fn value_noise(seed: u64, x: f32, y: f32, scale: f32) -> f32 {
    let gx = x / scale;
    let gy = y / scale;
    let x0 = gx.floor() as i32;
    let y0 = gy.floor() as i32;
    let tx = smooth(gx - x0 as f32);
    let ty = smooth(gy - y0 as f32);
    let a = hash01(seed, x0, y0);
    let b = hash01(seed, x0 + 1, y0);
    let c = hash01(seed, x0, y0 + 1);
    let d = hash01(seed, x0 + 1, y0 + 1);
    let top = a + (b - a) * tx;
    let bot = c + (d - c) * tx;
    top + (bot - top) * ty
}

/// fBm: `octaves` of value noise, each octave doubling in frequency and
/// halving in amplitude. Returns [0, 1].
pub fn fbm(seed: u64, x: f32, y: f32, octaves: u32, base_scale: f32) -> f32 {
    let mut amp = 1.0f32;
    let mut total = 0.0f32;
    let mut norm = 0.0f32;
    let mut scale = base_scale;
    let mut s = seed;
    for _ in 0..octaves {
        total += amp * value_noise(s, x, y, scale);
        norm += amp;
        amp *= 0.5;
        scale *= 0.5;
        s = s.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
    }
    total / norm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fbm_stays_in_range_and_varies() {
        let mut mn = 1.0f32;
        let mut mx = 0.0f32;
        for y in 0..40 {
            for x in 0..40 {
                let v = fbm(9, x as f32, y as f32, 4, 12.0);
                assert!((0.0..=1.0).contains(&v));
                mn = mn.min(v);
                mx = mx.max(v);
            }
        }
        assert!(mx - mn > 0.4, "fbm barely varies: {mn}..{mx}");
    }

    #[test]
    fn noise_is_deterministic() {
        let a = fbm(77, 13.5, 4.25, 4, 10.0);
        let b = fbm(77, 13.5, 4.25, 4, 10.0);
        assert_eq!(a, b);
    }
}
