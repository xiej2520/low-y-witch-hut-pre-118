//! Prints the modelled top stone y of each column around a block position (validation helper).
//! usage: terrain-dump <seed> <x> <z> [w] [d]

use mc1122_finder::cubiomes::BiomeGen;
use mc1122_finder::terrain::Terrain;

fn main() {
    let a: Vec<i64> = std::env::args().skip(1).map(|s| s.parse().expect("numbers only")).collect();
    let (seed, x, z) = (a[0], a[1] as i32, a[2] as i32);
    let (w, d) = (*a.get(3).unwrap_or(&9) as i32, *a.get(4).unwrap_or(&9) as i32);
    let biomes = BiomeGen::new_1_12(seed);
    let terrain = Terrain::new(seed);
    if std::env::var_os("DUMP_GRID").is_some() {
        // Validation: the 1:4 biomes and density grid of the chunk containing (x, z).
        let (cx, cz) = (x >> 4, z >> 4);
        let bio = biomes.biomes_scale4(cx * 4 - 2, cz * 4 - 2, 10, 10);
        println!("{}", bio.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(" "));
        for v in terrain.density_grid(&biomes, cx, cz) {
            println!("{v:e}");
        }
        return;
    }
    let mut cache = std::collections::HashMap::new();
    println!("rows z, cols x; value = modelled top stone y (biome)");
    for zz in z..z + d {
        let row: Vec<String> = (x..x + w)
            .map(|xx| {
                let top = cache
                    .entry((xx >> 4, zz >> 4))
                    .or_insert_with(|| terrain.chunk_top_solid(&biomes, xx >> 4, zz >> 4));
                format!(
                    "{:3}({:3})",
                    top[((xx & 15) * 16 + (zz & 15)) as usize],
                    biomes.biome_at_block(xx, zz)
                )
            })
            .collect();
        println!("{zz} {}", row.join(" "));
    }
}
