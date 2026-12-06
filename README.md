# agy-cockpit

A standalone Rust 24-bit TrueColor pill-deck statusline for Antigravity CLI (`agy`) paired with a theme-synchronized `tmux` 3.4+ top bar.

![agy-cockpit preview](assets/hero.png)

`agy-cockpit` compiles to a single stripped binary (~580 KB) with one Cargo dependency (`libc`), loads `libnvidia-ml.so.1` dynamically at runtime via `dlopen` (no compile-time CUDA/NVML SDK requirement), and renders warm frames in under 1 ms.

## Components

- **`agy-cockpit` (Rust binary)**: Three-line balanced full-width HUD (`╭─ … ─╮`, `├─ … ─┤`, `╰─ … ─╯`) with a strict 3-surface grammar — lighter `hero_bg` for the three left header badges (`✦ GEMINI`, state, `⬡ host`), uniform `pill_bg` for all docked metadata wings (``) and all right-aligned gauge capsules, and deeply recessed `track_bg` for inset bars:
  - **Line 1 (`╭─ … ─╮`) — Gemini usage showcase**: Left compound pill (`✦ GEMINI  TIER`, with animated starburst, flowing aurora gradient, and specular glint while active); right unified quota pill (`5h │ 1w`) with 1/8th-cell sub-block bars, elapsed-time pace hairlines, burn-rate cues, and reset countdowns.
  - **Line 2 (`├─ … ─┤`) — Session context & agent telemetry**: Left compound pill (`STATE  Model · branch · mode · counters`, with fixed-width header badge and orbital spinner when active); right context window gauge pill (`ctx`).
  - **Line 3 (`╰─ … ─╯`) — Local host & silicon telemetry**: Left compound pill (`⬡ host  CPU · RAM · power/battery`); right unified GPU pill (`libnvidia-ml.so.1` `nvmlDeviceGetMemoryInfo_v2`) on GPU hosts where idle GPUs stay compact and active/loaded GPUs show VRAM gauges, temperatures, and live compute arrows — or a dedicated right-aligned battery gauge pill on GPU-less laptops.
