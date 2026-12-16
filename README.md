# low-y-pre118

completely vibecoded

Low-y witch hut finders for Minecraft Java 1.13 to 1.17

The minimum height a witch hut can generate at in 1.13-1.17 is y11, if they are placed on a ravine
cutting down that far. Cave and ravine carvers fill everything <= y10 with lava, which counts as
ground for the witch hut, so they cannot generate lower.

From [kyoubitt](https://github.com/kyoubitt/low-y-witch-huts):

In 1.18+, witch huts can generate at sinkholes, placing witch huts at minimum y-54. Mineshafts can
further cut more lava, placing witch huts at y-59.


## Search a whole seed

Low witch hut finders for Minecraft Java before 1.18 (default world type):

- **1.12.2**: `hutfinder` lists a seed's huts with their exact y and how many witch spawning layers they keep.
- **1.13.2, 1.14.4, 1.15.2, 1.16.5, 1.17.1**: huts can sink below sea level where caves and canyons cut under
  them. `hutfinder --mc <v>` lists a seed's huts lowest first; `hutworld` finds every low hut of one seed over the
  whole world; `hutsearch` searches many seeds for record-low huts.

1.18+ is a separate project (`../witch_hut_project`).

## Run

```sh
nix develop            # cargo, rustc, clippy, just, java 8/17 and python for validation
cargo build --release
./target/release/hutfinder <seed> [--mc 1.17.1] [-r radius] [-y max_y] [-a] [-n limit] [--csv]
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
For 1.13+ those two columns are `y_terrain` (the hut's y on uncarved terrain) and `min_col` (the lowest
heightmap column under the hut).

### The whole world of one seed (1.13+)

```sh
nix develop -c just world all <seed>          # every release 1.13.2–1.17.1 in one pass, about 26 min on 16 CPUs
nix develop -c just world 1.16.5 <seed>       # one release, about 20 min
```

Options after the seed: `-y <target>` (default 40), `-r <radius>` (default 30,000,000). Output goes to
`scratch/world/<seed>-<version>.csv` (`version,x,z,y,bound,facing`, `y` the hut's y); the run is resumable.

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

## How low a 1.13–1.17 hut can be

1. The hut's y is the truncated mean of the `MOTION_BLOCKING_NO_LEAVES` heightmap over its footprint (7x9 or 9x7 at
   the chunk corner), with no floor. Only the hut's own chunk counts, and the spawning box follows the hut.
2. Water counts as ground, so a flat swamp gives about y 63. A hut goes lower only where caves and canyons cut dry
   holes down from the surface under its footprint. Carvers fill y 10 and below with lava, which also counts.
3. Only chunks first generated in 1.13 or later get this; a 1.12 chunk upgraded later keeps its 1.12 hut.

The scans use a lower bound first: every cave and canyon that can reach the hut's chunk, as if every source were
land and nothing blocked carving. It is never above the real y. Only huts whose bound reaches the target get the
exact y from the full chunk (terrain, surface, carvers).

## Accuracy

- Hut positions, biome checks and facing: cubiomes plus the game's structure RNG.
- 1.12.2 terrain: a port of `ChunkGeneratorOverworld`'s density field that matches the decompiled game code bit for
  bit (checked with `tools/java-harness`, including at x/z of ±29M). On a real 1.12.2 server (`tools/validate.py`),
  21 of 21 huts on seeds 12345, 1 and 2024 have the same position, size and y as `Temple.dat`. Not modelled: caves
  and ravines under a hut and feature blocks spilling in from neighbour chunks; both only matter where the ground is
  above y 63.
- 1.13+ terrain, surface and carvers: every checked chunk (300 to 400) identical to the real generator per release
  (`tools/java-harness-<v>`, `just hdiff`). Real-server hut checks (`tools/validate113.py`) match on several seeds
  per release. Seed -2215179550708638457, every hut at model y <= 20: 1.14.4, 1.16.5 and 1.17.1 all exact
  (85 huts); 1.13 26 of 30 exact, the other 4 higher in the game (a fossil, mineshaft planks).
- 1.13+ not modelled: features placed before the hut (lakes, fossils, mineshafts, dungeons, features spilling in
  from neighbour chunks). Fossils, water and mineshaft planks (laid under corridors that cross a pit) raise a hut,
  sometimes by 10 blocks. A lake can lower columns by up to 4 blocks
  (`LakeFeature` only clears the 4 layers above its water). Check finds on a real server.
- 1.13.1 uses the 1.13.2 model (checked on the 1.13.1 server).

## Validate

```sh
nix develop
python3 tools/validate.py <path to 1.12.2 server.jar> validate-work/seed1 1 3000      # 1.12.2
just validate 1.17.1 12345 huts.csv                                                  # 1.13+ (hutfinder --csv output)
```

1.12.2: it sets the world spawn on each hut, restarts the server so the spawn area generates, then compares
`data/Temple.dat`. 1.14+: it force-loads each hut chunk and compares the hut start in the region files; 1.13 has no
`/forceload`, so it restarts the server with the spawn on each hut.

## Credits

See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
