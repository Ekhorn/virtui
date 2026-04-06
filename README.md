# Virtui

A TUI for managing `libvirt` virtual machines.

<img src="demo.gif" width="600" height="300" alt="Virtui Demo">

## Features
- **Toggle VMs**: on/off with a `Space` or `Enter`.
- **Context Aware**: Communicates directly with `qemu:///system` for system-wide VM management.

## Quick Start

### Prerequisites
- `libvirt` and `qemu` are installed.
- Current is added to the `libvirt` group (or run with `sudo`).

### Installation

#### Running directly

```sh
nix run github:Ekhorn/virtui
```

```sh
nix shell github:Ekhorn/virtui
```

#### Adding to flake

Add the following input `flake.nix`.

```nix
{
  inputs = {
    virtui.url = "github:Ekhorn/virtui";
  };
}
```

Adding the package to your system configuration.

```nix
{ inputs, pkgs, ... }: {
  environment.systemPackages = [
    inputs.virtui.packages.${pkgs.system}.default
  ];
}
```

### Development

Start a development shell with the required dependencies.

```sh
nix develop
cargo run
```
