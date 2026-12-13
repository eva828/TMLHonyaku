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
      in
      {
        packages.tml-workshop = tmlWorkshop;
        packages.default = tmlWorkshop;

        devShells.review = pkgs.mkShell {
          buildInputs = [ tmlWorkshop ];
        };

        devShells.default = self.devShells.${system}.review;
      }
    );
}
