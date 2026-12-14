//! 1.13+ air carvers (`CaveWorldCarver`, `CanyonWorldCarver`), written from 1.17.1 with aquifers off, as
//! `applyCarvers` runs them for one chunk. Releases differ in which biome picks each source's carvers. Liquid carvers are left out: they only act below sea level and turn
//! solid blocks into water, which the motion-blocking heightmap can't tell apart.

use super::version::CarverBiome;
use super::{Block, Chunk, Version, biome};
use crate::cubiomes::BiomeGen;
use crate::jrand::JRand;
use std::f32::consts::PI;
use std::sync::OnceLock;

fn sin_table() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| {
        (0..65536)
            .map(|i| (i as f64 * std::f64::consts::PI * 2.0 / 65536.0).sin() as f32)
            .collect()
    })
}

/// `Mth.sin`
#[inline]
fn sin(f: f32) -> f32 {
    sin_table()[((f * 10430.378f32) as i32 & 65535) as usize]
}

/// `Mth.cos`
#[inline]
fn cos(f: f32) -> f32 {
    sin_table()[((f * 10430.378f32 + 16384.0f32) as i32 & 65535) as usize]
}

#[inline]
fn floor(v: f64) -> i32 {
    super::noise::floor(v)
}

const MIN_Y: i32 = 0;
const GEN_DEPTH: i32 = 256;
const LAVA_LEVEL: i32 = 10;
const RANGE: i32 = 4;

#[derive(Clone, Copy)]
enum Kind {
    Cave { probability: f32 },
    Canyon,
}

struct Ctx<'a> {
    cx: i32,
    cz: i32,
    /// None: geometry only (no terrain, no liquid checks), for the lower-bound prefilter.
    chunk: Option<&'a mut Chunk>,
    mask: Vec<bool>,
    /// Clip carving to local x < max_x, z < max_z, y <= max_y (geometry mode only).
    max_x: i32,
    max_z: i32,
    max_y: i32,
    version: Version,
}

enum Skip<'a> {
    Cave { floor: f64 },
    Canyon { widths: &'a [f32] },
}

impl Skip<'_> {
    fn skip(&self, d: f64, e: f64, f: f64, y: i32) -> bool {
        match self {
            Skip::Cave { floor } => e <= *floor || d * d + e * e + f * f >= 1.0,
            Skip::Canyon { widths } => (d * d + f * f) * widths[(y - MIN_Y - 1) as usize] as f64 + e * e / 6.0 >= 1.0,
        }
    }
}

impl Ctx<'_> {
    fn has_liquid(&self, i: i32, j: i32, k: i32, l: i32, m: i32, n: i32) -> bool {
        for q in i..=j {
            for r in m..=n {
                let mut s = k - 1;
                while s <= l + 1 {
                    if self.chunk.as_ref().unwrap().get(q as usize, s, r as usize) == Block::Water {
                        return true;
                    }
                    if s != l + 1 && !(q == i || q == j || r == m || r == n) {
                        s = l;
                    }
                    s += 1;
                }
            }
        }
        false
    }

    /// `carveEllipsoid`.
    fn ellipsoid(&mut self, d: f64, e: f64, f: f64, g: f64, h: f64, skip: &Skip) {
        let (cx, cz) = (self.cx, self.cz);
        let mid_x = (cx * 16 + 8) as f64;
        let mid_z = (cz * 16 + 8) as f64;
        let n = 16.0 + g * 2.0;
        if (d - mid_x).abs() > n || (f - mid_z).abs() > n {
            return;
        }
        let (o, p) = (cx * 16, cz * 16);
        let q = (floor(d - g) - o - 1).max(0);
        let r = (floor(d + g) - o).min(15);
        let s = (floor(e - h) - 1).max(MIN_Y + 1);
        let t = (floor(e + h) + 1).min(MIN_Y + GEN_DEPTH - 8);
        let u = (floor(f - g) - p - 1).max(0);
        let v = (floor(f + g) - p).min(15);
        if self.chunk.is_some() && self.has_liquid(q, r, s, t, u, v) {
            return;
        }
        let (r, v, t) = (r.min(self.max_x - 1), v.min(self.max_z - 1), t.min(self.max_y));
        for w in q..=r {
            let x = o + w;
            let y = (x as f64 + 0.5 - d) / g;
            for z in u..=v {
                let aa = p + z;
                let ab = (aa as f64 + 0.5 - f) / g;
                if y * y + ab * ab >= 1.0 {
                    continue;
                }
                let mut ac = t;
                while ac > s {
                    let ad = (ac as f64 - 0.5 - e) / h;
                    if !skip.skip(y, ad, ab, ac) {
                        let af = (w | (z << 4) | ((ac - MIN_Y) << 8)) as usize;
                        if !self.mask[af] {
                            self.mask[af] = true;
                            self.carve_block(w as usize, ac, z as usize);
                        }
                    }
                    ac -= 1;
                }
            }
        }
    }

    fn carve_block(&mut self, x: usize, y: i32, z: usize) {
        let Some(chunk) = self.chunk.as_mut() else { return };
        let st = chunk.get(x, y, z);
        let above = chunk.get(x, y + 1, z);
        let replaceable = st == Block::Rep || (st == Block::Sand && above != Block::Water);
        if !replaceable {
            return;
        }
        chunk.set(x, y, z, if y <= LAVA_LEVEL { Block::Lava } else { Block::Air });
    }
}

