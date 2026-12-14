# Third-party notices

## cubiomes (xpple fork)

`vendor/cubiomes` is a copy of https://github.com/xpple/cubiomes at commit
`d3290a8f421863b737ae7c31ad3d800b4fc584c7` (a fork of https://github.com/Cubitect/cubiomes), with the
`loot/`, `tests/`, `docs/`, `tests.c`, `xradv.c` and `CMakeLists.txt` files removed. MIT licence: see `vendor/cubiomes/LICENSE`.

## WitchHutFinder

https://github.com/hube12/WitchHutFinder was used as a reference for 1.12 swamp hut placement. No code was copied.

## Minecraft

The terrain port in `src/terrain.rs` and the harness in `tools/java-harness` follow Minecraft 1.12.2's
decompiled code (Feather mappings). The harness copies three of the game's noise classes for testing only.
Minecraft is © Mojang AB; this project is not affiliated with Mojang or Microsoft.
