//! 1.13+ swamp huts. Since 1.13 the structure's box is recalculated around the placed hut, so the
//! witch spawning volume always follows the hut. The hut's y is the truncated mean of the
//! `MOTION_BLOCKING_NO_LEAVES` heightmap over its footprint, all inside its own chunk; water counts as
//! ground, so a hut only goes below 63 where carvers cut dry holes under it.

use super::Version;
use super::carver;
use super::surface::Surface;
use super::terrain::Generator;
use crate::cubiomes::{self, BiomeGen};
use crate::hut::Facing;
use crate::jrand::JRand;

pub struct World {
    pub seed: i64,
    pub version: Version,
    pub biomes: BiomeGen,
    pub generator: Generator,
    pub surface: Surface,
}

impl World {
    pub fn new(seed: i64, version: Version) -> Self {
        World {
            seed,
            version,
            biomes: BiomeGen::new(version.cubiomes(), seed),
            generator: Generator::new(seed, version),
            surface: Surface::new(seed, version),
        }
    }

    /// The chunk as it is when features start: terrain, surface, air carvers.
    pub fn chunk(&self, chunk_x: i32, chunk_z: i32, carve: bool) -> super::Chunk {
        let mut c = self.generator.fill(&self.biomes, chunk_x, chunk_z);
        self.surface.build(&mut c, &self.biomes, &self.generator.surface_noise);
        if carve {
            carver::carve(&mut c, self.seed, &self.biomes, self.version);
        }
        c
    }
}

#[derive(Clone, Debug)]
pub struct Hut {
    pub x: i32,
    pub z: i32,
    pub facing: Facing,
    pub size_x: i32,
    pub size_z: i32,
    /// Hut y with carvers applied (what the game uses).
    pub y: i32,
    /// Hut y on the uncarved terrain, for comparison.
    pub y_uncarved: i32,
    /// Lowest heightmap column under the footprint.
    pub min_column: i32,
}

pub fn facing(seed: i64, chunk_x: i32, chunk_z: i32) -> Facing {
    // StructureStart: WorldgenRandom.setLargeFeatureSeed(seed, x, z), then Direction.Plane.HORIZONTAL.getRandomDirection
    let mut r = JRand::new(seed);
    let a = r.next_long();
    let b = r.next_long();
    r.set_seed((chunk_x as i64).wrapping_mul(a) ^ (chunk_z as i64).wrapping_mul(b) ^ seed);
    match r.next_int_bound(4) {
        0 => Facing::North,
        1 => Facing::East,
        2 => Facing::South,
        _ => Facing::West,
    }
}

pub fn hut_in_region(world: &mut World, rx: i32, rz: i32) -> Option<(i32, i32)> {
    let (x, z) = cubiomes::swamp_hut_attempt_mc(world.version.cubiomes(), world.seed, rx, rz)?;
    // Fast reject first; the exact check below decides. cubiomes' check misses some 1.15 huts (the
    // zoomed 1:1 biome at chunk + 9 can be swamp where its own lookup isn't), so 1.15 skips it.
    if world.version != Version::V1_15 && !world.biomes.swamp_hut_viable(x, z) {
        return None;
    }
    is_swamp_hut_biome(&world.biomes, world.version, world.surface.sha(), x, z).then_some((x, z))
}

/// Whether the attempt at block (x, z) gets a hut: the game's biome check for the release. Only plain
/// swamp has huts (not swamp_hills). `sha` is `BiomeManager.obfuscateSeed(seed)` (used by 1.15).
pub fn is_swamp_hut_biome(biomes: &BiomeGen, version: Version, sha: i64, x: i32, z: i32) -> bool {
    let (cx, cz) = (x >> 4, z >> 4);
    let id = if version >= Version::V1_16 {
        // createStructures: getNoiseBiome((cx << 2) + 2, 0, (cz << 2) + 2)
        biomes.biome_at_quart(cx * 4 + 2, cz * 4 + 2)
    } else if version <= Version::V1_14 {
        // 1.13/1.14: biomeSource.getBiome(chunk min + 9, 0, chunk min + 9), the 2D 1:1 voronoi
        biomes.biome_at_block(cx * 16 + 9, cz * 16 + 9)
    } else {
        // 1.15: biomeManager.getBiome(chunk min + 9, 0, chunk min + 9), through the 1:1 zoom
        let (qx, qz) = super::zoom::cell(sha, cx * 16 + 9, cz * 16 + 9);
        biomes.biome_at_quart(qx, qz)
    };
    id == cubiomes::SWAMPLAND
}

