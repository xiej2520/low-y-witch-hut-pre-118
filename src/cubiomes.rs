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
}

pub const SWAMPLAND: i32 = 6;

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
