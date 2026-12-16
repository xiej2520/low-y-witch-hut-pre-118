#!/bin/sh
# usage: just/stats.sh [--gpu] <version> <structure seeds> [hutseeds options]
# hutseeds runs from random starts (out/stats/<version>-<start>.csv and .log), then the odds per world from
# every finished run of that version. About 1500 hut attempts per structure seed (radius 10000).
# --gpu: target/gpu/stagea (just gpu-build) takes 4/5 of the seeds (its candidates rechecked on the CPU), the
# CPU the rest at the same time.
set -e
gpu=; [ "$1" = --gpu ] && { gpu=1; shift; }
v=$1; n=$2; shift 2
extra="$*"  # hutseeds options (simple words)
mkdir -p out/stats
new() { python3 -c 'import random; print(random.SystemRandom().randrange(1 << 48))'; }
cpu_run() { # seeds
  out=out/stats/$v-$(new)
  nice -n 19 ./target/release/hutseeds --mc "$v" --start "${out##*-}" --count "$1" -y 16 $extra > "$out.csv" 2> "$out.log"
}
if [ -z "$gpu" ]; then
  echo "running $n structure seeds on the CPU (progress in out/stats/$v-*.log)"
  cpu_run "$n"
else
  g=$((n * 4 / 5)); gv=1.16; [ "$v" = 1.17.1 ] && gv=1.17
  out=out/stats/$v-$(new)
  echo "running $g structure seeds on the GPU ($out.log), $((n - g)) on the CPU"
  cpu_run $((n - g)) &
  target/gpu/stagea $gv "${out##*-}" "$g" 10000 16 "$out.attempts" 2> "$out.log"
  nice -n 19 ./target/release/hutseeds --mc "$v" -y 16 --attempts "$out.attempts" $extra > "$out.csv" 2>> "$out.log"
  wait
fi
python3 tools/stats.py $(grep -l 'stage B: .* total' out/stats/$v-*.log | sed 's/\.log$/.csv/')
