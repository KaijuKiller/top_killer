{
  description = "top_killer: terminal system monitor for CPU, memory, disks, network, NVIDIA and AMD GPUs, sensors and processes";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      cargo = builtins.fromTOML (builtins.readFile ./Cargo.toml);
    in
    {
      packages = forAll (pkgs: rec {
        top_killer = pkgs.rustPlatform.buildRustPackage {
          pname = "top_killer";
          version = cargo.package.version;
          src = pkgs.lib.cleanSource ./.;
          cargoLock.lockFile = ./Cargo.lock;

          # NVML (libnvidia-ml.so.1) is opened at run time. On NixOS the driver
          # puts it in /run/opengl-driver/lib, so add that to the search path.
          # GPU names come from hwdata's pci.ids, which isn't under /usr there.
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postInstall = ''
            install -Dm644 assets/top_killer.desktop $out/share/applications/top_killer.desktop
            install -Dm644 assets/top_killer.svg $out/share/icons/hicolor/scalable/apps/top_killer.svg
            install -Dm644 README.md $out/share/doc/top_killer/README.md
            install -Dm644 -t $out/share/licenses/top_killer \
              LICENSE-MIT LICENSE-APACHE THIRD-PARTY-LICENSES.md packaging/RUST-STD-LICENSES.html
            wrapProgram $out/bin/top_killer \
              --suffix LD_LIBRARY_PATH : /run/opengl-driver/lib \
              --set-default TOP_KILLER_PCI_IDS ${pkgs.hwdata}/share/hwdata/pci.ids
          '';

          meta = {
            description = "Terminal system monitor: CPU, memory, disks, network, GPUs, sensors, processes";
            homepage = "https://github.com/KaijuKiller/top_killer";
            mainProgram = "top_killer";
            license = with pkgs.lib.licenses; [ mit asl20 ];
            platforms = systems;
          };
        };
        default = top_killer;
      });

      apps = forAll (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.system}.default}/bin/top_killer";
        };
      });

      overlays.default = final: prev: {
        top_killer = self.packages.${final.system}.default;
      };

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc clippy rustfmt rust-analyzer ];
        };
      });
    };
}
