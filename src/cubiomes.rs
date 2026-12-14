//! Safe wrapper over the vendored cubiomes (xpple fork) via src/shim.c.

use std::ffi::c_void;

unsafe extern "C" {
    fn shim_gen_new(mc: i32, seed: u64) -> *mut c_void;
    fn shim_gen_free(g: *mut c_void);
    fn shim_biome_at(g: *const c_void, scale: i32, x: i32, z: i32) -> i32;
    fn shim_biome_at_y(g: *const c_void, scale: i32, x: i32, y: i32, z: i32) -> i32;
    fn shim_mc(minor: i32) -> i32;
    fn shim_viable(ty: i32, g: *mut c_void, x: i32, z: i32) -> i32;
    fn shim_gen_biomes(g: *const c_void, scale: i32, x: i32, z: i32, sx: i32, sz: i32, out: *mut i32) -> i32;
    fn shim_structure_pos(ty: i32, mc: i32, seed: u64, rx: i32, rz: i32, x: *mut i32, z: *mut i32) -> i32;
    fn shim_mc_1_12() -> i32;
    fn shim_swamp_hut() -> i32;
    fn shim_voronoi_sha(seed: u64) -> u64;
    fn shim_apply_seed(g: *mut c_void, seed: u64);
    fn shim_cs_new(g: *const c_void) -> *mut c_void;
    fn shim_cs_free(cs: *mut c_void);
    fn shim_cs_load(cs: *mut c_void, x0: i32, z0: i32, w: i32, h: i32) -> *const i32;
    fn shim_cs_load_from(cs: *mut c_void, src: *const c_void) -> *const i32;
    fn shim_cs_strip(cs: *const c_void) -> *const i32;
    fn shim_cs_area(cs: *mut c_void, real: *const c_void, id: i32, x: i32, z: i32, w: i32, h: i32, out: *mut i32) -> i32;
    fn shim_layer_id(which: i32) -> i32;
    fn shim_fg_new(g: *const c_void) -> *mut c_void;
    fn shim_fg_free(fg: *mut c_void);
    fn shim_fg_load(fg: *mut c_void, x0: i32, z0: i32, w: i32, h: i32) -> *const i32;
    fn shim_fg_any(fg: *mut c_void, qx: i32, qz: i32, n: i32, id: i32) -> i32;
    fn shim_smooth4_window(g: *const c_void, fg: *mut c_void, qx: i32, qz: i32, n: i32, out: *mut i32) -> i32;
    fn shim_any_land_4(g: *const c_void, x: i32, z: i32, w: i32, id: i32) -> i32;
}

pub const SWAMPLAND: i32 = 6;
pub const SWAMP_HILLS: i32 = 134;
/// Window (in 1:64 cells around the hut chunk) of the whole-world scans' bulk swamp check.
pub const GATE_64_RADIUS: i32 = 3;

/// An overworld biome generator for one seed. Read-only after creation, so it can be shared between threads.
pub struct BiomeGen {
    ptr: *mut c_void,
}

unsafe impl Send for BiomeGen {}
unsafe impl Sync for BiomeGen {}

impl BiomeGen {
    pub fn new_1_12(seed: i64) -> Self {
        Self::new(unsafe { shim_mc_1_12() }, seed)
    }

    /// A generator for cubiomes version `mc` (see `mc_version`).
    pub fn new(mc: i32, seed: i64) -> Self {
        let ptr = unsafe { shim_gen_new(mc, seed as u64) };
        assert!(!ptr.is_null(), "out of memory creating the biome generator");
        BiomeGen { ptr }
    }

    /// Whether any 1:4 cell from (cx*4, cz*4) to (cx*4 + 4, cz*4 + 4) of the chunk holding block (x, z) is
    /// swamp: every release's hut biome check (1:4 cell cx*4 + 2, or the 1:1 biome at chunk + 9) lands in
    /// this square. Whole-world scans run it once, with one release's generator, for all of 1.13–1.17.
    pub fn swamp_near_chunk(&self, x: i32, z: i32) -> bool {
        // Read before the ocean mix, which leaves land cells alone (1.13+ only).
        unsafe { shim_any_land_4(self.ptr, (x >> 4) * 4, (z >> 4) * 4, 5, SWAMPLAND) != 0 }
    }

