#!/bin/sh
# usage: just/gpu-check.sh <version> [structure seeds] -- target/gpu/stagea's bound against the exact one on every
# hut attempt of random structure seeds (fails if the GPU's is ever higher).
set -e
v=$1; n=${2:-3000}
gv=1.16; [ "$v" = 1.17.1 ] && gv=1.17
start=$(python3 -c 'import random; print(random.SystemRandom().randrange(1 << 48))')
d=out/gpu-check; mkdir -p $d
echo "$v, $n structure seeds from $start"
target/gpu/stagea $gv "$start" "$n" 10000 1000 $d/gpu.csv --all 2>&1 | tail -1
./target/release/hutseeds --mc "$v" --start "$start" --count "$n" -y 1000 --bound-only > $d/cpu.csv 2>/dev/null
python3 tools/gpu/compare.py $d/gpu.csv $d/cpu.csv
