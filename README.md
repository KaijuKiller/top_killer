# top_killer

A terminal system monitor built with Rust and ratatui. It puts btop-style CPU,
memory, disk, network and process views, nvtop-style GPU views for NVIDIA and
AMD, s-tui-style sensor graphs and a neofetch-style About page behind one
menu. It follows the Entropy_OS style guide and runs on any Linux.

![Overview page](docs/screenshots/overview.png)

| | |
| --- | --- |
| ![GPU page](docs/screenshots/gpu.png) | ![Processes page](docs/screenshots/processes.png) |
| **GPU**: every card with history, clocks, power and its processes | **Processes**: sort, filter and signal, with GPU % and VRAM per process |
| ![Sensors page](docs/screenshots/sensors.png) | ![Disks page](docs/screenshots/disks.png) |
| **Sensors**: CPU temperature, clock, load and power, plus every hwmon chip | **Disks**: read and write history, and every mount with its device speed |
| ![CPU page](docs/screenshots/cpu.png) | ![Network page](docs/screenshots/network.png) |
| **CPU**: total history and every core | **Network**: download and upload history per interface |

![About page](docs/screenshots/about.png)

The screenshots use a made-up machine (demo data) so they stay the same;
`docs/screenshots.sh` regenerates them.

## Pages

| Page | Shows |
| --- | --- |
| 1 Overview | CPU, memory, disks, network and each GPU at a glance |
| 2 CPU | total history, per-core bars, clock, temperature and load |
| 3 Memory | RAM and swap use with history |
| 4 Disks | disk I/O history and every mounted filesystem |
| 5 Network | download and upload history and totals |
| 6 GPU | every GPU in detail, and the processes using them |
| 7 Sensors | temperature, clock, utilisation and power graphs, and every hwmon sensor |
| 8 Processes | every process, sortable and filterable, with signals |
| 9 About | system info next to your distribution's logo |

All graphs are braille history graphs, and the layout adapts to the
terminal's size.

## Disks

The Disks page graphs read and write speed across all disks and lists each
mounted filesystem with a usage meter, size, free space and its device's
read and write speed. A device mounted more than once (btrfs subvolumes)
counts once in the totals. Snap and AppImage images (squashfs), overlays and
ISO images are left out. The Overview shows space per mount under memory.

## GPUs

- **NVIDIA** through NVML (`libnvidia-ml.so`, part of the driver). It is loaded
  at run time, so top_killer runs without it; NVIDIA cards are then listed with
  a note instead of numbers.
- **AMD** through amdgpu's sysfs files (utilisation, VRAM, temperature, power,
  fan, clocks). Per-process GPU use comes from DRM `fdinfo`, which needs
  permission to read other users' `/proc/<pid>/fdinfo` to see their processes.
- A card whose runtime power state is `suspended` (a sleeping laptop dGPU) is
  shown as sleeping and not queried, so top_killer doesn't wake it up.

## Processes

The Processes page lists every process with PID, user, state, threads,
CPU %, memory and, when there are GPUs, GPU % and VRAM.

- `c` `m` `g` `v` `p` `n` `u` sort by CPU, memory, GPU, VRAM, PID, name or
  user (again to reverse); `s` cycles the sort, `r` reverses it.
- `/` filters by name, command, user or exact PID, from any page. `Enter`
  keeps the filter, `Esc` clears it.
- `↑ ↓`, `PgUp PgDn`, `Home End`, a click or the wheel select a process. The
  selection follows the process as the order changes.
- `x` or `Del` asks before sending SIGTERM (`y`) or SIGKILL (`K`).

CPU % is as `top` shows it: 100 per busy core.

## Sensors

The Sensors page shows CPU temperature, clock, utilisation and package power
as graphs, and every hwmon chip's temperatures, fans, voltages and power in a
list (scroll it with `↑ ↓` when the pane has focus).

- CPU temperature comes from `coretemp` (Intel), `k10temp` or `zenpower`
  (AMD), an ARM thermal zone, or `acpitz` as a last resort.
- Package power comes from the RAPL energy counter, which most kernels only
  let root read. Without it the power graph says so.

## Install

