//! Minecraft Java 1.13–1.17 (default overworld): terrain, surface, cave/canyon carvers and swamp huts.
//! Written from 1.17.1; each release's differences are branches on `Version`.

pub mod carver;
pub mod hut;
pub mod noise;
pub mod surface;
pub mod terrain;
pub mod version;
pub mod zoom;

pub use version::Version;

mod biome_table;

/// What the carvers and heightmaps need to know about a block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Block {
    Air,
    /// Stone, dirt, grass and the rest of `WorldCarver.replaceableBlocks`.
    Rep,
    /// Sand or gravel: replaceable unless water is directly above.
    Sand,
    /// Any other solid block (red sand, ice, snow block, ...).
    Fixed,
    Water,
    Lava,
    /// Not air but not motion-blocking either, and never carved: 1.13's surface lily pads.
    Plant,
}

impl Block {
    pub fn motion_blocking(self) -> bool {
        !matches!(self, Block::Air | Block::Plant)
    }
}

/// Material classes of a biome's surface config.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mat {
    Rep,
    Sand,
    Fixed,
}

impl Mat {
    pub fn block(self) -> Block {
        match self {
            Mat::Rep => Block::Rep,
            Mat::Sand => Block::Sand,
            Mat::Fixed => Block::Fixed,
        }
    }
}

pub struct Biome117 {
    pub id: i32,
    pub depth: f32,
    pub scale: f32,
    pub ocean: bool,
    pub swamp_surface: bool,
    pub top: Mat,
    pub under: Mat,
    pub underwater: Mat,
    /// The under material is exactly sand (the surface builder turns deep sand into sandstone).
    pub under_sand: bool,
    pub temperature: f32,
}

pub fn biome(id: i32) -> &'static Biome117 {
    biome_table::BIOMES.iter().find(|b| b.id == id).unwrap_or(&biome_table::BIOMES[1])
}

pub const SEA_LEVEL: i32 = 63;
pub const HEIGHT: usize = 256;

/// A 16x256x16 chunk of block classes, indexed `(y * 16 + z) * 16 + x`.
#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Vec<Block>,
}

impl Chunk {
    #[inline]
    pub fn get(&self, x: usize, y: i32, z: usize) -> Block {
        if !(0..HEIGHT as i32).contains(&y) {
            return Block::Air;
        }
        self.blocks[(y as usize * 16 + z) * 16 + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: i32, z: usize, b: Block) {
        self.blocks[(y as usize * 16 + z) * 16 + x] = b;
    }

    /// `MOTION_BLOCKING(_NO_LEAVES)` heightmap value: one above the top non-air block.
    pub fn motion_blocking_height(&self, x: usize, z: usize) -> i32 {
        (0..HEIGHT as i32)
            .rev()
            .find(|&y| self.get(x, y, z).motion_blocking())
            .map_or(0, |y| y + 1)
    }
}
