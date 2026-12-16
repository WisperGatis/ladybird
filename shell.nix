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

    # Rust (the exact toolchain is pinned in rust-toolchain.toml and rustup installs it)
    rustup
  ];
}
