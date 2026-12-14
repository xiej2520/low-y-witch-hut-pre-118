fn main() {
    let dir = "vendor/cubiomes";
    let sources = [
        "biomes.c",
        "biomenoise.c",
        "generator.c",
        "layers.c",
        "noise.c",
        "finders.c",
        "util.c",
        "quadbase.c",
        "terrainnoise.c",
        "carver.c",
        "features/abandoned_camp.c",
        "features/end_city.c",
        "features/fortress.c",
        "features/ore.c",
        "features/stronghold.c",
    ];
    let mut build = cc::Build::new();
    build.include(dir).opt_level(3).warnings(false).flag_if_supported("-fwrapv");
    // This machine's CPU, without fused multiply-adds (they would change cubiomes' noise results).
    build.flag_if_supported("-march=native").flag("-ffp-contract=off");
    for s in sources {
        build.file(format!("{dir}/{s}"));
    }
    build.file("src/shim.c").compile("cubiomes");
    println!("cargo:rustc-link-lib=m");
    println!("cargo:rerun-if-changed=src/shim.c");
    println!("cargo:rerun-if-changed={dir}");
}
