//! 1.12.2 overworld terrain shape (`ChunkGeneratorOverworld`, default world type), ported for exact
//! block heights. Only the density field is modelled: no caves, ravines or decoration.
//!
//! Every float/double operation keeps the game's types and order, because a single rounding
//! difference can move a block boundary.

use crate::cubiomes::BiomeGen;
use crate::jrand::JRand;

/// `NoiseGeneratorImproved` (named SimplexNoiseGenerator in Feather mappings).
struct Improved {
    perm: [i32; 512],
    ox: f64,
    oy: f64,
    oz: f64,
}

const GRAD_X: [f64; 16] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0];
const GRAD_Y: [f64; 16] = [1.0, 1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
const GRAD_Z: [f64; 16] = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 0.0, 1.0, 0.0, -1.0];

#[inline]
fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

#[inline]
fn grad2(hash: i32, x: f64, z: f64) -> f64 {
    let i = (hash & 15) as usize;
    GRAD_X[i] * x + GRAD_Z[i] * z
}

#[inline]
fn grad3(hash: i32, x: f64, y: f64, z: f64) -> f64 {
    let i = (hash & 15) as usize;
    GRAD_X[i] * x + GRAD_Y[i] * y + GRAD_Z[i] * z
}

#[inline]
fn floor_int(v: f64) -> i32 {
    let i = v as i32;
    if v < i as f64 { i - 1 } else { i }
}

#[inline]
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

impl Improved {
    fn new(rand: &mut JRand) -> Self {
        let ox = rand.next_double() * 256.0;
        let oy = rand.next_double() * 256.0;
        let oz = rand.next_double() * 256.0;
        let mut perm = [0i32; 512];
        for (i, p) in perm.iter_mut().enumerate().take(256) {
            *p = i as i32;
        }
        for i in 0..256 {
            let j = (rand.next_int_bound(256 - i as i32) + i as i32) as usize;
            perm.swap(i, j);
            perm[i + 256] = perm[i];
        }
        Improved { perm, ox, oy, oz }
    }

    #[allow(clippy::too_many_arguments)]
    fn add(&self, out: &mut [f64], x: f64, y: f64, z: f64, sx: usize, sy: usize, sz: usize, scx: f64, scy: f64, scz: f64, amp: f64) {
        let p = &self.perm;
        let inv = 1.0 / amp;
        let mut idx = 0;
        if sy == 1 {
            for n in 0..sx {
                let mut g = x + n as f64 * scx + self.ox;
                let o = floor_int(g);
                let pi = (o & 0xFF) as usize;
                g -= o as f64;
                let h = fade(g);
                for q in 0..sz {
                    let mut r = z + q as f64 * scz + self.oz;
                    let s = floor_int(r);
                    let t = s & 0xFF;
                    r -= s as f64;
                    let u = fade(r);
                    let i = p[pi] as usize;
                    let j = (p[i] + t) as usize;
                    let k = p[pi + 1] as usize;
                    let l = (p[k] + t) as usize;
                    let d = lerp(h, grad2(p[j], g, r), grad3(p[l], g - 1.0, 0.0, r));
                    let e = lerp(h, grad3(p[j + 1], g, 0.0, r - 1.0), grad3(p[l + 1], g - 1.0, 0.0, r - 1.0));
                    out[idx] += lerp(u, d, e) * inv;
                    idx += 1;
                }
            }
            return;
        }
        // The four lerped gradients are only refreshed when the integer y cell changes, so later
        // samples in a cell reuse values computed with an older y fraction. That is how the game
        // does it, and it changes the terrain.
        let mut last = -1;
        let (mut af, mut g, mut ag, mut h) = (0.0, 0.0, 0.0, 0.0);
        for q in 0..sx {
            let mut r = x + q as f64 * scx + self.ox;
            let s = floor_int(r);
            let t = (s & 0xFF) as usize;
            r -= s as f64;
            let u = fade(r);
            for ah in 0..sz {
                let mut ai = z + ah as f64 * scz + self.oz;
                let aj = floor_int(ai);
                let ak = aj & 0xFF;
                ai -= aj as f64;
                let al = fade(ai);
                for am in 0..sy {
                    let mut an = y + am as f64 * scy + self.oy;
                    let ao = floor_int(an);
                    let ap = ao & 0xFF;
                    an -= ao as f64;
                    let aq = fade(an);
                    if am == 0 || ap != last {
                        last = ap;
                        let aa = (p[t] + ap) as usize;
                        let ab = (p[aa] + ak) as usize;
                        let ac = (p[aa + 1] + ak) as usize;
                        let ad = (p[t + 1] + ap) as usize;
                        let m = (p[ad] + ak) as usize;
                        let ae = (p[ad + 1] + ak) as usize;
                        af = lerp(u, grad3(p[ab], r, an, ai), grad3(p[m], r - 1.0, an, ai));
                        g = lerp(u, grad3(p[ac], r, an - 1.0, ai), grad3(p[ae], r - 1.0, an - 1.0, ai));
                        ag = lerp(u, grad3(p[ab + 1], r, an, ai - 1.0), grad3(p[m + 1], r - 1.0, an, ai - 1.0));
                        h = lerp(
                            u,
                            grad3(p[ac + 1], r, an - 1.0, ai - 1.0),
                            grad3(p[ae + 1], r - 1.0, an - 1.0, ai - 1.0),
                        );
                    }
                    let ar = lerp(aq, af, g);
                    let as_ = lerp(aq, ag, h);
                    out[idx] += lerp(al, ar, as_) * inv;
                    idx += 1;
                }
            }
        }
    }
}