fn can_reach(cx: i32, cz: i32, d: f64, e: f64, i: i32, j: i32, f: f32) -> bool {
    let g = (cx * 16 + 8) as f64;
    let h = (cz * 16 + 8) as f64;
    let k = d - g;
    let l = e - h;
    let m = (j - i) as f64;
    let n = (f + 2.0f32 + 16.0f32) as f64;
    k * k + l * l - m * m <= n * n
}

/// Runs every air carver that can reach `chunk` (sources within 8 chunks), in the game's order.
pub fn carve(chunk: &mut Chunk, seed: i64, biomes: &BiomeGen, version: Version) {
    let (cx, cz) = (chunk.x, chunk.z);
    let mut ctx = Ctx {
        cx,
        cz,
        chunk: Some(chunk),
        mask: vec![false; 16 * 16 * GEN_DEPTH as usize],
        max_x: 16,
        max_z: 16,
        max_y: 255,
        version,
    };
    let ocean = |id: i32| biome(id).ocean;
    match version.carver_biome() {
        CarverBiome::SourceQuart => run(&mut ctx, seed, |sx, sz| ocean(biomes.biome_at_quart(sx * 4, sz * 4))),
        CarverBiome::SourceBlock => run(&mut ctx, seed, |sx, sz| ocean(biomes.biome_at_block(sx * 16, sz * 16))),
        CarverBiome::TargetQuart => {
            let o = ocean(biomes.biome_at_quart(cx * 4, cz * 4));
            run(&mut ctx, seed, |_, _| o)
        }
        CarverBiome::TargetBlock => {
            let o = ocean(biomes.biome_at_block(cx * 16, cz * 16));
            run(&mut ctx, seed, |_, _| o)
        }
        CarverBiome::TargetZoom => {
            let (qx, qz) = super::zoom::cell(crate::cubiomes::voronoi_sha(seed), cx * 16, cz * 16);
            let o = ocean(biomes.biome_at_quart(qx, qz));
            run(&mut ctx, seed, |_, _| o)
        }
    }
}

/// Lower bound on the heightmap of local columns x < size_x, z < size_z after carving, without terrain.
/// Every source is treated as land (the larger cave chance, same RNG) and nothing blocks carving, so the
/// real carved set is a subset. A column can only end below 63 through cells carved down from y 62.
pub fn column_floor_bound(seed: i64, version: Version, chunk_x: i32, chunk_z: i32, size_x: i32, size_z: i32) -> Vec<i32> {
    let mut ctx = Ctx {
        cx: chunk_x,
        cz: chunk_z,
        chunk: None,
        mask: vec![false; 16 * 16 * GEN_DEPTH as usize],
        max_x: size_x,
        max_z: size_z,
        max_y: 62,
        version,
    };
    run(&mut ctx, seed, |_, _| false);
    let mut out = Vec::with_capacity((size_x * size_z) as usize);
    for z in 0..size_z {
        for x in 0..size_x {
            let mut y = 62;
            while y > MIN_Y && ctx.mask[(x | (z << 4) | ((y - MIN_Y) << 8)) as usize] {
                y -= 1;
            }
            out.push(y + 1);
        }
    }
    out
}

