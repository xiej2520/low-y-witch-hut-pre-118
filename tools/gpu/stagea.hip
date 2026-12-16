// GPU prefilter for hutseeds stage A: for random structure seeds, a lower bound on every hut attempt's carver
// bound (src/v113/carver.rs column_floor_bound, 1.13-1.16 or 1.17 carvers, every source as land). The CPU
// recomputes the exact bound for the attempts that pass (hutseeds --attempts); `just gpu-check` compares the
// two on every attempt.
//
// It follows the Rust code draw for draw (Java RNG, float angles, Mth.sin's table index), but to be fast on a
// GPU it computes a superset of the carved cells, so its bound is never above the exact one:
// - positions and radii in float relative to the hut chunk, not double; every ellipsoid grown by EPS blocks,
//   the cave floor and the tunnels' give-up test with margins (positions stay within about 260 blocks of the
//   chunk, so a step's rounding is below 3e-5, and a path has at most about 230 steps);
// - the table's sines from the hardware sine of the same angle (within about 1e-6);
// - only y LOW_Y..62 kept, a column carved down to LOW_Y counting as carved to the bottom.
// Each thread takes one attempt; it runs its own caves' tunnels one after another (no recursion) so that the
// threads of a wave mostly walk at the same time.
//
// usage: stagea <1.16|1.17> <start> <count> <radius> <target> <out> [--all] [--ms n]
//   <out>: `s48,x,z,,gpu bound,` per attempt whose GPU bound <= target (every attempt with --all);
//   stderr: progress, then `stage A: <count> structure seeds, <n> hut attempts, <k> with bound <= <target>`.
#include <hip/hip_runtime.h>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

typedef int64_t i64;
typedef uint64_t u64;

#define MULT 0x5DEECE66DULL
#define MASK ((1ULL << 48) - 1)
#define PI_F 3.14159265358979323846f
#define EPS 0.05f        // ellipsoid growth, blocks
#define REACH_EPS 16.0f  // can_reach margin (squared blocks)
#define BLOCK 32
// Only y LOW_Y..62 are kept (8 bits a column: little LDS, so many threads run at once, and walkers that can't
// reach that band stop early); a column carved all the way down to LOW_Y counts as carved to the bottom, which
// only lowers the bound. With 55, about 0.08% of attempts reach y 16 here (the exact bound keeps about 1 in 1.5
// million); the CPU rechecks them.
#define LOW_Y 55

struct JRand { u64 s; };
__device__ inline void jset(JRand *r, i64 seed) { r->s = ((u64)seed ^ MULT) & MASK; }
__device__ inline int jnext(JRand *r, int bits) {
    r->s = (r->s * MULT + 0xBULL) & MASK;
    return (int)(i64)(r->s >> (48 - bits));
}
__device__ inline int jint(JRand *r, int bound) {
    if ((bound & -bound) == bound) return (int)(((i64)bound * (i64)jnext(r, 31)) >> 31);
    for (;;) {
        int bits = jnext(r, 31);
        int val = bits % bound;
        if ((int)((unsigned)bits - (unsigned)val + (unsigned)(bound - 1)) >= 0) return val;
    }
}
__device__ inline i64 jlong(JRand *r) {
    i64 hi = (i64)jnext(r, 32);
    i64 lo = (i64)jnext(r, 32);
    return (i64)(((u64)hi << 32) + (u64)lo);
}
__device__ inline float jfloat(JRand *r) { return (float)jnext(r, 24) / (float)(1 << 24); }

// Mth.sin's table entry i is sin(i * 2 pi / 65536); the hardware sine of that angle is within about 1e-6 of it,
// far inside EPS over a path. The index is computed exactly as the game does.
#define TWO_PI_65536 9.5873799242852576e-5f
__device__ inline float msin(float f) { return __sinf((float)((int)(f * 10430.378f) & 65535) * TWO_PI_65536); }
__device__ inline float mcos(float f) { return __sinf((float)((int)(f * 10430.378f + 16384.0f) & 65535) * TWO_PI_65536); }

