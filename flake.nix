{
  description = "low-y-witch-hut-pre-118: low witch hut finders for Minecraft Java 1.12.2 and 1.13.2 to 1.17.1";

  inputs.nixpkgs.url = "https://channels.nixos.org/nixos-26.11/nixexprs.tar.zst";
  # Rust from an earlier nixpkgs (rustc 1.99.0, LLVM 21): the carver bound, most of a scan, runs about 20% faster
  # than with nixos-26.11's rustc 1.99.1 (LLVM 23), same results (22 vs 27 us per bound).
  inputs.nixpkgs-rust.url = "github:NixOS/nixpkgs/02c087f3fe673c9e317f206a627cb6b910336dbe";

  outputs = { self, nixpkgs, nixpkgs-rust }:
    let
      supportedSystems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forEachSupportedSystem = f: nixpkgs.lib.genAttrs supportedSystems (system: f nixpkgs.legacyPackages.${system});

      rust = pkgs: nixpkgs-rust.legacyPackages.${pkgs.stdenv.hostPlatform.system};

      finder = pkgs: (rust pkgs).rustPlatform.buildRustPackage {
        pname = "low-y-pre118";
        version = "0.1.0";
        src = pkgs.lib.cleanSourceWith {
          src = ./.;
          filter = path: type: !(pkgs.lib.hasInfix "/validate-work" path) && !(pkgs.lib.hasInfix "/target" path);
        };
        cargoLock.lockFile = ./Cargo.lock;
        doCheck = false;
        meta.mainProgram = "hutworld";
      };
    in {
      packages = forEachSupportedSystem (pkgs: { default = finder pkgs; });

      apps = forEachSupportedSystem (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.default}/bin/hutworld";
        };
      });

      devShells = forEachSupportedSystem (pkgs: {
        default = pkgs.mkShell {
          # jdk8 + python3 are for tools/validate.py and tools/java-harness (a real 1.12.2 server needs Java 8);
          # numpy for tools/quads.py.
          # 1.13+ servers and harnesses run on Java 17 ($JAVA17; 1.17 needs 16+, older releases run on it too).
          packages = with (rust pkgs); [ cargo rustc rustfmt clippy ] ++ (with pkgs; [ jdk8_headless (python3.withPackages (ps: [ ps.numpy ])) just ]);
          JAVA17 = "${pkgs.jdk17_headless}/bin/java";
          JAVAC17 = "${pkgs.jdk17_headless}/bin/javac";
        };
        # `nix develop .#gpu`: also ROCm, for tools/gpu (just gpu-build).
        gpu = pkgs.mkShell {
          inputsFrom = [ self.devShells.${pkgs.stdenv.hostPlatform.system}.default ];
          packages = with pkgs; [ rocmPackages.clr patchelf ];
          HIP_DEVICE_LIB_PATH = "${pkgs.rocmPackages.rocm-device-libs}/amdgcn/bitcode";
          GLIBC = "${pkgs.glibc}";
        };
      });
    };
}