fn run(ctx: &mut Ctx, seed: i64, is_ocean: impl Fn(i32, i32) -> bool) {
    let (cx, cz) = (ctx.cx, ctx.cz);
    let mut r = JRand::new(0);
    for j in -8..=8 {
        for k in -8..=8 {
            let (sx, sz) = (cx + j, cz + k);
            let carvers = if is_ocean(sx, sz) {
                [Kind::Cave { probability: 0.06666667 }, Kind::Canyon]
            } else {
                [Kind::Cave { probability: 0.14285715 }, Kind::Canyon]
            };
            for (m, kind) in carvers.iter().enumerate() {
                // setLargeFeatureSeed(seed + m, sx, sz)
                let s = seed.wrapping_add(m as i64);
                r.set_seed(s);
                let a = r.next_long();
                let bb = r.next_long();
                r.set_seed((sx as i64).wrapping_mul(a) ^ (sz as i64).wrapping_mul(bb) ^ s);
                match *kind {
                    Kind::Cave { probability } => {
                        if r.next_float() <= probability {
                            cave(ctx, &mut r, sx, sz);
                        }
                    }
                    Kind::Canyon => {
                        if r.next_float() <= 0.02f32 {
                            canyon(ctx, &mut r, sx, sz);
                        }
                    }
                }
            }
        }
    }
}

