//! Overworld terrain density. 1.16–1.17: `NoiseBasedChunkGenerator` / `NoiseSampler` with the default
//! overworld settings (no aquifers, noise caves, ore veins or deepslate; those are all off in 1.17.1 worlds).
//! 1.15 and earlier: `OverworldLevelSource.getDepthAndScale` / `getYOffset` (`legacy_column`), same noises
//! and interpolation.

use super::noise::{BlendedNoise, PerlinNoise, PerlinSimplexNoise, clamped_lerp, lerp};
use super::{Block, Chunk, HEIGHT, SEA_LEVEL, biome};
use crate::cubiomes::BiomeGen;
use crate::jrand::JRand;

const CELL_W: i32 = 4;
const CELL_H: i32 = 8;
const CELLS_Y: usize = 32;
const XZ_SCALE: f64 = 684.412 * 0.9999999814507745;
const Y_SCALE: f64 = 684.412 * 0.9999999814507745;

pub struct Generator {
    version: super::Version,
    blended: BlendedNoise,
    pub surface_noise: PerlinSimplexNoise,
    depth: PerlinNoise,
    weights: [f32; 25],
    /// 1.13.2 runs the 1.12 density code (`crate::terrain`) on its own biomes.
    terrain_113: Option<crate::terrain::Terrain>,
}

impl Generator {
    pub fn new(seed: i64, version: super::Version) -> Self {
        let mut r = JRand::new(seed);
        let blended = BlendedNoise::new(&mut r, version != super::Version::V1_17);
        let surface_noise = PerlinSimplexNoise::new(&mut r, -3);
        r.consume_count(2620);
        let depth = PerlinNoise::new(&mut r, -15);
        let mut weights = [0f32; 25];
        for i in -2i32..=2 {
            for j in -2i32..=2 {
                weights[(i + 2 + (j + 2) * 5) as usize] = 10.0f32 / ((i * i + j * j) as f32 + 0.2f32).sqrt();
            }
        }
        Generator {
            version,
            terrain_113: (version == super::Version::V1_13).then(|| crate::terrain::Terrain::new(seed)),
            blended,
            surface_noise,
            depth,
            weights,
        }
    }

    fn random_density(&self, i: i32, j: i32) -> f64 {
        let d = self.depth.get_value((i * 200) as f64, 10.0, (j * 200) as f64, 1.0, 0.0, true);
        let e = if d < 0.0 { -d * 0.3 } else { d };
        let f = e * 24.575625 - 2.0;
        if f < 0.0 {
            f * 0.009486607142857142
        } else {
            f.min(1.0) * 0.006640625
        }
    }

    /// `NoiseSampler.fillNoiseColumn` for cell column (i, j): 33 densities, cell y 0..=32.
    /// `quart` maps quart coordinates to biome ids.
    fn column(&self, i: i32, j: i32, quart: &dyn Fn(i32, i32) -> i32) -> [f64; CELLS_Y + 1] {
        let (mut f, mut g, mut h) = (0f32, 0f32, 0f32);
        let p = biome(quart(i, j)).depth;
        for q in -2..=2 {
            for r in -2..=2 {
                let b = biome(quart(i + q, j + r));
                let (s, t) = (b.depth, b.scale);
                let w = if s > p { 0.5f32 } else { 1.0f32 };
                let x = w * self.weights[(q + 2 + (r + 2) * 5) as usize] / (s + 2.0f32);
                f += t * x;
                g += s * x;
                h += x;
            }
        }
        let y = g / h;
        let z = f / h;
        let aa = (y * 0.5f32 - 0.125f32) as f64;
        let ab = (z * 0.9f32 + 0.1f32) as f64;
        let d = aa * 0.265625;
        let e = 96.0 / ab;

        let ae = XZ_SCALE / 80.0;
        let af = Y_SCALE / 160.0;
        let rd = self.random_density(i, j);
        let mut out = [0.0; CELLS_Y + 1];
        for (ah, v) in out.iter_mut().enumerate() {
            let ah = ah as i32;
            let ai = self.blended.sample_and_clamp(i, ah, j, XZ_SCALE, Y_SCALE, ae, af);
            // computeInitialDensity
            let g0 = 1.0 - ah as f64 * 2.0 / 32.0 + rd;
            let h0 = g0 * 1.0 + -0.46875;
            let j0 = (h0 + d) * e;
            let mut aj = j0 * if j0 > 0.0 { 4.0 } else { 1.0 } + ai;
            // applySlide: top (-10, 3, 0), bottom (15, 3, 0)
            let te = (CELLS_Y as i32 - ah) as f64 / 3.0;
            aj = clamped_lerp(-10.0, aj, te);
            let be = ah as f64 / 3.0;
            aj = clamped_lerp(15.0, aj, be);
            *v = aj;
        }
        out
    }