// Per thread: carved cells of the footprint, column x + z * 9, bit y (y <= 62), in LDS as mask[col][tid].
struct Ctx {
    unsigned char *mask;  // &lds[0][tid], stride BLOCK; bit y - LOW_Y for y LOW_Y..62
    int sx, sz;
    bool v17;
};
#define M(c, k) ((c)->mask[(k) * BLOCK])

// carveEllipsoid, grown by EPS, clipped to the footprint (local x < sx, z < sz, y <= 62). Positions are
// relative to the hut chunk's corner. kind 0: cave (floor), 1: canyon (widths).
__device__ void ellipsoid(Ctx *c, float d, float e, float f, float g0, float h0, int kind, float floorv,
                          const float *widths) {
    float g = g0 + EPS, h = h0 + EPS;
    float n = 16.0f + g * 2.0f;
    if (fabsf(d - 8.0f) > n || fabsf(f - 8.0f) > n) return;
    int q = max((int)floorf(d - g) - 1, 0);
    int r = min(min((int)floorf(d + g), 15), c->sx - 1);
    int s = max((int)floorf(e - h) - 1, LOW_Y - 1);  // the game's lower limit is 1; below LOW_Y nothing is kept
    int t = min((int)floorf(e + h) + 1, 62);
    int u = max((int)floorf(f - g) - 1, 0);
    int v = min(min((int)floorf(f + g), 15), c->sz - 1);
    if (q > r || u > v || s >= t) return;
    for (int w = q; w <= r; w++) {
        float y = ((float)w + 0.5f - d) / g;
        for (int z = u; z <= v; z++) {
            float ab = ((float)z + 0.5f - f) / g;
            float xz = y * y + ab * ab;
            if (xz >= 1.0f) continue;
            unsigned bits = 0;
            for (int ac = t; ac > s; ac--) {
                float ad = ((float)ac - 0.5f - e) / h;
                bool skip;
                if (kind == 0) skip = ad <= floorv || xz + ad * ad >= 1.0f;
                else skip = xz * widths[ac - 1] + ad * ad / 6.0f >= 1.0f;
                if (!skip) bits |= 1u << (ac - LOW_Y);
            }
            M(c, w + z * 9) |= bits;
        }
    }
}

// A walker moves at most one block a step (its step is a unit vector) and carves only cells whose centre is
// within `hr` of it horizontally and `vr` vertically. If the kept cells (local [0, sx] x [LOW_Y - 1, 62] x
// [0, sz]) are farther than the steps left, it carves nothing more that is kept, and nothing else uses its
// random numbers (its branches are thinner and start from its position): it can stop.
__device__ inline bool out_of_reach(const Ctx *c, float d, float e, float f, int steps_left, float hr, float vr) {
    float dx = fmaxf(fmaxf(-d, d - (float)c->sx), 0.0f), dz = fmaxf(fmaxf(-f, f - (float)c->sz), 0.0f);
    float dh = fmaxf(sqrtf(dx * dx + dz * dz) - hr - 0.5f, 0.0f);
    float dv = fmaxf(fmaxf((float)(LOW_Y - 1) - e, e - 62.0f) - vr - 0.5f, 0.0f);
    float m = (float)steps_left + 0.5f;
    return dh * dh + dv * dv > m * m;
}

// can_reach, giving up only when clearly out of reach (so never earlier than the game).
__device__ inline bool can_reach(float d, float e, int i, int j, float f) {
    float k = d - 8.0f, l = e - 8.0f, m = (float)(j - i), n = f + 2.0f + 16.0f;
    return k * k + l * l - m * m <= n * n + REACH_EPS;
}

// A cave tunnel to walk (`tunnel` arguments; branch: whether it may branch).
struct Tun { i64 seed; float d, e, f, i, j, k; int m, n; bool branch; };