    /// Switches this generator to another seed (same version).
    pub fn set_seed(&mut self, seed: i64) {
        unsafe { shim_apply_seed(self.ptr, seed as u64) }
    }

    /// Biome at block coordinates including y (1.15+ zooms biomes in 3D).
    pub fn biome_at_block_y(&self, x: i32, y: i32, z: i32) -> i32 {
        unsafe { shim_biome_at_y(self.ptr, 1, x, y, z) }
    }

    /// cubiomes' swamp hut biome check (uses cheap low-resolution layers first). It writes to the
    /// generator, hence `&mut self`: give each thread its own `BiomeGen`.
    pub fn swamp_hut_viable(&mut self, x: i32, z: i32) -> bool {
        unsafe { shim_viable(shim_swamp_hut(), self.ptr, x, z) != 0 }
    }

    /// Biome at 1:4 (quart) coordinates.
    pub fn biome_at_quart(&self, x: i32, z: i32) -> i32 {
        unsafe { shim_biome_at_y(self.ptr, 4, x, 0, z) }
    }

    /// Biome at block coordinates (scale 1, the voronoi layer `World.getBiome` reads).
    pub fn biome_at_block(&self, x: i32, z: i32) -> i32 {
        unsafe { shim_biome_at(self.ptr, 1, x, z) }
    }

    /// `sx * sz` biomes at the given scale (1, 4, 16, 64 or 256) starting at (x, z) in that scale, z-major.
    pub fn biomes_at(&self, scale: i32, x: i32, z: i32, sx: i32, sz: i32) -> Vec<i32> {
        let mut out = vec![0; (sx * sz) as usize];
        let err = unsafe { shim_gen_biomes(self.ptr, scale, x, z, sx, sz, out.as_mut_ptr()) };
        assert_eq!(err, 0, "cubiomes genBiomes failed");
        out
    }

    /// `sx * sz` biomes at 1:4 scale starting at (x, z), z-major: what `getBiomesForGeneration` returns.
    pub fn biomes_scale4(&self, x: i32, z: i32, sx: i32, sz: i32) -> Vec<i32> {
        let mut out = vec![0; (sx * sz) as usize];
        let err = unsafe { shim_gen_biomes(self.ptr, 4, x, z, sx, sz, out.as_mut_ptr()) };
        assert_eq!(err, 0, "cubiomes genBiomes failed");
        out
    }
}

/// `BiomeManager.obfuscateSeed(seed)`, the hash the 1.15+ 1:1 biome zoom is seeded with.
pub fn voronoi_sha(seed: i64) -> i64 {
    unsafe { shim_voronoi_sha(seed as u64) as i64 }
}

impl Drop for BiomeGen {
    fn drop(&mut self) {
        unsafe { shim_gen_free(self.ptr) }
    }
}

/// The 1.12 swamp hut attempt chunk in region (rx, rz), as block coordinates of the chunk corner.
pub fn swamp_hut_attempt(seed: i64, rx: i32, rz: i32) -> Option<(i32, i32)> {
    attempt(unsafe { shim_mc_1_12() }, seed, rx, rz)
}

/// cubiomes' `MCVersion` for the last release of 1.`minor` (13..=17).
pub fn mc_version(minor: i32) -> i32 {
    unsafe { shim_mc(minor) }
}

/// The swamp hut attempt in region (rx, rz) for cubiomes version `mc` (the salt differs from 1.12).
pub fn swamp_hut_attempt_mc(mc: i32, seed: i64, rx: i32, rz: i32) -> Option<(i32, i32)> {
    attempt(mc, seed, rx, rz)
}

fn attempt(mc: i32, seed: i64, rx: i32, rz: i32) -> Option<(i32, i32)> {
    let (mut x, mut z) = (0, 0);
    let ok = unsafe { shim_structure_pos(shim_swamp_hut(), mc, seed as u64, rx, rz, &mut x, &mut z) };
    (ok != 0).then_some((x, z))
}

/// Fast swamp gate for whole-world scans (1.13+; see shim.c): cubiomes' 1:64 biome-branch layer generated
/// in bulk per strip, then only the layers down to `L_SMOOTH_4` per query. Swamp in `L_SMOOTH_4` is a
/// superset of final swamp. One per thread; it borrows the generator's layer seeds, so keep the `BiomeGen`.
pub struct FastGate {
    ptr: *mut c_void,
}

