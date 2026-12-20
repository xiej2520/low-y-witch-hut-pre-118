# Third-party notices

This project's own code is licensed under the GNU General Public License version 3 (see
`LICENSE`). The third-party parts below keep their own terms.

## cubiomes (xpple fork)

`vendor/cubiomes` is a copy of https://github.com/xpple/cubiomes at commit
`d3290a8f421863b737ae7c31ad3d800b4fc584c7` (a fork of https://github.com/Cubitect/cubiomes), with the
`loot/`, `tests/`, `docs/`, `tests.c`, `xradv.c` and `CMakeLists.txt` files removed. MIT licence: see `vendor/cubiomes/LICENSE`.

## WitchHutFinder

https://github.com/hube12/WitchHutFinder was used as a reference for 1.12 swamp hut placement. No code was copied.

## Minecraft

The terrain port in `src/terrain.rs` follows Minecraft 1.12.2's decompiled code (Feather mappings),
and `src/v113` follows the decompiled code of 1.13.2 to 1.17.1.

Three files in `tools/java-harness` are copied from Minecraft 1.12.2's decompiled code, for testing
the terrain port against the game only: `NoiseGenerator.java`, `OctaveNoiseGenerator.java` and
`SimplexNoiseGenerator.java`. They belong to Mojang and are not covered by this project's license.
The harnesses for 1.13.2 to 1.17.1 (`tools/java-harness-113` to `-117`) contain no game code; they
load the game's classes from a server jar you download yourself.

Minecraft is © Mojang AB; this project is not affiliated with Mojang or Microsoft.