// Walks one tunnel. When it branches, its two side tunnels go to `pend` (the game runs them right there, but
// they have their own random numbers and carving only sets bits, so later is the same) and it stops.
__device__ void walk(Ctx *c, const Tun &tj, Tun *pend, int *npend) {
    const float floorv = -0.7f - 0.01f;
    float d = tj.d, e = tj.e, f = tj.f, i = tj.i, j = tj.j, k = tj.k;
    int n = tj.n;
    JRand r; jset(&r, tj.seed);
    int p = jint(&r, n / 2) + n / 4;
    bool bl = jint(&r, 6) == 0;
    float q = 0.0f, rr = 0.0f;
    for (int s = tj.m; s < n; s++) {
        if (out_of_reach(c, d, e, f, n - s, 1.5f + i, 1.5f + i)) return;
        float t = 1.5f + msin(PI_F * (float)s / (float)n) * i;
        float v = mcos(k);
        d += mcos(j) * v;
        e += msin(k);
        f += msin(j) * v;
        k *= bl ? 0.92f : 0.7f;
        k += rr * 0.1f;
        j += q * 0.1f;
        rr *= 0.9f;
        q *= 0.75f;
        { float a = jfloat(&r), b = jfloat(&r), cc = jfloat(&r); rr += (a - b) * cc * 2.0f; }
        { float a = jfloat(&r), b = jfloat(&r), cc = jfloat(&r); q += (a - b) * cc * 4.0f; }
        if (tj.branch && s == p && i > 1.0f) {
            i64 s1 = jlong(&r);
            float t1 = jfloat(&r) * 0.5f + 0.5f;
            i64 s2 = jlong(&r);
            float t2 = jfloat(&r) * 0.5f + 0.5f;
            pend[(*npend)++] = Tun{s1, d, e, f, t1, j - PI_F / 2.0f, k / 3.0f, s, n, false};
            pend[(*npend)++] = Tun{s2, d, e, f, t2, j + PI_F / 2.0f, k / 3.0f, s, n, false};
            return;
        }
        if (jint(&r, 4) != 0) {
            if (!can_reach(d, f, s, n, i)) return;
            ellipsoid(c, d, e, f, t, t, 0, floorv, nullptr);
        }
    }
}

// All caves of the 17x17 sources: each thread draws its next tunnel (rooms are carved on the way), then all
// threads walk their tunnels together.
__device__ void caves(Ctx *c, int cx, int cz, const i64 *k0) {
    const float floorv = -0.7f - 0.01f;
    JRand r;
    int idx = 0, caves_left = 0, tuns_left = 0, npend = 0;
    float d = 0, e = 0, f = 0;
    Tun pend[2];
    for (;;) {
        Tun tj;
        bool have = false;
        while (!have) {
            if (npend > 0) { tj = pend[--npend]; have = true; break; }
            if (tuns_left > 0) {
                tuns_left--;
                float q = jfloat(&r) * (PI_F * 2.0f);
                float o = (jfloat(&r) - 0.5f) / 4.0f;
                float th;
                { float a = jfloat(&r), b = jfloat(&r); th = a * 2.0f + b; }
                if (jint(&r, 10) == 0) { float a = jfloat(&r), b = jfloat(&r); th *= a * b * 3.0f + 1.0f; }
                int s = 112 - jint(&r, 112 / 4);
                i64 seed = jlong(&r);
                tj = Tun{seed, d, e, f, th, q, o, 0, s, true};
                have = true;
                break;
            }
            if (caves_left > 0) {
                caves_left--;
                d = (float)((idx - 1) / 17 * 16 - 128 + jint(&r, 16));
                int kk = jint(&r, 120);
                e = (float)(jint(&r, kk + 8));
                f = (float)((idx - 1) % 17 * 16 - 128 + jint(&r, 16));
                tuns_left = 1;
                if (jint(&r, 4) == 0) {
                    float o = 1.0f + jfloat(&r) * 6.0f;
                    (void)jlong(&r);
                    float ri = 1.5f + msin(PI_F / 2.0f) * o;
                    ellipsoid(c, d + 1.0f, e, f, ri, ri * 0.5f, 0, floorv, nullptr);
                    tuns_left += jint(&r, 4);
                }
                continue;
            }
            // Next source starting a cave.
            bool hit = false;
            while (idx < 289 && !hit) {
                int j = idx / 17 - 8, k = idx % 17 - 8;
                jset(&r, (i64)(((u64)(i64)(cx + j) * (u64)k0[1]) ^ ((u64)(i64)(cz + k) * (u64)k0[2]) ^ (u64)k0[0]));
                hit = jfloat(&r) <= 0.14285715f;
                idx++;
            }
            if (!hit) break;
            int b1 = jint(&r, 15) + 1;
            int b2 = jint(&r, b1) + 1;
            caves_left = jint(&r, b2);
        }
        if (!have) break;
        walk(c, tj, pend, &npend);
    }
}

