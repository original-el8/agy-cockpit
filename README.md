# agy-cockpit

A 24-bit TrueColor pill-deck statusline for Antigravity CLI (`agy`) paired with a theme-synchronized `tmux` 3.4+ top bar.

Zero external Python dependencies: `statusline.py` uses only the Python 3 standard library plus direct `ctypes` calls into `libnvidia-ml.so.1` for local GPU telemetry.

## Components

- **`statusline.py`**: Three-line balanced full-width HUD (`╭─ … ─╮`, `├─ … ─┤`, `╰─ … ─╯`) rendered below the `agy` prompt box:
  - **Line 1 (`╭─ … ─╮`) — Gemini usage showcase**: Left hero brand pill (animated starburst, flowing aurora gradient, specular glint, and chasing chevrons while active) and subscription tier pill; right-aligned 5-hour / 1-week quota gauges with 1/8th-cell sub-block precision, elapsed-time pace hairlines, burn-rate cues, and reset countdowns.
  - **Line 2 (`├─ … ─┤`) — Session context & agent telemetry**: Left state-specific orbital spinners and kinetic arrow streams (`READY`, `WORK`, `THINK`, `TOOL`, `REVIEW`, `ERROR`), active model, and context window gauge with token counts; right-aligned cycle/vim mode badges, fast `.git/HEAD` branch indicator, and live subagent/task/artifact counters.
  - **Line 3 (`╰─ … ─╯`) — Local silicon telemetry**: Left host badge (`⬡`), `/proc/stat` delta CPU% with recessed rolling sparklines, CPU temperature, and `/proc/meminfo` RAM bar and GiB readout; right-aligned per-GPU compute sparklines + VRAM sub-block bars + temperature + wattage via `libnvidia-ml.so.1` (`nvmlDeviceGetMemoryInfo_v2`, degrading cleanly on unified-memory GPUs and CPU-only hosts), and aggregate system silicon power draw (`hwmon` socket power + GPU power).
- **`tmux.conf`**: Top-positioned floating Powerline pill bar (`status-position top`) matched to the active `agy` theme:
  - Live mode-aware session pill (`◈ <session>`, `▸ PREFIX`, `◈ COPY`, `↯ SYNC`).
  - Window pills with automatic directory disambiguation for `agy`/`bash`/`zsh` tabs (`0 agy·project`) and zoom markers (`⊕`).
  - Trackpad/mouse quality-of-life bindings: smooth 2-line scrollback scrolling, Option/Alt + scroll force-scrollback inside TUIs, non-jumping OSC 52 drag-to-copy, clickable window pills, top-bar scroll window cycling, session-pill tree picker, and double-click empty bar for a new window.
  - Interactive theme switcher (`Prefix + T`) updating both `tmux` and `agy` simultaneously, plus an optional `Prefix + g` floating popup binding for [corona](https://github.com/original-el8/corona).

## Themes

Every theme enforces a strict 3-elevation monochrome surface family (`track_bg` < `pill_bg` < `hero_bg`) so pills remain visually unified while foregrounds, gauges, and animations carry semantic color:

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

# Watch the live state animation cycle
~/.gemini/antigravity-cli/statusline.py --demo --theme amber
```

Inside `tmux`, press `Ctrl-b` then `Shift-T` to open the centered theme and cap picker menu. Inside `agy`, `/statusline ~/.gemini/antigravity-cli/statusline.py --theme <name>` also switches both `agy` and `tmux` automatically.

## Testing

```bash
python3 -m unittest discover -s tests -v
```

## License

MIT — see [LICENSE](LICENSE).
