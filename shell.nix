# Development shell for building Ladybird on NixOS or any system with Nix.
#
# Usage (from the repository root):
#   nix-shell
#   ./Meta/ladybird.py build
#
# Package list follows Documentation/BuildInstructionsLadybird.md (Linux
# section) plus the tools that Meta/ladybird.py and the vcpkg bootstrap need.
{ pkgs ? import <nixpkgs> { } }:

pkgs.mkShell {
  packages = with pkgs; [
    # Build system and toolchain
    cmake
    ninja
    gnumake
    gperf
    nasm
    ccache
    pkg-config
    stdenv.cc
    python3

    # Autotools (needed by vcpkg ports)
    autoconf
    autoconf-archive
    automake
    libtool

    # Archive and fetch tools (needed by the vcpkg bootstrap)
    git
    curl
    zip
    unzip
    gnutar
    perl

    # Graphics, audio and text libraries
    libdrm
    libglvnd
    libpulseaudio
    ncurses
    glslang
    liberation_ttf
    patchelf

    # Qt 6 (UI)
    qt6.qtbase
    qt6.qtpositioning
    qt6.qttools
    qt6.qtwayland

    # Rust: rustup provides the cargo/rustc proxies and reads the toolchain
    # pinned in rust-toolchain.toml.
    rustup
  ];

  shellHook = ''
    export RUSTUP_HOME="''${RUSTUP_HOME:-$HOME/.rustup}"
    export CARGO_HOME="''${CARGO_HOME:-$HOME/.cargo}"
    # Install the pinned toolchain up front so cargo and rustc work on the first
    # build, instead of relying on rustup's lazy auto-install during ninja.
    if [ -f rust-toolchain.toml ]; then
      rustup show active-toolchain >/dev/null 2>&1 || echo "warning: could not install the toolchain pinned in rust-toolchain.toml" >&2
    fi
  '';
}