/// `is_swamp_hut_biome` through a `CachedStack` (whole-world scans): the same rule on the same cubiomes
/// layers, minus their expensive upper part. None if the cache doesn't cover the attempt.
pub fn is_swamp_hut_biome_cached(cs: &mut cubiomes::CachedStack, version: Version, sha: i64, x: i32, z: i32) -> Option<bool> {
    use cubiomes::Layer;
    let (cx, cz) = (x >> 4, z >> 4);
    let id = if version >= Version::V1_16 {
        cs.get(Layer::RiverMix4, cx * 4 + 2, cz * 4 + 2)?
    } else if version <= Version::V1_14 {
        cs.get(Layer::Voronoi1, cx * 16 + 9, cz * 16 + 9)?
    } else {
        let (qx, qz) = super::zoom::cell(sha, cx * 16 + 9, cz * 16 + 9);
        cs.get(Layer::RiverMix4, qx, qz)?
    };
    Some(id == cubiomes::SWAMPLAND)
}

/// The 1:4 cells (origin, size) that the release's hut biome rule reads (`L_OCEAN_MIX_4` cells, the same as
/// `L_SMOOTH_4` cells for land): one cell for 1.15–1.17, the voronoi's 2x2 parents for 1.13/1.14.
pub fn hut_rule_quarts(version: Version, sha: i64, x: i32, z: i32) -> (i32, i32, i32) {
    let (cx, cz) = (x >> 4, z >> 4);
    if version >= Version::V1_16 {
        (cx * 4 + 2, cz * 4 + 2, 1)
    } else if version == Version::V1_15 {
        let (qx, qz) = super::zoom::cell(sha, cx * 16 + 9, cz * 16 + 9);
        (qx, qz, 1)
    } else {
        // mapVoronoi114 for one block reads parents (b - 2) >> 2 and the next one.
        (((cx * 16 + 9) - 2) >> 2, ((cz * 16 + 9) - 2) >> 2, 2)
    }
}

/// Whole-world scans' swamp hut check on a `CachedStack` whose 1:256 strip covers the attempt: cheap
/// necessary conditions first (swamp in the 1:256 and 1:64 (`L_ZOOM_64`) cells the rule's 1:4 cells depend on, then in
/// those `L_SMOOTH_4` cells), then the exact rule. Equals `is_swamp_hut_biome` (test cached_gate_is_exact).
/// None if the cache doesn't cover the attempt.
pub fn swamp_hut_gate(cs: &mut cubiomes::CachedStack, version: Version, sha: i64, x: i32, z: i32) -> Option<bool> {
    let (qx, qz, n) = hut_rule_quarts(version, sha, x, z);
    let (d64x, d64z) = (cubiomes::smooth4_deps_64(qx, n), cubiomes::smooth4_deps_64(qz, n));
    if !cs.any_256(cubiomes::deps_64_to_256(d64x), cubiomes::deps_64_to_256(d64z), cubiomes::SWAMPLAND)? {
        return Some(false);
    }
    let w64 = cs.area(cubiomes::Layer::Zoom64, d64x.0, d64z.0, d64x.1 - d64x.0 + 1, d64z.1 - d64z.0 + 1)?;
    if !w64.contains(&cubiomes::SWAMPLAND) {
        return Some(false);
    }
    if !cs.area(cubiomes::Layer::Smooth4, qx, qz, n, n)?.contains(&cubiomes::SWAMPLAND) {
        return Some(false);
    }
    is_swamp_hut_biome_cached(cs, version, sha, x, z)
}

