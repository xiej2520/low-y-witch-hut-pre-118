"""Multi-hut spots from mixing 1.12 and 1.13+ chunks.

1.12.2 and 1.13+ put each region's hut attempt in different chunks, so around one region corner there can be up to
eight hut candidates: four regions, each with a 1.12 attempt and a 1.13 attempt. A world started in 1.12 and
continued in 1.13 can get huts from both. This lists every spot where 4 or more real huts fit inside one circle of
radius --limit (default 128, the witch spawning range), measured horizontally over every block of their footprints.

usage: quads.py <1.12 csv> <1.13 csv> [--limit 128] [--min 4] [--csv out.csv]
  1.12 csv: hut1122 --csv -a -n 0 output; 1.13 csv: hutworld --mc 1.13.2 -y 400 -n 0 output (both from one seed
  and radius). Prints one line per spot, nearest to 0,0 first:
    dist <from 0,0> | <AFK x> <AFK z> | r <radius> 1.12 y.. 1.13 y..
"""

import argparse
import csv
import math
import random
import sys
from itertools import combinations

import numpy as np


def circle(pts):
    """Smallest enclosing circle (Welzl, iterative): (cx, cz, r)."""

    def c2(a, b):
        cx, cz = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        return cx, cz, math.dist(a, (cx, cz))

    def c3(a, b, c):
        (ax, az), (bx, bz), (cx, cz) = a, b, c
        d = 2 * (ax * (bz - cz) + bx * (cz - az) + cx * (az - bz))
        if d == 0:
            return max((c2(p, q) for p, q in ((a, b), (a, c), (b, c))), key=lambda t: t[2])
        ux = ((ax * ax + az * az) * (bz - cz) + (bx * bx + bz * bz) * (cz - az) + (cx * cx + cz * cz) * (az - bz)) / d
        uz = ((ax * ax + az * az) * (cx - bx) + (bx * bx + bz * bz) * (ax - cx) + (cx * cx + cz * cz) * (bx - ax)) / d
        return ux, uz, math.dist(a, (ux, uz))

    def inside(c, p):
        return math.dist((c[0], c[1]), p) <= c[2] + 1e-9

    pts = pts[:]
    random.Random(0).shuffle(pts)
    c = (pts[0][0], pts[0][1], 0.0)
    for i, p in enumerate(pts):
        if inside(c, p):
            continue
        c = (p[0], p[1], 0.0)
        for j, q in enumerate(pts[:i]):
            if inside(c, q):
                continue
            c = c2(p, q)
            for r in pts[:j]:
                if not inside(c, r):
                    c = c3(p, q, r)
    return c


def footprint(h):
    """Corners of the hut's footprint (block edges)."""
    x, z, sx, sz = h["x"], h["z"], h["sx"], h["sz"]
    return [(x, z), (x + sx, z), (x, z + sz), (x + sx, z + sz)]


def load(path, release):
    huts = []
    with open(path) as f:
        for r in csv.DictReader(f):
            if release == "1.12":
                sx, sz = int(r["size_x"]), int(r["size_z"])
                extra = {"layers": int(r["layers"])}
            else:
                sx, sz = map(int, r["size"].split("x"))
                extra = {}
            huts.append(dict(x=int(r["x"]), z=int(r["z"]), sx=sx, sz=sz, y=int(r["y"]), v=release, **extra))
    return huts


