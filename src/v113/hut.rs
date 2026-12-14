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
    // Fast reject first; the exact check below decides.
    if !world.biomes.swamp_hut_viable(x, z) {
        return None;
    }
    // Only plain swamp has huts (not swamp_hills). The biome checked:
    let (cx, cz) = (x >> 4, z >> 4);
    let id = if world.version >= Version::V1_16 {
        // createStructures: getNoiseBiome((cx << 2) + 2, 0, (cz << 2) + 2)
        world.biomes.biome_at_quart(cx * 4 + 2, cz * 4 + 2)
    } else if world.version <= Version::V1_14 {
        // 1.13/1.14: biomeSource.getBiome(chunk min + 9, 0, chunk min + 9), the 2D 1:1 voronoi
        world.biomes.biome_at_block(cx * 16 + 9, cz * 16 + 9)
    } else {
        // 1.15: biomeManager.getBiome(chunk min + 9, 0, chunk min + 9), through the 1:1 zoom
        let (qx, qz) = super::zoom::cell(world.surface.sha(), cx * 16 + 9, cz * 16 + 9);
        world.biomes.biome_at_quart(qx, qz)
    };
    (id == cubiomes::SWAMPLAND).then_some((x, z))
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
