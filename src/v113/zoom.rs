//! `FuzzyOffsetConstantColumnBiomeZoomer`, the 1.15–1.17 overworld's 1:1 biome lookup (`BiomeManager.getBiome`):
//! picks one of the eight surrounding 1:4 cells by a seeded jittered distance, with y fixed at 0.
//! Ported from the game rather than using cubiomes' scale-1 layer, which disagrees on some border columns.

/// `LinearCongruentialGenerator.next`
#[inline]
fn lcg(a: i64, b: i64) -> i64 {
    a.wrapping_mul(a.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407))
        .wrapping_add(b)
}

#[inline]
fn fiddle(l: i64) -> f64 {
    let d = (l >> 24).rem_euclid(1024) as f64 / 1024.0;
    (d - 0.5) * 0.9
}

fn fiddled_distance(sha: i64, i: i32, j: i32, k: i32, d: f64, e: f64, f: f64) -> f64 {
    let (i, j, k) = (i as i64, j as i64, k as i64);
    let mut m = lcg(sha, i);
    m = lcg(m, j);
    m = lcg(m, k);
    m = lcg(m, i);
    m = lcg(m, j);
    m = lcg(m, k);
    let g = fiddle(m);
    m = lcg(m, sha);
    let h = fiddle(m);
    m = lcg(m, sha);
    let n = fiddle(m);
    (f + n) * (f + n) + (e + h) * (e + h) + (d + g) * (d + g)
}

/// The 1:4 cell (quart x, quart z) whose biome `BiomeManager.getBiome` returns for block (x, any y, z).
pub fn cell(sha: i64, x: i32, z: i32) -> (i32, i32) {
    let (m, n, o) = (x - 2, -2, z - 2);
    let (p, q, r) = (m >> 2, n >> 2, o >> 2);
    let (d, e, f) = ((m & 3) as f64 / 4.0, (n & 3) as f64 / 4.0, (o & 3) as f64 / 4.0);
    let (mut s, mut g) = (0, f64::INFINITY);
    for t in 0..8 {
        let (bx, by, bz) = (t & 4 == 0, t & 2 == 0, t & 1 == 0);
        let dist = fiddled_distance(
            sha,
            if bx { p } else { p + 1 },
            if by { q } else { q + 1 },
            if bz { r } else { r + 1 },
            if bx { d } else { d - 1.0 },
            if by { e } else { e - 1.0 },
            if bz { f } else { f - 1.0 },
        );
        if g > dist {
            s = t;
            g = dist;
        }
    }
    (if s & 4 == 0 { p } else { p + 1 }, if s & 1 == 0 { r } else { r + 1 })
}
