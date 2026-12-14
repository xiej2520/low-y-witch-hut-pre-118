// Thin C layer over cubiomes so the Rust side never needs the Generator layout.
#include <stdlib.h>
#include <string.h>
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

// Whether any 1:4 cell in the w x w square from (x, z) is the given land biome, read from the river-mix
// layer. For land biomes it equals the final 1:4 biome (1.13+'s ocean mix only changes ocean cells) and it
// skips the ocean-temperature layers, which are most of the cost.
int shim_any_land_4(const void *g, int x, int z, int w, int id)
{
    const Generator *gen = (const Generator *)g;
    const Layer *l = &gen->ls.layers[L_RIVER_MIX_4];
    int *buf = (int *)malloc(sizeof(int) * getMinLayerCacheSize(l, w, w));
    if (!buf) return 1;
    int err = genArea(l, buf, x, z, w, w), any = err != 0;
    for (int i = 0; !err && i < w * w; i++) any |= buf[i] == id;
    free(buf);
    return any;
}

// ---------------------------------------------------------------------------------------------------------
// Fast swamp gate for whole-world scans (1.13+). The 1:64 layer feeding the biome branch (L_SUNFLOWER_64) is
// generated in bulk once per strip of regions; per hut, only cubiomes' own layers from there down to
// L_SMOOTH_4 run, on copies whose top parent reads the strip. Same code and seeds, so the output equals
// cubiomes' L_SMOOTH_4. Swamp there is a superset of final swamp: the river and ocean-temperature branches
// mixed in afterwards only ever replace swamp.

typedef struct { int *buf; int x0, z0, w, h, cap; } Strip;

static int mapStrip(const Layer *l, int *out, int x, int z, int w, int h)
{
    const Strip *s = (const Strip *)l->data;
    if (x < s->x0 || z < s->z0 || x + w > s->x0 + s->w || z + h > s->z0 + s->h)
        return 1;
    for (int j = 0; j < h; j++)
        memcpy(out + j * w, s->buf + (int64_t)(z + j - s->z0) * s->w + (x - s->x0), sizeof(int) * w);
    return 0;
}

typedef struct {
    Layer chain[16];   // copies from L_SMOOTH_4 up to the layer below L_SUNFLOWER_64; chain[0] = smooth
    Layer top;         // stands in for L_SUNFLOWER_64
    Strip strip;
    const Layer *src64;
    int *tmp;
    size_t tmpcap;
} FastGate;

void *shim_fg_new(const void *g)
{
    const Generator *gen = (const Generator *)g;
    FastGate *fg = (FastGate *)calloc(1, sizeof(FastGate));
    if (!fg) return NULL;
    const Layer *src64 = &gen->ls.layers[L_SUNFLOWER_64];
    const Layer *l = &gen->ls.layers[L_SMOOTH_4];
    int n = 0;
    while (l && l != src64 && n < 16) { fg->chain[n++] = *l; l = l->p; }
    if (l != src64) { free(fg); return NULL; }
    for (int i = 0; i + 1 < n; i++) fg->chain[i].p = &fg->chain[i + 1];
    fg->top = *src64;
    fg->top.getMap = mapStrip;
    fg->top.data = &fg->strip;
    fg->top.p = fg->top.p2 = NULL;
    fg->top.zoom = 1;
    fg->top.edge = 0;
    fg->chain[n - 1].p = &fg->top;
    fg->src64 = src64;
    return fg;
}

void shim_fg_free(void *p)
{
    FastGate *fg = (FastGate *)p;
    if (!fg) return;
    free(fg->strip.buf);
    free(fg->tmp);
    free(fg);
}