/// `swamp_hut_gate` for 1.14 and 1.15 at once, on a 1.14 cache: their cubiomes layers are the same up to
/// `L_OCEAN_MIX_4` (bamboo and the old badlands rules in both); only the last step differs (1.14's voronoi
/// picks one of its 2x2 parent cells, 1.15 zooms with `sha`). The shared layers are read once, over the cells
/// both rules read; 1.14's voronoi only when one of its parents is swamp. `[1.14, 1.15]`; None if the cache
/// doesn't cover the attempt.
pub fn swamp_hut_gates_114_115(cs: &mut cubiomes::CachedStack, sha: i64, x: i32, z: i32) -> Option<[bool; 2]> {
    use cubiomes::{Layer, SWAMPLAND};
    let (ax, az, _) = hut_rule_quarts(Version::V1_14, sha, x, z); // 2x2 from (ax, az)
    let (bx, bz, _) = hut_rule_quarts(Version::V1_15, sha, x, z);
    let (x0, z0) = (ax.min(bx), az.min(bz));
    let (w, h) = ((ax + 1).max(bx) - x0 + 1, (az + 1).max(bz) - z0 + 1);
    let (d64x, d64z) = (cubiomes::smooth4_deps_64(x0, w), cubiomes::smooth4_deps_64(z0, h));
    if !cs.any_256(cubiomes::deps_64_to_256(d64x), cubiomes::deps_64_to_256(d64z), SWAMPLAND)? {
        return Some([false; 2]);
    }
    if !cs
        .area(Layer::Zoom64, d64x.0, d64z.0, d64x.1 - d64x.0 + 1, d64z.1 - d64z.0 + 1)?
        .contains(&SWAMPLAND)
    {
        return Some([false; 2]);
    }
    let at = |cells: &[i32], qx: i32, qz: i32| cells[((qz - z0) * w + (qx - x0)) as usize] == SWAMPLAND;
    let parents = |cells: &[i32]| (0..4).any(|k| at(cells, ax + k % 2, az + k / 2));
    let smooth = cs.area(Layer::Smooth4, x0, z0, w, h)?;
    let (sa, sb) = (parents(&smooth), at(&smooth, bx, bz));
    if !sa && !sb {
        return Some([false; 2]);
    }
    let last = cs.area(Layer::RiverMix4, x0, z0, w, h)?; // swamp exactly where Final4 has it
    let a = sa && parents(&last) && cs.get(Layer::Voronoi1, (x >> 4) * 16 + 9, (z >> 4) * 16 + 9)? == SWAMPLAND;
    Some([a, sb && at(&last, bx, bz)])
}

pub fn footprint(seed: i64, x: i32, z: i32) -> (Facing, i32, i32) {
    let facing = facing(seed, x >> 4, z >> 4);
    let (sx, sz) = match facing {
        Facing::North | Facing::South => (7, 9),
        Facing::East | Facing::West => (9, 7),
    };
    (facing, sx, sz)
}

/// A lower bound on the hut's y from carver geometry alone (no terrain, no biomes). Cheap enough to run
/// on every swamp hut, so whole-world scans only build terrain where a low hut is possible.
pub fn y_lower_bound(seed: i64, version: Version, x: i32, z: i32) -> i32 {
    let (_, sx, sz) = footprint(seed, x, z);
    let cols = carver::column_floor_bound(seed, version, x >> 4, z >> 4, sx, sz);
    cols.iter().sum::<i32>() / (sx * sz)
}

/// `y_lower_bound` for the given releases at once, never above any of theirs: 1.13 to 1.16 share one
/// carver bound; with 1.17 among others, `carver::column_floor_bound_all`.
pub fn y_lower_bound_for(seed: i64, versions: &[Version], x: i32, z: i32) -> i32 {
    let v17 = versions.contains(&Version::V1_17);
    if v17 && versions.len() > 1 {
        let (_, sx, sz) = footprint(seed, x, z);
        let cols = carver::column_floor_bound_all(seed, x >> 4, z >> 4, sx, sz);
        cols.iter().sum::<i32>() / (sx * sz)
    } else {
        y_lower_bound(seed, if v17 { Version::V1_17 } else { Version::V1_16 }, x, z)
    }
}

/// The hut's y and facing only (`measure` without the uncarved chunk), for scans.
pub fn hut_y(world: &World, x: i32, z: i32) -> (i32, Facing) {
    let (cx, cz) = (x >> 4, z >> 4);
    let facing = facing(world.seed, cx, cz);
    let (size_x, size_z) = match facing {
        Facing::North | Facing::South => (7, 9),
        Facing::East | Facing::West => (9, 7),
    };
    let carved = world.chunk(cx, cz, true);
    let mut sum = 0;
    for lz in 0..size_z as usize {
        for lx in 0..size_x as usize {
            sum += carved.motion_blocking_height(lx, lz);
        }
    }
    (sum.div_euclid(size_x * size_z), facing)
}