unsafe impl Send for FastGate {}

impl FastGate {
    pub fn new(biomes: &BiomeGen) -> Self {
        let ptr = unsafe { shim_fg_new(biomes.ptr) };
        assert!(!ptr.is_null(), "fast gate needs a 1.7+ layer stack");
        FastGate { ptr }
    }

    /// Generates the 1:64 strip (x0, z0, w, h) and returns it (z-major).
    pub fn load(&mut self, x0: i32, z0: i32, w: i32, h: i32) -> &[i32] {
        let p = unsafe { shim_fg_load(self.ptr, x0, z0, w, h) };
        assert!(!p.is_null(), "cubiomes genArea failed");
        unsafe { std::slice::from_raw_parts(p, (w * h) as usize) }
    }

    /// Any `id` in the n x n `L_SMOOTH_4` cells from (qx, qz); None if the loaded strip doesn't cover them.
    pub fn any(&mut self, qx: i32, qz: i32, n: i32, id: i32) -> Option<bool> {
        match unsafe { shim_fg_any(self.ptr, qx, qz, n, id) } {
            -1 => None,
            v => Some(v != 0),
        }
    }

    /// The n x n `L_SMOOTH_4` cells through the gate (for tests).
    pub fn window(&mut self, qx: i32, qz: i32, n: i32) -> Option<Vec<i32>> {
        let mut out = vec![0; (n * n) as usize];
        (unsafe { shim_smooth4_window(std::ptr::null(), self.ptr, qx, qz, n, out.as_mut_ptr()) } == 0).then_some(out)
    }
}

impl Drop for FastGate {
    fn drop(&mut self) {
        unsafe { shim_fg_free(self.ptr) }
    }
}

impl BiomeGen {
    /// The n x n `L_SMOOTH_4` cells from (qx, qz) through cubiomes' full stack (for tests).
    pub fn smooth4_window(&self, qx: i32, qz: i32, n: i32) -> Vec<i32> {
        let mut out = vec![0; (n * n) as usize];
        assert_eq!(
            unsafe { shim_smooth4_window(self.ptr, std::ptr::null_mut(), qx, qz, n, out.as_mut_ptr()) },
            0
        );
        out
    }
}

/// Layers the cached stack is queried at.
#[derive(Clone, Copy, Debug)]
pub enum Layer {
    /// Biome branch at 1:4, before rivers and ocean temperatures (swamp there is a superset of final swamp).
    Smooth4,
    /// Final 1:4 biomes (1.13+).
    Final4,
    /// Final 1:1 biomes of 1.13 and 1.14 (2D voronoi).
    Voronoi1,
    /// 1:64 biome branch (`L_SUNFLOWER_64`), the input of the layers above `Smooth4`.
    Sunflower64,
    /// 1:64 biome branch before biome edges and hills (`L_ZOOM_64`). Those layers and sunflower give a cell
    /// swamp (or swamp hills) only if it was swamp here, so it is a cheaper test for swamp in `Sunflower64`.
    Zoom64,
    /// 1:4 biomes with rivers, before ocean temperatures (`L_RIVER_MIX_4`). The ocean mix keeps every land cell
    /// and only makes oceans, so a cell is swamp here exactly when it is in `Final4`, without the ocean
    /// temperature branch (test river_mix_swamp_is_final_swamp).
    RiverMix4,
}

/// The `Sunflower64` cells, inclusive `(lo, hi)` along one axis, that swamp in the `Smooth4` cells
/// `q .. q + n` can come from (`Smooth4 <- zoom 4 <- zoom 8 <- shore 16 <- zoom 16 <- land 32 <- zoom 32 <-
/// Sunflower64`). Smooth and land can copy a neighbour's biome (one cell each side), a zoom cell takes one of
/// its parents' values (`[x >> 1, (x + 1) >> 1]`), and shore keeps swamp only where it already was; none of
/// them makes swamp from anything else, so a `Smooth4` window can only hold swamp if swamp or swamp hills is
/// in this range.
/// The `L_BIOME_256` cells that swamp or swamp hills in the inclusive `Sunflower64` range can come from
/// (`Sunflower64 <- hills 64 <- biome edge 64 <- zoom 64 <- zoom 128 <- bamboo 256 <- biome 256`). Sunflower,
/// hills, biome edge and bamboo give a cell swamp (or swamp hills) only if it was swamp in their parent, and a
/// zoom cell takes one of its parents' values, so swamp there needs swamp in this range.
pub fn deps_64_to_256((a, b): (i32, i32)) -> (i32, i32) {
    let (a, b) = (a >> 1, (b + 1) >> 1); // zoom 64 -> 1:128
    (a >> 1, (b + 1) >> 1) // zoom 128 -> 1:256
}