// Generates L_SUNFLOWER_64 for (x0, z0, w, h) at 1:64 into the gate's strip; returns its buffer (w*h, z-major).
const int *shim_fg_load(void *p, int x0, int z0, int w, int h)
{
    FastGate *fg = (FastGate *)p;
    size_t need = getMinLayerCacheSize(fg->src64, w, h);
    if ((size_t)fg->strip.cap < need) {
        free(fg->strip.buf);
        fg->strip.buf = (int *)malloc(sizeof(int) * need);
        fg->strip.cap = (int)need;
    }
    if (genArea(fg->src64, fg->strip.buf, x0, z0, w, h)) return NULL;
    fg->strip.x0 = x0; fg->strip.z0 = z0; fg->strip.w = w; fg->strip.h = h;
    return fg->strip.buf;
}

// Whether any L_SMOOTH_4 cell in the n x n square from (qx, qz) is `id`; -1 if the strip doesn't cover it.
int shim_fg_any(void *p, int qx, int qz, int n, int id)
{
    FastGate *fg = (FastGate *)p;
    size_t need = getMinLayerCacheSize(&fg->chain[0], n, n);
    if (fg->tmpcap < need) { free(fg->tmp); fg->tmp = (int *)malloc(sizeof(int) * need); fg->tmpcap = need; }
    if (genArea(&fg->chain[0], fg->tmp, qx, qz, n, n)) return -1;
    for (int i = 0; i < n * n; i++)
        if (fg->tmp[i] == id) return 1;
    return 0;
}

// The n x n L_SMOOTH_4 cells from (qx, qz): through the gate (fg != NULL) or the full stack (for tests).
int shim_smooth4_window(const void *g, void *fg, int qx, int qz, int n, int *out)
{
    if (fg) {
        FastGate *f = (FastGate *)fg;
        size_t need = getMinLayerCacheSize(&f->chain[0], n, n);
        int *buf = (int *)malloc(sizeof(int) * need);
        int err = genArea(&f->chain[0], buf, qx, qz, n, n);
        if (!err) memcpy(out, buf, sizeof(int) * n * n);
        free(buf);
        return err;
    }
    const Layer *l = &((const Generator *)g)->ls.layers[L_SMOOTH_4];
    int *buf = (int *)malloc(sizeof(int) * getMinLayerCacheSize(l, n, n));
    int err = genArea(l, buf, qx, qz, n, n);
    if (!err) memcpy(out, buf, sizeof(int) * n * n);
    free(buf);
    return err;
}

// ---------------------------------------------------------------------------------------------------------
// Cached layer stack (1.13+): a copy of the generator's whole layer stack whose L_DEEP_OCEAN_256 reads a
// strip generated in bulk by the real stack. Everything above it (continents, climate) is the expensive part,
// and both the biome branch (L_BIOME_256) and the river and hills noise (L_RIVER_INIT_256) read it; every
// layer below is cheap, and the copies run cubiomes' own code with the same seeds, so any query on the copy
// equals the real stack wherever the strip covers it (else the query fails).

typedef struct {
    LayerStack ls;       // copy; parents point into this copy
    Strip strip;         // L_DEEP_OCEAN_256 output
    const Layer *src256; // the real L_DEEP_OCEAN_256
    int *biomes;         // L_BIOME_256 over the strip
    size_t biomecap;
    int *tmp;
    size_t tmpcap;
} CachedStack;

void *shim_cs_new(const void *g)
{
    const Generator *gen = (const Generator *)g;
    CachedStack *cs = (CachedStack *)calloc(1, sizeof(CachedStack));
    if (!cs) return NULL;
    cs->ls = gen->ls;
    const Layer *base = gen->ls.layers;
    for (int i = 0; i < L_NUM; i++) {
        Layer *l = &cs->ls.layers[i];
        if (l->p >= base && l->p < base + L_NUM) l->p = cs->ls.layers + (l->p - base);
        if (l->p2 >= base && l->p2 < base + L_NUM) l->p2 = cs->ls.layers + (l->p2 - base);
    }
    Layer *b = &cs->ls.layers[L_DEEP_OCEAN_256];
    b->getMap = mapStrip;
    b->data = &cs->strip;
    b->p = b->p2 = NULL;
    b->zoom = 1;
    b->edge = 0;
    cs->src256 = &gen->ls.layers[L_DEEP_OCEAN_256];
    return cs;
}

