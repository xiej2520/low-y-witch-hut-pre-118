# AGENTS.md

Low witch hut finders for Minecraft Java before 1.18 (1.12.2, and 1.13.2 to 1.17.1), in Rust. Goal: exact
answers (what the game does), checked against real servers, not estimates. 1.18+ is out of scope (see README).

## Status

- 1.12.2 `hut1122`: done, validated (21/21 huts against real `Temple.dat`). Ocean monument finder: planned, not started.
- 1.13.2–1.17.1: model done for all five releases (harness diffs identical, real-server hut checks match).
  `hutworld` (one seed, whole world or `-r` area; all releases in about 26 min on 16 CPUs; the default program),
  `hutseeds` (many seeds, two stages).
- Known gap: features placed before the hut are not modelled (see 1.13+ facts).

## Layout

| path | what |
|---|---|
| `src/bin/hut1122.rs` | 1.12.2 only: one seed's huts in an area, table or CSV (`tools/validate.py` reads its CSV) |
| `src/bin/hutworld.rs` | one seed, whole world or area, 1.13+ releases (all by default); resumable sorted CSV, summary table; `--bench-bound n` |
| `src/bin/hutseeds.rs` | many seeds: A. 48-bit carver bound per structure seed, B. 65536 world seeds per kept attempt |
| `src/hut.rs`, `src/terrain.rs`, `src/biome_table.rs` | 1.12.2: hut facing/footprint/y/layers, `ChunkGeneratorOverworld` density port, biome table |
| `src/v113/` | 1.13–1.17 model, written from 1.17.1; per-release differences are branches on `Version` (`version.rs`) |
| `src/v113/terrain.rs`, `noise.rs`, `surface.rs`, `zoom.rs` | terrain fill, game noise, surface builders, 1.15+ biome zoom (ported; cubiomes' scale 1 differs on borders) |
| `src/v113/carver.rs` | caves and canyons: full-chunk carving, and the lower bound (`column_floor_bound`, batched 8 lanes) |
| `src/v113/hut.rs` | hut biome rules and the scans' cached checks, facing, exact y (`hut_y`), bounds |
| `src/jrand.rs` | `java.util.Random` |
| `src/cubiomes.rs`, `src/shim.c`, `build.rs` | FFI to vendored cubiomes (biomes, structure attempts, `CachedStack`: layers below a bulk 1:256 cache) |
| `src/bin/terrain-dump*.rs` | debug: modelled column heights (1.12.2 / 1.13+) |
| `tools/validate.py`, `tools/validate113.py` | real-server checks: 1.12.2 `Temple.dat`; 1.13+ hut starts in region files |
| `tools/java-harness*`, `tools/harnessdiff.py` | decompiled game classes per release, for exact diffs against the Rust model |
| `tools/remap`, `tools/gen_biomes117.py`, `tools/data` | Mojang-name remapping for harness jars; biome table generation |
| `tools/columns.py` | debug: real column tops from a world's region files |
| `tools/gpu` | `stagea.hip`: hutseeds stage A on the GPU (`just gpu-build`, `gpu-check`, `stats --gpu`). Ask before running GPU compute: the GPU may drive a display |
| `vendor/cubiomes` | xpple/cubiomes copy (see THIRD-PARTY-NOTICES.md) |
| `validate-work/` | gitignored server jars (`server-<v>.jar`), `mojmap-<v>.jar`, harness builds, test worlds |
| `out/` | gitignored output of the just recipes: `world/` (just world), `stats/` (just stats), `gpu-check/` |
| `scratch/` | gitignored notes (`TODO.md`) and logs |

## Build and check

```sh
nix develop                      # cargo rustc rustfmt clippy just jdk8_headless python3; $JAVA17, $JAVAC17
just --list                      # build, harness, hdiff, validate, world
cargo fmt && cargo clippy --release
cargo test --release             # about 20 s
nix build                        # packaged binaries (nix run: hutworld)
```

Server jars come from Mojang's version manifest (check the SHA-1); 1.12.2 is `validate-work/server.jar`
(sha1 `886945bfb2b978778c3a0288fd7fab09d315b25f`). Game sources: decompile the server jars (feather names for 1.12.2 and
1.13.2, Mojang mappings for 1.14.4 to 1.17.1); they are not part of this repository.

## Rules

- **Match the game, then prove it.** Any change to terrain, carver or structure logic gets a harness diff
  (`just hdiff`, 0 differences) and/or a real-server run (`tools/validate.py`, `just validate`). State the result.
- Keep Java's types and operation order (`float` vs `double`, e.g. 1.17's float canyon length and jitter and its
  `-0.7F` cave floor). Don't "simplify" game quirks; e.g. the 1.12.2 3D noise reuses gradients computed with a stale
  y fraction within a y cell, and removing that changes the terrain.
