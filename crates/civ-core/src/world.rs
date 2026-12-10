//! The 320x180 procedural world: 12 biomes, dome-shaped island, downhill rivers,
//! food regrowth and O(1) BFS direction fields that agents use to navigate
//! toward water and food without any hard-coded pathfinding policy.

use crate::noise::fbm;
use crate::rng::Rng;

pub const W: usize = 320;
pub const H: usize = 180;
pub const N: usize = W * H;

// ---- 12 biomes -----------------------------------------------------------
pub const B_DEEP: u8 = 0;
pub const B_OCEAN: u8 = 1;
pub const B_BEACH: u8 = 2;
pub const B_WETLAND: u8 = 3;
pub const B_GRASS: u8 = 4;
pub const B_SAVANNA: u8 = 5;
pub const B_FOREST: u8 = 6;
pub const B_TAIGA: u8 = 7;
pub const B_DESERT: u8 = 8;
pub const B_TUNDRA: u8 = 9;
pub const B_SNOW: u8 = 10;
pub const B_MOUNTAIN: u8 = 11;
pub const BIOME_COUNT: usize = 12;

pub const BIOME_NAMES: [&str; 12] = [
    "deep ocean",
    "ocean",
    "beach",
    "wetland",
    "grassland",
    "savanna",
    "forest",
    "taiga",
    "desert",
    "tundra",
    "snow",
    "mountain",
];

fn fertility(b: u8) -> f32 {
    match b {
        B_DEEP => 0.0,
        B_OCEAN => 0.0,
        B_BEACH => 0.15,
        B_WETLAND => 0.45,
        B_GRASS => 0.55,
        B_SAVANNA => 0.30,
        B_FOREST => 0.72,
        B_TAIGA => 0.25,
        B_DESERT => 0.05,
        B_TUNDRA => 0.12,
        B_SNOW => 0.03,
        B_MOUNTAIN => 0.05,
        _ => 0.0,
    }
}

fn is_water_biome(b: u8) -> bool {
    b == B_DEEP || b == B_OCEAN || b == B_WETLAND
}

pub fn walkable(b: u8) -> bool {
    b != B_DEEP && b != B_OCEAN && b != B_MOUNTAIN
}

pub struct World {
    pub seed: u64,
    pub biome: Vec<u8>,
    pub river: Vec<u8>,
    pub elev: Vec<f32>,
    pub food: Vec<f32>,
    pub fert: Vec<f32>,
    /// 1.0 on ocean / wetland / river tiles.
    pub water: Vec<f32>,
    // BFS direction fields: 8-way unit step toward the nearest source.
    pub dw_x: Vec<i8>,
    pub dw_y: Vec<i8>,
    pub df_x: Vec<i8>,
    pub df_y: Vec<i8>,
    pub fields_dirty: bool,
}

impl World {
    pub fn generate(seed: u64) -> World {
        let mut w = World {
            seed,
            biome: vec![0; N],
            river: vec![0; N],
            elev: vec![0.0; N],
            food: vec![0.0; N],
            fert: vec![0.0; N],
            water: vec![0.0; N],
            dw_x: vec![0; N],
            dw_y: vec![0; N],
            df_x: vec![0; N],
            df_y: vec![0; N],
            fields_dirty: true,
        };
        w.build_terrain();
        w.carve_rivers();
        w.finish();
        w
    }

    fn build_terrain(&mut self) {
        let ew = 48.0f32; // elevation base scale
        let es = 7u32; // elevation octaves
        let mw = 31.0f32; // moisture base scale
        let ms = 5u32; // moisture octaves
        for y in 0..H {
            for x in 0..W {
                let i = y * W + x;
                let nx = x as f32;
                let ny = y as f32;
                let mut e = fbm(self.seed, nx, ny, es, ew);
                let m = fbm(self.seed ^ 0xABCD, nx, ny, ms, mw);
                // Multiplicative island dome: the factor itself falls to 0 at the
                // border rectangle, so nothing on the rim can stay above sea level.
                let dx = (x as f32 / W as f32) * 2.0 - 1.0;
                let dy = (y as f32 / H as f32) * 2.0 - 1.0;
                let rx = 1.0 - dx.abs().powf(2.6);
                let ry = 1.0 - dy.abs().powf(2.6);
                let dome = (rx * ry).clamp(0.0, 1.0);
                e = (e * 0.82 + 0.30) * dome;
                self.elev[i] = e;
                let b = if e < 0.30 {
                    if e < 0.22 {
                        B_DEEP
                    } else {
                        B_OCEAN
                    }
                } else if e < 0.345 {
                    B_BEACH
                } else if e > 0.78 {
                    B_MOUNTAIN
                } else if m < 0.28 {
                    B_DESERT
                } else if m > 0.72 {
                    if e > 0.52 {
                        B_TAIGA
                    } else {
                        B_FOREST
                    }
                } else if e < 0.42 {
                    if m > 0.55 {
                        B_WETLAND
                    } else {
                        B_SAVANNA
                    }
                } else if m > 0.45 {
                    B_FOREST
                } else {
                    B_GRASS
                };
                // Cold poles: snow/tundra bands top and bottom.
                let lat = (y as f32 / H as f32 - 0.5).abs() * 2.0;
                let b = if b == B_MOUNTAIN || b == B_DEEP || b == B_OCEAN {
                    b
                } else if lat > 0.82 {
                    B_SNOW
                } else if lat > 0.70 && m < 0.6 {
                    B_TUNDRA
                } else {
                    b
                };
                self.biome[i] = b;
            }
        }
    }

