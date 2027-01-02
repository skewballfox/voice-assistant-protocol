{
  description = "Tools for the VAP benchmarks";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      shell = system:
        let
          pkgs = import nixpkgs { inherit system; overlays = [ rust-overlay.overlays.default ]; };
          # The boards: a Cortex-M7 (NUCLEO), and the ESP32-C3.
          rust = pkgs.rust-bin.stable."1.92.0".minimal.override {
            extensions = [ "clippy" "rustfmt" ];
            targets = [ "thumbv7em-none-eabihf" "riscv32imc-unknown-none-elf" ];
          };
        in pkgs.mkShell {
          packages = with pkgs; [ rust go nodejs_24 python313 uv protobuf just gh iproute2 util-linux ];
          UV_PYTHON = "${pkgs.python313}/bin/python3";
          UV_PYTHON_DOWNLOADS = "never";
          GOTOOLCHAIN = "local";
          # Python packages with compiled code need this.
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.stdenv.cc.cc.lib ];
          TARGETS = "thumbv7em-none-eabihf riscv32imc-unknown-none-elf";
        };
    in {
      devShells = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (system: { default = shell system; });
    };
}