- Scan shortcuts must never drop a hut: each filter is exact or a proven necessary condition, with a test
  (`cached_gate_is_exact`, `gate_114_115_is_exact`, `all_releases_bound_is_below_each`, ...). After a speed change,
  compare a `hutworld -r 3000000` run's finds with the previous build's.
- cubiomes layers are not all the same across releases: 1.14+ add the bamboo layer, 1.13–1.15 treat badlands
  plateaus differently (`areSimilar`/`getCategory`), 1.14 has its own voronoi. Test before sharing work between releases.
- Population boxes (1.12.2) are offset by +8 from the chunk; a structure only reads the columns inside the box being populated.
- Keep THIRD-PARTY-NOTICES.md current when vendoring or copying anything.

## 1.12.2 hut facts (verified)

- Attempts: 32-chunk regions, offset `nextInt(24)`, salt 14357617; the biome at chunk corner +8,+8 (voronoi, scale 1) must be swampland (6).
- Facing: `MapGenBase` seeds `(cx*a) ^ (cz*b) ^ seed`, one `nextInt()`, then `nextInt(4)` over N,E,S,W. N/S → 7x9 (x by z), E/W → 9x7.
- y = truncated mean of `max(getTopSolidOrLiquidBlock, 64)` (top movement-blocking non-leaf block + 1) over the populated part of the footprint. Never below 64.
- Spawning: `getStructureAt` needs the position inside both the start box (fixed y 64..70, confirmed in `Temple.dat`) and the piece box (y..y+6).

## 1.13–1.17 hut facts (verified)

- The hut is post-processed with its own chunk's box, so only that chunk's columns count: y = truncated mean of
  `MOTION_BLOCKING_NO_LEAVES` over the footprint at the chunk corner, no floor. Water and lava (carvers fill y <= 10) count.
- Attempts are at the same place in every release 1.13–1.17 (test `hut_attempt_same_from_1_13_to_1_17`).
- Hut biome: 1.13/1.14 the block at chunk +9 (voronoi), 1.15 the zoomed cell of chunk +9, 1.16/1.17 the 1:4 cell chunk*4+2.
  cubiomes' `isViableStructurePos` drops about 5% of real 1.15 huts, so it is skipped for 1.15.
- Carvers: sources within ±8 chunks, seeded `setLargeFeatureSeed(seed + index, sx, sz)` (low 48 bits only). Land: cave 1/7,
  canyon 0.02; ocean: cave 1/15. Biome that picks the carver list: 1.13 source block, 1.14 target block, 1.15 target
  zoom, 1.16 target quart, 1.17 source quart.
- Before the hut, its chunk gets lakes, local modifications and underground structures (fossils, mineshafts,
  dungeons), and neighbours decorated earlier can spill in. Not modelled. Fossils and water raise a hut (seed
  172544160723634659 hut 3344,-6560: model 17, game 18). Mineshaft corridors lay planks under themselves over air,
  so a corridor crossing a pit raises the hut a lot (1.13, seed -2215179550708638457 hut -5738848,22008368: model
  18, game 28, planks at y 44 over 21 footprint columns). `LakeFeature` clears only the 4 layers above its water, so
  a lake lowers a column by at most 4.
- 1.13.1 generates like 1.13.2 (checked on the 1.13.1 server).
