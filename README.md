# low-y-witch-hut-pre-118

Low-y witch hut finders for Minecraft Java 1.13.2, 1.14.4, 1.15.2, 1.16.5, and 1.17.1.

***completely vibecoded, written by AI***

The minimum height a witch hut can generate at in 1.13-1.17 is y11, if they are placed on a ravine
cutting down that far. Cave and ravine carvers fill everything <= y10 with lava, which counts as
ground for the witch hut, so they cannot generate lower.

From [xvyz1, kyoubitt](https://github.com/kyoubitt/low-y-witch-huts):

In 1.18+, witch huts can generate at sinkholes, placing witch huts at minimum y-54. Mineshafts can
carve air under the floor, which can bring witch huts down to y-59 (1.21.4).

1.12 witch huts cannot generate below y64 `max(ground, 64)`, and their bounding boxes are broken
at other heights anyway. (Full structure bounding box isn't equal to child bounding box)
1.13 fixes the generation of witch huts so the structure bounding box moves, and higher witch huts
will spawn witches. 1.17 no longer saves the structure bounding box, only children, and 1.12 witch
huts will work starting in 1.17.

---

Alternate wacko plan:

If a 1.12 witch hut gets suppressed before finishing population, it doesn't write its HPos (HPos stays -1),
but it does save to Temple.dat. Then updating directly to 1.18 will place the hut.
So in 1.12, if population of the northwest chunk is update suppressed, and the witch hut chunk
is made invisible, then all blocks under the witch hut are removed (including bedrock), updating
to 1.18 should remove all the blocks under y0 and place the hut at y-64.

## Running

Requires C and Rust compilers, or nix

```sh
nix develop
cargo build --release

# search a whole seed on version 1.13.2, 1.14.4, 1.15.2, 1.16.5, and 1.17.1 simultaneously (~20 minutes on 7950X3D)
./target/release/hutworld <seed> -y 20
# search 1.17.1 only
./target/release/hutworld <seed> --mc 1.17.1 -y 20
# search within +- 20000 blocks around 0, 0 for huts <= y40
./target/release/hutworld <seed> --mc 1.17.1 -r 20000 -y 40

# search many seeds
./target/release/hutseeds --mc <version> [-r radius] [-y max_y] [--start n] [--count n]

```

## Spawn Rates

Witch hut spawning box is 7 blocks tall (base y to y+6), can fit 3 spawning layers.

1.12 spawn rates is random up to highest subchunk with opaque block, witch huts will be ~1/80.
- y80

1.13-1.17: proportional to 1/y (1.14+ includes transparent blocks). y + 12 for roofed farm.
Witch hut bottom is at y63/y64 normally. y64 has spawning layers at y64 y67 y70, with highest block:
- Roof at y73 for normal farm,
- y71 portal for eol portal
- y70 for eol vindicator, nothing above top floor.

1.18+: bottom y-64
- y + 76 for roofed farm.

### Layouts (1.0 = y64 hut in the same version)
ESTIMATED FROM HEIGHTS

**1.13–1.17:**

| Layout                                  | Value                  |
| --------------------------------------- | ---------------------- |
| single / double / triple / quad at y64  | 1.0 / 2.0 / 3.0 / 4.0  |
| y64 eol portal / eol vindicator         | 1.03 / 1.04            |
| y11 / y12 / y14 / y16                   | 3.3 / 3.2 / 2.9 / 2.7  |
| y11 eol portal / eol vindicator         | 3.6 / 3.8              |
| y11 + y64                               | 4.3                    |
| y40 + y64 + y64                         | 3.5                    |

**1.18+:**

| Layout                                  | Value                  |
| --------------------------------------- | ---------------------- |
| single / double / triple / quad at y64  | 1.0 / 2.0 / 3.0 / 4.0  |
| y-59 / eol portal / eol vindicator      | 8.2 / 9.3 / 10.0       |
| y-54 / y-53 / y-52                      | 6.4 / 6.1 / 5.8        |
| y-54 eol portal / eol vindicator        | 7.0 / 7.4              |
| y12                                     | 1.6                    |

## Credits

See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

---

*Everything below is AI-written.*

## Example

A whole-world search of one seed, all five releases, huts at y <= 40 (the default):

```
$ hutworld -2215179550708638457 -n 8
seed -2215179550708638457, releases 1.13.2 to 1.17.1: huts at y <= 40 within 30000000 of 0,0
output: hutworld--2215179550708638457-all.csv
... progress every 10 s: percent done, time left, huts found, lowest so far ...
done in 25m 40s: 13732949181 hut attempts, 452616285 in swamp, 219832 measured
85873 huts at y <= 40 in hutworld--2215179550708638457-all.csv; lowest 8:
release         x         z    y facing  size  teleport
 1.13.2   1987632 -11728752   12   west   9x7  /tp @p 1987636 14 -11728749
 1.14.4   1987632 -11728752   12   west   9x7  /tp @p 1987636 14 -11728749
 1.15.2   1987632 -11728752   12   west   9x7  /tp @p 1987636 14 -11728749
 1.16.5   1987632 -11728752   12   west   9x7  /tp @p 1987636 14 -11728749
 1.17.1   1987632 -11728752   12   west   9x7  /tp @p 1987636 14 -11728749
 1.17.1   -166320 -24346080   14  north   7x9  /tp @p -166317 16 -24346076
 1.17.1  10119952  27557472   14   west   9x7  /tp @p 10119956 16 27557475
 1.13.2  10119952  27557472   15   west   9x7  /tp @p 10119956 17 27557475
```

(The table is this seed's real result; every hut in it was confirmed on a real server.)

- `release`: the hut's y depends on the release the hut's chunk was first generated in. The same hut
  can sit at different heights in different releases (here 14 in 1.17.1 and 15 in 1.13.2).
- `x`, `z`: the hut's north-west corner, a chunk corner. `y`: the hut's base (its floor is y + 1).
- `facing` and `size`: the footprint along x by z (7x9 facing north or south, 9x7 facing east or
  west).
- `teleport`: puts you inside the hut.
- The CSV file has every hut at or below the target, sorted lowest first, with one more column,
  `bound` (the lower bound the search used; see Design). Each hut is written as soon as its part of
  the world is done, so an interrupted run loses nothing: rerun the same command to continue.

`hutworld -r 20000` searches x and z from -20,000 to 20,000 only (a few seconds). `hutseeds`
searches many seeds for record-low huts (see Design).

## How low a hut can be in 1.13–1.17

1. The hut's y is the truncated mean of the `MOTION_BLOCKING_NO_LEAVES` heightmap over its 63
   footprint columns, with no floor. Only the hut's own chunk counts (the hut is placed with that
   chunk's box), and the box where witches spawn moves with the hut.
2. Water counts as ground, so a hut in a flat swamp sits at about y 63. A hut goes lower only where
   caves and ravines have cut dry holes down from the surface under its footprint.
3. Carvers fill everything they carve at y 10 and below with lava, which also counts as ground. So
   no column reads below 11, and **y 11 is the floor**, reached only if all 63 columns are carved
   down to the lava. It happens: a sample of random seeds turned up a y 11 hut (seed
   -9011880434037595361, 1.16.5, at -4076752, 22032176), confirmed on a 1.16.5 server.
   In the seed above the lowest is y 12.
4. Only chunks first generated in 1.13 or later get this. A 1.12 chunk loaded in a later release
   keeps its hut.

## How low a hut can be in 1.12.2

1.12.2 can't go below sea level at all:

1. The hut is placed at the truncated average of `max(ground, 64)` over its footprint columns
   (`offsetToAverageGroundLevel`; 64 is sea level + 1). **y 64 is the floor**, and most huts in flat
   swamps reach it.
2. Only the columns inside the chunk being populated count. Chunk (cx-1, cz-1) covers 56 of the 63
   columns and usually goes first. If the neighbour on the hut's long side populates first, the hut
   uses only that 7-column strip instead. Huts at 64 either way are 64 whatever order chunks load
   in.
3. The structure start's box stays at y 64..70 for good, and only the hut piece's box moves up.
   Witches spawn only where the two overlap, so **each block above 64 costs one of the 7 spawning
   layers**, and a hut at y 71 or higher spawns none.

`hut1122 <seed>` lists 1.12.2 huts with both possible heights and the spawning layers.

## How low a hut can be in 1.18+

This project doesn't search 1.18+. The hut rule is the same as in 1.13–1.17, but the terrain is
different:

- Swamps can sit over deep sinkholes, but every open cell at y -55 and below is filled with lava by
  aquifers, so natural ground under a hut stops at y -54.
- Deeper huts need a mineshaft generated under the pit floor before the hut: the hut averages in the
  mineshaft's air. In 1.21.4, 208 huts at y -58 and 29 at y -59 are known, and none deeper
  ([kyoubitt/low-y-witch-huts](https://github.com/kyoubitt/low-y-witch-huts)).
- Checked here in the 1.18.2 code (decompiled) and on real 1.18, 1.18.1 and 1.18.2 servers:
  - A hut is only planned if the biome at the centre of its chunk, at the surface height computed
    from the seed's noise, is swamp. Over a deep pit that surface is the pit floor, where the biome
    is usually a cave biome (often dripstone caves), so many of the lowest candidates never
    generate. This is decided before any chunk exists, so no chunk-loading order changes it.
  - A hut that does generate takes the heightmap of its own chunk as it is at that moment: the
    chunk's own lakes, geodes and mineshaft parts are always there, and so is whatever neighbouring
    chunks decorated earlier have placed in it. That last part depends on loading order.

Credits for 1.18+:

- [M33Galaxy/LowYSwampHut](https://github.com/M33Galaxy/LowYSwampHut) (core by
  [M33Galaxy](https://github.com/M33Galaxy), inspiration and UI by
  [SunnySlopes](https://github.com/SunnySlopes)): the 1.18+ low swamp hut finder used to check 1.18
  huts for this project's seed.
- [kyoubitt/Low-Witch-Finder](https://github.com/kyoubitt/Low-Witch-Finder) (with
  [xvyz1](https://github.com/xvyz1)): the 1.21.4 mineshaft search and game-code oracle.
- [kyoubitt/low-y-witch-huts](https://github.com/kyoubitt/low-y-witch-huts): the list of 643 1.21.4
  huts at y -55 or lower.
- [team109/ultra_low_swamp_hut](https://github.com/team109/ultra_low_swamp_hut): first catalogued
  most of those huts.

## Quads from mixing 1.12 and 1.13 chunks

1.12.2 and 1.13+ put each region's hut attempt in different chunks. A world started in 1.12 and
continued in 1.13 or later can have both huts of a region, so two 1.12 huts and two 1.13 huts can
share one AFK spot. `just quads <seed> [radius] [limit]` lists every spot where 4 or more huts fit
inside a circle of radius `limit` (default 128) around the AFK spot, measured horizontally over
every block of the huts:

```
$ just quads -2215179550708638457 300000
dist   196425 |   187533   -58428 | r 103 1.12 y67 y64 1.13 y63 y63
dist   246926 |   105660   223178 | r 109 1.12 y64 y64 1.13 y69 y64
```

`dist` is the AFK spot's distance from 0,0 and `r` the radius needed. A 1.12 hut above y64 loses
spawning layers until 1.17 (see above). The hut lists go to `out/quads/` and are reused for other
limits; a radius of 4,200,000 takes about 30 minutes (294 quads on the seed above, none with 5 or
more huts).

## Accuracy and validation

- Hut positions, biome checks and facing: cubiomes plus the game's structure RNG.
- 1.13–1.17 terrain, surface and carvers: every chunk checked (300 to 400 per release) is identical
  to the game's own generator code run on the same seed (`tools/java-harness-<v>`, `just hdiff`).
- Real servers (`tools/validate113.py`, `just validate`): for the seed above, every hut the model
  puts at y <= 20 in every release: 1.14.4, 1.15.2, 1.16.5 and 1.17.1 115 of 115 exact; 1.13.1 26 of
  30 exact (1.13.2 gives the same). Several other seeds per release match too.
- Not modelled: features placed before the hut (lakes, fossils, mineshafts, dungeons, and features
  spilling in from neighbour chunks). They explain every mismatch seen so far, and all put the hut
  **higher** than predicted:
  - fossils and water: a block or so;
  - mineshafts lay planks under their corridors wherever there's air, so a corridor crossing the pit
    can raise the hut by 10 or more blocks (the 1.13 mismatches above: +1 from a fossil, +3, +10,
    +12 from mineshafts).
  - A lake could lower columns, by at most 4 blocks (`LakeFeature` only clears the 4 layers above
    its water). No hut has been seen lower than predicted. So a listed y can be too low; a real hut
    can only be missing if a lake brings it down past the target. Check finds on a real server.
- 1.13.1 uses the 1.13.2 model (checked on the 1.13.1 server).
- 1.12.2: a port of `ChunkGeneratorOverworld` that matches the game bit for bit
  (`tools/java-harness`, including at x/z of ±29M); 21 of 21 huts on seeds 12345, 1 and 2024 match a
  real server's `Temple.dat` (`tools/validate.py`).

```sh
nix develop
just validate 1.17.1 12345 hutworld-12345-all.csv   # 1.13+: hutworld output
python3 tools/validate.py <1.12.2 server.jar> validate-work/seed1 1 3000      # 1.12.2
```

1.14+: the server force-loads each hut chunk and the hut's position and height are read from the
saved region files. 1.13 has no `/forceload`, so the server restarts with the world spawn on each
hut.

## Design

Each 32x32-chunk region has one hut attempt. A whole world is 13.7 billion attempts, so `hutworld`
rules out almost all of them cheaply, and every shortcut is exact or a proven necessary condition
(each has a test that it never drops a hut):

1. **Biome.** The hut must be in a swamp, by each release's own rule. cubiomes' biome layers are
   generated in bulk at 1:256 for a block of regions, and each attempt only computes the small
   layers below that, cheapest test first (1:256, then 1:64, then 1:4). 1.16 and 1.17 share one
   check, 1.14 and 1.15 another; about 3% of attempts are in a swamp.
2. **Lower bound.** Every cave and ravine that can reach the hut's chunk is traced without any
   terrain, as if every source chunk were land and nothing stopped the carving. That carves at least
   as much as the game, so the hut can't be lower than the average depth of the holes reaching y 62.
   Tunnels and ravines are stepped eight at a time with AVX-512, in exactly the game's arithmetic
   (Java's `float` and `double`). One bound covers all five releases. About 23 µs per hut; about
   0.05% get through at y 40.
3. **Exact height.** For those, the hut's chunk is generated: terrain, surface and carvers, ported
   from each release (`src/v113`), and the hut's y is the heightmap average.

The whole world takes about 26 minutes for all five releases on a Ryzen 9 7950X3D limited to 16 of
its 32 threads (a container's CPU quota); all 32 threads should take roughly 20 minutes (not
measured).

`hutseeds` searches many seeds for record-low huts. The hut attempt's position and facing and every
cave and ravine depend only on the low 48 bits of the seed, so stage A computes the lower bound once
per 48-bit structure seed (about 500,000 huts a second), and stage B checks the 65,536 world seeds
sharing each promising one with the exact biome and height. With ROCm, `just gpu-build` builds a GPU
version of stage A (`tools/gpu/stagea.hip`, about 2.6 million huts a second on an RX 7800 XT), and
`just stats --gpu <version> <seeds>` runs it next to the CPU and turns the finds into the odds of a
world having a hut at or below each y.