    /// `OverworldLevelSource.getRdepth` (1.15 and earlier). 1.15 normalises the noise and scales it back by
    /// 65535; 1.14 uses the raw sum.
    fn legacy_rdepth(&self, i: i32, j: i32) -> f64 {
        let (x, z) = ((i * 200) as f64, (j * 200) as f64);
        let mut d = if self.version == super::Version::V1_15 {
            self.depth.get_value_115(x, 10.0, z, 1.0, 0.0, true) * 65535.0 / 8000.0
        } else {
            self.depth.get_value_114(x, 10.0, z, 1.0, 0.0, true) / 8000.0
        };
        if d < 0.0 {
            d = -d * 0.3;
        }
        d = d * 3.0 - 2.0;
        if d < 0.0 { d / 28.0 } else { d.min(1.0) / 40.0 }
    }

    /// `NoiseBasedChunkGenerator.fillNoiseColumn` with `OverworldLevelSource`'s depth, scale and y offset
    /// (1.15 and earlier).
    fn legacy_column(&self, i: i32, j: i32, quart: &dyn Fn(i32, i32) -> i32) -> [f64; CELLS_Y + 1] {
        // getDepthAndScale
        let (mut f, mut g, mut h) = (0f32, 0f32, 0f32);
        let m = biome(quart(i, j)).depth;
        for n in -2..=2 {
            for o in -2..=2 {
                let b = biome(quart(i + n, j + o));
                let (p, q) = (b.depth, b.scale);
                let mut r = self.weights[(n + 2 + (o + 2) * 5) as usize] / (p + 2.0f32);
                if p > m {
                    r /= 2.0f32;
                }
                f += q * r;
                g += p * r;
                h += r;
            }
        }
        f /= h;
        g /= h;
        f = f * 0.9f32 + 0.1f32;
        g = (g * 4.0f32 - 1.0f32) / 8.0f32;
        let depth = g as f64 + self.legacy_rdepth(i, j);
        let scale = f as f64;
        // fillNoiseColumn(ds, i, j, 684.412F, 684.412F, 684.412F / 80, 684.412F / 160, 3, -10)
        let s = 684.412f32 as f64;
        let top_start = (CELLS_Y + 1 - 4) as f64;
        let mut out = [0.0; CELLS_Y + 1];
        for (p, v) in out.iter_mut().enumerate() {
            let mut q = self
                .blended
                .sample_and_clamp(i, p as i32, j, s, s, 8.555149841308594, 4.277574920654297);
            // getYOffset
            let mut y = (p as f64 - (8.5 + depth * 8.5 / 8.0 * 4.0)) * 12.0 * 128.0 / 256.0 / scale;
            if y < 0.0 {
                y *= 4.0;
            }
            q -= y;
            if p as f64 > top_start {
                q = clamped_lerp(q, -10.0, (p as f64 - top_start) / 3.0);
            }
            *v = q;
        }
        out
    }

