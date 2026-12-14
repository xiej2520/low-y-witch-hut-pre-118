//! 1.13+ validation helper; the model side of tools/harnessdiff.py and tools/validate113.py.
//!
//! usage: terrain-dump-113 <version> <raw|surface|carved> <seed> <x0> <z0> <w> <d>
//!          prints `x z top water` per column, where top is the highest non-air block
//!        terrain-dump-113 <version> chunks <seed> [noise|surface|carved|colbiomes|quart]   (`cx cz` lines on stdin)
//!          prints one line per chunk: `cx cz ` and 65536 block classes after that stage (default carved),
//!          A air, R/S/F solid, W water, L lava, indexed `(y * 16 + z) * 16 + x`. `colbiomes` prints
//!          `x z biome swampnoise>0` per column and `quart` the 1:4 biomes around the chunk, for debugging.

use mc1122_finder::v113::hut::World;
use mc1122_finder::v113::{Block, Chunk, Version};
use std::collections::HashMap;
use std::io::{BufRead, Write};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let Some(version) = a.first().and_then(|s| Version::parse(s)) else {
        eprintln!("usage: terrain-dump-113 <version> <raw|surface|carved|chunks> ...");
        std::process::exit(2)
    };
    let mode = a[1].as_str();
    if mode == "chunks" {
        return chunks(a[2].parse().expect("seed"), version, a.get(3).map_or("carved", |s| s.as_str()));
    }
    let n: Vec<i64> = a[2..].iter().map(|s| s.parse().expect("numbers only")).collect();
    let (seed, x0, z0, w, d) = (n[0], n[1] as i32, n[2] as i32, n[3] as i32, n[4] as i32);
    let world = World::new(seed, version);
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

fn chunks(seed: i64, version: Version, stage: &str) {
    let world = World::new(seed, version);
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("stdin");
        let v: Vec<i32> = line.split_whitespace().map(|s| s.parse().expect("cx cz")).collect();
        if stage == "quart" {
            for qz in v[1] * 4 - 2..v[1] * 4 + 6 {
                for qx in v[0] * 4 - 2..v[0] * 4 + 6 {
                    writeln!(out, "{qx} {qz} {}", world.biomes.biome_at_quart(qx, qz)).expect("stdout");
                }
            }
            continue;
        }
        if stage == "colbiomes" {
            let info = mc1122_finder::v113::noise::PerlinSimplexNoise::new(&mut mc1122_finder::jrand::JRand::new(2345), 0);
            let sha = mc1122_finder::cubiomes::voronoi_sha(seed);
            for z in 0..16 {
                for x in 0..16 {
                    let (bx, bz) = (v[0] * 16 + x, v[1] * 16 + z);
                    let (qx, qz) = mc1122_finder::v113::zoom::cell(sha, bx, bz);
                    let id = world.biomes.biome_at_quart(qx, qz);
                    let e = info.get_value(bx as f64 * 0.25, bz as f64 * 0.25, false) > 0.0;
                    writeln!(out, "{bx} {bz} {id} {}", e as i32).expect("stdout");
                }
            }
            continue;
        }
        let c = match stage {
            "noise" => world.generator.fill(&world.biomes, v[0], v[1]),
            "surface" => world.chunk(v[0], v[1], false),
            _ => world.chunk(v[0], v[1], true),
        };
        let s: String = c
            .blocks
            .iter()
            .map(|b| match b {
                Block::Air => 'A',
                Block::Rep => 'R',
                Block::Sand => 'S',
                Block::Fixed => 'F',
                Block::Water => 'W',
                Block::Lava => 'L',
                Block::Plant => 'P',
            })
            .collect();
        writeln!(out, "{} {} {s}", v[0], v[1]).expect("stdout");
        out.flush().expect("stdout");
    }
}
