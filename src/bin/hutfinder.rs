//! Lists the swamp huts of one seed (Java 1.12.2, or 1.13.2 to 1.17.1), lowest first.

use low_y_pre118::cubiomes::BiomeGen;
use low_y_pre118::hut;
use low_y_pre118::terrain::Terrain;
use low_y_pre118::v113;
use rayon::prelude::*;
use std::io::Write;
use std::process::exit;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

const USAGE: &str = "\
usage: hutfinder <seed> [options]

Finds swamp huts on a Minecraft Java seed (default world type) and prints them lowest first.

  1.12.2: a hut can't go below y 64, and each block above 64 costs one of its 7 witch spawning layers.
  1.13+:  the spawning box follows the hut. Water counts as ground, so a hut only goes below 63 where
          caves or canyons cut dry holes under its footprint (chunks first generated in that version).

options:
      --mc <version>      1.12.2 (default), 1.13.2, 1.14.4, 1.15.2, 1.16.5 or 1.17.1
  -r, --radius <blocks>   search |x|,|z| <= radius around 0,0 (default 20000)
  -y, --max-y <y>         only show huts at or below this y (default 64 for 1.12.2, 62 for 1.13+)
  -a, --all               show every hut
  -n, --limit <count>     print at most this many huts (default 50; 0 = no limit)
      --csv               print CSV instead of a table
  -h, --help              show this help";

#[derive(Clone, Copy, PartialEq)]
enum Version {
    V1_12,
    Modern(v113::Version),
}

struct Args {
    seed: i64,
    version: Version,
    limit: usize,
    radius: i32,
    max_y: Option<i32>,
    csv: bool,
}

/// One output line, shared by both versions.
struct Row {
    x: i32,
    z: i32,
    y: i32,
    /// 1.12.2: y if the other neighbour chunk populates first. 1.13+: y on uncarved terrain.
    y2: i32,
    /// 1.12.2: spawning layers. 1.13+: lowest heightmap column under the hut.
    extra: i32,
    facing: hut::Facing,
    size_x: i32,
    size_z: i32,
}

impl Row {
    fn dist(&self) -> f64 {
        ((self.x as f64).powi(2) + (self.z as f64).powi(2)).sqrt()
    }
}

fn parse_seed(s: &str) -> i64 {
    // Text seeds work like the game's world screen: numbers parse as numbers, anything else hashes.
    s.parse::<i64>().unwrap_or_else(|_| {
        let h = s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32));
        h as i64
    })
}

fn parse_args() -> Args {
    let mut it = std::env::args().skip(1);
    let mut seed = None;
    let (mut radius, mut max_y, mut csv, mut limit, mut version) = (20000, None, false, 50, Version::V1_12);
    let num = |v: Option<String>, what: &str| -> i32 {
        v.and_then(|v| v.parse().ok()).unwrap_or_else(|| {
            eprintln!("{what} needs a whole number\n\n{USAGE}");
            exit(2)
        })
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                exit(0)
            }
            "--mc" => {
                version = match it.next().as_deref() {
                    Some("1.12.2" | "1.12") => Version::V1_12,
                    Some(s) if v113::Version::parse(s).is_some_and(|v| v.supported()) => Version::Modern(v113::Version::parse(s).unwrap()),
                    Some(s) if v113::Version::parse(s).is_some() => {
                        eprintln!("--mc {s} isn't ported yet; supported: 1.12.2, 1.13.2 to 1.17.1");
                        exit(2)
                    }
                    _ => {
                        eprintln!("--mc must be 1.12.2, 1.16.5 or 1.17.1\n\n{USAGE}");
                        exit(2)
                    }
                }
            }
            "-r" | "--radius" => radius = num(it.next(), "--radius"),
            "-y" | "--max-y" => max_y = Some(num(it.next(), "--max-y")),
            "-a" | "--all" => max_y = Some(i32::MAX),
            "-n" | "--limit" => limit = num(it.next(), "--limit").max(0) as usize,
            "--csv" => csv = true,
            _ if seed.is_none() && (!a.starts_with('-') || a.parse::<i64>().is_ok()) => seed = Some(parse_seed(&a)),
            _ => {
                eprintln!("unknown argument {a}\n\n{USAGE}");
                exit(2)
            }
        }
    }
    let Some(seed) = seed else {
        eprintln!("{USAGE}");
        exit(2)
    };
    Args {
        seed,
        version,
        limit,
        radius: radius.clamp(0, 30_000_000),
        max_y,
        csv,
    }
}

fn find_1_12(args: &Args, max_y: i32) -> Vec<Row> {
    let biomes = BiomeGen::new_1_12(args.seed);
    let terrain = Terrain::new(args.seed);
    scan(args, |rx, rz| {
        let (x, z) = hut::hut_in_region(args.seed, &biomes, rx, rz)?;
        in_range(args, x, z)?;
        let h = hut::measure(args.seed, &biomes, &terrain, x, z);
        (h.y <= max_y).then(|| Row {
            x: h.x,
            z: h.z,
            y: h.y,
            y2: h.y_alt,
            extra: h.layers(),
            facing: h.facing,
            size_x: h.size_x,
            size_z: h.size_z,
        })
    })
}

