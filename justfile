# Build the finder and the dump tools.
build:
    cargo build --release

# Compile the Java harness for a 1.13+ version (e.g. 1.16.5); needs validate-work/{mojmap,server}-<v>.jar.
harness version:
    v={{ replace_regex(version, '^1\.(\d+).*', '1$1') }}; mkdir -p validate-work/harness-$v && \
    $JAVAC17 -nowarn -d validate-work/harness-$v -cp validate-work/mojmap-{{version}}.jar:validate-work/server-{{version}}.jar tools/java-harness-$v/Harness$v.java

# Diff model and real generator: just hdiff 1.17.1 12345 carved -5 -5 10 10
hdiff version seed stage cx cz w d *flags: build
    python3 tools/harnessdiff.py {{version}} {{seed}} {{stage}} {{cx}} {{cz}} {{w}} {{d}} {{flags}}

# Check hutworld finds against a real server: just validate 1.17.1 12345 hutworld-12345-all.csv
validate version seed csv *flags: build
    python3 tools/validate113.py --mc {{version}} validate-work/server-{{version}}.jar validate-work/v{{version}}-{{seed}} {{seed}} {{csv}} {{flags}}

# Lowest huts of one seed over the whole world (about 20 min per version, 26 min for `all`, on 16 CPUs; resumable).
# `all` (or a comma list) scans several versions in one pass, sharing most of the work:
# just world 1.16.5 -2215179550708638457 [-y 40] [-r 30000000];  just world all <seed>
world version seed *flags: build
    mkdir -p out/world && nice -n 19 ./target/release/hutworld {{seed}} --mc {{version}} --out out/world/{{seed}}-{{version}}.csv {{flags}}

# 1.12 + 1.13 quads: spots with 4+ huts within <limit> blocks if the world mixes 1.12 and 1.13 chunks.
# just quads <seed> [radius=1000000] [limit=128]; about 30 min for radius 4200000 on 16 CPUs.
quads seed radius="1000000" limit="128": build
    just/quads.sh {{seed}} {{radius}} {{limit}}

# How common are low huts per world: random structure seeds, then the odds table from all runs so far.
# CPU: about 2.3 billion hut attempts (0.17 worlds of cave layouts) an hour on 16 threads; --gpu (after
# just gpu-build) about 5x that with an RX 7800 XT. just stats 1.16.5 1000000;  just stats --gpu 1.16.5 5000000
stats *args: build
    just/stats.sh {{args}}

# Build the GPU stage A prefilter (tools/gpu/stagea.hip) into target/gpu/ (ROCm via nix develop .#gpu).
gpu-build:
    nix develop .#gpu -c just/gpu-build.sh

# Check the GPU bound is never above the exact one, on every attempt of random structure seeds.
gpu-check version="1.16.5" seeds="3000": build
    just/gpu-check.sh {{version}} {{seeds}}
