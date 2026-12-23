# Changelog

## 0.1.3

- Colours follow the Entropy_OS style guide: themes entropy, cobalt, emerald,
  amber, amethyst and mono, each calm and bright, plus classic (the original
  look).
- New default theme `system`, which follows the desktop palette
  (`~/.config/entropy/palette.toml`) and recolours live on `SIGUSR1`.
- Packages: .debs and tarballs for x86_64 and aarch64 (glibc 2.28 or newer),
  a Nix flake, and a release workflow that builds them all.
- `TOP_KILLER_PCI_IDS` sets where GPU names are read from.
- Licensed under MIT OR Apache-2.0, with third-party notices in every package.

## 0.1.2

- Desktop entry (System › Monitor) and app icon, installed by the Arch package.

## 0.1.1

- Graphs show low readings: the CPU history graph on the CPU and Overview
  pages no longer stays empty under light load.

## 0.1.0

- First release: Overview, CPU, Memory, Disks, Network, GPU (NVIDIA and AMD),
  Sensors, Processes and About pages; Arch package.