fn cave(ctx: &mut Ctx, r: &mut JRand, sx: i32, sz: i32) {
    let i = (RANGE * 2 - 1) * 16;
    let b1 = r.next_int_bound(15) + 1;
    let b2 = r.next_int_bound(b1) + 1;
    let j = r.next_int_bound(b2);
    for _ in 0..j {
        let d = (sx * 16 + r.next_int_bound(16)) as f64;
        // BiasedToBottomHeight(0, 127, 8): min 0, so the game's `- min` and `+ min` drop out.
        let kk = r.next_int_bound(127 - 8 + 1);
        let e = r.next_int_bound(kk + 8) as f64;
        let f = (sz * 16 + r.next_int_bound(16)) as f64;
        let (g, h, l) = (1.0f32 as f64, 1.0f32 as f64, -0.7f32 as f64);
        let skip = Skip::Cave { floor: l };
        let mut m = 1;
        if r.next_int_bound(4) == 0 {
            let n = 0.5f32 as f64;
            let o = 1.0f32 + r.next_float() * 6.0f32;
            let _room_seed = r.next_long();
            // createRoom
            let ri = 1.5 + (sin(PI / 2.0) * o) as f64;
            let rj = ri * n;
            ctx.ellipsoid(d + 1.0, e, f, ri, rj, &skip);
            m += r.next_int_bound(4);
        }
        for _ in 0..m {
            let q = r.next_float() * (PI * 2.0);
            let o = (r.next_float() - 0.5f32) / 4.0f32;
            let thickness = {
                let mut t = r.next_float() * 2.0f32 + r.next_float();
                if r.next_int_bound(10) == 0 {
                    t *= r.next_float() * r.next_float() * 3.0f32 + 1.0f32;
                }
                t
            };
            let s = i - r.next_int_bound(i / 4);
            let seed = r.next_long();
            tunnel(ctx, seed, d, e, f, g, h, thickness, q, o, 0, s, 1.0, &skip);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn tunnel(
    ctx: &mut Ctx,
    seed: i64,
    mut d: f64,
    mut e: f64,
    mut f: f64,
    g: f64,
    h: f64,
    i: f32,
    mut j: f32,
    mut k: f32,
    m: i32,
    n: i32,
    o: f64,
    skip: &Skip,
) {
    let mut r = JRand::new(seed);
    let p = r.next_int_bound(n / 2) + n / 4;
    let bl = r.next_int_bound(6) == 0;
    let (mut q, mut rr) = (0f32, 0f32);
    for s in m..n {
        let t = 1.5 + (sin(PI * s as f32 / n as f32) * i) as f64;
        let u = t * o;
        let v = cos(k);
        d += (cos(j) * v) as f64;
        e += sin(k) as f64;
        f += (sin(j) * v) as f64;
        k *= if bl { 0.92f32 } else { 0.7f32 };
        k += rr * 0.1f32;
        j += q * 0.1f32;
        rr *= 0.9f32;
        q *= 0.75f32;
        rr += (r.next_float() - r.next_float()) * r.next_float() * 2.0f32;
        q += (r.next_float() - r.next_float()) * r.next_float() * 4.0f32;
        if s == p && i > 1.0f32 {
            let s1 = r.next_long();
            let t1 = r.next_float() * 0.5f32 + 0.5f32;
            tunnel(ctx, s1, d, e, f, g, h, t1, j - PI / 2.0, k / 3.0f32, s, n, 1.0, skip);
            let s2 = r.next_long();
            let t2 = r.next_float() * 0.5f32 + 0.5f32;
            tunnel(ctx, s2, d, e, f, g, h, t2, j + PI / 2.0, k / 3.0f32, s, n, 1.0, skip);
            return;
        }
        if r.next_int_bound(4) != 0 {
            if !can_reach(ctx.cx, ctx.cz, d, f, s, n, i) {
                return;
            }
            ctx.ellipsoid(d, e, f, t * g, u * h, skip);
        }
    }
}

fn canyon(ctx: &mut Ctx, r: &mut JRand, sx: i32, sz: i32) {
    let i = (RANGE * 2 - 1) * 16;
    let d = (sx * 16 + r.next_int_bound(16)) as f64;
    // BiasedToBottomHeight(20, 67, 8)
    let kk = r.next_int_bound(67 - 20 - 8 + 1);
    let j = r.next_int_bound(kk + 8) + 20;
    let e = (sz * 16 + r.next_int_bound(16)) as f64;
    let f = r.next_float() * (PI * 2.0);
    let g = r.next_float() * (0.125f32 - -0.125f32) + -0.125f32; // UniformFloat(-0.125, 0.125)
    let h = 3.0f32 as f64; // yScale
    let thickness = {
        // TrapezoidFloat(0, 6, 2)
        let span = 6.0f32 - 0.0f32;
        let gg = (span - 2.0f32) / 2.0f32;
        let hh = span - gg;
        0.0f32 + r.next_float() * hh + r.next_float() * gg
    };
    // Length: 1.17 UniformFloat(0.75, 1) of the range; before, `n - nextInt(n / 4)`.
    let l = if ctx.version == Version::V1_17 {
        (i as f32 * (r.next_float() * (1.0f32 - 0.75f32) + 0.75f32)) as i32
    } else {
        i - r.next_int_bound(i / 4)
    };
    // Radius jitter: 1.17 `Mth.randomBetween` in float; before, `nextFloat() * 0.25 + 0.75` in double.
    let v17 = ctx.version == Version::V1_17;
    let jitter = |r: &mut JRand| -> f64 {
        if v17 {
            (r.next_float() * (1.0f32 - 0.75f32) + 0.75f32) as f64
        } else {
            r.next_float() as f64 * 0.25 + 0.75
        }
    };
    let seed = r.next_long();

    // doCarve
    let mut r = JRand::new(seed);
    let mut widths = vec![0f32; GEN_DEPTH as usize];
    let mut wf = 1.0f32;
    for (jj, w) in widths.iter_mut().enumerate() {
        if jj == 0 || r.next_int_bound(3) == 0 {
            wf = 1.0f32 + r.next_float() * r.next_float();
        }
        *w = wf * wf;
    }
    let skip = Skip::Canyon { widths: &widths };
    let (mut dd, mut ee, mut ff) = (d, j as f64, e);
    let (mut yaw, mut pitch) = (f, g);
    let (mut n, mut o) = (0f32, 0f32);
    for p in 0..l {
        let mut q = 1.5 + (sin(p as f32 * PI / l as f32) * thickness) as f64;
        let mut rv = q * h;
        q *= jitter(&mut r);
        // updateVerticalRadius(rv, l, p)
        let hf = 1.0f32 - (0.5f32 - p as f32 / l as f32).abs() * 2.0f32;
        let iv = 1.0f32 + 0.0f32 * hf;
        rv = iv as f64 * rv * jitter(&mut r);
        let s = cos(pitch);
        let t = sin(pitch);
        dd += (cos(yaw) * s) as f64;
        ee += t as f64;
        ff += (sin(yaw) * s) as f64;
        pitch *= 0.7f32;
        pitch += o * 0.05f32;
        yaw += n * 0.05f32;
        o *= 0.8f32;
        n *= 0.5f32;
        o += (r.next_float() - r.next_float()) * r.next_float() * 2.0f32;
        n += (r.next_float() - r.next_float()) * r.next_float() * 4.0f32;
        if r.next_int_bound(4) != 0 {
            if !can_reach(ctx.cx, ctx.cz, dd, ff, p, l, thickness) {
                return;
            }
            ctx.ellipsoid(dd, ee, ff, q, rv, &skip);
        }
    }
}
