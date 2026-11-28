{
  description = "nixpkgs-browser — terminal browser for NixOS package search";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      forAllSystems =
        f: nixpkgs.lib.genAttrs systems (
          system:
          f {
            inherit system;
            pkgs = import nixpkgs {
              inherit system;
              overlays = [ ];
            };
          }
        );

      mkNixpkgsBrowser = pkgs: pkgs.callPackage ./package.nix { };

      packages = forAllSystems (
        { pkgs, ... }:
        let
          nixpkgs-browser = mkNixpkgsBrowser pkgs;
        in
        {
          default = nixpkgs-browser;
          inherit nixpkgs-browser;
        }
      );
    in
    {
      inherit packages;

      checks = packages;

      apps = forAllSystems (
        { system, ... }:
        {
          default = {
            type = "app";
            program = "${self.packages.${system}.default}/bin/nixpkgs-browser";
          };
        }
      );

      devShells = forAllSystems (
        { pkgs, ... }:
        {
          default = pkgs.mkShellNoCC {
            inputsFrom = [ (mkNixpkgsBrowser pkgs) ];

            packages = with pkgs; [
              rustc
              cargo
              rust-analyzer
              rustfmt
              clippy
              cargo-watch
            ];

            env.RUST_BACKTRACE = "1";

            shellHook = ''
              echo "Rust dev shell ready"
            '';
          };
        }
      );

      overlays.default = final: prev: {
        nixpkgs-browser = final.callPackage ./package.nix { };
      };

      formatter = forAllSystems ({ pkgs, ... }: pkgs.nixfmt-rfc-style);
    };
}
