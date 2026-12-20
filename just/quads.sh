#!/bin/sh
# usage: just/quads.sh <seed> [radius] [limit]
# Huts of both releases (out/quads/<seed>-r<radius>-1.12.csv and -1.13.csv, reused if done), then every spot with
# 4+ huts within <limit> blocks (out/quads/<seed>-r<radius>-l<limit>.txt and .csv).
set -e
seed=$1; r=${2:-1000000}; lim=${3:-128}
d=out/quads; mkdir -p "$d"
a=$d/$seed-r$r-1.12.csv; b=$d/$seed-r$r-1.13.csv; o=$d/$seed-r$r-l$lim
beat() { # command...: run it with a heartbeat every 10 s
  start=$(date +%s); "$@" & pid=$!
  while kill -0 $pid 2>/dev/null; do sleep 10; kill -0 $pid 2>/dev/null && echo "  ... $(( $(date +%s) - start ))s"; done
  wait $pid
}
if [ ! -e "$a.ok" ]; then
  echo "1.12 huts within $r (hut1122; about 15 min for 4,200,000 on 16 threads)"
  beat sh -c "nice -n 19 ./target/release/hut1122 '$seed' -r $r -a -n 0 --csv > '$a'"
  touch "$a.ok"
fi
if [ ! -e "$b.ok" ]; then
  echo "1.13 huts within $r (hutworld; resumable)"
  nice -n 19 ./target/release/hutworld "$seed" --mc 1.13.2 -r "$r" -y 400 -n 0 --out "$b" > /dev/null
  touch "$b.ok"
fi
echo "spots with 4+ huts within $lim"
python3 tools/quads.py "$a" "$b" --limit "$lim" --csv "$o.csv" > "$o.txt"
head -n 20 "$o.txt"
echo "all: $o.txt (huts: $o.csv)"
