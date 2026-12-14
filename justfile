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

# Check hutfinder against a real server: just validate 1.17.1 12345 huts.csv
validate version seed csv *flags: build
    python3 tools/validate113.py --mc {{version}} validate-work/server-{{version}}.jar validate-work/v{{version}}-{{seed}} {{seed}} {{csv}} {{flags}}
