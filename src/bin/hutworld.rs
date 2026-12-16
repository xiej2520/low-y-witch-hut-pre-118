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
//! Usage: see `USAGE`. Finished tiles (their first region column) are logged to `<file>.done`, and a rerun with
//! the same file skips them.

use low_y_pre118::cubiomes::{self, CachedStack};
use low_y_pre118::v113::Version;
use low_y_pre118::v113::hut::{self, World};
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

const USAGE: &str = "\
usage: hutworld <seed> [options]

Finds every swamp hut of a Minecraft Java seed (default world type) at or below a target y, over the
whole world, for 1.13.2 to 1.17.1. Huts only go low where caves and canyons cut under them, in chunks
first generated in that release. About 26 minutes for all five releases on 16 CPUs.

options:
      --mc <versions>     all (default), or one or more of 1.13.2,1.14.4,1.15.2,1.16.5,1.17.1
  -y <y>                  report huts at or below this y (default 40)
  -r <blocks>             search |x|,|z| <= radius around 0,0 (default 30000000, the whole world)
  -n <count>              huts in the summary table at the end (default 20; 0 = all)
      --out <file>        CSV output (default hutworld-<seed>-<versions>.csv); a rerun with the same
                          file resumes where it stopped
      --threads <n>       worker threads (default: all CPUs)
  -h, --help              show this help

Each hut is added to the CSV file as soon as its part of the world is done, so stopping the run loses
nothing; rerun the same command to continue. When the run finishes, the file is sorted (lowest
first) and the lowest huts are printed with /tp commands.

CSV columns: release,x,z,y,facing,size,bound. x,z is the hut's north-west corner and y its base;
size is the footprint along x by z; bound is the lower bound on y the scan used.";

/// Region columns per task, and regions per cached 1:256 block within it.
const TILE_X: i32 = 16;
const BLOCK: i32 = 256;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let get = |flag: &str| a.iter().position(|s| s == flag).and_then(|i| a.get(i + 1)).cloned();
    if a.is_empty() || a.iter().any(|s| s == "-h" || s == "--help") {
        println!("{USAGE}");
        std::process::exit(if a.is_empty() { 2 } else { 0 })
    }
    // Text seeds work like the game's world screen: numbers parse as numbers, anything else hashes.
    let seed = a[0]
        .parse::<i64>()
        .unwrap_or_else(|_| a[0].encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32)) as i64);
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
        None | Some("all") => Version::ALL.to_vec(),
        Some(list) => list
            .split(',')
            .map(|s| {
                Version::parse(s).unwrap_or_else(|| {
                    eprintln!("unknown version {s} (1.13.2 to 1.17.1, or all)\n\n{USAGE}");
                    std::process::exit(2)
                })
            })
            .collect(),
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
    // Finds of earlier runs into the same file (it is resumed), after the header.
    let previous = std::fs::read_to_string(&out_path).unwrap_or_default();
    let mut lines = previous.lines();
    match lines.next() {
        None => std::fs::write(&out_path, format!("{HEADER}\n")).expect("output file"),
        Some(h) if h == HEADER => {}
        Some(_) => {
            eprintln!("{out_path} wasn't written by this hutworld (no `{HEADER}` header); give another --out");
            std::process::exit(2)
        }
    }
    let state = Mutex::new(Progress::default());
    for f in lines.filter_map(Find::parse) {
        state.lock().unwrap().add(&f);
    }
    let out = Mutex::new(OpenOptions::new().append(true).open(&out_path).expect("output file"));
    let done_log = Mutex::new(OpenOptions::new().create(true).append(true).open(&done_path).expect("done file"));

    let (rmin, rmax) = ((-radius).div_euclid(512), radius.div_euclid(512));
    let all_tiles = (rmin..=rmax).step_by(TILE_X as usize).count();
    let tiles: Vec<i32> = (rmin..=rmax).step_by(TILE_X as usize).filter(|rx| !done.contains(rx)).collect();
    let total = tiles.len() as u64;
    let what = if versions.len() == 1 {
        versions[0].name().to_string()
    } else {
        format!("releases {}", names.replace("all", "1.13.2 to 1.17.1"))
    };
    eprintln!("seed {seed}, {what}: huts at y <= {target} within {radius} of 0,0\noutput: {out_path}");
    if !done.is_empty() {
        let p = state.lock().unwrap();
        eprintln!(
            "resuming: {:.1}% was done before, {} huts found so far",
            100.0 * (all_tiles - tiles.len()) as f64 / all_tiles as f64,
            p.count
        );
    }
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
                            found.push(Find {
                                release: world.version.name().to_string(),
                                x,
                                z,
                                y,
                                facing: facing.name().to_string(),
                                bound,
                            });
                        }
                    }
                }
            }
            for (c, l) in counts.iter().zip(local) {
                c.fetch_add(l, Relaxed);
            }
            // The finds first, then the tile as done: an interruption in between only repeats the tile.
            {
                let mut o = out.lock().unwrap();
                for f in &found {
                    writeln!(o, "{}", f.csv()).unwrap();
                }
                o.flush().unwrap();
                let mut p = state.lock().unwrap();
                for f in &found {
                    p.add(f);
                }
            }
            writeln!(done_log.lock().unwrap(), "{rx0}").unwrap();
            let n = finished.fetch_add(1, Relaxed) + 1;
            let mut t = last.lock().unwrap();
            if t.elapsed().as_secs() >= 10 || n == total {
                *t = Instant::now();
                let secs = start.elapsed().as_secs_f64();
                let p = state.lock().unwrap();
                let lowest = p
                    .lowest
                    .as_ref()
                    .map_or(String::new(), |f| format!(", lowest y {} ({} at {}, {})", f.y, f.release, f.x, f.z));
                eprintln!(
                    "{:.1}% done, {} left: {} huts at y <= {target}{lowest}",
                    100.0 * (all_tiles - tiles.len() + n as usize) as f64 / all_tiles as f64,
                    duration(secs * (total - n) as f64 / n as f64),
                    p.count,
                );
            }
        },
    );
    let c: Vec<u64> = counts.iter().map(|c| c.load(Relaxed)).collect();
    eprintln!(
        "done in {}: {} hut attempts, {} in swamp, {} measured",
        duration(start.elapsed().as_secs_f64()),
        c[0],
        c[1],
        c[2]
    );
    drop(out);
    let finds = sort_file(&out_path);
    let limit: usize = get("-n").map_or(20, |v| v.parse().expect("-n"));
    summary(&finds, target, &what, &out_path, limit);
}

