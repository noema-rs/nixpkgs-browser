{
  lib,
  rustPlatform,
}:

rustPlatform.buildRustPackage rec {
  pname = "nixpkgs-browser";
  version = "0.2.0";

  src = lib.cleanSource ./.;

  cargoLock = {
    lockFile = ./Cargo.lock;
  };

  doCheck = false;

  meta = with lib; {
    description = "Terminal browser for NixOS package search";
    homepage = "https://github.com/noema-rs/nixpkgs-browser";
    license = with licenses; [ mit asl20 ];
    mainProgram = "nixpkgs-browser";
    platforms = platforms.linux ++ platforms.darwin;
  };
}
