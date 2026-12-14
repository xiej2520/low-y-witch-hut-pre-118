//! 1.13+ air carvers (`CaveWorldCarver`, `CanyonWorldCarver`), written from 1.17.1 with aquifers off, as
//! `applyCarvers` runs them for one chunk. Releases differ in which biome picks each source's carvers. Liquid carvers are left out: they only act below sea level and turn
//! solid blocks into water, which the motion-blocking heightmap can't tell apart.

use super::version::CarverBiome;
use super::{Block, Chunk, Version, biome};
use crate::cubiomes::BiomeGen;
use crate::jrand::JRand;
use std::f32::consts::PI;
use std::sync::OnceLock;

pub fn sin_table() -> &'static [f32; 65536] {
    static T: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = Box::new([0f32; 65536]);
        for (i, v) in t.iter_mut().enumerate() {
            *v = (i as f64 * std::f64::consts::PI * 2.0 / 65536.0).sin() as f32;
        }
        t
    })
}

type Sin = [f32; 65536];

/// Java's `(int) v` for v well inside the int range (carver angles stay within a few hundred radians, block
/// coordinates within 2^25), without Rust's saturation checks; same result there.
#[inline]
fn to_int(v: f32) -> i32 {
    debug_assert!(v.abs() < 2e9);
    unsafe { v.to_int_unchecked() }
}

/// `Mth.sin`
#[inline]
fn sin(t: &Sin, f: f32) -> f32 {
    t[(to_int(f * 10430.378f32) & 65535) as usize]
}

/// `Mth.cos`
#[inline]
fn cos(t: &Sin, f: f32) -> f32 {
    t[(to_int(f * 10430.378f32 + 16384.0f32) & 65535) as usize]
}

/// `Mth.floor` for block coordinates (well inside the int range).
#[inline]
fn floor(v: f64) -> i32 {
    debug_assert!(v.abs() < 2e9);
    let i: i32 = unsafe { v.to_int_unchecked() };
    if v < i as f64 { i - 1 } else { i }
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
    /// Carving mask of a full chunk (terrain mode), indexed `x | z << 4 | y << 8`; empty in geometry mode.
    mask: Vec<bool>,
    /// Geometry mode: carved cells per footprint column (`x + z * 16`), bit y (y <= 62).
    cols: [u64; 256],
    /// Clip carving to local x < max_x, z < max_z, y <= max_y (geometry mode only).
    max_x: i32,
    max_z: i32,
    max_y: i32,
    version: Version,
    /// Bound mode with batching: cave tunnels queued for `run_tunnels` instead of run one by one.
    jobs: Option<Vec<Job>>,
    /// Likewise canyons, for `run_canyons`.
    canyons: Vec<CanyonJob>,
    /// Bound mode for every release at once: canyons both ways (1.17's float variant too).
    both_canyons: bool,
}

/// A canyon's `doCarve` arguments.
#[derive(Clone, Copy)]
struct CanyonJob {
    seed: i64,
    d: f64,
    y: f64,
    e: f64,
    yaw: f32,
    pitch: f32,
    thickness: f32,
    l: i32,
    /// 1.17's float jitter (and length, already in `l`).
    v17: bool,
    /// All-releases bound: when not 0, the same canyon (same seed) as 1.17 has it, with this length: both
    /// run as one walk (their paths are the same) carving with the larger radii (`run_canyons`).
    l17: i32,
}

/// A cave tunnel to run (`tunnel` arguments; caves' width, height and step scales are all 1).
#[derive(Clone, Copy)]
struct Job {
    seed: i64,
    d: f64,
    e: f64,
    f: f64,
    i: f32,
    j: f32,
    k: f32,
    m: i32,
    n: i32,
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
    #[inline]
    fn ellipsoid(&mut self, d: f64, e: f64, f: f64, g: f64, h: f64, skip: &Skip) {
        // Bound mode: nothing to do unless the ellipsoid can hold a footprint cell centre at y <= max_y
        // (a cell is carved only if its centre is inside the ellipsoid).
        if self.chunk.is_none() {
            let (x0, z0) = ((self.cx * 16) as f64, (self.cz * 16) as f64);
            if d + g < x0 || d - g > x0 + self.max_x as f64 || f + g < z0 || f - g > z0 + self.max_z as f64 {
                return;
            }
            if e - h > (self.max_y + 1) as f64 {
                return;
            }
        }
        self.ellipsoid_cells(d, e, f, g, h, skip);
    }

