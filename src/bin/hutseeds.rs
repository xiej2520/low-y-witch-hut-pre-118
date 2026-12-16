//! Searches many seeds for low swamp huts (1.13–1.17), using the same model as `hutworld`.
//!
//! The hut attempt's position and facing and every cave and canyon depend only on the low 48 bits of
//! the seed (the structure seed), so the search runs in two stages:
//!   A. for each structure seed and region, the carver-only lower bound on the hut's y (no terrain,
//!      no biomes); keep the attempts whose bound reaches the target;
//!   B. for each kept attempt, the 65536 world seeds sharing its low 48 bits: the game's biome check,
//!      then the exact hut y on real terrain.
//! Every find still needs a check on a real server (tools/validate113.py).

use low_y_pre118::cubiomes::{self, BiomeGen};
use low_y_pre118::v113::Version;
use low_y_pre118::v113::hut::{self, World};
use rayon::prelude::*;
use std::io::Write;
use std::process::exit;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

const USAGE: &str = "\
usage: hutseeds --mc <version> [options]

Searches structure seeds for swamp huts at or below a target y (Java 1.13.2 to 1.17.1).

options:
      --mc <version>      1.13.2, 1.14.4, 1.15.2, 1.16.5 or 1.17.1
  -y, --target <y>        report huts at or below this y (default 50)
  -r, --radius <blocks>   attempts with |x|,|z| <= radius (default 10000)
      --start <n>         first structure seed (low 48 bits; default 0)
      --count <n>         structure seeds to try (default 100)
      --bound-only        stage A only: print attempts whose lower bound reaches the target
      --attempts <csv>    stage B only, on attempts listed as seed,x,z (as --bound-only or tools/gpu/stagea
                          print them); their bounds are recomputed and those above the target dropped
  -h, --help              show this help

Output: CSV `seed,x,z,y,bound,facing`, one line per hut found, as it is found.";

struct Args {
    version: Version,
    target: i32,
    radius: i32,
    start: i64,
    count: i64,
    bound_only: bool,
    attempts: Option<String>,
}

fn parse_args() -> Args {
    let mut it = std::env::args().skip(1);
    let mut a = Args {
        version: Version::V1_17,
        target: 50,
        radius: 10000,
        start: 0,
        count: 100,
        bound_only: false,
        attempts: None,
    };
    let mut version = None;
    let fail = |msg: &str| -> ! {
        eprintln!("{msg}\n\n{USAGE}");
        exit(2)
    };
    let num = |v: Option<String>, what: &str| -> i64 {
        v.and_then(|v| v.parse().ok())
            .unwrap_or_else(|| fail(&format!("{what} needs a whole number")))
    };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                exit(0)
            }
            "--mc" => version = it.next().and_then(|s| Version::parse(&s)),
            "-y" | "--target" => a.target = num(it.next(), "--target") as i32,
            "-r" | "--radius" => a.radius = num(it.next(), "--radius").clamp(0, 30_000_000) as i32,
            "--start" => a.start = num(it.next(), "--start"),
            "--count" => a.count = num(it.next(), "--count"),
            "--bound-only" => a.bound_only = true,
            "--attempts" => a.attempts = it.next(),
            _ => fail(&format!("unknown argument {arg}")),
        }
    }
    a.version = version.unwrap_or_else(|| fail("--mc <version> is required (1.13.2 to 1.17.1)"));
    a
}

/// Stage A: attempts of one structure seed whose carver-only bound reaches the target. Counts every attempt
/// tried in `tried` (for per-world rates: a world has about 13.7 billion).
fn stage_a(args: &Args, s48: i64, tried: &AtomicU64) -> Vec<(i32, i32, i32)> {
    let mc = args.version.cubiomes();
    let (rmin, rmax) = ((-args.radius).div_euclid(512), args.radius.div_euclid(512));
    let mut out = Vec::new();
    for rx in rmin..=rmax {
        for rz in rmin..=rmax {
            let Some((x, z)) = cubiomes::swamp_hut_attempt_mc(mc, s48, rx, rz) else {
                continue;
            };
            if x.abs() > args.radius || z.abs() > args.radius {
                continue;
            }
            tried.fetch_add(1, Relaxed);
            let bound = hut::y_lower_bound(s48, args.version, x, z);
            if bound <= args.target {
                out.push((x, z, bound));
            }
        }
    }
    out
}

