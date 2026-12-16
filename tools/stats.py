#!/usr/bin/env python3
"""How common are low huts per world? Reads hutseeds runs (CSV on stdout, log on stderr) and prints, for each y,
the expected number of huts at or below y in one world and the chance that a world has at least one.

usage: stats.py <run.csv> [<run.csv> ...]   (each with its log next to it: <run>.log)

A world has about 13.73 billion hut attempts (hutworld's count for |x|,|z| < 30M). hutseeds tries attempts for
random structure seeds; each attempt stands for 65536 worlds (the upper 16 bits), so the expected count at <= y
per world is hits / (attempts tried * 65536) * 13.73e9. The hits come in clumps (one cave layout gives a hut in
many of its 65536 worlds), so the ranges come from resampling whole layouts (Poisson bootstrap), not from the
number of hits. The chance of at least one is 1 - exp(-expected) (huts in one world are nearly independent).
"""
import collections
import csv
import math
import random
import re
import sys

ATTEMPTS_PER_WORLD = 13_732_949_000
S48 = (1 << 48) - 1


def load(paths):
    tried, target, layouts = 0, 1000, collections.defaultdict(collections.Counter)
    for path in paths:
        log = re.sub(r'\.csv$', '', path) + '.log'
        m = re.search(r'stage A: \d+ structure seeds, (\d+) hut attempts, \d+ with bound <= (-?\d+)', open(log).read())
        if not m:
            sys.exit(f'{log}: no stage A summary (run not finished?)')
        tried += int(m.group(1))
        target = min(target, int(m.group(2)))
        for r in csv.DictReader(open(path)):
            layouts[(int(r['seed']) & S48, int(r['x']), int(r['z']))][int(r['y'])] += 1
    # Runs with a higher target found more: count only what every run looked for.
    for c in layouts.values():
        for y in [y for y in c if y > target]:
            del c[y]
    return tried, {k: c for k, c in layouts.items() if c}


def main():
    paths = sys.argv[1:]
    if not paths:
        sys.exit(__doc__)
    tried, layouts = load(paths)
    scale = ATTEMPTS_PER_WORLD / (tried * 65536)
    if not layouts:
        print(f'{tried:,} hut attempts tried, no huts found')
        return
    ys = range(min(min(c) for c in layouts.values()), max(max(c) for c in layouts.values()) + 1)
    keys = list(layouts)
    at_or_below = {k: [sum(v for y, v in layouts[k].items() if y <= t) for t in ys] for k in keys}
    est = [sum(at_or_below[k][i] for k in keys) * scale for i in range(len(ys))]
    rng = random.Random(1)
    boots = []
    for _ in range(2000):
        tot = [0] * len(ys)
        for k in keys:
            w = poisson1(rng)
            if w:
                for i, v in enumerate(at_or_below[k]):
                    tot[i] += w * v
        boots.append([t * scale for t in tot])
    p = lambda lam: 100 * (1 - math.exp(-lam))
    print(f'{tried:,} hut attempts tried ({tried / ATTEMPTS_PER_WORLD:.2f} worlds of layouts), '
          f'{len(keys)} layouts with a hut found')
    print('y   huts per world at <= y (90% range)   chance of one at <= y (90% range)   layouts')
    for i, y in enumerate(ys):
        b = sorted(x[i] for x in boots)
        lo, hi = b[len(b) // 20], b[len(b) - 1 - len(b) // 20]
        n = sum(1 for k in keys if at_or_below[k][i])
        print(f'{y:<3} {est[i]:8.3f} ({lo:.3f}-{hi:.3f}){"":10} {p(est[i]):5.1f}% ({p(lo):.1f}-{p(hi):.1f}%){"":12} {n}')


def poisson1(rng):
    k, t = 0, rng.random()
    while t > math.exp(-1):
        k += 1
        t *= rng.random()
    return k


main()