Packages for each release are on the
[releases page](https://github.com/KaijuKiller/top_killer/releases), for
x86_64 and aarch64 (ARM). They need glibc 2.28 or newer, so any distro from
about 2019 on. Each adds top_killer to your app menu (System › Monitor) with
its icon; it opens in your terminal.

**Arch, Manjaro, EndeavourOS**

```bash
sudo pacman -U top_killer-<ver>-1-x86_64.pkg.tar.zst
```

or build it yourself: `cd packaging/arch && makepkg -si`.

**Debian, Ubuntu, Mint, Pop!_OS** (the package is named `top-killer`; Debian
names can't have underscores, the command is still `top_killer`)

```bash
sudo apt install ./top-killer_<ver>-1_amd64.deb
```

**Entropy_OS, NixOS, or anywhere with Nix**

```bash
nix run https://github.com/KaijuKiller/top_killer/archive/refs/tags/v0.1.3.tar.gz
```

To install it on NixOS, add the flake as an input and put
`inputs.top_killer.packages.${pkgs.system}.default` in
`environment.systemPackages`, or use its `overlays.default`:

```nix
inputs.top_killer.url = "https://github.com/KaijuKiller/top_killer/archive/refs/tags/v0.1.3.tar.gz";
```

Use the tarball URL as shown: `github:KaijuKiller/top_killer` and `git+https`
don't work yet, because Nix can't read this repository's SHA-256 commit ids.
`archive/main.tar.gz` follows the latest code instead of a release.

**Any other Linux:** unpack the tarball and run its installer:

```bash
tar xzf top_killer-<ver>-x86_64-linux.tar.gz
cd top_killer-<ver>-x86_64-linux && sudo ./install.sh
```

`PREFIX=~/.local ./install.sh` installs it just for you, without sudo;
`./install.sh --uninstall` removes it.

### Building the packages

- `packaging/release.sh`: tarballs and .debs for both architectures, in `dist/`
  (needs cargo-zigbuild, zig and cargo-deb; see the script).
- `packaging/arch/build-pkg.sh`: the Arch package without makepkg.
- `nix build "path:.#default"`: the Nix package, from a local clone (`path:`
  because Nix can't read this repository's SHA-256 git objects).
- Pushing a tag such as `v0.1.3` runs `.github/workflows/release.yml`, which
  builds all of them and attaches them to a GitHub release.

## Run from the source

```bash
cargo run --release
```

Needs Rust 1.85 or newer (edition 2024). NVIDIA support needs only the driver
at run time; nothing extra is needed to build.

## Keys

| Key | Does |
| --- | --- |
| `1` … `9` | jump to a page |
| `↑ ↓` / `j k` | move in the menu, or scroll the pane |
| `PgUp` / `PgDn`, `Home` / `End` | scroll a page at a time, or to the top or bottom |
| `Tab` | switch between the menu and the pane |
| `Enter` / `→` / `l` | go into the pane |
| `Esc` / `←` / `h` | back to the menu |
| `t` | next theme |
| `/` | filter processes (from any page) |
| `F1` / `?` | help |
| `q` / `Ctrl+Q` / `Ctrl+C` | quit |

On the Processes page, with the pane focused:

| Key | Does |
| --- | --- |
| `c` `m` `g` `v` `p` `n` `u` | sort by CPU, memory, GPU, VRAM, PID, name or user (again to reverse) |
| `s` / `r` | cycle the sort column / reverse it |
| `x` / `Del` | signal the selected process: `y` or `Enter` for SIGTERM, `K` for SIGKILL, `n` or `Esc` to cancel |
| `Esc` | clear the filter |

The mouse works too: click a menu entry or a process, and scroll the menu,
a pane or the process list with the wheel.

## Config

`$XDG_CONFIG_HOME/top_killer/config.toml` (usually `~/.config/top_killer/config.toml`):

```toml
theme = "system"    # see Themes below
refresh_ms = 1000   # how often to sample, in milliseconds
```

Both are optional. An unknown theme name falls back to `system`.

`TOP_KILLER_PCI_IDS=/path/to/pci.ids` says where to read GPU names from when
the `pci.ids` database is not in `/usr/share/hwdata`, `/usr/share/misc` or `/usr/share`
(the Nix package sets it).

## Themes

The colours follow the Entropy_OS style guide. `t` steps through the themes,
or set one with `theme = "..."` in `~/.config/top_killer/config.toml`.

![All themes](docs/screenshots/themes.png)

- **system** (the default): follows the desktop palette, from
  `~/.config/entropy/palette.toml`, then `/etc/entropy/theme/palette.toml`,
  else calm Entropy. It reloads when the app gets `SIGUSR1`; Entropy_OS
  Settings sends that to apps listed in `~/.config/entropy/themed-apps`, so add
  `top_killer` there to have it recolour live.
- **entropy**, **cobalt**, **emerald**, **amber**, **amethyst**, **mono**: red,
  blue, green, orange, purple and grey on black.
- **<name> bright** (such as `cobalt bright`): louder values, heavy focus
  borders and badge titles.
- **classic**: the original look, dark grey with a colour per pane.

The old names crimson, ocean, forest and violet still work.

## Layout of the code

```
src/
  main.rs      start-up: config, terminal, run
  app.rs       state, key and mouse handling
  page.rs      the menu's pages and sections
  theme.rs     colour roles and the built-in themes
  config.rs    config file
  about.rs     system info for the About page
  collect.rs   background sampler thread (sysinfo)
  metrics.rs   latest sample and graph histories
  procs.rs     process list, sort, filter, selection, signals
  sensors.rs   hwmon chips, CPU temperature, RAPL power
  gpu/         GPUs: discovery in sysfs, NVML, amdgpu, fdinfo processes, pci.ids names
  logo.rs      ASCII logos, picked by os-release ID
  ui/          drawing: bars, menu, panes, pages, braille graph
docs/          README screenshots and the script that makes them
packaging/     Arch, Debian, tarball and release scripts, licence files
assets/        icon and desktop entry
```

## License

Copyright (c) 2026 kaiju_killer.

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

Release binaries are statically linked with third-party Rust crates and the
Rust standard library. Their licenses and notices are listed in
[THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md) and
[packaging/RUST-STD-LICENSES.html](packaging/RUST-STD-LICENSES.html), and ship
inside every release package. `packaging/gen-third-party.py` regenerates the
first after a dependency change.
