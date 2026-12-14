#!/usr/bin/env python3
"""Print the block column tops of a 1.12 world around a block position (for debugging heights).

usage: columns.py <world dir> <x> <z> [w] [d]
Shows the highest block that blocks movement (what getTopSolidOrLiquidBlock stops on, minus leaves),
ignoring the hut's own blocks above y 64 is up to the reader.
"""
import os, struct, sys, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import io, gzip

NOT_SOLID = {0, 6, 8, 9, 10, 11, 18, 161, 31, 32, 37, 38, 39, 40, 50, 51, 55, 59, 63, 65, 66, 68, 69, 70, 72, 75, 76, 77,
             78, 83, 104, 105, 106, 111, 115, 131, 132, 141, 142, 143, 147, 148, 171, 175, 207}


def nbt(buf):
    data = io.BytesIO(buf)
    rd = lambda f: struct.unpack('>' + f, data.read(struct.calcsize('>' + f)))[0]
    st = lambda: data.read(rd('H')).decode('utf-8', 'replace')

    def pl(t):
        if t == 1: return rd('b')
        if t == 2: return rd('h')
        if t == 3: return rd('i')
        if t == 4: return rd('q')
        if t == 5: return rd('f')
        if t == 6: return rd('d')
        if t == 7: return data.read(rd('i'))
        if t == 8: return st()
        if t == 9:
            et = rd('b'); n = rd('i'); return [pl(et) for _ in range(n)]
        if t == 10:
            o = {}
            while True:
                et = rd('b')
                if et == 0: return o
                k = st(); o[k] = pl(et)
        if t == 11:
            n = rd('i'); return [rd('i') for _ in range(n)]
        if t == 12:
            n = rd('i'); return [rd('q') for _ in range(n)]
    t = rd('b'); st(); return pl(t)


_cache = {}


def chunk(world, cx, cz):
    if (cx, cz) in _cache: return _cache[(cx, cz)]
    path = os.path.join(world, 'region', f'r.{cx >> 5}.{cz >> 5}.mca')
    with open(path, 'rb') as f:
        hdr = f.read(4096)
        off = struct.unpack('>I', hdr[4 * ((cx & 31) + (cz & 31) * 32):][:4])[0]
        if off == 0: return None
        f.seek((off >> 8) * 4096)
        ln, comp = struct.unpack('>IB', f.read(5))
        lvl = nbt(zlib.decompress(f.read(ln - 1)))['Level']
    secs = {s['Y']: s['Blocks'] for s in lvl['Sections']}
    _cache[(cx, cz)] = (secs, lvl.get('TerrainPopulated'))
    return _cache[(cx, cz)]


def block(world, x, y, z):
    c = chunk(world, x >> 4, z >> 4)
    if c is None: return None
    b = c[0].get(y >> 4)
    return 0 if b is None else b[(y & 15) * 256 + (z & 15) * 16 + (x & 15)]


def top(world, x, z, below=256):
    for y in range(below - 1, -1, -1):
        b = block(world, x, y, z)
        if b is None: return None
        if b not in NOT_SOLID: return y, b
    return -1, 0


if __name__ == '__main__':
    world, x, z = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    w = int(sys.argv[4]) if len(sys.argv) > 4 else 9
    d = int(sys.argv[5]) if len(sys.argv) > 5 else 9
    print('rows z, cols x; value = top solid y (block id)')
    for zz in range(z, z + d):
        print(zz, ' '.join(f'{top(world, xx, zz)[0]:3d}({top(world, xx, zz)[1]:3d})' for xx in range(x, x + w)))
