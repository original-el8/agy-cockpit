---
name: agy-cockpit-dev
description: >-
  Extend, customize, add or remove HUD widgets, hardware collectors, themes, or
  tmux integrations in agy-cockpit, and build or publish releases. Use when asked
  to modify the Antigravity CLI statusline, add/remove statusline metrics, add
  themes, adjust tmux.conf pill bindings, or release agy-cockpit.
---

# Developing and Customizing `agy-cockpit`

`agy-cockpit` is a standalone Rust 24-bit TrueColor 3-line HUD binary (`libc`-only dependency, sub-millisecond warm render, runtime `dlopen("libnvidia-ml.so.1")`) paired with a theme-synchronized `tmux` 3.4+ top bar.

## Module Map

| File | Responsibility |
| --- | --- |
| `src/main.rs` | CLI (`--theme`, `--caps`, `--battery`, `--hide`, `--set-*`, `--list-widgets`, `--themes`, `--demo`, `--tmux-activity`, `--sync-tmux`), stdin JSON render, unit tests |
| `src/widgets/mod.rs` | `HudConfig`, `WIDGET_CATALOG`, `render_statusline()`, shared rails/gauges/framing (`frame_hud_line`, `render_gauge`, `render_rail`, formatters, `fast_git_branch`) |
| `src/widgets/quota.rs` | Line 1: Gemini brand split-pill, Gemini quota bucket matcher, 5h / 1w sub-block gauges + pace hairlines |
| `src/widgets/session.rs` | Line 2: Fixed-width animated state badge, toggleable session metadata chips (`model`, `vcs`, `mode`, `vim`, `subagents`, `tasks`, `artifacts`, `queued`, `sandbox`), context window pill |
| `src/widgets/silicon.rs` | Line 3: Host vitals (`cpu`, `ram`, `power`, inline `battery`), unified NVIDIA GPU pill, right-aligned laptop battery gauge pill, responsive width profiles |
| `src/hw.rs` | Linux `/proc` + `/sys/class/hwmon` + `/sys/class/power_supply/BAT*`, macOS `sysctl` + `vm_stat` + `pmset`, `dlopen` NVML GPU query, 0.75s file cache |
| `src/state.rs` | Config/prefs paths, `settings.json` CLI flag sync, mtime precedence, per-pane agent state, `@agy_busy` window option, `--tmux-activity` 1s ticker |
| `src/session_store.rs` | Native tmux session persistence (`--save-sessions`, `--restore-sessions`, 5-minute silent auto-save to `tmux_sessions.json`) |
| `src/theme.rs` | 9 monochrome-surface themes, `CapStyle`, `BatteryMode`, gradients, pills/split-pills, `sync_tmux_theme()` |
| `src/json.rs` | Self-contained RFC 8259 JSON parser and serializer |
| `tmux.conf` | Top pill bar, `Alt` pane/window navigation (`Alt+Arrows`/`hjkl`, `Alt+0..9`), `Prefix+Space` scratchpad popup, `Prefix+Ctrl-s/r` session persistence, `Prefix+T` theme menu, `Prefix+g` `corona` popup |
| `install.sh` | POSIX `sh` installer supporting `curl | sh` prebuilt release downloads (SHA-256 verified) and local source builds |

## Design Invariants (Always Preserve)

1. **Strict 3-surface visual grammar**:
   - Terminal background: pure negative space between left and right pills.
   - `hero_bg` (lighter): ONLY the 3 left header badges (`✦ GEMINI`, state, `⬡ host`).
   - `pill_bg` (uniform darker): ALL left detail wings and ALL 3 right-aligned telemetry pills.
   - `track_bg` (deepest): recessed gauge wells only.
2. **Zero horizontal layout shift**: All 3 left header badges share one fixed width (`head_w`) across every agent state (`READY`, `WORK`, `THINK`, `TOOL`, `REVIEW`, `AUTH`, `INIT`, `ERROR`). Keep state icons to 1-cell Unicode glyphs (no wide emojis).
3. **`tmux` conditional syntax**: Never put commas inside `#[fg=...,bg=...]` inside tmux `#{?cond,true,false}` branches; always write separate `#[fg=...]#[bg=...]` tags or tmux treats the comma as a branch separator.

## Runtime Widget Toggling (No Recompile)

List all toggleable widget IDs:

```bash
agy-cockpit --list-widgets
```

- Temporarily hide widgets: `agy-cockpit --hide vcs,artifacts,power` or `AGY_STATUSLINE_HIDE=line3`.
- Persist hidden widgets: `agy-cockpit --set-hide vcs,artifacts` (clear with `--set-hide none`).
- Hiding `line3` automatically collapses the HUD to 2 lines and closes the bottom frame (`╰─ … ─╯`) on Line 2.

## Adding or Removing a HUD Widget

1. **Register the widget ID** in `WIDGET_CATALOG` (`src/widgets/mod.rs`).
2. **Add telemetry (if host-sourced)** in `src/hw.rs`:
   - Add the field to `HwSnapshot`, wire it in `to_json()` and `from_json()` (so the 0.75s hardware cache and `--hw-json` previews preserve it), and collect it in `collect_local_hw()`.
   - Gate OS-specific code with `#[cfg(target_os = "macos")]` / `#[cfg(not(target_os = "macos"))]`.
3. **Render the widget** in the matching line module:
   - Line 1: `src/widgets/quota.rs`
   - Line 2: `src/widgets/session.rs` (append to `meta2` guarded by `if cfg.enabled("<id>")`; overflow trimming automatically pops lowest-priority tail chips on narrow terminals)
   - Line 3: `src/widgets/silicon.rs` (guard with `cfg.enabled("<id>")` and verify all `LOCAL_PROFILES` fit without overflowing `frame_w`)
4. **Add a unit test** in `src/main.rs` checking visibility, `--hide`, zero layout shift, and narrow terminal widths (`64..160`).

## Adding or Editing a Theme

1. Add the `Theme` struct to `THEMES` in `src/theme.rs` obeying `track_bg < pill_bg < hero_bg`, with matching `tmux_accents`.
2. Add a menu entry to `bind T display-menu` in `tmux.conf`.
3. Add the theme metadata to `THEME_META` and `order` in `scripts/render_previews.py` and the table in `README.md`.
4. Mirror the identical palette in `corona/src/theme.rs` so `agy-cockpit`, `tmux`, and `corona` stay synchronized.

## Validation, Live Deploy & Release

```bash
# Run unit tests and build stripped release binary (verify zero warnings)
cargo test
cargo build --release

# Verify warm render latency (~1 ms target) and desktop output
echo '{"terminal_width":160,"agent_state":"idle"}' | ./target/release/agy-cockpit --no-sync

# Deploy live binary + tmux.conf and sync active tmux session
install -m 755 target/release/agy-cockpit ~/.local/bin/agy-cockpit
install -m 644 tmux.conf ~/.tmux.conf
tmux source-file ~/.tmux.conf && ~/.local/bin/agy-cockpit --sync-tmux

# Regenerate README previews (requires Pillow) and inspect visually
python3 scripts/render_previews.py
```

To publish a new prebuilt release (`linux-x86_64`, `linux-aarch64`, `macos-aarch64` via `.github/workflows/release.yml`), bump `version` in `Cargo.toml`, commit, tag, and push:

```bash
git tag -a vX.Y.Z -m "agy-cockpit vX.Y.Z"
git push origin main vX.Y.Z
```
