# top_killer

A terminal system monitor for Entropy_OS, built with ratatui: btop-style
CPU, memory, disk and network views, nvtop-style GPU views for NVIDIA and
AMD, s-tui-style sensors, and a neofetch-style About page.

Status: every page works: Overview, CPU, Memory, Disks, Network, GPU,
Sensors, Processes and About, with braille history graphs. GPU and sensor
code is tested against fake data so far, not real hardware.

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

GPU and sensor code is tested against fake sysfs trees and fake samples, not
yet on real hardware.

## Install

On Arch (or an Arch-based distro such as Entropy_OS), build and install the
pacman package from the PKGBUILD:

```bash
cd packaging/arch && makepkg -si
```

Or install a prebuilt package with `sudo pacman -U top_killer-<ver>-x86_64.pkg.tar.zst`.
`packaging/arch/build-pkg.sh` builds that package on a machine without
makepkg; it lands in `dist/`. Remove it with `sudo pacman -R top_killer`.

The package adds top_killer to your app menu (System › Monitor) with its
icon; it opens in your terminal.

## Run from the source

```bash
cargo run --release
```

## Keys

| Key | Does |
| --- | --- |
| `1` … `9` | jump to a page |
| `↑ ↓` / `j k` | move in the menu, or scroll a list in the pane |
| `PgUp` / `PgDn` | scroll a page at a time |
| `Tab` | switch between the menu and the pane |
| `Enter` / `→` | go into the pane |
| `Esc` / `←` | back to the menu |
| `t` | next theme |
| `/` | filter processes |
| `F1` / `?` | help |
| `q` / `Ctrl+Q` | quit |

The mouse works too: click a menu entry, scroll to move through the menu.

## Config

`$XDG_CONFIG_HOME/top_killer/config.toml` (usually `~/.config/top_killer/config.toml`):

```toml
theme = "entropy"   # entropy | entropy bright | classic
refresh_ms = 1000
```

## Themes

- **entropy**: the Entropy_OS default, red and black.
- **entropy bright**: louder values, heavy focus borders and badge titles.
- **classic**: the original look, dark grey with a colour per pane.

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
```
