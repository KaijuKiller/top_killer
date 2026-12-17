# top_killer

A terminal system monitor for Entropy_OS, built with ratatui: btop-style
CPU, memory, disk and network views, nvtop-style GPU views for NVIDIA and
AMD, s-tui-style sensors, and a neofetch-style About page.

Status: early. Working: navigation, themes, config, the About page, and live
CPU and memory (Overview, CPU and Memory pages) with braille history graphs.
Next: network, GPU (NVML for NVIDIA, sysfs for AMD), sensors, processes, disks.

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
  logo.rs      ASCII logos, picked by os-release ID
  ui/          drawing: bars, menu, panes, pages, braille graph
```
