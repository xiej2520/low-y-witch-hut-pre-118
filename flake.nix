{
  description = "low-y-witch-hut-pre-118: low witch hut finders for Minecraft Java 1.12.2 and 1.13.2 to 1.17.1";

  inputs.nixpkgs.url = "https://channels.nixos.org/nixos-26.11/nixexprs.tar.zst";

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];
      forEachSupportedSystem = f: nixpkgs.lib.genAttrs supportedSystems (system: f nixpkgs.legacyPackages.${system});

      finder = pkgs: pkgs.rustPlatform.buildRustPackage {
        pname = "low-y-pre118";
        version = "0.1.0";
        src = pkgs.lib.cleanSourceWith {
          src = ./.;
          filter = path: type: !(pkgs.lib.hasInfix "/validate-work" path) && !(pkgs.lib.hasInfix "/target" path);
        };
        cargoLock.lockFile = ./Cargo.lock;
        doCheck = false;
        meta.mainProgram = "hutfinder";
      };
    in {
      packages = forEachSupportedSystem (pkgs: { default = finder pkgs; });

      apps = forEachSupportedSystem (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.system}.default}/bin/hutfinder";
        };
      });

      devShells = forEachSupportedSystem (pkgs: {
        default = pkgs.mkShell {
          # jdk8 + python3 are for tools/validate.py and tools/java-harness (a real 1.12.2 server needs Java 8).
          # 1.13+ servers and harnesses run on Java 17 ($JAVA17; 1.17 needs 16+, older releases run on it too).
          packages = with pkgs; [ cargo rustc rustfmt clippy jdk8_headless python3 just ];
          JAVA17 = "${pkgs.jdk17_headless}/bin/java";
          JAVAC17 = "${pkgs.jdk17_headless}/bin/javac";
        };
      });
    };
}
