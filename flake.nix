{
  description = "Mumble plugin that shows your channel and who's talking in your status bar";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      forAllSystems = nixpkgs.lib.genAttrs [
        "x86_64-linux"
        "aarch64-linux"
      ];
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          cargo = pkgs.lib.importTOML ./Cargo.toml;
        in
        {
          # lib/libmumble_bar.so, for ~/.local/share/Mumble/Mumble/Plugins
          default = pkgs.rustPlatform.buildRustPackage {
            pname = cargo.package.name;
            inherit (cargo.package) version;
            src = pkgs.lib.cleanSource self;
            cargoLock.lockFile = ./Cargo.lock;

            meta = {
              inherit (cargo.package) description;
              homepage = "https://github.com/RobertPlant/mumble-bar";
              license = pkgs.lib.licenses.mit;
              platforms = pkgs.lib.platforms.linux;
            };
          };
        }
      );

      # the package build runs cargo test
      checks = forAllSystems (system: {
        default = self.packages.${system}.default;
      });
    };
}