- **`tmux.conf`**: Top-positioned floating Powerline pill bar (`status-position top`) matched to the active `agy` theme:
  - Live mode-aware session pill (`◈ <session>`, `▸ PREFIX`, `◈ COPY`, `↯ SYNC`).
  - Live 1-second `agy` activity & elapsed-time pill (`⣻ TOOL 14s` / `⠋ WORK 8s`) in the right top bar strictly for the focused pane (continuing to tick during silent in-flight tool calls and disappearing on `READY`), plus a per-window `◆` marker directly on any background window tab whose `agy` session is busy.
  - Window pills with automatic directory disambiguation for `agy`/`bash`/`zsh` tabs (`0 agy·project`) and zoom markers (`⊕`).
  - Trackpad/mouse quality-of-life bindings: smooth 2-line scrollback scrolling, Option/Alt + scroll force-scrollback inside TUIs, drag-to-copy to both system clipboard and primary selection via OSC 52 (auto-exiting copy mode on release), clickable window pills, top-bar scroll window cycling, session-pill tree picker, and double-click empty bar for a new window.
  - Fast navigation & scratchpad: prefix-less smart `Alt + Arrows` / `Alt + h/j/k/l` navigation (moves between panes when split and cycles windows at the edge), 1-indexed windows with `Alt + 1..9` direct jump (`Alt + 0` for window 10), repeatable `Prefix + H/J/K/L` pane resizing, and a toggleable floating persistent scratchpad terminal (`Prefix + Space`).
  - Native session persistence across reboots: automatic 5-minute background snapshots plus manual `Prefix + Ctrl-s` (save) and `Prefix + Ctrl-r` (restore) built directly into `agy-cockpit` (`--save-sessions` / `--restore-sessions`, zero external tmux plugins required).
  - Interactive theme switcher (`Prefix + T`) updating both `tmux` and `agy` simultaneously, plus a clickable `🔥` top-bar hot button and `Prefix + g` floating popup binding for [corona](https://github.com/original-el8/corona).

## Themes

Every theme enforces a strict 3-elevation monochrome surface family (`track_bg` < `pill_bg` < `hero_bg`) so pills remain visually unified while foregrounds, gauges, and animations carry semantic color:

![All 9 themes](assets/themes.png)

| Theme | Surface Family | Accents |
| --- | --- | --- |
| `amber` | Dark espresso charcoal | Avionics gold, phosphor ivory, copper, cool ice |
| `obsidian` | Pure neutral carbon-graphite | Silver, arctic cyan, amber |
| `cyberpunk` | Night City OLED-black | Cyber yellow, neon pink, electric cyan, acid green |
| `midnight` | Deep cobalt-slate | Ice-cyan, cobalt blue, violet, gold |
| `tokyo` | Violet-indigo | Neon magenta, hyper-blue, spring-teal, tangerine |
| `synthwave` | Deep plum-violet | Hot neon pink, laser cyan, sunset gold |
| `jade` | Deep emerald-pine | Luminous jade, seafoam, warm gold |
| `nord` | Desaturated polar-grey | Glacial frost, glacier blue, soft aurora |
| `catppuccin` | Warm Mocha velvet | Sapphire, lavender, mauve, peach |

Two pill endcap styles are supported:
- `round` (default): Powerline rounded semicircles (` … `, requires a Nerd Font or Powerline-patched font).
- `block`: Pure-Unicode half-block capsules (`▐ … ▌`, works in any monospace font).

## Laptop & Battery Mode

Battery telemetry is optional and controlled by `--battery <auto|on|off>` (or `AGY_STATUSLINE_BATTERY`):

![Laptop battery mode](assets/laptop.png)

- **`auto` (default)**: Detects laptop batteries automatically via `/sys/class/power_supply/BAT*` on Linux or `pmset -g batt` on macOS (alongside `sysctl` + `vm_stat` memory telemetry on macOS), and hides battery elements on battery-less desktops and workstations.
- **`on`**: Displays battery telemetry whenever a battery is reported.
- **`off`**: Disables battery polling and display completely.

On laptops without NVIDIA GPUs, Line 3 places a right-aligned battery gauge pill showing charge level, discharge/charge direction (`↓` / `↑`), live wattage (`W`), and remaining time (`4h20m` / `0h24m`). On NVIDIA-equipped laptops (such as RTX laptops), the right pill stays dedicated to GPU telemetry and a compact inline `BAT 74%↓ 18W` readout docks inside Line 3's left host vitals wing.

## Installation

### Quick Install (Prebuilt Binary)

Downloads the prebuilt release binary for `linux-x86_64`, `linux-aarch64`, or `macos-aarch64` with SHA-256 verification, installs `~/.local/bin/agy-cockpit` and `~/.tmux.conf` (backing up any existing `~/.tmux.conf`), and syncs any active `tmux` session:

```bash
curl -fsSL https://raw.githubusercontent.com/original-el8/agy-cockpit/main/install.sh | sh -s -- --theme cyberpunk
```

### Build from Source

Requires a Rust toolchain (`rustc` + `cargo`) on Linux (`aarch64` or `x86_64`) or macOS:

```bash
git clone https://github.com/original-el8/agy-cockpit.git
cd agy-cockpit
./install.sh --theme obsidian
```

Installer flags:
- `--statusline-only` — install `~/.local/bin/agy-cockpit` only
- `--tmux-only` — install `~/.tmux.conf` only
- `--from-source` — force building from source with `cargo`
- `--version <tag>` — install a specific GitHub Release tag (`latest` default)
- `--theme <name>` — set the initial theme
- `--caps <round|block>` — set the pill endcap style
- `--battery <auto|on|off>` — configure laptop battery display (`auto` default)

Enable the statusline inside `agy`:

```text
/statusline ~/.local/bin/agy-cockpit
```

## Switching Themes & Previewing

```bash
# Preview all 9 themes live in your terminal
~/.local/bin/agy-cockpit --themes

# Switch theme (updates both agy and any running tmux session)
~/.local/bin/agy-cockpit --set-theme cyberpunk

# Toggle pill caps (round | block)
~/.local/bin/agy-cockpit --set-caps round

# Configure laptop battery telemetry (auto | on | off)
~/.local/bin/agy-cockpit --set-battery auto

# List or hide individual HUD widgets (persists with --set-hide)
~/.local/bin/agy-cockpit --list-widgets
~/.local/bin/agy-cockpit --set-hide artifacts,sandbox

# Watch the live state animation cycle
~/.local/bin/agy-cockpit --demo --theme cyberpunk
```

Inside `tmux`, press `Ctrl-b` then `Shift-T` to open the centered theme and cap picker menu. Inside `agy`, `/statusline ~/.local/bin/agy-cockpit --theme <name>` also switches both `agy` and `tmux` automatically.

## Testing & Previews

```bash
cargo test
```

To regenerate the PNG previews in `assets/` (requires Pillow):

```bash
cargo build --release && python3 scripts/render_previews.py
```

## License

Apache License 2.0 — see [LICENSE](LICENSE).