pub fn smooth4_deps_64(q: i32, n: i32) -> (i32, i32) {
    let edge = |(a, b): (i32, i32)| (a - 1, b + 1);
    let zoom = |(a, b): (i32, i32)| (a >> 1, (b + 1) >> 1);
    let r = edge((q, q + n - 1)); // smooth 4
    let r = zoom(r); // zoom 4 -> 1:8
    let r = zoom(r); // zoom 8 -> 1:16
    let r = zoom(r); // zoom 16 -> 1:32
    let r = edge(r); // land 32
    zoom(r) // zoom 32 -> 1:64
}

impl Layer {
    fn id(self) -> i32 {
        unsafe { shim_layer_id(self as i32) }
    }
}

/// cubiomes' 1.13+ layer stack with `L_DEEP_OCEAN_256` read from a bulk-generated cache (see shim.c):
/// queries on any layer below it equal the real stack and skip its expensive upper part. One per thread; it borrows
/// the generator's seeds and noise, so keep the `BiomeGen` alive.
pub struct CachedStack {
    ptr: *mut c_void,
    /// `L_BIOME_256` over the cached strip: origin, size, cells (z-major).
    x0: i32,
    z0: i32,
    w: i32,
    h: i32,
    cells: *const i32,
}

unsafe impl Send for CachedStack {}

impl CachedStack {
    pub fn new(biomes: &BiomeGen) -> Self {
        let ptr = unsafe { shim_cs_new(biomes.ptr) };
        assert!(!ptr.is_null(), "out of memory");
        CachedStack {
            ptr,
            x0: 0,
            z0: 0,
            w: 0,
            h: 0,
            cells: std::ptr::null(),
        }
    }

    /// Caches the real `L_DEEP_OCEAN_256` for (x0, z0, w, h) in 1:256 cells, and `L_BIOME_256` from it.
    pub fn load(&mut self, x0: i32, z0: i32, w: i32, h: i32) {
        let cells = unsafe { shim_cs_load(self.ptr, x0, z0, w, h) };
        assert!(!cells.is_null(), "cubiomes genArea failed");
        (self.x0, self.z0, self.w, self.h, self.cells) = (x0, z0, w, h, cells);
    }

    /// `load` with the cells another release's cache loaded (the 1:256 layers are the same in every 1.13+
    /// release: test cache_256_same_in_every_release).
    pub fn load_from(&mut self, src: &CachedStack) {
        let cells = unsafe { shim_cs_load_from(self.ptr, src.ptr) };
        assert!(!cells.is_null(), "out of memory");
        (self.x0, self.z0, self.w, self.h, self.cells) = (src.x0, src.z0, src.w, src.h, cells);
    }

    /// The loaded `L_DEEP_OCEAN_256` cells (z-major).
    pub fn strip(&self) -> &[i32] {
        unsafe { std::slice::from_raw_parts(shim_cs_strip(self.ptr), (self.w * self.h) as usize) }
    }

    /// The loaded `L_BIOME_256` cells (z-major).
    pub fn biomes_256(&self) -> &[i32] {
        unsafe { std::slice::from_raw_parts(self.cells, (self.w * self.h) as usize) }
    }

    /// Whether any cached `L_BIOME_256` cell in the inclusive 1:256 rectangle is `id`; None if not cached.
    pub fn any_256(&self, (x0, x1): (i32, i32), (z0, z1): (i32, i32), id: i32) -> Option<bool> {
        if x0 < self.x0 || z0 < self.z0 || x1 >= self.x0 + self.w || z1 >= self.z0 + self.h {
            return None;
        }
        let cells = unsafe { std::slice::from_raw_parts(self.cells, (self.w * self.h) as usize) };
        Some((z0..=z1).any(|z| (x0..=x1).any(|x| cells[((z - self.z0) * self.w + (x - self.x0)) as usize] == id)))
    }

