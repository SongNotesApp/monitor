{
  description = "SongNotes monitor";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      # The prebuilt release (packaging/nix/release.json): `songnotes-monitor` with the desktop entry and icons,
      # `songnotes-monitor-standalone` with only the binary.
      packages = forAll (pkgs: rec {
        songnotes-monitor = pkgs.callPackage ./packaging/nix/package.nix { };
        songnotes-monitor-standalone = pkgs.callPackage ./packaging/nix/package.nix { desktop = false; };
        default = songnotes-monitor;
      });

      apps = forAll (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.songnotes-monitor}/bin/songnotes-monitor";
          meta.description = "SongNotes monitor, the desktop app";
        };
      });
    };
}
