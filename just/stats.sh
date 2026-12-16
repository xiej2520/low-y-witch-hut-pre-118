#!/bin/sh
# usage: just/stats.sh <version> <structure seeds> [hutseeds options]
# One hutseeds run from a random start (out/stats/<version>-<start>.csv and .log), then the odds per world
# from every finished run of that version. About 1500 hut attempts per structure seed (radius 10000).
set -e
v=$1; n=$2; shift 2
mkdir -p out/stats
start=$(python3 -c 'import random; print(random.SystemRandom().randrange(1 << 48))')
out=out/stats/$v-$start
echo "run $out ($n structure seeds; progress in $out.log)"
nice -n 19 ./target/release/hutseeds --mc "$v" --start "$start" --count "$n" -y 16 "$@" > "$out.csv" 2> "$out.log"
python3 tools/stats.py $(grep -l 'stage B: .* total' out/stats/$v-*.log | sed 's/\.log$/.csv/')
