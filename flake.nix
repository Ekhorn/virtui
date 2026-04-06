{
  description = "A simple TUI for managing libvirt VMs";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      forAllSystems = f: builtins.mapAttrs f nixpkgs.legacyPackages;
    in
    {
      packages = forAllSystems (
        system: pkgs: {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "virtui";
            version = "0.1.0";
            src = ./.;

            cargoLock = {
              lockFile = ./Cargo.lock;
            };

            nativeBuildInputs = with pkgs; [
              pkg-config
              makeWrapper
            ];

            buildInputs = with pkgs; [
              libvirt
            ];

            # This ensures 'virsh' is available to the binary at runtime
            postInstall = ''
              wrapProgram $out/bin/virtui \
                --prefix PATH : ${pkgs.libvirt}/bin
            '';
          };
        }
      );

      devShells = forAllSystems (
        system: pkgs: {
          default = pkgs.mkShell {
            nativeBuildInputs = with pkgs; [
              rustc
              cargo
              pkg-config
              libvirt
              gcc
            ];

            shellHook = ''
              echo "--- Virtui Development Environment ---"
              echo "Hypervisor: qemu:///system"
            '';
          };
        }
      );
    };
}