void shim_cs_free(void *p)
{
    CachedStack *cs = (CachedStack *)p;
    if (!cs) return;
    free(cs->strip.buf);
    free(cs->tmp);
    free(cs->biomes);
    free(cs);
}

// Generates the real L_DEEP_OCEAN_256 for (x0, z0, w, h) (1:256 cells) into the cache; returns L_BIOME_256
// over the same cells (z-major), or NULL.
const int *shim_cs_load(void *p, int x0, int z0, int w, int h)
{
    CachedStack *cs = (CachedStack *)p;
    size_t need = getMinLayerCacheSize(cs->src256, w, h);
    if ((size_t)cs->strip.cap < need) {
        free(cs->strip.buf);
        cs->strip.buf = (int *)malloc(sizeof(int) * need);
        cs->strip.cap = (int)need;
    }
    if (genArea(cs->src256, cs->strip.buf, x0, z0, w, h)) return NULL;
    cs->strip.x0 = x0; cs->strip.z0 = z0; cs->strip.w = w; cs->strip.h = h;
    const Layer *bl = &cs->ls.layers[L_BIOME_256];
    size_t bneed = getMinLayerCacheSize(bl, w, h);
    if (cs->biomecap < bneed) { free(cs->biomes); cs->biomes = (int *)malloc(sizeof(int) * bneed); cs->biomecap = bneed; }
    if (genArea(bl, cs->biomes, x0, z0, w, h)) return NULL;
    return cs->biomes;
}

// Copies the cells another cache loaded (same seed; the 1:256 layers are the same in every 1.13+ release);
// returns L_BIOME_256 as shim_cs_load does, or NULL.
const int *shim_cs_load_from(void *p, const void *q)
{
    CachedStack *cs = (CachedStack *)p;
    const CachedStack *src = (const CachedStack *)q;
    size_t n = (size_t)src->strip.w * src->strip.h;
    if ((size_t)cs->strip.cap < n) {
        free(cs->strip.buf);
        cs->strip.buf = (int *)malloc(sizeof(int) * n);
        cs->strip.cap = (int)n;
    }
    if (cs->biomecap < n) { free(cs->biomes); cs->biomes = (int *)malloc(sizeof(int) * n); cs->biomecap = n; }
    if (!cs->strip.buf || !cs->biomes) return NULL;
    memcpy(cs->strip.buf, src->strip.buf, sizeof(int) * n);
    memcpy(cs->biomes, src->biomes, sizeof(int) * n);
    cs->strip.x0 = src->strip.x0; cs->strip.z0 = src->strip.z0; cs->strip.w = src->strip.w; cs->strip.h = src->strip.h;
    return cs->biomes;
}

const int *shim_cs_strip(const void *p) { return ((const CachedStack *)p)->strip.buf; }

// Layer ids the Rust side asks for.
int shim_layer_id(int which)
{
    switch (which) {
    case 0: return L_SMOOTH_4;
    case 1: return L_OCEAN_MIX_4;
    case 2: return L_VORONOI_1;
    case 3: return L_SUNFLOWER_64;
    case 4: return L_ZOOM_64;
    case 5: return L_RIVER_MIX_4;
    default: return -1;
    }
}

// Cells (x, z, w, h) of layer `id` of the copy (or of the real stack if real != NULL, for tests) into out;
// nonzero if the cache doesn't cover them.
int shim_cs_area(void *p, const void *real, int id, int x, int z, int w, int h, int *out)
{
    CachedStack *cs = (CachedStack *)p;
    const Layer *l = real ? &((const Generator *)real)->ls.layers[id] : &cs->ls.layers[id];
    size_t need = getMinLayerCacheSize(l, w, h);
    if (cs->tmpcap < need) { free(cs->tmp); cs->tmp = (int *)malloc(sizeof(int) * need); cs->tmpcap = need; }
    if (genArea(l, cs->tmp, x, z, w, h)) return 1;
    memcpy(out, cs->tmp, sizeof(int) * w * h);
    return 0;
}
