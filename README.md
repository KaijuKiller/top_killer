# top_killer

A terminal system monitor for Entropy_OS, built with ratatui: btop-style
CPU, memory, disk and network views, nvtop-style GPU views for NVIDIA and
AMD, s-tui-style sensors, and a neofetch-style About page.

Status: early. Working: navigation, themes, config, the About page, and live
CPU, memory, network and GPU views with braille history graphs. Next: sensors,
processes, disks.

## GPUs

- **NVIDIA** through NVML (`libnvidia-ml.so`, part of the driver). It is loaded
  at run time, so top_killer runs without it; NVIDIA cards are then listed with
  a note instead of numbers.
- **AMD** through amdgpu's sysfs files (utilisation, VRAM, temperature, power,
  fan, clocks). Per-process GPU use comes from DRM `fdinfo`, which needs
  permission to read other users' `/proc/<pid>/fdinfo` to see their processes.
- A card whose runtime power state is `suspended` (a sleeping laptop dGPU) is
  shown as sleeping and not queried, so top_killer doesn't wake it up.

Tested against fake sysfs trees and fake samples, not yet on real hardware.

## Run

```bash
cargo run --release
```

## Keys

| Key | Does |
| --- | --- |
| `1` … `9` | jump to a page |
| `↑ ↓` / `j k` | move in the menu |
| `Tab` | switch between the menu and the pane |
| `Enter` / `→` | go into the pane |
| `Esc` / `←` | back to the menu |
| `t` | next theme |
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
  gpu/         GPUs: discovery in sysfs, NVML, amdgpu, fdinfo processes, pci.ids names
  logo.rs      ASCII logos, picked by os-release ID
  ui/          drawing: bars, menu, panes, pages, braille graph
```
