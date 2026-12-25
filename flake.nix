{
  description = "TMLHonyaku review environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    tml-workshop = {
      url = "github:eva828/tml-workshop";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-utils.follows = "flake-utils";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      tml-workshop,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
        tmlWorkshop = tml-workshop.packages.${system}.default;

        reviewTool = pkgs.rustPlatform.buildRustPackage {
          pname = "review-tool";
          version = "0.1.0";
          src = ./.opencode/tools/review-tool;
          cargoLock = {
            lockFile = ./.opencode/tools/review-tool/Cargo.lock;
            outputHashes = {
              "hjson-edit-0.1.0" = "sha256-hLFOvdoJJsoNNzkf6KhR+NI8TLIlucdaRqO6Hi4Sldg=";
            };
          };
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postInstall = ''
            wrapProgram $out/bin/review-tool \
              --prefix PATH : ${pkgs.lib.makeBinPath [ tmlWorkshop pkgs.git pkgs.gh ]}
          '';
        };
      in
      {
        packages.tml-workshop = tmlWorkshop;
        packages.review-tool = reviewTool;
        packages.default = tmlWorkshop;

        apps.review-tool = {
          type = "app";
          program = "${reviewTool}/bin/review-tool";
        };

        devShells.review = pkgs.mkShell {
          buildInputs = [
            tmlWorkshop
            pkgs.cargo
            pkgs.rustc
            pkgs.clippy
            pkgs.rustfmt
            pkgs.gcc
            pkgs.git
            pkgs.gh
          ];
        };

        devShells.default = self.devShells.${system}.review;
      }
    );
}