__device__ void canyon(Ctx *c, JRand *r, int lx, int lz) {
    const int i = 112;
    float d = (float)(lx * 16 + jint(r, 16));
    int kk = jint(r, 40);
    int j = jint(r, kk + 8) + 20;
    float e = (float)(lz * 16 + jint(r, 16));
    float yaw = jfloat(r) * (PI_F * 2.0f);
    float pitch = jfloat(r) * 0.25f + -0.125f;
    float th;
    { float a = jfloat(r), b = jfloat(r); th = 0.0f + a * 4.0f + b * 2.0f; }
    int l = c->v17 ? (int)((float)i * (jfloat(r) * 0.25f + 0.75f)) : i - jint(r, i / 4);
    i64 seed = jlong(r);

    JRand rr; jset(&rr, seed);
    float widths[62];
    float wf = 1.0f;
    for (int jj = 0; jj < 256; jj++) {
        if (jj == 0 || jint(&rr, 3) == 0) { float a = jfloat(&rr), b = jfloat(&rr); wf = 1.0f + a * b; }
        if (jj < 62) widths[jj] = wf * wf;
    }
    float dd = d, ee = (float)j, ff = e;
    float n = 0.0f, o = 0.0f;
    for (int p = 0; p < l; p++) {
        if (out_of_reach(c, dd, ee, ff, l - p, 1.5f + th, 3.0f * (1.5f + th))) return;
        float q = 1.5f + msin((float)p * PI_F / (float)l) * th;
        float rv = q * 3.0f;
        q *= jfloat(&rr) * 0.25f + 0.75f;
        rv *= jfloat(&rr) * 0.25f + 0.75f;  // iv is 1
        float s = mcos(pitch), t = msin(pitch);
        dd += mcos(yaw) * s;
        ee += t;
        ff += msin(yaw) * s;
        pitch *= 0.7f;
        pitch += o * 0.05f;
        yaw += n * 0.05f;
        o *= 0.8f;
        n *= 0.5f;
        { float a = jfloat(&rr), b = jfloat(&rr), cc = jfloat(&rr); o += (a - b) * cc * 2.0f; }
        { float a = jfloat(&rr), b = jfloat(&rr), cc = jfloat(&rr); n += (a - b) * cc * 4.0f; }
        if (jint(&rr, 4) != 0) {
            if (!can_reach(dd, ff, p, l, th)) return;
            ellipsoid(c, dd, ee, ff, q, rv, 1, 0.0f, widths);
        }
    }
}

struct Hit { i64 s48; int x, z, b; };

