// Thin C layer over cubiomes so the Rust side never needs the Generator layout.
#include <stdlib.h>
#include "generator.h"
#include "finders.h"

void *shim_gen_new(int mc, uint64_t seed)
{
    Generator *g = malloc(sizeof(Generator));
    if (!g) return NULL;
    setupGenerator(g, mc, 0);
    applySeed(g, DIM_OVERWORLD, seed);
    return g;
}

void shim_gen_free(void *g) { free(g); }

int shim_biome_at(const void *g, int scale, int x, int z)
{
    return getBiomeAt((const Generator *)g, scale, x, 0, z);
}

int shim_biome_at_y(const void *g, int scale, int x, int y, int z)
{
    return getBiomeAt((const Generator *)g, scale, x, y, z);
}


// Fills out[sx*sz] (row-major, z outer) at the given scale. Returns 0 on success.
int shim_gen_biomes(const void *g, int scale, int x, int z, int sx, int sz, int *out)
{
    Range r = {scale, x, z, sx, sz, 0, 1};
    int *cache = allocCache((const Generator *)g, r);
    if (!cache) return -1;
    int err = genBiomes((const Generator *)g, cache, r);
    if (!err)
        for (int i = 0; i < sx * sz; i++) out[i] = cache[i];
    free(cache);
    return err;
}

// Block position of the structure attempt in region (rx, rz); returns 0 when the region has none.
int shim_structure_pos(int type, int mc, uint64_t seed, int rx, int rz, int *x, int *z)
{
    Pos p;
    if (!getStructurePos(type, mc, seed, rx, rz, &p)) return 0;
    *x = p.x;
    *z = p.z;
    return 1;
}

// cubiomes' own biome check for a structure attempt. Not thread-safe: one Generator per thread.
int shim_viable(int type, void *g, int x, int z)
{
    return isViableStructurePos(type, (Generator *)g, x, z, 0);
}

int shim_mc_1_12(void) { return MC_1_12; }
// cubiomes' MCVersion for the last release of 1.<minor>.
int shim_mc(int minor)
{
    switch (minor) {
    case 13: return MC_1_13_2;
    case 14: return MC_1_14_4;
    case 15: return MC_1_15_2;
    case 16: return MC_1_16_5;
    case 17: return MC_1_17_1;
    default: return MC_1_12_2;
    }
}
int shim_swamp_hut(void) { return Swamp_Hut; }
int shim_monument(void) { return Monument; }

// BiomeManager.obfuscateSeed: the seed hash the 1.15+ voronoi zoom uses.
uint64_t shim_voronoi_sha(uint64_t seed) { return getVoronoiSHA(seed); }

// Re-seeds an existing generator (much cheaper than a new one per seed).
void shim_apply_seed(void *g, uint64_t seed) { applySeed((Generator *)g, DIM_OVERWORLD, seed); }