    /// The w x h cells of `layer` from (x, z) (in that layer's scale); None if the cache doesn't cover them.
    pub fn area(&mut self, layer: Layer, x: i32, z: i32, w: i32, h: i32) -> Option<Vec<i32>> {
        let mut out = vec![0; (w * h) as usize];
        (unsafe { shim_cs_area(self.ptr, std::ptr::null(), layer.id(), x, z, w, h, out.as_mut_ptr()) } == 0).then_some(out)
    }

    /// The same cells from the real stack (for tests).
    pub fn area_real(&mut self, real: &BiomeGen, layer: Layer, x: i32, z: i32, w: i32, h: i32) -> Vec<i32> {
        let mut out = vec![0; (w * h) as usize];
        assert_eq!(
            unsafe { shim_cs_area(self.ptr, real.ptr, layer.id(), x, z, w, h, out.as_mut_ptr()) },
            0
        );
        out
    }

    pub fn get(&mut self, layer: Layer, x: i32, z: i32) -> Option<i32> {
        self.area(layer, x, z, 1, 1).map(|v| v[0])
    }
}

impl Drop for CachedStack {
    fn drop(&mut self) {
        unsafe { shim_cs_free(self.ptr) }
    }
}

#[cfg(test)]
mod tests {
    /// Every 1.13+ release puts its hut attempt in the same place, so a scan of several releases needs one.
    #[test]
    fn hut_attempt_same_from_1_13_to_1_17() {
        let mcs: Vec<i32> = crate::v113::Version::ALL.iter().map(|v| v.cubiomes()).collect();
        for seed in [12345i64, -2215179550708638457, 7] {
            for a in 0..2000 {
                let (rx, rz) = (a * 977 - 900_000, a * -613 + 40_000);
                let first = swamp_hut_attempt_mc(mcs[0], seed, rx, rz);
                for &mc in &mcs[1..] {
                    assert_eq!(
                        swamp_hut_attempt_mc(mc, seed, rx, rz),
                        first,
                        "mc {mc} seed {seed} region {rx},{rz}"
                    );
                }
            }
        }
    }

    use super::*;

    /// The cached stack gives exactly the real stack's cells, for every 1.13+ release and queried layer.
    #[test]
    fn cached_stack_matches_full_stack() {
        for minor in 13..=17 {
            for seed in [12345i64, -2215179550708638457] {
                let g = BiomeGen::new(mc_version(minor), seed);
                let mut cs = CachedStack::new(&g);
                for (bx, bz) in [(0, 0), (-7, 3), (1000, -2000), (-58593, 58592), (123, 45678)] {
                    // 1:256 cells of region (bx, bz) +- a margin; regions are 2 cells wide.
                    cs.load(bx * 2 - 4, bz * 2 - 4, 10, 10);
                    for k in 0..16 {
                        let (bxk, bzk) = (bx * 512 + (k % 4) * 128, bz * 512 + (k / 4) * 128);
                        for (layer, x, z) in [
                            (Layer::Smooth4, bxk >> 2, bzk >> 2),
                            (Layer::Final4, bxk >> 2, bzk >> 2),
                            (Layer::Voronoi1, bxk, bzk),
                        ] {
                            if minor >= 15 && matches!(layer, Layer::Voronoi1) {
                                continue; // 1.15+ zoom is ported in v113::zoom, not read from cubiomes
                            }
                            let got = cs.area(layer, x, z, 5, 5).expect("cache covers the window");
                            assert_eq!(got, cs.area_real(&g, layer, x, z, 5, 5), "1.{minor} seed {seed} at {x},{z}");
                        }
                    }
                }
            }
        }
    }