    fn carve_rivers(&mut self) {
        // Start from the highest peaks, walk steepest descent, mark river tiles.
        let mut rng = Rng::new(self.seed ^ 0x5113);
        let mut starts: Vec<usize> = (0..N)
            .filter(|&i| self.biome[i] == B_MOUNTAIN)
            .collect();
        starts.sort_by(|a, b| self.elev[*b].partial_cmp(&self.elev[*a]).unwrap());
        let mut carved = 0usize;
        for &start in starts.iter().take(64) {
            let mut pos = start;
            for _ in 0..400 {
                if !walkable(self.biome[pos]) {
                    break;
                }
                if self.biome[pos] != B_MOUNTAIN {
                    self.river[pos] = 1;
                    carved += 1;
                }
                // steepest 8-neighbour
                let (cx, cy) = (pos % W, pos / W);
                let mut best = pos;
                let mut best_e = self.elev[pos];
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                            continue;
                        }
                        let np = ny as usize * W + nx as usize;
                        if self.elev[np] < best_e || (self.elev[np] == best_e && rng.below(2) == 0) {
                            best_e = self.elev[np];
                            best = np;
                        }
                    }
                }
                if best == pos {
                    // local minimum -> become lake/wetland
                    self.biome[pos] = B_WETLAND;
                    break;
                }
                pos = best;
            }
        }
        let _ = carved;
    }

    fn finish(&mut self) {
        for i in 0..N {
            let b = self.biome[i];
            let mut f = fertility(b);
            if self.river[i] == 1 {
                f = (f + 0.25).min(0.85);
            }
            self.fert[i] = f;
            self.food[i] = f * fbm(self.seed ^ 0xF00D, (i % W) as f32, (i / W) as f32, 3, 9.0);
            self.water[i] = if is_water_biome(b) || self.river[i] == 1 {
                1.0
            } else {
                0.0
            };
        }
    }

    /// Multi-source BFS distance transform + direction fields, recomputed
    /// whenever terrain was mutated by a god tool.
    pub fn recompute_fields(&mut self) {
        let (mut d_w, mut d_f) = (vec![u16::MAX; N], vec![u16::MAX; N]);
        let mut q: Vec<usize> = Vec::with_capacity(N);
        // Water sources.
        for i in 0..N {
            if self.water[i] > 0.0 {
                d_w[i] = 0;
                q.push(i);
            }
        }
        bfs_dist(&mut d_w, &mut q);
        // Food sources: the most food-dense quartile of walkable land.
        q.clear();
        let mut lands: Vec<usize> = (0..N).filter(|&i| walkable(self.biome[i])).collect();
        lands.sort_by(|a, b| self.food[*b].partial_cmp(&self.food[*a]).unwrap());
        let sources = (lands.len() / 4).max(8);
        for &i in lands.iter().take(sources) {
            d_f[i] = 0;
            q.push(i);
        }
        if q.is_empty() {
            for i in 0..N.min(64) {
                d_f[i] = 0;
            }
        }
        bfs_dist(&mut d_f, &mut q);
        // Direction = step toward the 8-neighbour with the smallest distance.
        for i in 0..N {
            let (dx, dy) = step_dir(&d_w, i);
            self.dw_x[i] = dx;
            self.dw_y[i] = dy;
            let (dx, dy) = step_dir(&d_f, i);
            self.df_x[i] = dx;
            self.df_y[i] = dy;
        }
        self.fields_dirty = false;
    }

    /// Logistic food regrowth toward local fertility. Called every 4th tick
    /// with 4x rate, which keeps long runs cheap without changing semantics.
    pub fn regrow(&mut self, rate4: f32) {
        for i in 0..N {
            let cap = self.fert[i];
            if cap > 0.0 {
                let f = self.food[i];
                self.food[i] = f + rate4 * cap * 0.05 * (1.0 - f / cap);
            }
        }
    }

    /// A blank world (all deep ocean) used as the deserialisation target.
    pub fn empty() -> World {
        World {
            seed: 0,
            biome: vec![B_DEEP; N],
            river: vec![0; N],
            elev: vec![0.0; N],
            food: vec![0.0; N],
            fert: vec![0.0; N],
            water: vec![0.0; N],
            dw_x: vec![0; N],
            dw_y: vec![0; N],
            df_x: vec![0; N],
            df_y: vec![0; N],
            fields_dirty: true,
        }
    }

    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * W + x
    }
}