// One thread per (structure seed, region). Regions rmin..rmin+nr-1 in x and z.
__global__ void scan(i64 start, int nseeds, int rmin, int nr, int radius, int target, int v17, int all,
                     Hit *out, unsigned *count, unsigned cap, unsigned long long *tried) {
    __shared__ unsigned char lds[81 * BLOCK];
    long idx = (long)blockIdx.x * BLOCK + threadIdx.x;
    long per = (long)nr * nr;
    if (idx >= per * nseeds) return;
    i64 seed = (i64)(((u64)start + (u64)(idx / per)) & MASK);
    int rx = rmin + (int)(idx % per / nr), rz = rmin + (int)(idx % nr);
    // cubiomes getFeaturePos, 1.13+ swamp hut (salt 14357620, region 32, range 24).
    u64 s = (u64)seed + (u64)(i64)rx * 341873128712ULL + (u64)(i64)rz * 132897987541ULL + 14357620ULL;
    s = (s ^ MULT) & MASK;
    s = (s * MULT + 0xBULL) & MASK;
    int px = (int)(s >> 17) % 24;
    s = (s * MULT + 0xBULL) & MASK;
    int pz = (int)(s >> 17) % 24;
    int x = (rx * 32 + px) * 16, z = (rz * 32 + pz) * 16;
    if (abs(x) > radius || abs(z) > radius) return;
    atomicAdd(tried, 1ULL);
    int cx = x >> 4, cz = z >> 4;
    JRand r; jset(&r, seed);
    i64 a = jlong(&r), b = jlong(&r);
    jset(&r, (i64)(((u64)(i64)cx * (u64)a) ^ ((u64)(i64)cz * (u64)b) ^ (u64)seed));
    int facing = jint(&r, 4);
    Ctx c;
    c.mask = &lds[threadIdx.x];
    c.sx = (facing == 0 || facing == 2) ? 7 : 9;
    c.sz = (facing == 0 || facing == 2) ? 9 : 7;
    c.v17 = v17;
    for (int k = 0; k < 81; k++) M(&c, k) = 0;
    i64 consts[2][3];
    for (int m = 0; m < 2; m++) {
        i64 sm = (i64)((u64)seed + (u64)m);
        jset(&r, sm);
        consts[m][0] = sm;
        consts[m][1] = jlong(&r);
        consts[m][2] = jlong(&r);
    }
    // Each thread jumps to its own next source starting a cave (then canyon), so the threads of a wave run
    // their caves side by side instead of waiting at every source where any one of them has one.
    caves(&c, cx, cz, consts[0]);
    // Canyons: each thread jumps to its own next source starting one.
    int src = 0;
    for (;;) {
        bool hit = false;
        while (src < 289 && !hit) {
            int j = src / 17 - 8, k = src % 17 - 8;
            jset(&r, (i64)(((u64)(i64)(cx + j) * (u64)consts[1][1]) ^ ((u64)(i64)(cz + k) * (u64)consts[1][2]) ^
                           (u64)consts[1][0]));
            hit = jfloat(&r) <= 0.02f;
            src++;
        }
        if (!hit) break;
        canyon(&c, &r, (src - 1) / 17 - 8, (src - 1) % 17 - 8);
    }
    int sum = 0;
    for (int zz = 0; zz < c.sz; zz++)
        for (int xx = 0; xx < c.sx; xx++) {
            unsigned col = M(&c, xx + zz * 9);
            int y = 62;
            while (y >= LOW_Y && ((col >> (y - LOW_Y)) & 1)) y--;
            if (y < LOW_Y) y = 0;  // carved down to LOW_Y: counted as carved to the bottom
            sum += y + 1;
        }
    int bound = sum / (c.sx * c.sz);
    if (all || bound <= target) {
        unsigned k = atomicAdd(count, 1u);
        if (k < cap) out[k] = Hit{seed, x, z, bound};
    }
}

#define CHECK(e) do { hipError_t err = (e); if (err != hipSuccess) { fprintf(stderr, "%s: %s\n", #e, hipGetErrorString(err)); exit(1); } } while (0)

