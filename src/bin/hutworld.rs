//! Lowest swamp huts of one world seed over the whole world, for one or more releases (1.13.2 to 1.17.1).
//!
//! Per hut attempt (one per 32x32-chunk region):
//! The attempt is the same in every release. For several releases, the 1:256 cache is built once, step 1 runs
//! once for 1.14 and 1.15 (hut::swamp_hut_gates_114_115) and once for 1.16 and 1.17 (same layers and rule),
//! step 2 once (hut::y_lower_bound_for, never above any release's) and step 3 per release.
//!   1. the release's own hut biome rule (hut::swamp_hut_gate): cubiomes' layers below a bulk-generated
//!      cache of `L_DEEP_OCEAN_256` (cubiomes::CachedStack), with exact necessary conditions first at 1:256, 1:64
//!      and 1:4 (equal to the game's rule, test cached_gate_is_exact);
//!   2. the carver-only lower bound on the hut's y (never above the real y, test lower_bound_never_exceeds_y);
//!   3. the exact hut y (hut::hut_y).
//!
//! Every hut at or below the target is found.
//!
//! usage: hutworld <seed> --mc <version>[,<version>...|all] [-y target] [-r radius] [--out file] [--threads n]
//! Finds go to the CSV file as they turn up (`version,x,z,y,bound,facing`); finished tiles (their first
//! region column) are logged to `<file>.done`, and a rerun with the same file skips them.