    /// Raw terrain of a chunk: stone, water below sea level, air (`doFill`).
    pub fn fill(&self, biomes: &BiomeGen, chunk_x: i32, chunk_z: i32) -> Chunk {
        if let Some(t) = &self.terrain_113 {
            let hm = t.density_grid_with(biomes, chunk_x, chunk_z, |id| {
                let b = biome(id);
                (b.depth, b.scale)
            });
            let mut chunk = Chunk {
                x: chunk_x,
                z: chunk_z,
                blocks: vec![Block::Air; 16 * 16 * HEIGHT],
            };
            crate::terrain::interpolate(&hm, |x, y, z, density| {
                if density > 0.0 {
                    chunk.set(x, y, z, Block::Rep);
                } else if y < SEA_LEVEL {
                    chunk.set(x, y, z, Block::Water);
                }
            });
            return chunk;
        }
        // Quart biomes for cells chunk*4-2 ..= chunk*4+6.
        let (qx0, qz0) = (chunk_x * 4 - 2, chunk_z * 4 - 2);
        let mut qb = [0i32; 81];
        for dz in 0..9 {
            for dx in 0..9 {
                qb[dz * 9 + dx] = biomes.biome_at_quart(qx0 + dx as i32, qz0 + dz as i32);
            }
        }
        let quart = |x: i32, z: i32| qb[((z - qz0) * 9 + (x - qx0)) as usize];
        let mut cols = vec![[0.0; CELLS_Y + 1]; 25];
        for cx in 0..5 {
            for cz in 0..5 {
                let (i, j) = (chunk_x * 4 + cx as i32, chunk_z * 4 + cz as i32);
                cols[cx * 5 + cz] = if self.version <= super::Version::V1_15 {
                    self.legacy_column(i, j, &quart)
                } else {
                    self.column(i, j, &quart)
                };
            }
        }
        let mut chunk = Chunk {
            x: chunk_x,
            z: chunk_z,
            blocks: vec![Block::Air; 16 * 16 * HEIGHT],
        };
        for m in 0..4 {
            for o in 0..4 {
                let s0z0 = &cols[m * 5 + o];
                let s0z1 = &cols[m * 5 + o + 1];
                let s1z0 = &cols[(m + 1) * 5 + o];
                let s1z1 = &cols[(m + 1) * 5 + o + 1];
                for p in (0..CELLS_Y).rev() {
                    let (n000, n001, n100, n101) = (s0z0[p], s0z1[p], s1z0[p], s1z1[p]);
                    let (n010, n011, n110, n111) = (s0z0[p + 1], s0z1[p + 1], s1z0[p + 1], s1z1[p + 1]);
                    for s in (0..CELL_H).rev() {
                        let t = p as i32 * CELL_H + s;
                        let d = s as f64 / CELL_H as f64;
                        let xz00 = lerp(d, n000, n010);
                        let xz10 = lerp(d, n100, n110);
                        let xz01 = lerp(d, n001, n011);
                        let xz11 = lerp(d, n101, n111);
                        for w in 0..CELL_W {
                            let e = w as f64 / CELL_W as f64;
                            let z0 = lerp(e, xz00, xz10);
                            let z1 = lerp(e, xz01, xz11);
                            for z in 0..CELL_W {
                                let f = z as f64 / CELL_W as f64;
                                let g = lerp(f, z0, z1);
                                let mut e2 = (g / 200.0).clamp(-1.0, 1.0);
                                e2 = e2 / 2.0 - e2 * e2 * e2 / 24.0;
                                let b = if e2 > 0.0 {
                                    Block::Rep
                                } else if t < SEA_LEVEL {
                                    Block::Water
                                } else {
                                    Block::Air
                                };
                                chunk.set((m as i32 * CELL_W + w) as usize, t, (o as i32 * CELL_W + z) as usize, b);
                            }
                        }
                    }
                }
            }
        }
        chunk
    }
}