const HEADER: &str = "release,x,z,y,facing,size,bound";

/// One hut at or below the target.
#[derive(Clone)]
struct Find {
    release: String,
    x: i32,
    z: i32,
    y: i32,
    facing: String,
    bound: i32,
}

impl Find {
    fn size(&self) -> (i32, i32) {
        if self.facing == "east" || self.facing == "west" {
            (9, 7)
        } else {
            (7, 9)
        }
    }

    fn csv(&self) -> String {
        let (sx, sz) = self.size();
        format!(
            "{},{},{},{},{},{sx}x{sz},{}",
            self.release, self.x, self.z, self.y, self.facing, self.bound
        )
    }

    fn parse(line: &str) -> Option<Find> {
        let f: Vec<&str> = line.split(',').collect();
        let [release, x, z, y, facing, _size, bound] = f[..] else {
            return None;
        };
        Some(Find {
            release: release.to_string(),
            x: x.parse().ok()?,
            z: z.parse().ok()?,
            y: y.parse().ok()?,
            facing: facing.to_string(),
            bound: bound.parse().ok()?,
        })
    }

    fn key(&self) -> (i32, i64, String) {
        (self.y, (self.x as i64).pow(2) + (self.z as i64).pow(2), self.release.clone())
    }
}

#[derive(Default)]
struct Progress {
    count: u64,
    lowest: Option<Find>,
}

impl Progress {
    fn add(&mut self, f: &Find) {
        self.count += 1;
        if self.lowest.as_ref().is_none_or(|l| f.key() < l.key()) {
            self.lowest = Some(f.clone());
        }
    }
}

fn duration(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
    }
}

/// Sorts the CSV file lowest first (then nearest to 0,0) and drops repeated lines (a tile redone after an
/// interruption). Writes a new file and renames it over the old one, so an interruption keeps one of them.
fn sort_file(path: &str) -> Vec<Find> {
    let text = std::fs::read_to_string(path).expect("output file");
    let mut finds: Vec<Find> = text.lines().skip(1).filter_map(Find::parse).collect();
    finds.sort_by_key(|f| (f.key(), f.x, f.z));
    finds.dedup_by(|a, b| a.csv() == b.csv());
    let mut sorted = format!("{HEADER}\n");
    for f in &finds {
        sorted.push_str(&f.csv());
        sorted.push('\n');
    }
    let tmp = format!("{path}.sorting");
    std::fs::write(&tmp, sorted).expect("write sorted output");
    std::fs::rename(&tmp, path).expect("replace output");
    finds
}

fn summary(finds: &[Find], target: i32, what: &str, path: &str, limit: usize) {
    if finds.is_empty() {
        println!("no huts at y <= {target} ({what})");
        return;
    }
    let shown = if limit == 0 { finds.len() } else { limit.min(finds.len()) };
    println!("{} huts at y <= {target} in {path}; lowest {shown}:", finds.len());
    println!(
        "{:>7} {:>9} {:>9} {:>4} {:>6} {:>5}  teleport",
        "release", "x", "z", "y", "facing", "size"
    );
    for f in &finds[..shown] {
        let (sx, sz) = f.size();
        println!(
            "{:>7} {:>9} {:>9} {:>4} {:>6} {:>5}  /tp @p {} {} {}",
            f.release,
            f.x,
            f.z,
            f.y,
            f.facing,
            format!("{sx}x{sz}"),
            f.x + sx / 2,
            f.y + 2,
            f.z + sz / 2
        );
    }
}
