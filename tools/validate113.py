#!/usr/bin/env python3
"""Check `hutworld` finds (1.13.2+) against a real server of that version.

Force-loads each hut's chunk (which generates it fully, neighbours included), saves, then reads the
swamp hut start from the region files and compares size and HPos. Also compares the chunk's
MOTION_BLOCKING_NO_LEAVES heightmap with the model's carved terrain (features like trees make some
columns differ; carving bugs show up as large, clustered differences).

1.13.2 has no /forceload: each hut gets the world spawn and a restart, so the spawn area generates
around it (as tools/validate.py does for 1.12.2).

usage: validate113.py --mc <version> <server jar> <workdir> <seed> <csv> [--reuse]
       <csv>: hutworld output (release,x,z,y,facing,size,...; only rows of this release are checked), or
       any CSV with x,z,y,size_x,size_z columns
       (runs $JAVA17 from `nix develop`, or java 8 on PATH for 1.13.2)
"""
import csv, os, shutil, socket, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from columns import nbt  # noqa: E402
import struct, zlib  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def run_server(jar, wd, commands, wait=None, java=None):
    p = subprocess.Popen([java or os.environ.get('JAVA17', 'java'), '-Xmx4G', '-jar', jar, 'nogui'], cwd=wd, stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    for line in p.stdout:
        if 'Done (' in line:
            break
    for c in commands:
        p.stdin.write(c + '\n')
        p.stdin.flush()
    # forceload generates asynchronously; give far-away chunks time to reach full status.
    time.sleep(20 + 4 * len(commands) if wait is None else wait)
    p.stdin.write('save-all flush\n')
    p.stdin.flush()
    for line in p.stdout:
        if 'Saved the game' in line:
            break
    p.stdin.write('stop\n')
    p.stdin.flush()
    p.wait()


def free_port():
    # Several validations may run at once; each server needs its own port.
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def read_chunk(world, cx, cz):
    path = os.path.join(world, 'region', f'r.{cx >> 5}.{cz >> 5}.mca')
    if not os.path.exists(path):
        return None
    with open(path, 'rb') as f:
        hdr = f.read(4096)
        off = struct.unpack('>I', hdr[4 * ((cx & 31) + (cz & 31) * 32):][:4])[0]
        if off == 0:
            return None
        f.seek((off >> 8) * 4096)
        ln, comp = struct.unpack('>IB', f.read(5))
        return nbt(zlib.decompress(f.read(ln - 1)))['Level']


def heightmap(longs, spanning):
    """9 bits per value. 1.16+: 7 values per long, no spanning; before: one bit string across the longs."""
    out = []
    if spanning:
        bits = 0
        for i, v in enumerate(longs):
            bits |= (v & ((1 << 64) - 1)) << (64 * i)
        return [(bits >> (9 * i)) & 511 for i in range(256)]
    for v in longs:
        v &= (1 << 64) - 1
        for i in range(7):
            if len(out) < 256:
                out.append((v >> (9 * i)) & 511)
    return out


def main():
    argv = sys.argv[1:]
    i = argv.index('--mc')
    version = argv[i + 1]
    del argv[i:i + 2]
    jar, wd, seed, csvpath = os.path.abspath(argv[0]), argv[1], argv[2], argv[3]
    huts = list(csv.DictReader(open(csvpath)))
    if huts and 'size' in huts[0]:  # hutworld output
        huts = [h for h in huts if h.get('release') == version]
        for h in huts:
            h['size_x'], h['size_z'] = h['size'].split('x')
    if not ('--reuse' in sys.argv and os.path.exists(os.path.join(wd, 'world'))):
        shutil.rmtree(wd, ignore_errors=True)
        os.makedirs(wd)
        open(os.path.join(wd, 'eula.txt'), 'w').write('eula=true\n')
        open(os.path.join(wd, 'server.properties'), 'w').write(
            f'level-seed={seed}\nonline-mode=false\nspawn-protection=0\nmax-tick-time=-1\nsync-chunk-writes=false\n'
            f'server-port={free_port()}\n')
        if version.startswith('1.13'):
            run_server(jar, wd, [], wait=2, java='java')
            for h in huts:
                run_server(jar, wd, [f"setworldspawn {int(h['x']) + 4} 64 {int(h['z']) + 4}"], wait=2, java='java')
            run_server(jar, wd, [], wait=5, java='java')  # the last hut's spawn area generates on this start
        else:
            cmds = [f"forceload add {h['x']} {h['z']}" for h in huts]
            run_server(jar, wd, cmds)
    world = os.path.join(wd, 'world')
    model = os.path.join(HERE, '..', 'target', 'release', 'terrain-dump-113')
    bad = 0
    for h in huts:
        x, z = int(h['x']), int(h['z'])
        lvl = read_chunk(world, x >> 4, z >> 4)
        if lvl is None or lvl.get('Status') not in ('full', 'postprocessed'):
            print(f"MISSING hut {x},{z}: chunk not fully generated ({None if lvl is None else lvl.get('Status')})")
            bad += 1
            continue
        starts = lvl.get('Structures', {}).get('Starts', {})
        hut = next((s for k, s in starts.items() if 'swamp' in k.lower() and s.get('id') != 'INVALID'), None)
        if not hut:
            print(f"FAIL hut {x},{z}: no swamp hut start in chunk (starts: {list(starts)})")
            bad += 1
            continue
        piece = hut['Children'][0]
        bb = piece['BB']
        got = (bb[3] - bb[0] + 1, bb[5] - bb[2] + 1, piece['HPos'])
        want = (int(h['size_x']), int(h['size_z']), int(h['y']))
        ok = got == want
        bad += not ok
        # heightmap vs model (carved), for context
        real = heightmap(lvl['Heightmaps']['MOTION_BLOCKING_NO_LEAVES'], version < '1.16')
        out = subprocess.run([model, version, 'carved', seed, str(x), str(z), '16', '16'], capture_output=True, text=True).stdout.split('\n')
        diffs = 0
        for line in out:
            if not line:
                continue
            bx, bz, top, _ = map(int, line.split())
            if real[(bz & 15) * 16 + (bx & 15)] != top + 1:
                diffs += 1
        print(f"{'ok  ' if ok else 'FAIL'} hut {x},{z}: predicted size {want[0]}x{want[1]} y {want[2]} "
              f"(terrain {h.get('y_terrain')}); game {got}; heightmap columns differing from model: {diffs}/256")
    print(f"{len(huts) - bad}/{len(huts)} match")
    sys.exit(1 if bad else 0)


main()
