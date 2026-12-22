#!/usr/bin/env bash
# Builds the release files for Linux on x86_64 and aarch64:
#   top_killer-<ver>-<arch>-linux.tar.gz   binary, icon, desktop entry, install.sh
#   top-killer_<ver>-1_<amd64|arm64>.deb   Debian, Ubuntu, Mint, Pop!_OS ...
#
# Both are built against glibc 2.28 with cargo-zigbuild, so they run on any
# distro from about 2019 on (Debian 10, Ubuntu 20.04, RHEL 8, Fedora 29).
# The Arch package is packaging/arch/build-pkg.sh; Nix uses flake.nix.
#
# Needs: cargo, rustup targets x86_64- and aarch64-unknown-linux-gnu,
#        cargo-zigbuild with zig (pip install ziglang), cargo-deb.
# Output: dist/ at the top of the checkout. ARCHES="x86_64" limits the build.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
glibc=2.28
mkdir -p dist

for arch in ${ARCHES:-x86_64 aarch64}; do
  triple="$arch-unknown-linux-gnu"
  cargo zigbuild --locked --release --target "$triple.$glibc"

  name="top_killer-$ver-$arch-linux"
  work="$(mktemp -d)"
  mkdir "$work/$name"
  install -m755 "target/$triple/release/top_killer" "$work/$name/"
  install -m644 assets/top_killer.desktop assets/top_killer.svg README.md "$work/$name/"
  install -m644 LICENSE-MIT LICENSE-APACHE THIRD-PARTY-LICENSES.md packaging/RUST-STD-LICENSES.html "$work/$name/"
  install -m755 packaging/tarball/install.sh "$work/$name/"
  tar -C "$work" --owner=0 --group=0 --numeric-owner --sort=name -czf "dist/$name.tar.gz" "$name"
  rm -rf "$work"
  echo "dist/$name.tar.gz"

  cargo deb --no-build --no-strip --target "$triple" -o dist/ | tail -1
done

cd dist && sha256sum ./*"$ver"* > "SHA256SUMS-$ver"
