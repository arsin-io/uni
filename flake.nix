{
  description = "uni — a text manipulation workspace";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { nixpkgs, ... }:
    let
      system = "aarch64-darwin";
      pkgs = import nixpkgs { inherit system; };
        # Upstream JSON paste support landed just after the nixpkgs release.
        kak = pkgs.wrapKakoune (pkgs.kakoune-unwrapped.overrideAttrs (old: {
          patches = (old.patches or []) ++ [ (pkgs.fetchurl {
            url = "https://github.com/mawww/kakoune/commit/187f819f0cff24f6ae0789a95eef45bca1c94f19.patch";
            hash = "sha256-ZC29eWismiCQa7gpgu1S0gB+nKAL6G8nH3eVSc+K90k=";
          }) ];
        })) { plugins = []; };
    in {
      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [
          rustc
          cargo
          rustfmt
          clippy
          kak
          pkg-config
        ];
      };
    };
}
