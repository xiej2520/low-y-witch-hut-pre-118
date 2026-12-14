//! 1.17.1 surface building (`buildSurfaceAndBedrock`) for the block classes the carvers care about.
//! The default and swamp surface builders are exact; other builders (badlands, frozen ocean, mountains,
//! giant tree taiga, shattered savanna) are treated as the default builder with their biome's materials.

use super::noise::PerlinSimplexNoise;
use super::{Block, Chunk, SEA_LEVEL, biome};
use crate::cubiomes::BiomeGen;
use crate::jrand::JRand;

pub struct Surface {
    biome_info: PerlinSimplexNoise,
    /// `BiomeManager.obfuscateSeed`, for the 1:1 biome zoom.
    sha: i64,
    version: super::Version,
}

impl Surface {
    pub fn new(seed: i64, version: super::Version) -> Self {
        // Biome.BIOME_INFO_NOISE
        Surface {
            biome_info: PerlinSimplexNoise::new(&mut JRand::new(2345), 0),
            sha: crate::cubiomes::voronoi_sha(seed),
            version,
        }
    }

    /// `BiomeManager.obfuscateSeed(seed)`.
    pub fn sha(&self) -> i64 {
        self.sha
    }

    pub fn build(&self, chunk: &mut Chunk, biomes: &BiomeGen, surface_noise: &PerlinSimplexNoise) {
        let mut r = JRand::new(0);
        r.set_seed(
            (chunk.x as i64)
                .wrapping_mul(341873128712)
                .wrapping_add((chunk.z as i64).wrapping_mul(132897987541)),
        );
        let (k0, l0) = (chunk.x * 16, chunk.z * 16);
        // The zoom picks 1:4 cells from (chunk*4 - 1) to (chunk*4 + 4).
        let (qx0, qz0) = (chunk.x * 4 - 1, chunk.z * 4 - 1);
        let quart = biomes.biomes_at(4, qx0, qz0, 6, 6);
        // 1.13/1.14: the chunk's 1:1 biomes, in one call.
        let blocks = (self.version < super::Version::V1_15).then(|| biomes.biomes_at(1, k0, l0, 16, 16));
        for m in 0..16usize {
            for n in 0..16usize {
                let (o, p) = (k0 + m as i32, l0 + n as i32);
                let top = (0..256).rev().find(|&y| chunk.get(m, y, n) != Block::Air).unwrap_or(-1);
                let q = top + 1;
                let (e, b) = if self.version >= super::Version::V1_15 {
                    // Normalised surface noise times 15; biome through the 1:1 zoom.
                    let e = surface_noise.surface_value(o as f64 * 0.0625, p as f64 * 0.0625) * 15.0;
                    let (cx, cz) = super::zoom::cell(self.sha, o, p);
                    (e, biome(quart[((cz - qz0) * 6 + (cx - qx0)) as usize]))
                } else {
                    // 1.13/1.14: raw surface noise sum; the chunk's 2D 1:1 biome array.
                    let e = if self.version == super::Version::V1_13 {
                        surface_noise.region_value_113(o as f64, p as f64)
                    } else {
                        surface_noise.get_value_114(o as f64 * 0.0625, p as f64 * 0.0625, true) * 0.55
                    };
                    (e, biome(blocks.as_ref().unwrap()[n * 16 + m]))
                };
                let info = if b.swamp_surface {
                    self.biome_info.get_value(o as f64 * 0.25, p as f64 * 0.25, false)
                } else {
                    0.0
                };
                if b.swamp_surface && info > 0.0 {
                    for y in (0..=q).rev() {
                        let st = chunk.get(m, y, n);
                        if st != Block::Air {
                            if y == 62 && st != Block::Water {
                                chunk.set(m, y, n, Block::Water);
                                // 1.13 also put a lily pad on top where the noise is low.
                                if self.version == super::Version::V1_13 && info < 0.12 {
                                    chunk.set(m, y + 1, n, Block::Plant);
                                }
                            }
                            break;
                        }
                    }
                }
                default_surface(chunk, &mut r, m, n, q, e, b);
            }
        }
    }
}

fn default_surface(chunk: &mut Chunk, r: &mut JRand, x: usize, z: usize, k: i32, d: f64, b: &super::Biome117) {
    let l = SEA_LEVEL;
    let n = (d / 3.0 + 3.0 + r.next_double() * 0.25) as i32;
    let (top, under, underwater) = (b.top.block(), b.under.block(), b.underwater.block());
    if n == 0 {
        let mut bl = false;
        for o in (0..=k).rev() {
            let st = chunk.get(x, o, z);
            if st == Block::Air {
                bl = false;
            } else if st == Block::Rep {
                if !bl {
                    let nb = if o >= l {
                        Block::Air
                    } else if o == l - 1 {
                        if b.temperature < 0.15 { Block::Fixed } else { Block::Water }
                    } else if o >= l - (7 + n) {
                        Block::Rep
                    } else {
                        underwater
                    };
                    chunk.set(x, o, z, nb);
                }
                bl = true;
            }
        }
        return;
    }
    let mut s8 = under;
    let mut s8_sand = b.under_sand;
    let mut ox = -1;
    for p in (0..=k).rev() {
        let st = chunk.get(x, p, z);
        if st == Block::Air {
            ox = -1;
        } else if st == Block::Rep {
            if ox == -1 {
                ox = n;
                let s9;
                if p >= l + 2 {
                    s9 = top;
                } else if p >= l - 1 {
                    s8 = under;
                    s8_sand = b.under_sand;
                    s9 = top;
                } else if p >= l - 4 {
                    s8 = under;
                    s8_sand = b.under_sand;
                    s9 = under;
                } else if p >= l - (7 + n) {
                    s9 = s8;
                } else {
                    s8 = Block::Rep;
                    s8_sand = false;
                    s9 = underwater;
                }
                chunk.set(x, p, z, s9);
            } else if ox > 0 {
                ox -= 1;
                chunk.set(x, p, z, s8);
                if ox == 0 && s8_sand && n > 1 {
                    ox = r.next_int_bound(4) + 0.max(p - l);
                    s8 = Block::Rep; // sandstone
                    s8_sand = false;
                }
            }
        }
    }
}
