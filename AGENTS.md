# AGENTS.md

Minecraft Java **1.12.2** structure finders for a single seed, in Rust. Goal: exact answers (what the game
does), checked against a real 1.12.2 server, not estimates.

## Status

- `hutfinder`: done, validated (21/21 huts against real `Temple.dat`).
- Next: ocean monument finder (same seed-in, list-out shape; quad monuments as a later option).

## Layout

| path | what |
|---|---|
| `src/bin/hutfinder.rs` | CLI: scans regions in parallel (rayon), filters, sorts, prints table or CSV |
| `src/hut.rs` | hut facing (structure RNG), footprint, both possible y values, spawning layers |
| `src/terrain.rs` | port of `ChunkGeneratorOverworld` density field → top stone y per column |
| `src/biome_table.rs` | generated (id, depth, scale) from 1.12.2 `Biome.registerBiomes` |
| `src/jrand.rs` | `java.util.Random` |
| `src/cubiomes.rs`, `src/shim.c`, `build.rs` | FFI to vendored cubiomes (biomes, structure attempt positions) |
| `src/bin/terrain-dump.rs` | debug: modelled column heights; `DUMP_GRID=1` prints the 1:4 biomes and density grid |
| `tools/validate.py` | runs a real 1.12.2 server per hut, compares `Temple.dat` |
| `tools/columns.py` | debug: real column tops from a world's region files |
| `tools/java-harness` | decompiled game noise classes + `populateHeightMap`, for bit-exact diffs against the Rust port |
| `vendor/cubiomes` | xpple/cubiomes copy (see THIRD-PARTY-NOTICES.md) |
| `validate-work/` | gitignored server jar and test worlds |

## Build and check

```sh
nix develop                      # cargo rustc rustfmt clippy jdk8_headless python3
cargo build --release
cargo fmt && cargo clippy --release
nix build                        # packaged hutfinder
```

The 1.12.2 server jar (sha1 `886945bfb2b978778c3a0288fd7fab09d315b25f`) comes from Mojang's version manifest;
it lives in `validate-work/server.jar`. Game sources to read: `/workspace/reference/minecraft-repo-feather-1.12.2`.

## Rules

- **Match the game, then prove it.** Any change to terrain or structure logic gets a Java-harness diff (0 differing
  grid values) and/or a `tools/validate.py` run. State the result.
- Keep Java's types and operation order: the generator settings are `float`s, biome weighting is all `float`,
  noise is `double`. Don't "simplify" game quirks; e.g. the 3D noise reuses gradients computed with a stale y fraction
  within a y cell, and removing that changes the terrain.
- Population boxes are offset by +8 from the chunk; a structure only reads the columns inside the box being populated.
- Keep THIRD-PARTY-NOTICES.md current when vendoring or copying anything.

## 1.12.2 hut facts (verified)

- Attempts: 32-chunk regions, offset `nextInt(24)`, salt 14357617; the biome at chunk corner +8,+8 (voronoi, scale 1) must be swampland (6).
- Facing: `MapGenBase` seeds `(cx*a) ^ (cz*b) ^ seed`, one `nextInt()`, then `nextInt(4)` over N,E,S,W. N/S → 7x9 (x by z), E/W → 9x7.
- y = truncated mean of `max(getTopSolidOrLiquidBlock, 64)` (top movement-blocking non-leaf block + 1) over the populated part of the footprint. Never below 64.
- Spawning: `getStructureAt` needs the position inside both the start box (fixed y 64..70, confirmed in `Temple.dat`) and the piece box (y..y+6).