use mc1122_finder::cubiomes::{self, CachedStack};
use mc1122_finder::v113::Version;
use mc1122_finder::v113::hut::{self, World};
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// Region columns per task, and regions per cached 1:256 block within it.
const TILE_X: i32 = 16;
const BLOCK: i32 = 256;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |flag: &str| a.iter().position(|s| s == flag).and_then(|i| a.get(i + 1)).cloned();
    let Some(seed) = a.first().and_then(|s| s.parse::<i64>().ok()) else {
        eprintln!("usage: hutworld <seed> --mc <version> [-y target] [-r radius] [--out file] [--threads n]");
        std::process::exit(2)
    };
    if let Some(n) = get("--bench-bound") {
        // Single-thread timing of the carver bound over the first n attempts from region 1000,1000;
        // prints the checksum so changes can be checked for equal results.
        let n: i32 = n.parse().expect("--bench-bound n");
        // `--mc all`: the bound for every release at once.
        let all = get("--mc").as_deref() == Some("all");
        let version = get("--mc").and_then(|s| Version::parse(&s)).unwrap_or(Version::V1_17);
        let vs = if all { Version::ALL.to_vec() } else { vec![version] };
        let t = Instant::now();
        let (mut sum, mut low) = (0i64, 0);
        for i in 0..n {
            let (rx, rz) = (1000 + i % 300, 1000 + i / 300);
            let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(version.cubiomes(), seed, rx, rz) else {
                continue;
            };
            let b = hut::y_lower_bound_for(seed, &vs, x, z);
            sum += b as i64 * (i as i64 + 1);
            low += (b <= 40) as i32;
        }
        eprintln!(
            "{n} bounds: {:.1} us each, checksum {sum}, {low} at <= 40",
            t.elapsed().as_secs_f64() * 1e6 / n as f64
        );
        return;
    }
    let versions: Vec<Version> = match get("--mc").as_deref() {
        Some("all") => Version::ALL.to_vec(),
        Some(list) => list
            .split(',')
            .map(|s| Version::parse(s).unwrap_or_else(|| panic!("unknown version {s}")))
            .collect(),
        None => {
            eprintln!("--mc <version>[,<version>...|all] is required (1.13.2 to 1.17.1)");
            std::process::exit(2)
        }
    };
    let names = if versions.len() == Version::ALL.len() {
        "all".to_string()
    } else {
        versions.iter().map(|v| v.name()).collect::<Vec<_>>().join(",")
    };
    let target: i32 = get("-y").map_or(40, |v| v.parse().expect("-y"));
    let radius: i32 = get("-r").map_or(30_000_000, |v| v.parse().expect("-r"));
    if let Some(n) = get("--threads") {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n.parse().expect("--threads"))
            .build_global()
            .unwrap();
    }
    let out_path = get("--out").unwrap_or_else(|| format!("hutworld-{seed}-{names}.csv"));
    let done_path = format!("{out_path}.done");

    let done: HashSet<i32> = std::fs::read_to_string(&done_path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.parse().ok())
        .collect();
    let out = Mutex::new(OpenOptions::new().create(true).append(true).open(&out_path).expect("output file"));
    let done_log = Mutex::new(OpenOptions::new().create(true).append(true).open(&done_path).expect("done file"));

    let (rmin, rmax) = ((-radius).div_euclid(512), radius.div_euclid(512));
    let tiles: Vec<i32> = (rmin..=rmax).step_by(TILE_X as usize).filter(|rx| !done.contains(rx)).collect();
    let total = tiles.len() as u64;
    eprintln!(
        "{names} seed {seed}, |x|,|z| <= {radius}, huts at y <= {target}: {total} tiles of {TILE_X} region columns to scan ({} done before)",
        done.len()
    );
    let counts: [AtomicU64; 3] = Default::default(); // attempts, huts (in any release), bounds kept
    let (finished, last) = (AtomicU64::new(0), Mutex::new(Instant::now()));
    let start = Instant::now();
    let mc = versions[0].cubiomes();
    // Releases checked together: 1.14 and 1.15 (same layers up to 1:4, hut::swamp_hut_gates_114_115, on 1.14's
    // cache), 1.16 and 1.17 (same layers and rule, test hut_biome_same_in_1_16_and_1_17). Sorted, so a pair
    // starts with 1.14.
    let key = |v: Version| match v {
        Version::V1_13 => 0,
        Version::V1_14 | Version::V1_15 => 1,
        Version::V1_16 | Version::V1_17 => 2,
    };
    let mut sorted: Vec<usize> = (0..versions.len()).collect();
    sorted.sort_by_key(|&i| versions[i]);
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in sorted {
        match groups.iter_mut().find(|g| key(versions[g[0]]) == key(versions[i])) {
            Some(g) => g.push(i),
            None => groups.push(vec![i]),
        }
    }

    tiles.par_iter().for_each_init(
        || {
            let worlds: Vec<World> = versions.iter().map(|&v| World::new(seed, v)).collect();
            let stacks: Vec<CachedStack> = groups.iter().map(|g| CachedStack::new(&worlds[g[0]].biomes)).collect();
            (worlds, stacks)
        },
        |(worlds, stacks), &rx0| {
            let mut swamp = vec![false; worlds.len()];
            let mut found = Vec::new();
            let mut local = [0u64; 3];
            let rx1 = (rx0 + TILE_X - 1).min(rmax);
            // Per block of BLOCK regions: the 1:256 cache (2 cells per region, plus a margin).
            let mut block = i32::MIN;
            for rz in rmin..=rmax {
                if rz < block || rz >= block + BLOCK {
                    block = rz;
                    // The 1:256 layers are the same in every release: load once, copy to the others.
                    let (first, rest) = stacks.split_first_mut().unwrap();
                    first.load(rx0 * 2 - 4, rz * 2 - 4, (rx1 - rx0 + 1) * 2 + 8, BLOCK * 2 + 8);
                    for cs in rest {
                        cs.load_from(first);
                    }
                }
                for rx in rx0..=rx1 {
                    let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(mc, seed, rx, rz) else {
                        continue;
                    };
                    if x.abs() > radius || z.abs() > radius {
                        continue;
                    }
                    local[0] += 1;
                    for (g, cs) in groups.iter().zip(stacks.iter_mut()) {
                        if let [a, b] = g[..]
                            && versions[a] == Version::V1_14
                        {
                            let sha = worlds[b].surface.sha();
                            if let Some(sw) = hut::swamp_hut_gates_114_115(cs, sha, x, z) {
                                (swamp[a], swamp[b]) = (sw[0], sw[1]);
                            } else {
                                swamp[a] = hut::hut_in_region(&mut worlds[a], rx, rz).is_some();
                                swamp[b] = hut::hut_in_region(&mut worlds[b], rx, rz).is_some();
                            }
                            continue;
                        }
                        let w = &mut worlds[g[0]];
                        let (v, sha) = (w.version, w.surface.sha());
                        let sw = hut::swamp_hut_gate(cs, v, sha, x, z).unwrap_or_else(|| hut::hut_in_region(w, rx, rz).is_some());
                        for &i in g {
                            swamp[i] = sw;
                        }
                    }
                    if !swamp.contains(&true) {
                        continue;
                    }
                    local[1] += 1;
                    let bound = hut::y_lower_bound_for(seed, &versions, x, z);
                    if bound > target {
                        continue;
                    }
                    local[2] += 1;
                    for (world, _) in worlds.iter().zip(&swamp).filter(|(_, sw)| **sw) {
                        let (y, facing) = hut::hut_y(world, x, z);
                        if y <= target {
                            found.push(format!("{},{x},{z},{y},{bound},{}", world.version.name(), facing.name()));
                        }
                    }
                }
            }
            for (c, l) in counts.iter().zip(local) {
                c.fetch_add(l, Relaxed);
            }
            {
                let mut o = out.lock().unwrap();
                for l in &found {
                    writeln!(o, "{l}").unwrap();
                }
                o.flush().unwrap();
            }
            writeln!(done_log.lock().unwrap(), "{rx0}").unwrap();
            let n = finished.fetch_add(1, Relaxed) + 1;
            let mut t = last.lock().unwrap();
            if t.elapsed().as_secs() >= 10 || n == total {
                *t = Instant::now();
                let secs = start.elapsed().as_secs_f64();
                let c: Vec<u64> = counts.iter().map(|c| c.load(Relaxed)).collect();
                eprintln!(
                    "{n}/{total} tiles ({:.2}%), {} attempts, {} huts, {} kept; {:.0}s elapsed, ~{:.0}s left",
                    100.0 * n as f64 / total as f64,
                    c[0],
                    c[1],
                    c[2],
                    secs,
                    secs * (total - n) as f64 / n as f64
                );
            }
        },
    );
}