/// Stage B: the world seeds sharing `s48` whose hut at (x, z) exists and is at or below the target.
fn stage_b(args: &Args, s48: i64, x: i32, z: i32, bound: i32, report: &(dyn Fn(String) + Sync)) -> u64 {
    let version = args.version;
    (0..64i64)
        .into_par_iter()
        .map(|block| {
            let uppers = block * 1024..(block + 1) * 1024;
            let mut biomes = BiomeGen::new(version.cubiomes(), s48);
            let mut swamps = 0;
            for upper in uppers {
                let seed = (upper << 48) | s48;
                biomes.set_seed(seed);
                // cubiomes' quick check misses some 1.15 huts (see hut::hut_in_region).
                if version != Version::V1_15 && !biomes.swamp_hut_viable(x, z) {
                    continue;
                }
                let sha = if version == Version::V1_15 {
                    cubiomes::voronoi_sha(seed)
                } else {
                    0
                };
                if !hut::is_swamp_hut_biome(&biomes, version, sha, x, z) {
                    continue;
                }
                swamps += 1;
                let world = World::new(seed, version);
                let (y, facing) = hut::hut_y(&world, x, z);
                if y <= args.target {
                    report(format!("{seed},{x},{z},{y},{bound},{}", facing.name()));
                }
            }
            swamps
        })
        .sum()
}

fn main() {
    let args = parse_args();
    let start = Instant::now();
    let out = Mutex::new(std::io::stdout());
    let report = |line: String| {
        let mut o = out.lock().unwrap();
        let _ = writeln!(o, "{line}");
        let _ = o.flush();
    };
    if !args.bound_only {
        report("seed,x,z,y,bound,facing".into());
    }
    let (attempts, swamps, tried) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let s48s: Vec<i64> = (args.start..args.start + args.count).map(|s| s & ((1 << 48) - 1)).collect();
    // Stage A for all structure seeds in parallel, then stage B per kept attempt (itself parallel).
    let kept: Vec<(i64, i32, i32, i32)> = if let Some(path) = &args.attempts {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("can't read {path}: {e}");
            exit(2)
        });
        let listed: Vec<(i64, i32, i32)> = text
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split(',').collect();
                Some((f[0].parse().ok()?, f[1].parse().ok()?, f.get(2)?.parse().ok()?))
            })
            .collect();
        // The listed bounds may be looser (tools/gpu/stagea): recompute them exactly.
        let kept: Vec<_> = listed
            .par_iter()
            .filter_map(|&(s, x, z)| {
                let b = hut::y_lower_bound(s, args.version, x, z);
                (b <= args.target).then_some((s, x, z, b))
            })
            .collect();
        eprintln!(
            "stage A recheck: {} of {} listed attempts have bound <= {} ({:.1}s)",
            kept.len(),
            listed.len(),
            args.target,
            start.elapsed().as_secs_f64()
        );
        kept
    } else {
        let (done, last) = (AtomicU64::new(0), Mutex::new(Instant::now()));
        s48s.par_iter()
            .flat_map_iter(|&s| {
                let kept = stage_a(&args, s, &tried);
                let n = done.fetch_add(1, Relaxed) + 1;
                if let Ok(mut t) = last.try_lock()
                    && t.elapsed().as_secs() >= 10
                {
                    *t = Instant::now();
                    let secs = start.elapsed().as_secs_f64();
                    eprintln!(
                        "stage A: {:.1}% of structure seeds, {} hut attempts, ~{:.0}s left",
                        100.0 * n as f64 / args.count as f64,
                        tried.load(Relaxed),
                        secs * (args.count as u64 - n) as f64 / n as f64
                    );
                }
                kept.into_iter().map(move |(x, z, b)| (s, x, z, b))
            })
            .collect()
    };
    if args.attempts.is_none() {
        eprintln!(
            "stage A: {} structure seeds, {} hut attempts, {} with bound <= {} ({:.1}s)",
            args.count,
            tried.load(Relaxed),
            kept.len(),
            args.target,
            start.elapsed().as_secs_f64()
        );
    }
    if args.bound_only {
        for (s, x, z, b) in &kept {
            report(format!("{s},{x},{z},,{b},"));
        }
        return;
    }
    let mut last = Instant::now();
    for (i, &(s, x, z, b)) in kept.iter().enumerate() {
        attempts.fetch_add(1, Relaxed);
        swamps.fetch_add(stage_b(&args, s, x, z, b, &report), Relaxed);
        if last.elapsed().as_secs() >= 10 {
            last = Instant::now();
            eprintln!("stage B: {}/{} attempts, {:.0}s", i + 1, kept.len(), start.elapsed().as_secs_f64());
        }
    }
    eprintln!(
        "stage B: {} attempts, {} world seeds with the hut in swamp, {:.1}s total",
        attempts.into_inner(),
        swamps.into_inner(),
        start.elapsed().as_secs_f64()
    );
}
