//! 1.17.1 validation helper. Prints `x z top water` per column, where top is the highest non-air block.
//! usage: terrain-dump-117 <raw|surface|carved> <seed> <x0> <z0> <w> <d>
//! `raw` matches tools/java-harness-117 `columns` (NoiseBasedChunkGenerator.getBaseColumn).

use mc1122_finder::v117::hut::World;
use mc1122_finder::v117::{Block, Chunk};
use std::collections::HashMap;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mode = a[0].as_str();
    let n: Vec<i64> = a[1..].iter().map(|s| s.parse().expect("numbers only")).collect();
    let (seed, x0, z0, w, d) = (n[0], n[1] as i32, n[2] as i32, n[3] as i32, n[4] as i32);
    let world = World::new(seed);
    let mut cache: HashMap<(i32, i32), Chunk> = HashMap::new();
    for z in z0..z0 + d {
        for x in x0..x0 + w {
            let c = cache.entry((x >> 4, z >> 4)).or_insert_with(|| match mode {
                "raw" => world.generator.fill(&world.biomes, x >> 4, z >> 4),
                "surface" => world.chunk(x >> 4, z >> 4, false),
                _ => world.chunk(x >> 4, z >> 4, true),
            });
            let (lx, lz) = ((x & 15) as usize, (z & 15) as usize);
            let top = (0..256).rev().find(|&y| c.get(lx, y, lz) != Block::Air).unwrap_or(-1);
            let water = top >= 0 && c.get(lx, top, lz) == Block::Water;
            println!("{x} {z} {top} {}", water as i32);
        }
    }
}