pub fn measure(world: &World, x: i32, z: i32) -> Hut {
    let (cx, cz) = (x >> 4, z >> 4);
    let facing = facing(world.seed, cx, cz);
    let (size_x, size_z) = match facing {
        Facing::North | Facing::South => (7, 9),
        Facing::East | Facing::West => (9, 7),
    };
    let mean = |c: &super::Chunk| {
        let (mut sum, mut min) = (0, i32::MAX);
        for lz in 0..size_z as usize {
            for lx in 0..size_x as usize {
                let h = c.motion_blocking_height(lx, lz);
                sum += h;
                min = min.min(h);
            }
        }
        (sum.div_euclid(size_x * size_z), min)
    };
    let uncarved = world.chunk(cx, cz, false);
    let (y_uncarved, _) = mean(&uncarved);
    let carved = world.chunk(cx, cz, true);
    let (y, min_column) = mean(&carved);
    Hut {
        x,
        z,
        facing,
        size_x,
        size_z,
        y,
        y_uncarved,
        min_column,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The carved chunk (terrain, surface, carvers) of every release, pinned: speed-ups of `World::chunk`
    /// must give the same blocks. (Checksums from the version checked against real servers, 2026-12-16.)
    #[test]
    fn carved_chunks_unchanged() {
        let mut sums = Vec::new();
        for version in Version::ALL {
            let world = World::new(-2215179550708638457, version);
            let mut h: u64 = 0xcbf29ce484222325;
            for i in 0..24 {
                let (cx, cz) = (i * 977 % 5000 - 2500, i * -613 % 7000 + 124_000);
                let c = world.chunk(cx, cz, true);
                for b in &c.blocks {
                    h = (h ^ *b as u64).wrapping_mul(0x100000001b3);
                }
            }
            sums.push(h);
        }
        eprintln!("{sums:x?}");
        assert_eq!(sums, PINNED);
    }
    const PINNED: [u64; 5] = [
        0xd15cedec49cb9ad5,
        0xcd4485384d5be77e,
        0x8a86f6a6003a0909,
        0x8a86f6a6003a0909,
        0xc43f47acb4d1edd4,
    ];

    /// `hut_in_region` returns exactly the attempts the game's own biome rule accepts: its cubiomes
    /// prefilter must never drop one (that hut would silently go missing from every listing).
    #[test]
    fn hut_in_region_keeps_every_hut() {
        for version in Version::ALL {
            for seed in [12345i64, 1, -7, 2024] {
                let mut world = World::new(seed, version);
                let sha = world.surface.sha();
                let (mut huts, mut missed) = (0, 0);
                for rx in -40..40 {
                    for rz in -40..40 {
                        let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(version.cubiomes(), seed, rx, rz) else {
                            continue;
                        };
                        let game = is_swamp_hut_biome(&world.biomes, version, sha, x, z);
                        huts += game as i32;
                        missed += (game && hut_in_region(&mut world, rx, rz).is_none()) as i32;
                    }
                }
                assert!(huts > 20, "{version:?} seed {seed}: only {huts} huts");
                assert_eq!(missed, 0, "{version:?} seed {seed}: hut_in_region dropped {missed} of {huts} huts");
            }
        }
    }

    /// The shared gate of whole-world scans: swamp near the chunk in the 1.16 1:4 layer, checked once
    /// for every release. It must never rule out a hut of any release.
    #[test]
    fn shared_quart_gate_keeps_every_hut() {
        for seed in [12345i64, -2215179550708638457, -7, 1, 2024] {
            let gate = World::new(seed, Version::V1_16);
            for version in Version::ALL {
                let mut world = World::new(seed, version);
                let mut huts = 0;
                for rx in -150..150 {
                    for rz in -150..150 {
                        let Some((x, z)) = hut_in_region(&mut world, rx, rz) else {
                            continue;
                        };
                        huts += 1;
                        assert!(gate.biomes.swamp_near_chunk(x, z), "{version:?} seed {seed}: hut {x},{z} ruled out");
                    }
                }
                assert!(huts > 500, "{version:?} seed {seed}: only {huts} huts");
            }
        }
    }

    /// Whole-world scans read the 1.16 1:64 biomes in bulk and skip attempts with no swamp (or swamp
    /// hills) within `GATE_64_RADIUS` cells of the hut chunk's 1:64 cell. That must never rule out a hut.
    #[test]
    fn coarse_64_gate_keeps_every_hut() {
        for seed in [12345i64, -2215179550708638457, -7, 1, 2024] {
            let gate = World::new(seed, Version::V1_16);
            for version in Version::ALL {
                let mut world = World::new(seed, version);
                let mut huts = 0;
                for rx in -150..150 {
                    for rz in -150..150 {
                        let Some((x, z)) = hut_in_region(&mut world, rx, rz) else {
                            continue;
                        };
                        huts += 1;
                        let r = crate::cubiomes::GATE_64_RADIUS;
                        let ids = gate.biomes.biomes_at(64, (x >> 6) - r, (z >> 6) - r, 2 * r + 1, 2 * r + 1);
                        assert!(
                            ids.iter().any(|&b| b == cubiomes::SWAMPLAND || b == cubiomes::SWAMP_HILLS),
                            "{version:?} seed {seed}: hut {x},{z} ruled out"
                        );
                    }
                }
                assert!(huts > 500, "{version:?} seed {seed}: only {huts} huts");
            }
        }
    }

    /// The scans' gated check equals the game's rule on every attempt: no hut lost, none invented.
    #[test]
    fn cached_gate_is_exact() {
        for version in Version::ALL {
            for seed in [12345i64, -2215179550708638457, -7, 1, 2024] {
                let world = World::new(seed, version);
                let mut cs = cubiomes::CachedStack::new(&world.biomes);
                let sha = world.surface.sha();
                let mut huts = 0;
                for rx in -80..80 {
                    cs.load(rx * 2 - 4, -80 * 2 - 4, 10, 160 * 2 + 8);
                    for rz in -80..80 {
                        let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(version.cubiomes(), seed, rx, rz) else {
                            continue;
                        };
                        let want = is_swamp_hut_biome(&world.biomes, version, sha, x, z);
                        assert_eq!(
                            swamp_hut_gate(&mut cs, version, sha, x, z),
                            Some(want),
                            "{version:?} seed {seed} attempt {x},{z}"
                        );
                        huts += want as i32;
                    }
                }
                assert!(huts > 100, "{version:?} seed {seed}: only {huts} huts");
            }
        }
    }

    /// 1.16 and 1.17 have the same cubiomes layers and the same hut rule (1:4 cell chunk + 2), so whole-world
    /// scans check the biome once for both. (1.15 differs: badlands plateaus' category, cubiomes biomes.c.)
    #[test]
    fn hut_biome_same_in_1_16_and_1_17() {
        for seed in [12345i64, -2215179550708638457, -7] {
            let (a, b) = (World::new(seed, Version::V1_16), World::new(seed, Version::V1_17));
            let mut huts = 0;
            for rx in -100..100 {
                for rz in -100..100 {
                    let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(Version::V1_16.cubiomes(), seed, rx, rz) else {
                        continue;
                    };
                    let want = is_swamp_hut_biome(&a.biomes, Version::V1_16, a.surface.sha(), x, z);
                    assert_eq!(
                        is_swamp_hut_biome(&b.biomes, Version::V1_17, b.surface.sha(), x, z),
                        want,
                        "seed {seed} attempt {x},{z}"
                    );
                    huts += want as i32;
                }
            }
            assert!(huts > 300, "seed {seed}: only {huts} huts");
        }
    }

    /// 1.14 and 1.15 have the same cubiomes layers up to the 1:4 biomes (only the final zoom differs), so
    /// whole-world scans check both on 1.14's cache at once (`swamp_hut_gates_114_115`). It must equal each
    /// release's own rule on every attempt.
    #[test]
    fn gate_114_115_is_exact() {
        for seed in [12345i64, -2215179550708638457, -7, 1, 2024] {
            let (a, b) = (World::new(seed, Version::V1_14), World::new(seed, Version::V1_15));
            let mut cs = cubiomes::CachedStack::new(&a.biomes);
            let sha = b.surface.sha();
            let mut huts = [0; 2];
            for rx in -200..200 {
                cs.load(rx * 2 - 4, -200 * 2 - 4, 10, 400 * 2 + 8);
                for rz in -200..200 {
                    let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(Version::V1_14.cubiomes(), seed, rx, rz) else {
                        continue;
                    };
                    let want = [
                        is_swamp_hut_biome(&a.biomes, Version::V1_14, a.surface.sha(), x, z),
                        is_swamp_hut_biome(&b.biomes, Version::V1_15, sha, x, z),
                    ];
                    assert_eq!(
                        swamp_hut_gates_114_115(&mut cs, sha, x, z),
                        Some(want),
                        "seed {seed} attempt {x},{z}"
                    );
                    huts[0] += want[0] as i32;
                    huts[1] += want[1] as i32;
                }
            }
            assert!(huts.iter().all(|&h| h > 1000), "seed {seed}: only {huts:?} huts");
        }
    }

    /// The cached rule agrees with `is_swamp_hut_biome` on every attempt (huts and non-huts).
    #[test]
    fn cached_biome_rule_matches() {
        for version in Version::ALL {
            for seed in [12345i64, -2215179550708638457] {
                let world = World::new(seed, version);
                let mut cs = cubiomes::CachedStack::new(&world.biomes);
                let sha = world.surface.sha();
                let mut huts = 0;
                for rx in -30..30 {
                    cs.load(rx * 2 - 3, -30 * 2 - 3, 8, 60 * 2 + 6);
                    for rz in -30..30 {
                        let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(version.cubiomes(), seed, rx, rz) else {
                            continue;
                        };
                        let want = is_swamp_hut_biome(&world.biomes, version, sha, x, z);
                        let got = is_swamp_hut_biome_cached(&mut cs, version, sha, x, z).expect("cache covers it");
                        assert_eq!(got, want, "{version:?} seed {seed} attempt {x},{z}");
                        huts += want as i32;
                    }
                }
                assert!(huts > 30, "{version:?} seed {seed}: only {huts} huts");
            }
        }
    }

    /// The 1:64 dependency gate (whole-world scans' first test) never rules out a hut, and the `Smooth4`
    /// window it stands for holds swamp for every hut.
    #[test]
    fn dep64_gate_keeps_every_hut() {
        for version in Version::ALL {
            for seed in [12345i64, -2215179550708638457, -7, 1, 2024] {
                let mut world = World::new(seed, version);
                let mut cs = cubiomes::CachedStack::new(&world.biomes);
                let mut huts = 0;
                for rx in -100..100 {
                    for rz in -100..100 {
                        let Some((x, z)) = hut_in_region(&mut world, rx, rz) else {
                            continue;
                        };
                        huts += 1;
                        let (cx, cz) = (x >> 4, z >> 4);
                        let (x0, x1) = cubiomes::smooth4_deps_64(cx * 4, 5);
                        let (z0, z1) = cubiomes::smooth4_deps_64(cz * 4, 5);
                        cs.load((x0 >> 2) - 3, (z0 >> 2) - 3, 8, 8);
                        let ids = cs
                            .area(cubiomes::Layer::Sunflower64, x0, z0, x1 - x0 + 1, z1 - z0 + 1)
                            .expect("covered");
                        assert!(
                            ids.iter().any(|&b| b == cubiomes::SWAMPLAND || b == cubiomes::SWAMP_HILLS),
                            "{version:?} seed {seed}: hut {x},{z} ruled out at 1:64"
                        );
                        let w = cs.area(cubiomes::Layer::Smooth4, cx * 4, cz * 4, 5, 5).expect("covered");
                        assert!(
                            w.contains(&cubiomes::SWAMPLAND),
                            "{version:?} seed {seed}: hut {x},{z} ruled out at 1:4"
                        );
                    }
                }
                assert!(huts > 200, "{version:?} seed {seed}: only {huts} huts");
            }
        }
    }

    /// The carver-only lower bound (the search's stage A filter) is never above the exact hut y,
    /// or the search would throw away real low huts.
    #[test]
    fn lower_bound_never_exceeds_y() {
        for version in Version::ALL {
            for seed in [12345i64, -7] {
                let mut world = World::new(seed, version);
                let mut checked = 0;
                for rx in -25..25 {
                    for rz in -25..25 {
                        let Some((x, z)) = hut_in_region(&mut world, rx, rz) else {
                            continue;
                        };
                        let (bound, y) = (y_lower_bound(seed, version, x, z), measure(&world, x, z).y);
                        assert!(bound <= y, "{version:?} seed {seed} hut {x},{z}: bound {bound} > y {y}");
                        checked += 1;
                    }
                }
                assert!(checked > 10, "{version:?} seed {seed}: only {checked} huts");
            }
        }
    }
}
