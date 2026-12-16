#!/usr/bin/env python3
"""usage: compare.py <gpu list> <cpu list> -- both `s48,x,z,,bound,` for the same attempts (stagea --all,
hutseeds --bound-only -y 1000). Fails if any GPU bound is above the exact one or an attempt is missing."""
import sys


def load(path):
    out = {}
    for line in open(path):
        f = line.strip().split(',')
        if len(f) >= 5 and f[0].lstrip('-').isdigit():
            out[(int(f[0]), int(f[1]), int(f[2]))] = int(f[4])
    return out


gpu, cpu = load(sys.argv[1]), load(sys.argv[2])
above = sum(1 for k, b in cpu.items() if k in gpu and gpu[k] > b)
missing = len(cpu.keys() - gpu.keys()) + len(gpu.keys() - cpu.keys())
equal = sum(1 for k, b in cpu.items() if gpu.get(k) == b)
print(f'{len(cpu)} attempts: GPU bound above the exact one: {above}, missing: {missing}, '
      f'equal: {100 * equal / max(len(cpu), 1):.2f}%')
sys.exit(1 if above or missing or not cpu else 0)
