#!/usr/bin/env python3
"""Check hutfinder against a real 1.12.2 server.

For each hut, sets the world spawn on it and restarts the server so the spawn area generates
around it (chunks load x-major, so chunk (cx-1, cz-1) populates the hut first, the same case as
hutfinder's `y`). Then reads data/Temple.dat and compares position, size and HPos.

usage: validate.py <server.jar> <workdir> <seed> [radius]   (needs java 8 on PATH; run `nix develop`)
"""
import csv, gzip, io, os, shutil, struct, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))


def read_nbt(path):
    data = io.BytesIO(gzip.open(path).read())

    def rd(fmt):
        return struct.unpack('>' + fmt, data.read(struct.calcsize('>' + fmt)))[0]

    def string():
        return data.read(rd('H')).decode('utf-8')

    def payload(t):
        if t == 1: return rd('b')
        if t == 2: return rd('h')
        if t == 3: return rd('i')
        if t == 4: return rd('q')
        if t == 5: return rd('f')
        if t == 6: return rd('d')
        if t == 7: return data.read(rd('i'))
        if t == 8: return string()
        if t == 9:
            et, n = rd('b'), rd('i')
            return [payload(et) for _ in range(n)]
        if t == 10:
            out = {}
            while True:
                et = rd('b')
                if et == 0: return out
                name = string()
                out[name] = payload(et)
        if t == 11: return [rd('i') for _ in range(rd('i'))]
        if t == 12: return [rd('q') for _ in range(rd('i'))]
        raise ValueError(t)

    t = rd('b'); string()
    return payload(t)


def run_server(jar, wd, commands):
    p = subprocess.Popen(['java', '-Xmx2G', '-jar', jar, 'nogui'], cwd=wd, stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    for line in p.stdout:
        if 'Done (' in line:
            break
    for c in commands + ['stop']:
        p.stdin.write(c + '\n')
        p.stdin.flush()
    p.wait()


def main():
    jar, wd, seed = os.path.abspath(sys.argv[1]), sys.argv[2], sys.argv[3]
    radius = sys.argv[4] if len(sys.argv) > 4 and sys.argv[4] != '--reuse' else '3000'
    out = subprocess.run([os.path.join(HERE, '..', 'target', 'release', 'hutfinder'), seed, '-r', radius, '-a', '--csv'],
                         check=True, capture_output=True, text=True).stdout
    huts = list(csv.DictReader(io.StringIO(out)))
    if os.path.exists(os.path.join(wd, 'world', 'data', 'Temple.dat')) and '--reuse' in sys.argv:
        return compare(huts, wd, radius)
    shutil.rmtree(wd, ignore_errors=True)
    os.makedirs(wd)
    open(os.path.join(wd, 'eula.txt'), 'w').write('eula=true\n')
    open(os.path.join(wd, 'server.properties'), 'w').write(
        f'level-seed={seed}\nonline-mode=false\nspawn-protection=0\nmax-tick-time=-1\n')
    run_server(jar, wd, [])
    for h in huts:
        print(f"generating around hut {h['x']},{h['z']}", flush=True)
        run_server(jar, wd, [f"setworldspawn {int(h['x']) + 4} 64 {int(h['z']) + 4}"])
    run_server(jar, wd, [])  # the spawn area of the last hut loads on this start
    compare(huts, wd, radius)


def compare(huts, wd, radius):

    starts = read_nbt(os.path.join(wd, 'world', 'data', 'Temple.dat'))['data']['Features']
    real = {}
    for s in starts.values():
        for piece in s.get('Children', []):
            if piece.get('id') == 'TeSH':
                bb = piece['BB']
                real[(bb[0], bb[2])] = (bb[3] - bb[0] + 1, bb[5] - bb[2] + 1, piece['HPos'], bb[1])
    bad = 0
    for h in huts:
        key = (int(h['x']), int(h['z']))
        want = (int(h['size_x']), int(h['size_z']), int(h['y']))
        got = real.get(key)
        ok = got is not None and got[:3] == want
        bad += not ok
        print(f"{'ok  ' if ok else 'FAIL'} hut {key}: predicted size {want[0]}x{want[1]} y {want[2]}; game {got}")
    predicted = {(int(h['x']), int(h['z'])) for h in huts}
    r = int(radius)
    extra = [k for k in real if k not in predicted and abs(k[0]) <= r and abs(k[1]) <= r]
    print(f"{len(huts) - bad}/{len(huts)} match; huts in Temple.dat that hutfinder missed: {extra}")
    sys.exit(1 if bad or extra else 0)


main()
