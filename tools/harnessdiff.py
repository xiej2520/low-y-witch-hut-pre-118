#!/usr/bin/env python3
"""Diff the 1.13+ model against the real generator (tools/java-harness-<v> `chunks`) for one stage.

usage: harnessdiff.py <version> <seed> <noise|surface|carved> <cx0> <cz0> <w> <d> [--show]
Compares air / water / lava / solid for y 5..255 (bedrock is random and not modelled).
Needs `just harness <version>` first (compiled harness, Mojang-named jar and server jar in validate-work/)
and $JAVA17 (set by `nix develop`).
"""
import os, subprocess, sys
from collections import Counter

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
version, seed, stage = sys.argv[1], sys.argv[2], sys.argv[3]
cx0, cz0, w, d = map(int, sys.argv[4:8])
short = ''.join(version.split('.')[:2])  # 1.16.5 -> 116
todo = ''.join(f'{x} {z}\n' for z in range(cz0, cz0 + d) for x in range(cx0, cx0 + w))


def run(cmd, **kw):
    out = subprocess.run(cmd, input=todo, capture_output=True, text=True, check=True, **kw).stdout
    return {tuple(map(int, l.split(' ', 2)[:2])): l.split(' ', 2)[2] for l in out.splitlines() if l[:1] in '-0123456789'}


model = run([os.path.join(os.environ.get('MODEL_DIR', os.path.join(ROOT, 'target', 'release')), 'terrain-dump-113'), version, 'chunks', seed, stage])
cp = ':'.join(os.path.join(ROOT, p) for p in (f'validate-work/harness-{short}', f'validate-work/mojmap-{version}.jar',
                                              f'validate-work/server-{version}.jar'))
java = os.environ.get('JAVA17', 'java')
# The game writes logs/ into its working directory.
game = run([java, '-cp', cp, f'Harness{short}', 'chunks', seed, stage], cwd=os.path.join(ROOT, 'validate-work'))
total, kinds, bad = 0, Counter(), 0
for k, g in game.items():
    m = model[k].translate(str.maketrans('RSFP', 'XXXX'))
    diff = Counter((m[i], g[i]) for i in range(1280, 65536) if m[i] != g[i])
    total += 1
    if diff:
        bad += 1
        kinds.update(diff)
        if '--show' in sys.argv:
            ys = sorted({i >> 8 for i in range(1280, 65536) if m[i] != g[i]})
            print(f'chunk {k}: ' + ', '.join(f'model {a} game {b}: {n}' for (a, b), n in diff.most_common()) + f'  y {ys[0]}..{ys[-1]}')
print(f'{version} {stage}: {total} chunks, {total - bad} identical; '
      + ', '.join(f'model {a} game {b}: {n}' for (a, b), n in kinds.most_common()))
sys.exit(1 if bad else 0)