/// `NoiseGeneratorOctaves`.
struct Octaves(Vec<Improved>);

impl Octaves {
    fn new(rand: &mut JRand, n: usize) -> Self {
        Octaves((0..n).map(|_| Improved::new(rand)).collect())
    }

    #[allow(clippy::too_many_arguments)]
    fn noise(&self, x: i32, y: i32, z: i32, sx: usize, sy: usize, sz: usize, scx: f64, scy: f64, scz: f64) -> Vec<f64> {
        let mut out = vec![0.0; sx * sy * sz];
        let mut d = 1.0;
        for oct in &self.0 {
            let mut e = x as f64 * d * scx;
            let f = y as f64 * d * scy;
            let mut g = z as f64 * d * scz;
            let mut l = lfloor(e);
            let mut m = lfloor(g);
            e -= l as f64;
            g -= m as f64;
            l %= 16777216;
            m %= 16777216;
            e += l as f64;
            g += m as f64;
            oct.add(&mut out, e, f, g, sx, sy, sz, scx * d, scy * d, scz * d, d);
            d /= 2.0;
        }
        out
    }
}

fn lfloor(v: f64) -> i64 {
    let l = v as i64;
    if v < l as f64 { l - 1 } else { l }
}

fn clamped_lerp(min: f64, max: f64, t: f64) -> f64 {
    if t < 0.0 {
        min
    } else if t > 1.0 {
        max
    } else {
        min + (max - min) * t
    }
}

/// (depth, scale) of a 1.12.2 biome id, from `Biome.registerBiomes`.
fn depth_scale(id: i32) -> (f32, f32) {
    BIOME_TABLE.iter().find(|b| b.0 == id).map_or((0.1, 0.2), |b| (b.1, b.2))
}

include!("biome_table.rs");

/// The terrain generator for one seed (only the noises the density field needs).
pub struct Terrain {
    min_limit: Octaves,
    max_limit: Octaves,
    main: Octaves,
    depth: Octaves,
    weights: [f32; 25],
}

/// Default `ChunkGeneratorSettings` values; floats on purpose, as in the game.
const COORD_SCALE: f32 = 684.412;
const HEIGHT_SCALE: f32 = 684.412;
const MAIN_X: f32 = 80.0;
const MAIN_Y: f32 = 160.0;
const MAIN_Z: f32 = 80.0;
const DEPTH_SCALE: f32 = 200.0;
const BASE_SIZE: f32 = 8.5;
const STRETCH_Y: f32 = 12.0;
const LIMIT_SCALE: f32 = 512.0;

impl Terrain {
    pub fn new(seed: i64) -> Self {
        let mut r = JRand::new(seed);
        let min_limit = Octaves::new(&mut r, 16);
        let max_limit = Octaves::new(&mut r, 16);
        let main = Octaves::new(&mut r, 8);
        let _surface = Octaves::new(&mut r, 4); // NoiseGeneratorPerlin: same RNG use per octave
        let _scale = Octaves::new(&mut r, 10);
        let depth = Octaves::new(&mut r, 16);
        let mut weights = [0f32; 25];
        for i in -2i32..=2 {
            for j in -2i32..=2 {
                weights[(i + 2 + (j + 2) * 5) as usize] = 10.0f32 / ((i * i + j * j) as f32 + 0.2f32).sqrt();
            }
        }
        Terrain {
            min_limit,
            max_limit,
            main,
            depth,
            weights,
        }
    }

    /// The 5x33x5 density grid of a chunk (`generateHeightmap`), indexed `(x*5 + z)*33 + y`.
    pub fn density_grid(&self, biomes: &BiomeGen, chunk_x: i32, chunk_z: i32) -> Vec<f64> {
        self.density_grid_with(biomes, chunk_x, chunk_z, depth_scale)
    }