fn bfs_dist(dist: &mut [u16], q: &mut Vec<usize>) {
    let mut head = 0usize;
    while head < q.len() {
        let cur = q[head];
        head += 1;
        let d = dist[cur];
        if d == u16::MAX {
            continue;
        }
        let (cx, cy) = (cur % W, cur / W);
        let nd = d + 1;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = cx as i32 + dx;
                let ny = cy as i32 + dy;
                if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                    continue;
                }
                let np = ny as usize * W + nx as usize;
                if dist[np] > nd {
                    dist[np] = nd;
                    q.push(np);
                }
            }
        }
    }
}

fn step_dir(dist: &[u16], i: usize) -> (i8, i8) {
    let d0 = dist[i];
    let (cx, cy) = (i % W, i / W);
    let mut best_d = d0;
    let (mut bx, mut by) = (0i8, 0i8);
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let nx = cx as i32 + dx;
            let ny = cy as i32 + dy;
            if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                continue;
            }
            let np = ny as usize * W + nx as usize;
            if dist[np] < best_d {
                best_d = dist[np];
                bx = dx as i8;
                by = dy as i8;
            }
        }
    }
    (bx, by)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_has_all_twelve_biomes_and_inland() {
        let w = World::generate(7);
        let mut seen = [false; BIOME_COUNT];
        for &b in &w.biome {
            seen[b as usize] = true;
        }
        for (i, s) in seen.iter().enumerate() {
            assert!(*s, "biome {i} ({}) never appears", BIOME_NAMES[i]);
        }
        // Center must be walkable land; the rim must be ocean.
        assert!(walkable(w.biome[w.idx(W / 2, H / 2)]));
        assert!(!walkable(w.biome[w.idx(1, 1)]));
        assert!(!walkable(w.biome[w.idx(W - 2, H / 2)]));
    }

    #[test]
    fn direction_fields_point_toward_water_and_food() {
        let mut w = World::generate(3);
        w.recompute_fields();
        // Find a dry tile far from water; its direction step must decrease distance.
        let mut checked = 0;
        for i in (0..N).step_by(97) {
            if w.water[i] == 0.0 && (w.dw_x[i] != 0 || w.dw_y[i] != 0) {
                let (dx, dy) = (w.dw_x[i] as i32, w.dw_y[i] as i32);
                let (nx, ny) = ((i % W) as i32 + dx, (i / W) as i32 + dy);
                let np = ny as usize * W + nx as usize;
                // BFS distance to water strictly decreases following the field.
                // Recompute a private water-distance for the probe:
                let mut dw = vec![u16::MAX; N];
                let mut q = Vec::new();
                for j in 0..N {
                    if w.water[j] > 0.0 {
                        dw[j] = 0;
                        q.push(j);
                    }
                }
                bfs_dist(&mut dw, &mut q);
                assert!(dw[np] < dw[i], "field does not descend at {i}");
                checked += 1;
                if checked > 40 {
                    break;
                }
            }
        }
        assert!(checked > 5, "checked only {checked} tiles");
    }

    #[test]
    fn food_regrows_toward_cap() {
        let mut w = World::generate(5);
        w.recompute_fields();
        let mut total0 = 0.0f32;
        for &f in &w.food {
            total0 += f;
        }
        for _ in 0..16 {
            w.regrow(4.0);
        }
        let mut total1 = 0.0f32;
        let mut over_cap = 0;
        for i in 0..N {
            total1 += w.food[i];
            if w.food[i] > w.fert[i] + 1e-4 {
                over_cap += 1;
            }
        }
        assert!(total1 > total0);
        assert_eq!(over_cap, 0, "food exceeded fertility cap");
    }
}
