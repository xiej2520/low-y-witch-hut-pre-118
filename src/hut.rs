//! 1.12.2 swamp hut placement and height (`MapGenScatteredFeature`, `ComponentScatteredFeaturePieces`).
//!
//! The hut piece starts with a box at y 64..70 and the structure start keeps that box for good.
//! When the hut is first built, `offsetToAverageGroundLevel` moves the piece box to the truncated
//! average of `max(getTopSolidOrLiquidBlock, 64)` over the footprint columns inside the chunk being
//! populated. Witches spawn only where both boxes overlap (`MapGenStructure.getStructureAt`), so a
//! hut at y 64 gets all 7 layers and each block higher loses one; at y 71 or above it spawns nothing.

use crate::cubiomes::{self, BiomeGen, SWAMPLAND};
use crate::jrand::JRand;
use crate::terrain::Terrain;

/// Lowest possible hut y: `WorldProvider.getAverageGroundLevel` = sea level + 1.
pub const MIN_Y: i32 = 64;
/// Top of the start box, which never moves.
pub const START_TOP: i32 = 70;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

impl Facing {
    pub fn name(self) -> &'static str {
        match self {
            Facing::North => "north",
            Facing::East => "east",
            Facing::South => "south",
            Facing::West => "west",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hut {
    /// North-west corner of the footprint (the chunk corner).
    pub x: i32,
    pub z: i32,
    pub facing: Facing,
    /// Footprint size along x and z (7x9 or 9x7).
    pub size_x: i32,
    pub size_z: i32,
    /// Hut y when chunk (cx-1, cz-1) populates first, the usual case (56 of 63 columns).
    pub y: i32,
    /// Hut y when the other neighbour populates first (the 7-column strip on the 9-long side).
    pub y_alt: i32,
}

impl Hut {
    /// Witch spawning layers for a hut at y: the overlap of [y, y+6] and the fixed [64, 70].
    pub fn layers_at(y: i32) -> i32 {
        (START_TOP - y + 1).clamp(0, 7)
    }

    pub fn layers(&self) -> i32 {
        Self::layers_at(self.y)
    }

    pub fn center(&self) -> (i32, i32) {
        (self.x + self.size_x / 2, self.z + self.size_z / 2)
    }
}

/// The hut's facing, replaying the structure RNG (`MapGenBase.generate` + `MapGenStructure.recursiveGenerate`).
pub fn facing(seed: i64, chunk_x: i32, chunk_z: i32) -> Facing {
    let mut r = JRand::new(seed);
    let a = r.next_long();
    let b = r.next_long();
    r.set_seed((chunk_x as i64).wrapping_mul(a) ^ (chunk_z as i64).wrapping_mul(b) ^ seed);
    r.next_int();
    match r.next_int_bound(4) {
        0 => Facing::North,
        1 => Facing::East,
        2 => Facing::South,
        _ => Facing::West,
    }
}

/// The swamp hut of region (rx, rz), if the attempt chunk's centre is swampland.
pub fn hut_in_region(seed: i64, biomes: &BiomeGen, rx: i32, rz: i32) -> Option<(i32, i32)> {
    let (x, z) = cubiomes::swamp_hut_attempt(seed, rx, rz)?;
    (biomes.biome_at_block(x + 8, z + 8) == SWAMPLAND).then_some((x, z))
}

/// Builds the full hut record: facing, footprint and both possible heights.
pub fn measure(seed: i64, biomes: &BiomeGen, terrain: &Terrain, x: i32, z: i32) -> Hut {
    let (cx, cz) = (x >> 4, z >> 4);
    let facing = facing(seed, cx, cz);
    let (size_x, size_z) = match facing {
        Facing::North | Facing::South => (7, 9),
        Facing::East | Facing::West => (9, 7),
    };
    let top = terrain.chunk_top_solid(biomes, cx, cz);
    // getTopSolidOrLiquidBlock returns the block above the top solid one.
    let ground = |lx: i32, lz: i32| (top[(lx * 16 + lz) as usize] + 1).max(MIN_Y);
    let average = |xs: std::ops::Range<i32>, zs: std::ops::Range<i32>| {
        let (mut sum, mut n) = (0, 0);
        for lz in zs {
            for lx in xs.clone() {
                sum += ground(lx, lz);
                n += 1;
            }
        }
        sum / n
    };
    // Population boxes are offset by 8: chunk (cx-1, cz-1) covers local 0..7 on both axes.
    let y = average(0..size_x.min(8), 0..size_z.min(8));
    let y_alt = if size_x == 9 {
        average(8..9, 0..size_z)
    } else {
        average(0..size_x, 8..9)
    };
    Hut {
        x,
        z,
        facing,
        size_x,
        size_z,
        y,
        y_alt,
    }
}