fn find_113(args: &Args, max_y: i32, version: v113::Version) -> Vec<Row> {
    let (huts, candidates) = (AtomicU64::new(0), AtomicU64::new(0));
    let rows = scan_with(
        args,
        || v113::hut::World::new(args.seed, version),
        |world, rx, rz| {
            let (x, z) = v113::hut::hut_in_region(world, rx, rz)?;
            in_range(args, x, z)?;
            huts.fetch_add(1, Relaxed);
            // Carver geometry alone rules out almost every hut before any terrain is built.
            if max_y < 63 && v113::hut::y_lower_bound(args.seed, version, x, z) > max_y {
                return None;
            }
            candidates.fetch_add(1, Relaxed);
            let h = v113::hut::measure(world, x, z);
            (h.y <= max_y).then(|| Row {
                x: h.x,
                z: h.z,
                y: h.y,
                y2: h.y_uncarved,
                extra: h.min_column,
                facing: h.facing,
                size_x: h.size_x,
                size_z: h.size_z,
            })
        },
    );
    eprintln!(
        "{} swamp huts, {} could reach y <= {max_y} and got full terrain",
        huts.into_inner(),
        candidates.into_inner()
    );
    rows
}

fn in_range(args: &Args, x: i32, z: i32) -> Option<()> {
    (x.abs() <= args.radius && z.abs() <= args.radius).then_some(())
}

/// Visits every 32-chunk region that can hold an attempt inside the radius, in parallel.
fn scan(args: &Args, visit: impl Fn(i32, i32) -> Option<Row> + Sync) -> Vec<Row> {
    scan_with(args, || (), |_, rx, rz| visit(rx, rz))
}

/// `scan` with per-thread state (for generators that aren't thread-safe). Prints progress on big scans.
fn scan_with<S>(args: &Args, init: impl Fn() -> S + Sync, visit: impl Fn(&mut S, i32, i32) -> Option<Row> + Sync) -> Vec<Row> {
    let rmin = (-args.radius).div_euclid(512);
    let rmax = args.radius.div_euclid(512);
    let total = (rmax - rmin + 1) as u64;
    let done = AtomicU64::new(0);
    let start = Instant::now();
    let report = total >= 2000;
    let rows: Vec<Vec<Row>> = (rmin..=rmax)
        .into_par_iter()
        .map_init(&init, |state, rx| {
            let found: Vec<Row> = (rmin..=rmax).filter_map(|rz| visit(state, rx, rz)).collect();
            let n = done.fetch_add(1, Relaxed) + 1;
            if report && n % (total / 200).max(1) == 0 {
                let secs = start.elapsed().as_secs_f64();
                eprint!(
                    "\r{:5.1}%  {:.0}s elapsed, ~{:.0}s left   ",
                    100.0 * n as f64 / total as f64,
                    secs,
                    secs * (total - n) as f64 / n as f64
                );
            }
            found
        })
        .collect();
    if report {
        eprintln!();
    }
    rows.into_iter().flatten().collect()
}

fn main() {
    let args = parse_args();
    let (default_max, label) = match args.version {
        Version::V1_12 => (hut::MIN_Y, "1.12.2"),
        Version::Modern(v) => (62, v.name()),
    };
    let max_y = args.max_y.unwrap_or(default_max);
    let mut rows = match args.version {
        Version::V1_12 => find_1_12(&args, max_y),
        Version::Modern(v) => find_113(&args, max_y, v),
    };
    rows.sort_by(|a, b| (a.y, a.y2).cmp(&(b.y, b.y2)).then(a.dist().total_cmp(&b.dist())));
    let shown = if args.limit == 0 { rows.len() } else { rows.len().min(args.limit) };
    // A closed pipe (e.g. `| head`) just ends the listing.
    if print(&args, label, max_y, &rows[..shown], rows.len()).is_err() {
        exit(0)
    }
}

fn print(args: &Args, label: &str, max_y: i32, rows: &[Row], total: usize) -> std::io::Result<()> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let v17 = args.version != Version::V1_12;
    let (y2_name, extra_name) = if v17 { ("y_terrain", "min_col") } else { ("y_alt", "layers") };
    if args.csv {
        writeln!(out, "x,z,y,{y2_name},{extra_name},facing,size_x,size_z,distance")?;
        for r in rows {
            writeln!(
                out,
                "{},{},{},{},{},{},{},{},{:.0}",
                r.x,
                r.z,
                r.y,
                r.y2,
                r.extra,
                r.facing.name(),
                r.size_x,
                r.size_z,
                r.dist()
            )?;
        }
        return out.flush();
    }

    let cap = if max_y == i32::MAX {
        "any y".to_string()
    } else {
        format!("y <= {max_y}")
    };
    writeln!(
        out,
        "{label} seed {}  |x|,|z| <= {}  huts at {cap}: {total} (showing {})",
        args.seed,
        args.radius,
        rows.len()
    )?;
    if rows.is_empty() {
        return out.flush();
    }
    writeln!(
        out,
        "{:>9} {:>9} {:>4} {:>9} {:>7} {:>6} {:>5} {:>9}  teleport",
        "x", "z", "y", y2_name, extra_name, "facing", "size", "distance"
    )?;
    for r in rows {
        let extra = if v17 { r.extra.to_string() } else { format!("{}/7", r.extra) };
        writeln!(
            out,
            "{:>9} {:>9} {:>4} {:>9} {:>7} {:>6} {:>5} {:>9.0}  /tp @p {} {} {}",
            r.x,
            r.z,
            r.y,
            r.y2,
            extra,
            r.facing.name(),
            format!("{}x{}", r.size_x, r.size_z),
            r.dist(),
            r.x + r.size_x / 2,
            r.y + 2,
            r.z + r.size_z / 2
        )?;
    }
    out.flush()
}
