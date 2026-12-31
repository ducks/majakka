{
  description = "Majakka reader development and isolated Freenet lab";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  outputs = { self, nixpkgs }:
    let
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      tools = with pkgs; [ cargo rustc rustfmt clippy gnumake jq nushell ];
      upstream = name: sha256: pkgs.stdenvNoCC.mkDerivation {
        pname = name;
        version = "1.0.0";
        src = pkgs.fetchurl {
          url = "https://github.com/freenet/freenet-core/releases/download/v1.0.0/${name}-x86_64-unknown-linux-musl.tar.gz";
          inherit sha256;
        };
        sourceRoot = ".";
        installPhase = "install -Dm755 ${name} $out/bin/${name}";
      };
    in {
      devShells.x86_64-linux.default = pkgs.mkShell {
        packages = tools ++ [ pkgs.python3 ];
      };
      devShells.x86_64-linux.lab = pkgs.mkShell {
        packages = tools ++ (with pkgs; [
          (python3.withPackages (p: [ p.cryptography ]))
          util-linux iproute2 coreutils
          (upstream "freenet" "c4b7d1bda2b5fc06fc01bbea9a247c70bbf64b13c7ea44df81d557377077affc")
          (upstream "fdev" "0e6ab0e18f6cead5db497001f8aad6f51393f63e241cacdf857400ee6659888f")
        ]);
      };
    };
}
