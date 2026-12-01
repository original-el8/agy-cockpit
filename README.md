# agy-cockpit

A 24-bit TrueColor pill-deck statusline for Antigravity CLI (`agy`) paired with a theme-synchronized `tmux` 3.4+ top bar.

![agy-cockpit preview](assets/hero.png)

Zero external Python dependencies: `statusline.py` uses only the Python 3 standard library plus direct `ctypes` calls into `libnvidia-ml.so.1` for local GPU telemetry.

## Components

- **`statusline.py`**: Three-line balanced full-width HUD (`╭─ … ─╮`, `├─ … ─┤`, `╰─ … ─╯`) with a strict 3-surface grammar — lighter `hero_bg` for the three left header badges (`✦ GEMINI`, state, `⬡ host`), uniform `pill_bg` for all docked metadata wings (``) and all right-aligned gauge capsules, and deeply recessed `track_bg` for inset bars:
  - **Line 1 (`╭─ … ─╮`) — Gemini usage showcase**: Left compound pill (`✦ GEMINI  TIER`, with animated starburst, flowing aurora gradient, and specular glint while active); right unified quota pill (`5h │ 1w`) with 1/8th-cell sub-block bars, elapsed-time pace hairlines, burn-rate cues, and reset countdowns.
  - **Line 2 (`├─ … ─┤`) — Session context & agent telemetry**: Left compound pill (`STATE  Model · branch · mode · counters`, with fixed-width header badge and orbital spinner when active); right context window gauge pill (`ctx`).
  - **Line 3 (`╰─ … ─╯`) — Local host & silicon telemetry**: Left compound pill (`⬡ host  CPU · RAM · power/battery`); right unified GPU pill (`libnvidia-ml.so.1` `nvmlDeviceGetMemoryInfo_v2`) on GPU hosts where idle GPUs stay compact and active/loaded GPUs show VRAM gauges, temperatures, and live compute arrows — or a dedicated right-aligned battery gauge pill on GPU-less laptops.
- **`tmux.conf`**: Top-positioned floating Powerline pill bar (`status-position top`) matched to the active `agy` theme:
  - Live mode-aware session pill (`◈ <session>`, `▸ PREFIX`, `◈ COPY`, `↯ SYNC`).
  - Live 1-second `agy` activity & elapsed-time pill (`⣻ TOOL 14s` / `⠋ WORK 8s`) in the right top bar strictly for the focused pane (continuing to tick during silent in-flight tool calls and disappearing on `READY`), plus a per-window `◆` marker directly on any background window tab whose `agy` session is busy.
  - Window pills with automatic directory disambiguation for `agy`/`bash`/`zsh` tabs (`0 agy·project`) and zoom markers (`⊕`).
  - Trackpad/mouse quality-of-life bindings: smooth 2-line scrollback scrolling, Option/Alt + scroll force-scrollback inside TUIs, non-jumping OSC 52 drag-to-copy, clickable window pills, top-bar scroll window cycling, session-pill tree picker, and double-click empty bar for a new window.
  - Interactive theme switcher (`Prefix + T`) updating both `tmux` and `agy` simultaneously, plus an optional `Prefix + g` floating popup binding for [corona](https://github.com/original-el8/corona).

## Themes

Every theme enforces a strict 3-elevation monochrome surface family (`track_bg` < `pill_bg` < `hero_bg`) so pills remain visually unified while foregrounds, gauges, and animations carry semantic color:

![All 8 themes](assets/themes.png)

| Theme | Surface Family | Accents |
| --- | --- | --- |
| `midnight` | Deep cobalt-slate | Ice-cyan, cobalt blue, violet, gold |
| `obsidian` | Pure neutral carbon-graphite | Silver, arctic cyan, amber |
| `tokyo` | Violet-indigo | Neon magenta, hyper-blue, spring-teal, tangerine |
| `synthwave` | Deep plum-violet | Hot neon pink, laser cyan, sunset gold |
| `jade` | Deep emerald-pine | Luminous jade, seafoam, warm gold |
| `nord` | Desaturated polar-grey | Glacial frost, glacier blue, soft aurora |
| `catppuccin` | Warm Mocha velvet | Sapphire, lavender, mauve, peach |
| `amber` | Dark espresso charcoal | Avionics gold, phosphor ivory, copper, cool ice |

Two pill endcap styles are supported:
- `round` (default): Powerline rounded semicircles (` … `, requires a Nerd Font or Powerline-patched font).
- `block`: Pure-Unicode half-block capsules (`▐ … ▌`, works in any monospace font).

## Laptop & Battery Mode

Battery telemetry is optional and controlled by `--battery <auto|on|off>` (or `AGY_STATUSLINE_BATTERY`):

![Laptop battery mode](assets/laptop.png)

- **`auto` (default)**: Detects laptop batteries automatically via `/sys/class/power_supply/BAT*` on Linux or `pmset -g batt` on macOS (alongside `sysctl` + `vm_stat` memory telemetry on macOS), and hides battery elements on battery-less desktops and workstations.
- **`on`**: Displays battery telemetry whenever a battery is reported.
- **`off`**: Disables battery polling and display completely.

On laptops without NVIDIA GPUs, Line 3 places a right-aligned battery gauge pill showing charge level, discharge/charge direction (`↓` / `↑`), live wattage (`W`), and remaining time (`4h20m` / `0h24m`). On laptops that also report NVIDIA GPUs, the right pill stays dedicated to GPU telemetry and a compact inline `BAT 74%↓ 11W` readout docks inside Line 3's left host vitals wing.

## Installation

```bash
git clone https://github.com/original-el8/agy-cockpit.git
cd agy-cockpit
./install.sh --theme amber
```

Installer flags:
- `--statusline-only` — install `~/.gemini/antigravity-cli/statusline.py` only
- `--tmux-only` — install `~/.tmux.conf` only
- `--symlink` — symlink files directly from the repository checkout
- `--theme <name>` — set the initial theme
- `--caps <round|block>` — set the pill endcap style
- `--battery <auto|on|off>` — configure laptop battery display (`auto` default)

Enable the statusline inside `agy`:

```text
/statusline ~/.gemini/antigravity-cli/statusline.py
```

## Switching Themes & Previewing

```bash
# Preview all 8 themes live in your terminal
~/.gemini/antigravity-cli/statusline.py --themes

# Switch theme (updates both agy and any running tmux session)
~/.gemini/antigravity-cli/statusline.py --set-theme obsidian

# Toggle pill caps (round | block)
~/.gemini/antigravity-cli/statusline.py --set-caps round

# Configure laptop battery telemetry (auto | on | off)
~/.gemini/antigravity-cli/statusline.py --set-battery auto

# Watch the live state animation cycle
~/.gemini/antigravity-cli/statusline.py --demo --theme amber
```

Inside `tmux`, press `Ctrl-b` then `Shift-T` to open the centered theme and cap picker menu. Inside `agy`, `/statusline ~/.gemini/antigravity-cli/statusline.py --theme <name>` also switches both `agy` and `tmux` automatically.

## Testing & Previews

```bash
python3 -m unittest discover -s tests -v
```

To regenerate the PNG previews in `assets/` (requires Pillow):

```bash
python3 scripts/render_previews.py
```

## License

MIT — see [LICENSE](LICENSE).