    /// The 1:256 cache (`L_DEEP_OCEAN_256`, and `L_BIOME_256` over it) is the same in every 1.13+ release, so
    /// scans of several releases build it once and copy it (`load_from`); a copied cache answers every query
    /// like one loaded itself.
    #[test]
    fn cache_256_same_in_every_release() {
        for seed in [12345i64, -2215179550708638457, -7, 2024] {
            let gens: Vec<BiomeGen> = (13..=17).map(|m| BiomeGen::new(mc_version(m), seed)).collect();
            let mut own: Vec<CachedStack> = gens.iter().map(CachedStack::new).collect();
            let mut copy: Vec<CachedStack> = gens.iter().map(CachedStack::new).collect();
            for (bx, bz) in [(0, 0), (-3000, 700), (58000, -58000), (-123456, 2000)] {
                let (x0, z0, w, h) = (bx * 2 - 4, bz * 2 - 4, 72, 520);
                for cs in own.iter_mut() {
                    cs.load(x0, z0, w, h);
                }
                for cs in copy.iter_mut() {
                    cs.load_from(&own[3]);
                }
                for (m, (o, c)) in own.iter().zip(&copy).enumerate() {
                    assert_eq!(
                        o.strip(),
                        own[3].strip(),
                        "1.{} seed {seed} block {bx},{bz}: L_DEEP_OCEAN_256",
                        m + 13
                    );
                    assert_eq!(
                        o.biomes_256(),
                        own[3].biomes_256(),
                        "1.{} seed {seed} block {bx},{bz}: L_BIOME_256",
                        m + 13
                    );
                    assert_eq!(c.biomes_256(), o.biomes_256());
                }
                for (m, (o, c)) in own.iter_mut().zip(copy.iter_mut()).enumerate() {
                    for k in 0..40 {
                        let (x, z) = ((bx * 2 + k % 8 * 4) * 64, (bz * 2 + k * 12) * 64);
                        for layer in [Layer::Zoom64, Layer::Smooth4, Layer::Final4, Layer::Voronoi1] {
                            let (sx, sz) = match layer {
                                Layer::Zoom64 => (x >> 6, z >> 6),
                                Layer::Voronoi1 => (x, z),
                                _ => (x >> 2, z >> 2),
                            };
                            assert_eq!(
                                c.area(layer, sx, sz, 3, 3),
                                o.area(layer, sx, sz, 3, 3),
                                "1.{} {layer:?} at {x},{z}",
                                m + 13
                            );
                        }
                    }
                }
            }
        }
    }

    /// Swamp in `RiverMix4` is swamp in `Final4`, cell for cell, in every 1.13+ release.
    #[test]
    fn river_mix_swamp_is_final_swamp() {
        for minor in 13..=17 {
            for seed in [12345i64, -2215179550708638457, -7] {
                let g = BiomeGen::new(mc_version(minor), seed);
                let mut cs = CachedStack::new(&g);
                let mut swamps = 0;
                for (bx, bz) in [(0, 0), (-3000, 700), (58000, -58000), (-123456, 2000), (777, 777)] {
                    cs.load(bx * 2 - 4, bz * 2 - 4, 40, 40);
                    let (qx, qz) = (bx * 128, bz * 128);
                    let a = cs.area(Layer::RiverMix4, qx, qz, 256, 256).expect("cached");
                    let b = cs.area(Layer::Final4, qx, qz, 256, 256).expect("cached");
                    for (ra, rb) in a.iter().zip(&b) {
                        assert_eq!(*ra == SWAMPLAND, *rb == SWAMPLAND, "1.{minor} seed {seed} block {bx},{bz}");
                        swamps += (*rb == SWAMPLAND) as i32;
                    }
                }
                assert!(swamps > 1000, "1.{minor} seed {seed}: only {swamps} swamp cells");
            }
        }
    }

    /// The fast gate computes exactly cubiomes' `L_SMOOTH_4`, for every 1.13+ release.
    #[test]
    fn fast_gate_matches_full_stack() {
        for minor in 13..=17 {
            for seed in [12345i64, -2215179550708638457] {
                let g = BiomeGen::new(mc_version(minor), seed);
                let mut fg = FastGate::new(&g);
                for (bx, bz) in [(0, 0), (-7, 3), (1000, -2000), (-46875, 46874), (123, 45678)] {
                    // A strip of 1:64 cells around block-region (bx, bz) (in 1:64 cells), then windows inside it.
                    let (x0, z0) = (bx * 8 - 4, bz * 8 - 4);
                    fg.load(x0, z0, 16, 64);
                    for k in 0..20 {
                        let (qx, qz) = ((bx * 8 + (k % 8)) * 16, (bz * 8 + k * 2) * 16);
                        let got = fg.window(qx, qz, 5).expect("strip covers the window");
                        assert_eq!(got, g.smooth4_window(qx, qz, 5), "1.{minor} seed {seed} at quart {qx},{qz}");
                    }
                }
            }
        }
    }
}