    /// `density_grid` with another release's biome (depth, scale) table: 1.13.2 runs the same code
    /// (`OverworldChunkGenerator.populateHeightMap`) on its own biomes.
    pub fn density_grid_with(&self, biomes: &BiomeGen, chunk_x: i32, chunk_z: i32, depth_scale: impl Fn(i32) -> (f32, f32)) -> Vec<f64> {
        let bio = biomes.biomes_scale4(chunk_x * 4 - 2, chunk_z * 4 - 2, 10, 10);
        let (x, y, z) = (chunk_x * 4, 0, chunk_z * 4);
        let depth = self.depth.noise(x, 10, z, 5, 1, 5, DEPTH_SCALE as f64, 1.0, DEPTH_SCALE as f64);
        let (f, g) = (COORD_SCALE, HEIGHT_SCALE);
        let main = self
            .main
            .noise(x, y, z, 5, 33, 5, (f / MAIN_X) as f64, (g / MAIN_Y) as f64, (f / MAIN_Z) as f64);
        let minl = self.min_limit.noise(x, y, z, 5, 33, 5, f as f64, g as f64, f as f64);
        let maxl = self.max_limit.noise(x, y, z, 5, 33, 5, f as f64, g as f64, f as f64);

        let mut grid = vec![0.0; 825];
        let (mut i, mut j) = (0usize, 0usize);
        for k in 0..5 {
            for l in 0..5 {
                let (mut h, mut m, mut n) = (0f32, 0f32, 0f32);
                let center = depth_scale(bio[k + 2 + (l + 2) * 10]).0;
                for p in -2i32..=2 {
                    for q in -2i32..=2 {
                        let (bd, bs) = depth_scale(bio[(k as i32 + p + 2 + (l as i32 + q + 2) * 10) as usize]);
                        let r = 0.0f32 + bd * 1.0f32;
                        let s = 0.0f32 + bs * 1.0f32;
                        let mut t = self.weights[(p + 2 + (q + 2) * 5) as usize] / (r + 2.0f32);
                        if bd > center {
                            t /= 2.0f32;
                        }
                        h += s * t;
                        m += r * t;
                        n += t;
                    }
                }
                h /= n;
                m /= n;
                h = h * 0.9f32 + 0.1f32;
                m = (m * 4.0f32 - 1.0f32) / 8.0f32;
                let mut d = depth[j] / 8000.0;
                if d < 0.0 {
                    d = -d * 0.3;
                }
                d = d * 3.0 - 2.0;
                if d < 0.0 {
                    d /= 2.0;
                    if d < -1.0 {
                        d = -1.0;
                    }
                    d /= 1.4;
                    d /= 2.0;
                } else {
                    if d > 1.0 {
                        d = 1.0;
                    }
                    d /= 8.0;
                }
                j += 1;
                let mut e = m as f64;
                let u = h as f64;
                e += d * 0.2;
                e = e * BASE_SIZE as f64 / 8.0;
                let v = BASE_SIZE as f64 + e * 4.0;
                for w in 0..33 {
                    let mut aa = (w as f64 - v) * STRETCH_Y as f64 * 128.0 / 256.0 / u;
                    if aa < 0.0 {
                        aa *= 4.0;
                    }
                    let ab = minl[i] / LIMIT_SCALE as f64;
                    let ac = maxl[i] / LIMIT_SCALE as f64;
                    let ad = (main[i] / 10.0 + 1.0) / 2.0;
                    let mut ae = clamped_lerp(ab, ac, ad) - aa;
                    if w > 29 {
                        let af = ((w - 29) as f32 / 3.0f32) as f64;
                        ae = ae * (1.0 - af) + -10.0 * af;
                    }
                    grid[i] = ae;
                    i += 1;
                }
            }
        }
        grid
    }

    /// Highest stone block of every column of a chunk, indexed `x*16 + z` (local), or -1 for none.
    /// This is the raw terrain before surface blocks, caves and decoration.
    pub fn chunk_top_solid(&self, biomes: &BiomeGen, chunk_x: i32, chunk_z: i32) -> [i32; 256] {
        let hm = self.density_grid(biomes, chunk_x, chunk_z);
        let mut top = [-1i32; 256];
        interpolate(&hm, |x, y, z, density| {
            if density > 0.0 && y > top[x * 16 + z] {
                top[x * 16 + z] = y;
            }
        });
        top
    }
}

/// `generate`'s trilinear walk over the 5x33x5 grid, in the game's incremental order (the running sums
/// round differently from direct interpolation). Calls `visit(x, y, z, density)` for every block.
pub fn interpolate(hm: &[f64], mut visit: impl FnMut(usize, i32, usize, f64)) {
    for i in 0..4 {
        let j = i * 5;
        let k = (i + 1) * 5;
        for l in 0..4 {
            let m = (j + l) * 33;
            let n = (j + l + 1) * 33;
            let o = (k + l) * 33;
            let p = (k + l + 1) * 33;
            for q in 0..32 {
                let mut e = hm[m + q];
                let mut f = hm[n + q];
                let mut g = hm[o + q];
                let mut h = hm[p + q];
                let r = (hm[m + q + 1] - e) * 0.125;
                let s = (hm[n + q + 1] - f) * 0.125;
                let t = (hm[o + q + 1] - g) * 0.125;
                let u = (hm[p + q + 1] - h) * 0.125;
                for v in 0..8 {
                    let mut x = e;
                    let mut y = f;
                    let z = (g - e) * 0.25;
                    let aa = (h - f) * 0.25;
                    for ab in 0..4 {
                        let ae = (y - x) * 0.25;
                        let mut ad = x - ae;
                        for af in 0..4 {
                            ad += ae;
                            visit(i * 4 + ab, (q * 8 + v) as i32, l * 4 + af, ad);
                        }
                        x += z;
                        y += aa;
                    }
                    e += r;
                    f += s;
                    g += t;
                    h += u;
                }
            }
        }
    }
}