def find(h112, h113, limit, least):
    """Spots with at least `least` huts within `limit`, one per distinct hut set."""
    every = h112 + h113
    i0 = min(h["x"] for h in every) >> 9
    j0 = min(h["z"] for h in every) >> 9
    ni = (max(h["x"] for h in every) >> 9) - i0 + 2
    nj = (max(h["z"] for h in every) >> 9) - j0 + 2
    grids = []
    for huts in (h112, h113):
        g = np.full((ni + 1, nj + 1), -1, dtype=np.int64)
        for k, h in enumerate(huts):
            g[(h["x"] >> 9) - i0 + 1, (h["z"] >> 9) - j0 + 1] = k
        cx = np.array([h["x"] + h["sx"] / 2 for h in huts] + [np.nan])
        cz = np.array([h["z"] + h["sz"] / 2 for h in huts] + [np.nan])
        grids.append((g, cx, cz, huts))

    # Prefilter per strip of region rows: corner (i, j) is kept if some candidate has least - 1 others within
    # 2 * limit (centre to centre), which every set inside one circle of radius limit needs.
    corners = []
    for a in range(1, ni + 1, 256):
        b = min(a + 256, ni + 1)
        xs, zs = [], []
        for g, cx, cz, _ in grids:
            for di in (-1, 0):
                for dj in (-1, 0):
                    k = g[a + di:b + di, 1 + dj:nj + 1 + dj]
                    xs.append(cx[k])
                    zs.append(cz[k])
        xs, zs = np.stack(xs), np.stack(zs)
        near = np.zeros(xs.shape, dtype=np.int8)
        for p in range(len(xs)):
            for q in range(p + 1, len(xs)):
                ok = (xs[p] - xs[q]) ** 2 + (zs[p] - zs[q]) ** 2 <= (2 * limit) ** 2
                near[p] += ok
                near[q] += ok
        corners += [(a + r, 1 + c) for r, c in np.argwhere(near.max(axis=0) >= least - 1)]

    spots, seen = [], set()
    for i, j in corners:
        cand = {}
        for g, _, _, huts in grids:
            for di in (-1, 0):
                for dj in (-1, 0):
                    k = g[i + di, j + dj]
                    if k >= 0:
                        h = huts[k]
                        if (h["x"], h["z"]) in cand:  # an attempt in both releases: one chunk, one hut
                            cand[(h["x"], h["z"])] = dict(cand[(h["x"], h["z"])], v="both")
                        else:
                            cand[(h["x"], h["z"])] = h
        cand = list(cand.values())
        best = None
        for n in range(len(cand), least - 1, -1):
            for sub in combinations(cand, n):
                cx, cz, r = circle([p for h in sub for p in footprint(h)])
                if r <= limit and (best is None or r < best[2]):
                    best = (cx, cz, r, sub)
            if best:
                break
        if best:
            key = frozenset((h["x"], h["z"]) for h in best[3])
            if key not in seen:
                seen.add(key)
                spots.append(best)
    return sorted(spots, key=lambda s: math.hypot(s[0], s[1]))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("h112")
    ap.add_argument("h113")
    ap.add_argument("--limit", type=float, default=128)
    ap.add_argument("--min", type=int, default=4, dest="least")
    ap.add_argument("--csv", help="also write every hut of every spot here")
    a = ap.parse_args()
    spots = find(load(a.h112, "1.12"), load(a.h113, "1.13"), a.limit, a.least)
    for cx, cz, r, huts in spots:
        ys = {v: " ".join(f"y{h['y']}" for h in huts if h["v"] in (v, "both")) for v in ("1.12", "1.13")}
        print(f"dist {math.hypot(cx, cz):8.0f} | {cx:8.0f} {cz:8.0f} | r {r:3.0f} 1.12 {ys['1.12']} 1.13 {ys['1.13']}")
    if a.csv:
        with open(a.csv, "w", newline="") as f:
            w = csv.writer(f)
            w.writerow(["afk_x", "afk_z", "radius", "release", "x", "z", "y", "size", "layers"])
            for cx, cz, r, huts in spots:
                for h in huts:
                    w.writerow([round(cx), round(cz), round(r, 1), h["v"], h["x"], h["z"], h["y"],
                                f"{h['sx']}x{h['sz']}", h.get("layers", "")])
    sizes = {}
    for s in spots:
        sizes[len(s[3])] = sizes.get(len(s[3]), 0) + 1
    print(f"{len(spots)} spots within radius {a.limit:g}: " +
          ", ".join(f"{n} with {k} huts" for k, n in sorted(sizes.items())), file=sys.stderr)


if __name__ == "__main__":
    main()