    #[inline(never)]
    fn ellipsoid_cells(&mut self, d: f64, e: f64, f: f64, g: f64, h: f64, skip: &Skip) {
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
                        if self.chunk.is_none() {
                            self.cols[(w + z * 16) as usize] |= 1 << (ac - MIN_Y);
                        } else {
                            let af = (w | (z << 4) | ((ac - MIN_Y) << 8)) as usize;
                            if !self.mask[af] {
                                self.mask[af] = true;
                                self.carve_block(w as usize, ac, z as usize);
                            }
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
        cols: [0; 256],
        jobs: None,
        canyons: Vec::new(),
        both_canyons: false,
        max_x: 16,
        max_z: 16,
        max_y: 255,
        version,
    };
    let ocean = |id: i32| biome(id).ocean;
    match version.carver_biome() {
        CarverBiome::SourceQuart => {
            // The sources' 1:4 cells (every 4th of a 65x65 area), in one call.
            let q = biomes.biomes_at(4, (cx - 8) * 4, (cz - 8) * 4, 65, 65);
            run(&mut ctx, seed, |sx, sz| {
                ocean(q[((sz - cz + 8) * 4 * 65 + (sx - cx + 8) * 4) as usize])
            })
        }
        CarverBiome::SourceBlock => {
            // The 1.14 voronoi gives a block one of its 2x2 parent 1:4 cells ((b - 2) >> 2 and the next): when
            // those agree on ocean, that is the answer; else look the block up.
            let (q0x, q0z) = (((cx - 8) * 16 - 2) >> 2, ((cz - 8) * 16 - 2) >> 2);
            let q = biomes.biomes_at(4, q0x, q0z, 66, 66);
            run(&mut ctx, seed, |sx, sz| {
                let (px, pz) = (((sx * 16 - 2) >> 2) - q0x, ((sz * 16 - 2) >> 2) - q0z);
                let p = |dx: i32, dz: i32| ocean(q[((pz + dz) * 66 + px + dx) as usize]);
                let n = p(0, 0) as i32 + p(1, 0) as i32 + p(0, 1) as i32 + p(1, 1) as i32;
                match n {
                    0 => false,
                    4 => true,
                    _ => ocean(biomes.biome_at_block(sx * 16, sz * 16)),
                }
            })
        }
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
    column_floor_bound_with(seed, version, chunk_x, chunk_z, size_x, size_z, true)
}

/// `column_floor_bound` for every release at once (1.13 to 1.17), never above any release's: 1.13 to 1.16
/// share their carvers; 1.17's differ only in the cave floor (-0.7 carves a superset of 1.17's -0.7F) and
/// the canyons' float length and jitter, so canyons run both ways.
pub fn column_floor_bound_all(seed: i64, chunk_x: i32, chunk_z: i32, size_x: i32, size_z: i32) -> Vec<i32> {
    column_floor_bound_ctx(seed, Version::V1_16, true, chunk_x, chunk_z, size_x, size_z, true)
}

/// `column_floor_bound`, with the cave tunnels batched (`run_tunnels`) or run one by one as the game does.
fn column_floor_bound_with(seed: i64, version: Version, chunk_x: i32, chunk_z: i32, size_x: i32, size_z: i32, batched: bool) -> Vec<i32> {
    column_floor_bound_ctx(seed, version, false, chunk_x, chunk_z, size_x, size_z, batched)
}

#[allow(clippy::too_many_arguments)]
fn column_floor_bound_ctx(
    seed: i64,
    version: Version,
    both_canyons: bool,
    chunk_x: i32,
    chunk_z: i32,
    size_x: i32,
    size_z: i32,
    batched: bool,
) -> Vec<i32> {
    let mut ctx = Ctx {
        cx: chunk_x,
        cz: chunk_z,
        chunk: None,
        mask: Vec::new(),
        cols: [0; 256],
        jobs: batched.then(Vec::new),
        canyons: Vec::new(),
        both_canyons,
        max_x: size_x,
        max_z: size_z,
        max_y: 62,
        version,
    };
    if batched {
        run_land(&mut ctx, seed);
        run_tunnels(&mut ctx);
        run_canyons(&mut ctx);
    } else {
        run(&mut ctx, seed, |_, _| false);
    }
    let mut out = Vec::with_capacity((size_x * size_z) as usize);
    for z in 0..size_z {
        for x in 0..size_x {
            let mut y = 62;
            while y > MIN_Y && ctx.cols[(x + z * 16) as usize] >> (y - MIN_Y) & 1 != 0 {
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
    // setLargeFeatureSeed's two longs depend only on the seed.
    let consts = [0i64, 1].map(|m| {
        let s = seed.wrapping_add(m);
        r.set_seed(s);
        (s, r.next_long(), r.next_long())
    });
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
                let (s, a, bb) = consts[m];
                r.set_seed((sx as i64).wrapping_mul(a) ^ (sz as i64).wrapping_mul(bb) ^ s);
                match *kind {
                    Kind::Cave { probability } => {
                        if r.next_float() <= probability {
                            cave(ctx, &mut r, sx, sz);
                        }
                    }
                    Kind::Canyon => {
                        if r.next_float() <= 0.02f32 {
                            let v17 = ctx.version == Version::V1_17;
                            canyon(ctx, &mut r, sx, sz, v17);
                        }
                    }
                }
            }
        }
    }
}

/// Bound mode's `run` with every source as land. Each source's first draw decides whether it starts a cave
/// (or canyon); those draws are made for all sources at once, and only the sources that start one run.
/// Sources don't share random numbers and carving here only sets bits, so the order doesn't matter.
fn run_land(ctx: &mut Ctx, seed: i64) {
    const MULT: u64 = 0x5DEECE66D;
    const MASK: u64 = (1 << 48) - 1;
    const N: usize = 17 * 17;
    let (cx, cz) = (ctx.cx, ctx.cz);
    let mut state = [[0u64; N]; 2];
    let mut hit = [[false; N]; 2];
    for m in 0..2 {
        let s = seed.wrapping_add(m as i64);
        let mut r = JRand::new(s);
        let (a, bb) = (r.next_long(), r.next_long());
        let p = if m == 0 { 0.14285715f32 } else { 0.02f32 };
        for (idx, (st, h)) in state[m].iter_mut().zip(hit[m].iter_mut()).enumerate() {
            let (sx, sz) = (cx + (idx / 17) as i32 - 8, cz + (idx % 17) as i32 - 8);
            let x0 = ((sx as i64).wrapping_mul(a) ^ (sz as i64).wrapping_mul(bb) ^ s) as u64;
            let x = ((x0 ^ MULT) & MASK).wrapping_mul(MULT).wrapping_add(0xB) & MASK;
            *st = x;
            *h = (x >> 24) as i32 as f32 / (1 << 24) as f32 <= p;
        }
    }
    for idx in 0..N {
        let (sx, sz) = (cx + (idx / 17) as i32 - 8, cz + (idx % 17) as i32 - 8);
        if hit[0][idx] {
            cave(ctx, &mut JRand::from_state(state[0][idx]), sx, sz);
        }
        if hit[1][idx] {
            let v17 = ctx.version == Version::V1_17;
            if ctx.both_canyons && !v17 {
                // Both canyon variants draw one number for the length, so they get the same seed and walk the
                // same path (unless nextInt needed a retry); then one walk does for both.
                let a = canyon_job(&mut JRand::from_state(state[1][idx]), sx, sz, false);
                let b = canyon_job(&mut JRand::from_state(state[1][idx]), sx, sz, true);
                if a.seed == b.seed {
                    ctx.canyons.push(CanyonJob { l17: b.l, ..a });
                } else {
                    ctx.canyons.extend([a, b]);
                }
            } else {
                canyon(ctx, &mut JRand::from_state(state[1][idx]), sx, sz, v17);
            }
        }
    }
}

fn cave(ctx: &mut Ctx, r: &mut JRand, sx: i32, sz: i32) {
    let tb = sin_table();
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
        // Floor of the cave shape: 1.17's config is ConstantFloat(-0.7F); before, the literal -0.7 (double).
        let l = if ctx.version == Version::V1_17 { -0.7f32 as f64 } else { -0.7 };
        let (g, h) = (1.0f32 as f64, 1.0f32 as f64);
        let skip = Skip::Cave { floor: l };
        let mut m = 1;
        if r.next_int_bound(4) == 0 {
            let n = 0.5f32 as f64;
            let o = 1.0f32 + r.next_float() * 6.0f32;
            let _room_seed = r.next_long();
            // createRoom
            let ri = 1.5 + (sin(tb, PI / 2.0) * o) as f64;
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
            if let Some(jobs) = ctx.jobs.as_mut() {
                jobs.push(Job {
                    seed,
                    d,
                    e,
                    f,
                    i: thickness,
                    j: q,
                    k: o,
                    m: 0,
                    n: s,
                });
            } else {
                tunnel(ctx, seed, d, e, f, g, h, thickness, q, o, 0, s, 1.0, &skip);
            }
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
    let tb = sin_table();
    let mut r = JRand::new(seed);
    let p = r.next_int_bound(n / 2) + n / 4;
    let bl = r.next_int_bound(6) == 0;
    let (mut q, mut rr) = (0f32, 0f32);
    for s in m..n {
        let t = 1.5 + (sin(tb, PI * s as f32 / n as f32) * i) as f64;
        let u = t * o;
        let v = cos(tb, k);
        d += (cos(tb, j) * v) as f64;
        e += sin(tb, k) as f64;
        f += (sin(tb, j) * v) as f64;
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

/// Bound mode: runs the queued cave tunnels eight at a time, each lane doing exactly `tunnel`'s arithmetic
/// (same operations and order, so the same results). In bound mode carving only sets bits, so the order in
/// which tunnels carve doesn't matter. Branching and carving, which are rare, are done per lane.
fn run_tunnels(ctx: &mut Ctx) {
    const L: usize = 8;
    const MULT: u64 = 0x5DEECE66D;
    const MASK: u64 = (1 << 48) - 1;
    let tb = sin_table();
    let floor = if ctx.version == Version::V1_17 { -0.7f32 as f64 } else { -0.7 };
    let skip = Skip::Cave { floor };
    let mut jobs = ctx.jobs.take().unwrap_or_default();
    let (gx, gz) = ((ctx.cx * 16 + 8) as f64, (ctx.cz * 16 + 8) as f64);
    let (x0, z0) = ((ctx.cx * 16) as f64, (ctx.cz * 16) as f64);
    let (x1, z1, ytop) = (x0 + ctx.max_x as f64, z0 + ctx.max_z as f64, (ctx.max_y + 1) as f64);
    // Footprint cell centres.
    let (fx0, fz0) = (x0 + 0.5, z0 + 0.5);
    let (fx1, fz1) = (x1 - 0.5, z1 - 0.5);

    // Lane state; idle lanes hold harmless values (n = 1) and are ignored.
    let mut rs = [0u64; L];
    let (mut d, mut e, mut f) = ([0f64; L], [0f64; L], [0f64; L]);
    let (mut i, mut j, mut k, mut q, mut rr, mut c) = ([0f32; L], [0f32; L], [0f32; L], [0f32; L], [0f32; L], [0.7f32; L]);
    let (mut s, mut n, mut p) = ([0i32; L], [1i32; L], [-1i32; L]);
    let mut live = [false; L];
    let mut refill = true;
    loop {
        if refill {
            refill = false;
            for l in 0..L {
                while !live[l] {
                    let Some(job) = jobs.pop() else { break };
                    // It moves at most one block a step and carves a cell only within its radius (at most
                    // 1.5 + thickness, or 2.5 for its branches): if that can't reach the footprint, it carves
                    // nothing here, and nothing else uses its random numbers.
                    let bx = (fx0 - job.d).max(job.d - fx1).max(0.0);
                    let bz = (fz0 - job.f).max(job.f - fz1).max(0.0);
                    let reach = (job.n - job.m) as f64 + 2.5 + job.i as f64 + 1.0;
                    if job.m >= job.n || bx * bx + bz * bz > reach * reach {
                        continue;
                    }
                    let mut r = JRand::new(job.seed);
                    p[l] = r.next_int_bound(job.n / 2) + job.n / 4;
                    c[l] = if r.next_int_bound(6) == 0 { 0.92f32 } else { 0.7f32 };
                    rs[l] = r.state();
                    (d[l], e[l], f[l], i[l], j[l], k[l]) = (job.d, job.e, job.f, job.i, job.j, job.k);
                    (q[l], rr[l], s[l], n[l]) = (0.0, 0.0, job.m, job.n);
                    live[l] = true;
                }
            }
            if !live.iter().any(|&x| x) {
                break;
            }
        }
        let (mut t, mut before_draw) = ([0f64; L], [0u64; L]);
        let (mut branch, mut stop, mut carve, mut end) = ([false; L], [false; L], [false; L], [false; L]);
        for l in 0..L {
            let tl = 1.5 + (sin(tb, PI * s[l] as f32 / n[l] as f32) * i[l]) as f64;
            let v = cos(tb, k[l]);
            d[l] += (cos(tb, j[l]) * v) as f64;
            e[l] += sin(tb, k[l]) as f64;
            f[l] += (sin(tb, j[l]) * v) as f64;
            k[l] *= c[l];
            k[l] += rr[l] * 0.1f32;
            j[l] += q[l] * 0.1f32;
            rr[l] *= 0.9f32;
            q[l] *= 0.75f32;
            let mut x = rs[l];
            let mut fl = [0f32; 6];
            for v in fl.iter_mut() {
                x = (x.wrapping_mul(MULT).wrapping_add(0xB)) & MASK;
                *v = (x >> 24) as i32 as f32 / (1 << 24) as f32;
            }
            rr[l] += (fl[0] - fl[1]) * fl[2] * 2.0f32;
            q[l] += (fl[3] - fl[4]) * fl[5] * 4.0f32;
            before_draw[l] = x;
            // nextInt(4), unless the tunnel branches at this step (then it is discarded).
            x = (x.wrapping_mul(MULT).wrapping_add(0xB)) & MASK;
            let draw = ((4i64 * (x >> 17) as i32 as i64) >> 31) as i32;
            rs[l] = x;
            branch[l] = s[l] == p[l] && i[l] > 1.0f32;
            // can_reach
            let (kx, lz, m) = (d[l] - gx, f[l] - gz, (n[l] - s[l]) as f64);
            let nn = (i[l] + 2.0f32 + 16.0f32) as f64;
            let reach = kx * kx + lz * lz - m * m <= nn * nn;
            stop[l] = draw != 0 && !reach;
            carve[l] = draw != 0 && reach && !(d[l] + tl < x0 || d[l] - tl > x1 || f[l] + tl < z0 || f[l] - tl > z1 || e[l] - tl > ytop);
            t[l] = tl;
            s[l] += 1;
            end[l] = s[l] >= n[l];
        }
        // Rare events (and idle lanes) are handled per lane.
        let mut any = false;
        for l in 0..L {
            any |= live[l] & (branch[l] | stop[l] | carve[l] | end[l]);
        }
        if !any {
            continue;
        }
        for l in 0..L {
            if !live[l] {
                continue;
            }
            if branch[l] {
                let mut r = JRand::from_state(before_draw[l]);
                for side in [-1.0f32, 1.0f32] {
                    let seed = r.next_long();
                    let ti = r.next_float() * 0.5f32 + 0.5f32;
                    let yaw = if side < 0.0 { j[l] - PI / 2.0 } else { j[l] + PI / 2.0 };
                    jobs.push(Job {
                        seed,
                        d: d[l],
                        e: e[l],
                        f: f[l],
                        i: ti,
                        j: yaw,
                        k: k[l] / 3.0f32,
                        m: s[l] - 1,
                        n: n[l],
                    });
                }
                live[l] = false;
            } else if stop[l] {
                live[l] = false;
            } else {
                if carve[l] {
                    ctx.ellipsoid_cells(d[l], e[l], f[l], t[l], t[l], &skip);
                }
                live[l] = !end[l];
            }
            if !live[l] {
                refill = true;
                (d[l], e[l], f[l], i[l], j[l], k[l], q[l], rr[l], s[l], n[l], p[l]) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0, 1, -1);
            }
        }
    }
}

/// Bound mode: `canyon`'s `doCarve` for the queued canyons, eight at a time, each lane doing exactly the
/// scalar arithmetic. Carving (rare) is done per lane. A lane whose `nextInt(3)` would need Java's retry (two
/// values in 2^31) is redone with the scalar code.
fn run_canyons(ctx: &mut Ctx) {
    const L: usize = 8;
    const MULT: u64 = 0x5DEECE66D;
    const MASK: u64 = (1 << 48) - 1;
    #[inline(always)]
    fn next(x: u64) -> u64 {
        x.wrapping_mul(MULT).wrapping_add(0xB) & MASK
    }
    #[inline(always)]
    fn float(x: u64) -> f32 {
        (x >> 24) as i32 as f32 / (1 << 24) as f32
    }
    let tb = sin_table();
    let jobs = std::mem::take(&mut ctx.canyons);
    let (gx, gz) = ((ctx.cx * 16 + 8) as f64, (ctx.cz * 16 + 8) as f64);
    let (x0, z0) = ((ctx.cx * 16) as f64, (ctx.cz * 16) as f64);
    let (x1, z1, ytop) = (x0 + ctx.max_x as f64, z0 + ctx.max_z as f64, (ctx.max_y + 1) as f64);
    for batch in jobs.chunks(L) {
        let nl = batch.len();
        // widths: all 256 rows are drawn; rows above y 62 are never used here.
        let mut rs = [0u64; L];
        let mut wf = [0f32; L];
        let mut widths = [[0f32; 62]; L];
        let mut retry = [false; L];
        for l in 0..L {
            let x = (batch.get(l).map_or(0, |b| b.seed as u64) ^ MULT) & MASK;
            let (xa, xb) = (next(x), next(next(x)));
            wf[l] = 1.0f32 + float(xa) * float(xb);
            rs[l] = xb;
            widths[l][0] = wf[l] * wf[l];
        }
        // The RNG steps 256 times but only the first 62 widths are kept, so jj is not just an index.
        #[allow(clippy::needless_range_loop)]
        for jj in 1..256 {
            for l in 0..L {
                let xa = next(rs[l]);
                let bits = (xa >> 17) as i32;
                let val = bits % 3;
                retry[l] |= bits.wrapping_sub(val).wrapping_add(2) < 0;
                let (xb, xc) = (next(xa), next(next(xa)));
                let fresh = 1.0f32 + float(xb) * float(xc);
                let hit = val == 0;
                wf[l] = if hit { fresh } else { wf[l] };
                rs[l] = if hit { xc } else { xa };
                if jj < 62 {
                    widths[l][jj] = wf[l] * wf[l];
                }
            }
        }
        // Steps.
        let (mut dd, mut ee, mut ff) = ([0f64; L], [0f64; L], [0f64; L]);
        let (mut yaw, mut pitch, mut n, mut o, mut th) = ([0f32; L], [0f32; L], [0f32; L], [0f32; L], [0f32; L]);
        let (mut len, mut len17, mut live, mut v17) = ([1i32; L], [0i32; L], [false; L], [false; L]);
        for (l, b) in batch.iter().enumerate() {
            if retry[l] {
                continue;
            }
            (dd[l], ee[l], ff[l], yaw[l], pitch[l], th[l], len[l], v17[l]) = (b.d, b.y, b.e, b.yaw, b.pitch, b.thickness, b.l, b.v17);
            len17[l] = b.l17;
            live[l] = b.l.max(b.l17) > 0;
        }
        let mut p = 0;
        while live.iter().any(|&x| x) {
            let (mut q, mut rv, mut stop, mut carve) = ([0f64; L], [0f64; L], [false; L], [false; L]);
            for l in 0..L {
                let mut x = rs[l];
                let mut ql = 1.5 + (sin(tb, p as f32 * PI / len[l] as f32) * th[l]) as f64;
                let mut rvl = ql * 3.0f32 as f64;
                x = next(x);
                let j1 = if v17[l] {
                    (float(x) * (1.0f32 - 0.75f32) + 0.75f32) as f64
                } else {
                    float(x) as f64 * 0.25 + 0.75
                };
                ql *= j1;
                let hf = 1.0f32 - (0.5f32 - p as f32 / len[l] as f32).abs() * 2.0f32;
                let iv = 1.0f32 + 0.0f32 * hf;
                x = next(x);
                let j2 = if v17[l] {
                    (float(x) * (1.0f32 - 0.75f32) + 0.75f32) as f64
                } else {
                    float(x) as f64 * 0.25 + 0.75
                };
                rvl = iv as f64 * rvl * j2;
                if len17[l] != 0 {
                    // Merged walk: each variant carves only while it runs; take the larger radii.
                    if p >= len[l] {
                        (ql, rvl) = (0.0, 0.0);
                    }
                    if p < len17[l] {
                        let b = 1.5 + (sin(tb, p as f32 * PI / len17[l] as f32) * th[l]) as f64;
                        let (f1, f2) = (float(next(rs[l])), float(next(next(rs[l]))));
                        let qb = b * (f1 * (1.0f32 - 0.75f32) + 0.75f32) as f64;
                        let rb = b * 3.0f32 as f64 * (f2 * (1.0f32 - 0.75f32) + 0.75f32) as f64;
                        (ql, rvl) = (ql.max(qb), rvl.max(rb));
                    }
                }
                let sp = cos(tb, pitch[l]);
                let tp = sin(tb, pitch[l]);
                dd[l] += (cos(tb, yaw[l]) * sp) as f64;
                ee[l] += tp as f64;
                ff[l] += (sin(tb, yaw[l]) * sp) as f64;
                pitch[l] *= 0.7f32;
                pitch[l] += o[l] * 0.05f32;
                yaw[l] += n[l] * 0.05f32;
                o[l] *= 0.8f32;
                n[l] *= 0.5f32;
                let mut fl = [0f32; 6];
                for v in fl.iter_mut() {
                    x = next(x);
                    *v = float(x);
                }
                o[l] += (fl[0] - fl[1]) * fl[2] * 2.0f32;
                n[l] += (fl[3] - fl[4]) * fl[5] * 4.0f32;
                x = next(x);
                let draw = ((4i64 * (x >> 17) as i32 as i64) >> 31) as i32;
                rs[l] = x;
                let (kx, lz, m) = (dd[l] - gx, ff[l] - gz, (len[l].max(len17[l]) - p) as f64);
                let nn = (th[l] + 2.0f32 + 16.0f32) as f64;
                let reach = kx * kx + lz * lz - m * m <= nn * nn;
                stop[l] = draw != 0 && !reach;
                carve[l] =
                    draw != 0 && reach && !(dd[l] + ql < x0 || dd[l] - ql > x1 || ff[l] + ql < z0 || ff[l] - ql > z1 || ee[l] - rvl > ytop);
                q[l] = ql;
                rv[l] = rvl;
            }
            p += 1;
            for l in 0..L {
                if !live[l] {
                    continue;
                }
                if stop[l] {
                    live[l] = false;
                    continue;
                }
                if carve[l] {
                    let skip = Skip::Canyon { widths: &widths[l] };
                    ctx.ellipsoid_cells(dd[l], ee[l], ff[l], q[l], rv[l], &skip);
                }
                live[l] = p < len[l].max(len17[l]);
            }
        }
        // Lanes needing Java's retry: the scalar code.
        for (l, b) in batch.iter().enumerate().take(nl) {
            if retry[l] {
                carve_canyon(ctx, b);
                if b.l17 != 0 {
                    carve_canyon(ctx, &CanyonJob { v17: true, l: b.l17, ..*b });
                }
            }
        }
    }
}

fn canyon(ctx: &mut Ctx, r: &mut JRand, sx: i32, sz: i32, v17: bool) {
    let job = canyon_job(r, sx, sz, v17);
    if ctx.jobs.is_some() {
        ctx.canyons.push(job);
    } else {
        carve_canyon(ctx, &job);
    }
}

/// A canyon's start (`doCarve` arguments).
fn canyon_job(r: &mut JRand, sx: i32, sz: i32, v17: bool) -> CanyonJob {
    let i = (RANGE * 2 - 1) * 16;
    let d = (sx * 16 + r.next_int_bound(16)) as f64;
    // BiasedToBottomHeight(20, 67, 8)
    let kk = r.next_int_bound(67 - 20 - 8 + 1);
    let j = r.next_int_bound(kk + 8) + 20;
    let e = (sz * 16 + r.next_int_bound(16)) as f64;
    let f = r.next_float() * (PI * 2.0);
    let g = r.next_float() * (0.125f32 - -0.125f32) + -0.125f32; // UniformFloat(-0.125, 0.125)
    let thickness = {
        // TrapezoidFloat(0, 6, 2)
        let span = 6.0f32 - 0.0f32;
        let gg = (span - 2.0f32) / 2.0f32;
        let hh = span - gg;
        0.0f32 + r.next_float() * hh + r.next_float() * gg
    };
    // Length: 1.17 UniformFloat(0.75, 1) of the range; before, `n - nextInt(n / 4)`.
    let l = if v17 {
        (i as f32 * (r.next_float() * (1.0f32 - 0.75f32) + 0.75f32)) as i32
    } else {
        i - r.next_int_bound(i / 4)
    };
    let seed = r.next_long();
    CanyonJob {
        seed,
        d,
        y: j as f64,
        e,
        yaw: f,
        pitch: g,
        thickness,
        l,
        v17,
        l17: 0,
    }
}

/// `doCarve` of one canyon.
fn carve_canyon(ctx: &mut Ctx, job: &CanyonJob) {
    let tb = sin_table();
    let CanyonJob {
        seed,
        d,
        y,
        e,
        yaw: f,
        pitch: g,
        thickness,
        l,
        v17,
        l17: _,
    } = *job;
    let h = 3.0f32 as f64; // yScale
    // Radius jitter: 1.17 `Mth.randomBetween` in float; before, `nextFloat() * 0.25 + 0.75` in double.
    let jitter = |r: &mut JRand| -> f64 {
        if v17 {
            (r.next_float() * (1.0f32 - 0.75f32) + 0.75f32) as f64
        } else {
            r.next_float() as f64 * 0.25 + 0.75
        }
    };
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
    let (mut dd, mut ee, mut ff) = (d, y, e);
    let (mut yaw, mut pitch) = (f, g);
    let (mut n, mut o) = (0f32, 0f32);
    for p in 0..l {
        let mut q = 1.5 + (sin(tb, p as f32 * PI / l as f32) * thickness) as f64;
        let mut rv = q * h;
        q *= jitter(&mut r);
        // updateVerticalRadius(rv, l, p)
        let hf = 1.0f32 - (0.5f32 - p as f32 / l as f32).abs() * 2.0f32;
        let iv = 1.0f32 + 0.0f32 * hf;
        rv = iv as f64 * rv * jitter(&mut r);
        let s = cos(tb, pitch);
        let t = sin(tb, pitch);
        dd += (cos(tb, yaw) * s) as f64;
        ee += t as f64;
        ff += (sin(tb, yaw) * s) as f64;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Batched tunnels give exactly the bound of running them one by one.
    #[test]
    fn batched_bound_matches() {
        for version in [Version::V1_16, Version::V1_17] {
            for seed in [12345i64, -2215179550708638457, 7] {
                for a in 0..400 {
                    let (cx, cz) = (a * 37 - 7000, a * -53 + 900);
                    let (sx, sz) = if a % 2 == 0 { (7, 9) } else { (9, 7) };
                    assert_eq!(
                        column_floor_bound_with(seed, version, cx, cz, sx, sz, true),
                        column_floor_bound_with(seed, version, cx, cz, sx, sz, false),
                        "{version:?} seed {seed} chunk {cx},{cz}"
                    );
                }
            }
        }
    }

    /// The bound for all releases at once never lies above either carver variant's bound (1.13 to 1.16
    /// share theirs), column by column, so it never drops a hut any release's bound would keep.
    #[test]
    fn all_releases_bound_is_below_each() {
        let mut deeper = 0;
        for seed in [12345i64, -2215179550708638457, 7] {
            for a in 0..400 {
                let (cx, cz) = (a * 37 - 7000, a * -53 + 900);
                let (sx, sz) = if a % 2 == 0 { (7, 9) } else { (9, 7) };
                let all = column_floor_bound_all(seed, cx, cz, sx, sz);
                for version in [Version::V1_16, Version::V1_17] {
                    let one = column_floor_bound(seed, version, cx, cz, sx, sz);
                    for (c, (a, o)) in all.iter().zip(&one).enumerate() {
                        assert!(a <= o, "{version:?} seed {seed} chunk {cx},{cz} column {c}: {a} > {o}");
                        deeper += (a < o) as i32;
                    }
                }
            }
        }
        eprintln!("all-releases bound: {deeper} columns deeper than a release's own");
        assert!(deeper < 2000, "{deeper} columns deeper: the bound got much looser");
    }
}
