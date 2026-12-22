# Changelog

## 0.1.3

A terminal system monitor for Linux: CPU, memory, disks, network, NVIDIA and
AMD GPUs, hardware sensors and processes in one place, with a neofetch-style
About page. Built with Rust and ratatui, styled after Entropy_OS.

## What's in it

- **Overview** of CPU, memory, disks, network and GPUs on one screen.
- **CPU**: total and per-core load history, clocks, temperature, package power.
- **Memory** and **Disks**: usage, swap, per-mount space, read/write rates.
- **Network**: per-interface rates and totals with history graphs.
- **GPU**: NVIDIA (NVML) and AMD (sysfs) utilisation, VRAM, clocks, power,
  temperature, fan, encoder/decoder, and the processes using each GPU.
  Sleeping GPUs are left asleep.
- **Sensors**: every hwmon temperature, fan, voltage and power reading.
- **Processes**: sort, filter, and send SIGTERM/SIGKILL, with GPU columns.
- **About**: system info beside the OS logo.
- **Themes** from the Entropy_OS style guide: entropy, cobalt, emerald, amber,
  amethyst and mono, each calm and bright; **system** (the default) follows
  the desktop palette and recolours live on SIGUSR1; **classic** is the
  original btop-like look. `t` cycles them.
- App-menu entry (System › Monitor) and icon in every package.

## Downloads

| File | For |
|---|---|
| `top_killer-0.1.3-1-x86_64.pkg.tar.zst` | Arch, Manjaro, EndeavourOS |
| `top-killer_0.1.3-1_amd64.deb` | Debian, Ubuntu, Mint, Pop!_OS (x86_64) |
| `top-killer_0.1.3-1_arm64.deb` | the same on ARM |
| `top_killer-0.1.3-x86_64-linux.tar.gz` | any Linux (x86_64) |
| `top_killer-0.1.3-aarch64-linux.tar.gz` | any Linux on ARM |
| `SHA256SUMS-0.1.3` | checksums: `sha256sum -c SHA256SUMS-0.1.3` |

The .debs and tarballs need glibc 2.28 or newer (about 2019 on: Debian 10,
Ubuntu 20.04, RHEL 8, Fedora 29).

## Install

Arch:

```bash
sudo pacman -U top_killer-0.1.3-1-x86_64.pkg.tar.zst
```

Debian and Ubuntu (the package is `top-killer`, the command `top_killer`):

```bash
sudo apt install ./top-killer_0.1.3-1_amd64.deb
```

Nix, NixOS and Entropy_OS:

```bash
nix run github:KaijuKiller/top_killer
```

Any other Linux:

```bash
tar xzf top_killer-0.1.3-x86_64-linux.tar.gz
cd top_killer-0.1.3-x86_64-linux && sudo ./install.sh
```

(`PREFIX=~/.local ./install.sh` for just you; `./install.sh --uninstall` removes it.)

## Good to know

- CPU package power reads Intel RAPL, which most systems only allow root to read.
- NVIDIA stats need the driver's `libnvidia-ml` (nvidia-utils); GPU names
  come from `pci.ids` (hwdata).
- Licensed under MIT OR Apache-2.0, at your option. Third-party notices are
  in `THIRD-PARTY-LICENSES.md` and `RUST-STD-LICENSES.html`, inside every package.
- The ARM builds are cross-compiled and haven't been run on ARM hardware yet.