int main(int argc, char **argv) {
    if (argc < 7) {
        fprintf(stderr, "usage: stagea <1.16|1.17> <start> <count> <radius> <target> <out> [--all] [--ms n]\n");
        return 2;
    }
    int v17 = !strcmp(argv[1], "1.17");
    i64 start = strtoll(argv[2], nullptr, 10) & (i64)MASK, count = strtoll(argv[3], nullptr, 10);
    int radius = atoi(argv[4]), target = atoi(argv[5]);
    int all = 0;
    double max_ms = 50;  // target time per launch (keeps the desktop responsive)
    for (int i = 7; i < argc; i++) {
        if (!strcmp(argv[i], "--all")) all = 1;
        else if (!strcmp(argv[i], "--ms") && i + 1 < argc) max_ms = atof(argv[++i]);
    }
    FILE *out = fopen(argv[6], "w");
    if (!out) { perror(argv[6]); return 1; }

    int rmin = (int)((-(i64)radius) >> 9), rmax = radius >> 9;  // div_euclid by 512
    int nr = rmax - rmin + 1;
    CHECK(hipSetDeviceFlags(hipDeviceScheduleBlockingSync));  // sleep while waiting, leave the CPU to others
    Hit *dout; unsigned *dcount; unsigned long long *dtried;
    const unsigned cap = 1u << 20;
    CHECK(hipMalloc(&dout, sizeof(Hit) * cap));
    CHECK(hipMalloc(&dcount, 4));
    CHECK(hipMalloc(&dtried, 8));
    CHECK(hipMemset(dtried, 0, 8));
    std::vector<Hit> host(cap);

    auto t0 = std::chrono::steady_clock::now(), last = t0;
    i64 done = 0, kept = 0;
    int batch = 1;  // structure seeds per launch, adapted to max_ms
    while (done < count) {
        int n = (int)std::min<i64>(batch, count - done);
        CHECK(hipMemset(dcount, 0, 4));
        long threads = (long)n * nr * nr;
        auto a = std::chrono::steady_clock::now();
        hipLaunchKernelGGL(scan, dim3((unsigned)((threads + BLOCK - 1) / BLOCK)), dim3(BLOCK), 0, 0,
                           (i64)((u64)start + (u64)done), n, rmin, nr, radius, target, v17, all, dout, dcount,
                           cap, dtried);
        CHECK(hipGetLastError());
        unsigned cnt;
        CHECK(hipMemcpy(&cnt, dcount, 4, hipMemcpyDeviceToHost));  // waits for the launch
        double ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - a).count();
        if (cnt > cap) { fprintf(stderr, "too many hits (%u); lower --ms\n", cnt); return 1; }
        CHECK(hipMemcpy(host.data(), dout, sizeof(Hit) * cnt, hipMemcpyDeviceToHost));
        for (unsigned k = 0; k < cnt; k++)
            fprintf(out, "%lld,%d,%d,,%d,\n", (long long)host[k].s48, host[k].x, host[k].z, host[k].b);
        kept += cnt;
        done += n;
        if (ms > max_ms * 1.5 && batch > 1) batch = std::max(1, batch / 2);
        else if (ms < max_ms / 2) batch = std::min(batch * 2, 1 << 16);
        auto now = std::chrono::steady_clock::now();
        if (std::chrono::duration<double>(now - last).count() >= 10) {
            last = now;
            double secs = std::chrono::duration<double>(now - t0).count();
            fprintf(stderr, "stage A (GPU): %.1f%% of structure seeds, %.0f ms per launch, ~%.0fs left\n",
                    100.0 * done / count, ms, secs * (count - done) / done);
        }
    }
    fclose(out);
    unsigned long long tried;
    CHECK(hipMemcpy(&tried, dtried, 8, hipMemcpyDeviceToHost));
    double secs = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
    fprintf(stderr, "stage A: %lld structure seeds, %llu hut attempts, %lld with bound <= %d (%.1fs, GPU)\n",
            (long long)count, tried, (long long)kept, target, secs);
    return 0;
}
