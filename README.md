# mc1122-finder

Structure finders for one Minecraft Java **1.12.2** seed (default world type).

- `hutfinder`: swamp huts with their exact y level and how many witch spawning layers they keep.
- Ocean monument finder: planned.

## Run

```sh
nix develop            # cargo, rustc, clippy, plus java 8 and python for validation
cargo build --release
./target/release/hutfinder <seed> [-r radius] [-y max_y] [-a] [-n limit] [--csv]
```

Or without entering the dev shell: `nix run . -- <seed> -r 50000`.

```
$ hutfinder 12345 -r 5000 -y 70 -n 4
seed 12345  |x|,|z| <= 5000  huts at y <= 70: 16 (showing 4)
        x         z    y  y_alt  layers facing  size  distance  teleport
      784      -288   64     64     7/7   west   9x7       835  /tp @p 788 66 -285
     -416       784   64     64     7/7   west   9x7       888  /tp @p -412 66 787
    -1424      1120   64     64     7/7  south   7x9      1812  /tp @p -1421 66 1124
    -2208      -720   64     64     7/7   east   9x7      2322  /tp @p -2204 66 -717
```

Columns: `x`,`z` are the hut's north-west corner (a chunk corner), `y` the hut's base, `size` the footprint along x by z.
Huts are sorted by `y`, then `y_alt`, then distance from 0,0. Text seeds are hashed as the game does.

## How low a 1.12.2 hut can be

1.12.2 is not like 1.18+, where a hut can sit far below sea level:

1. The hut is placed at the truncated average of `max(ground, 64)` over its footprint columns
   (`offsetToAverageGroundLevel`; 64 is sea level + 1). **y 64 is the floor**, and most huts in flat swamps reach it.
2. Only the columns inside the chunk being populated count. Chunk (cx-1, cz-1) covers 56 of the 63 columns
   and usually goes first (`y`). If the neighbour on the hut's long side populates first, the hut uses only
   that 7-column strip instead (`y_alt`). Huts with `y = y_alt = 64` are 64 whatever order chunks load in.
3. The structure start's box stays at y 64..70 for good, and only the hut piece's box moves up. Witches spawn only
   where the two overlap, so **each block above 64 costs one of the 7 spawning layers**, and a hut at y 71 or higher spawns none.
   The `layers` column shows this (from `y`).

## Accuracy

- Hut positions, biome check and facing: cubiomes plus the game's structure RNG.
- Terrain height: a port of `ChunkGeneratorOverworld`'s density field that matches the decompiled game code bit for bit
  (checked with `tools/java-harness`, including at x/z of ±29M).
- Checked against a real 1.12.2 server (`tools/validate.py`): 21 of 21 huts on seeds 12345, 1 and 2024 have the same
  position, size and y as `Temple.dat`.
- Not modelled: caves and ravines cutting into the ground under a hut, and feature blocks spilling in from already
  populated neighbour chunks. Both can only matter where the ground is above y 63.

## Validate

```sh
nix develop
python3 tools/validate.py <path to 1.12.2 server.jar> validate-work/seed1 1 3000
```

It sets the world spawn on each hut, restarts the server so the spawn area generates, then compares `data/Temple.dat`.

## Credits

See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
