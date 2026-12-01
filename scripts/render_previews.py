#!/usr/bin/env python3
"""Render Retina PNG screenshots of agy-cockpit themes and modes directly from statusline.py."""

from __future__ import annotations

import importlib.util
import os
import re
import sys
from pathlib import Path
from typing import Any

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"

SPEC = importlib.util.spec_from_file_location("statusline", ROOT / "statusline.py")
assert SPEC and SPEC.loader
sl = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(sl)

FONT_REG_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
FONT_BOLD_PATH = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"

SGR_RE = re.compile(r"\033\[([0-9;]*)m")
SUBBLOCKS = {"▏": 1, "▎": 2, "▍": 3, "▌": 4, "▋": 5, "▊": 6, "▉": 7, "█": 8}

# Supersampled 2x terminal cell grid (downsampled to crisp 1x Retina PNG)
SCALE = 2
CELL_W = 9 * SCALE
CELL_H = 20 * SCALE
FONT_SIZE = 14 * SCALE


def _load_fonts() -> tuple[ImageFont.FreeTypeFont, ImageFont.FreeTypeFont, ImageFont.FreeTypeFont]:
    reg = ImageFont.truetype(FONT_REG_PATH, FONT_SIZE)
    bold = ImageFont.truetype(FONT_BOLD_PATH, FONT_SIZE)
    label = ImageFont.truetype(FONT_BOLD_PATH, 13 * SCALE)
    return reg, bold, label


def parse_ansi_line(
    line: str,
    default_fg: tuple[int, int, int],
    default_bg: tuple[int, int, int],
) -> list[tuple[str, tuple[int, int, int], tuple[int, int, int], bool]]:
    """Parse an ANSI TrueColor line into per-cell (char, fg, bg, bold) tuples."""
    cells: list[tuple[str, tuple[int, int, int], tuple[int, int, int], bool]] = []
    cur_fg = default_fg
    cur_bg = default_bg
    cur_bold = False
    i = 0
    n = len(line)
    while i < n:
        if line[i] == "\033":
            m = SGR_RE.match(line, i)
            if m:
                codes = [int(c) for c in m.group(1).split(";") if c] if m.group(1) else [0]
                k = 0
                while k < len(codes):
                    c = codes[k]
                    if c == 0:
                        cur_fg = default_fg
                        cur_bg = default_bg
                        cur_bold = False
                    elif c == 1:
                        cur_bold = True
                    elif c == 22:
                        cur_bold = False
                    elif c == 38 and k + 4 < len(codes) and codes[k + 1] == 2:
                        cur_fg = (codes[k + 2], codes[k + 3], codes[k + 4])
                        k += 4
                    elif c == 48 and k + 4 < len(codes) and codes[k + 1] == 2:
                        cur_bg = (codes[k + 2], codes[k + 3], codes[k + 4])
                        k += 4
                    k += 1
                i = m.end()
                continue
        cells.append((line[i], cur_fg, cur_bg, cur_bold))
        i += 1
    return cells


def draw_terminal_lines(
    draw: ImageDraw.ImageDraw,
    lines: list[str],
    x0: int,
    y0: int,
    canvas_bg: tuple[int, int, int],
    default_fg: tuple[int, int, int],
    font_reg: ImageFont.FreeTypeFont,
    font_bold: ImageFont.FreeTypeFont,
) -> None:
    """Rasterize ANSI lines with exact vector Powerline caps, chevrons, and sub-block bars."""
    stroke = max(1, int(round(1.4 * SCALE)))
    for row_idx, line in enumerate(lines):
        cy = y0 + row_idx * CELL_H
        cells = parse_ansi_line(line, default_fg, canvas_bg)
        for col_idx, (ch, fg_col, bg_col, is_bold) in enumerate(cells):
            cx = x0 + col_idx * CELL_W
            x1 = cx + CELL_W
            y1 = cy + CELL_H

            # Cell background fill (skip if canvas_bg)
            if bg_col != canvas_bg:
                draw.rectangle([cx, cy, x1, y1], fill=bg_col)

            # Vector Powerline rounded caps & chevron
            if ch == "\ue0b6":  # Left rounded semicircle pill cap
                r = CELL_H // 2
                draw.pieslice([cx, cy, cx + 2 * r, y1], 90, 270, fill=fg_col)
                if cx + r < x1:
                    draw.rectangle([cx + r, cy, x1, y1], fill=fg_col)
                continue
            if ch == "\ue0b4":  # Right rounded semicircle pill cap
                r = CELL_H // 2
                draw.pieslice([x1 - 2 * r, cy, x1, y1], 270, 90, fill=fg_col)
                if cx < x1 - r:
                    draw.rectangle([cx, cy, x1 - r, y1], fill=fg_col)
                continue
            if ch == "\ue0b0":  # Right-pointing Powerline chevron
                draw.polygon([(cx, cy), (x1, cy + CELL_H // 2), (cx, y1)], fill=fg_col)
                continue
            if ch == "▐":
                draw.rectangle([cx + CELL_W // 2, cy, x1, y1], fill=fg_col)
                continue
            if ch == "▌":
                draw.rectangle([cx, cy, cx + CELL_W // 2, y1], fill=fg_col)
                continue

            # Exact 1/8th-cell sub-block gauge fills
            if ch in SUBBLOCKS:
                frac = SUBBLOCKS[ch] / 8.0
                bw = max(1, int(round(CELL_W * frac)))
                pad_v = 2 * SCALE
                draw.rectangle([cx, cy + pad_v, cx + bw, y1 - pad_v], fill=fg_col)
                continue

            # Crisp box-drawing frame strokes
            mid_x = cx + CELL_W // 2
            mid_y = cy + CELL_H // 2
            if ch == "─":
                draw.line([(cx, mid_y), (x1, mid_y)], fill=fg_col, width=stroke)
                continue
            if ch == "│":
                draw.line([(mid_x, cy), (mid_x, y1)], fill=fg_col, width=stroke)
                continue
            if ch == "╭":
                draw.arc([mid_x, mid_y, x1 + (x1 - mid_x), y1 + (y1 - mid_y)], 180, 270, fill=fg_col, width=stroke)
                continue
            if ch == "╮":
                draw.arc([cx - (mid_x - cx), mid_y, mid_x, y1 + (y1 - mid_y)], 270, 360, fill=fg_col, width=stroke)
                continue
            if ch == "╰":
                draw.arc([mid_x, cy - (mid_y - cy), x1 + (x1 - mid_x), mid_y], 90, 180, fill=fg_col, width=stroke)
                continue
            if ch == "╯":
                draw.arc([cx - (mid_x - cx), cy - (mid_y - cy), mid_x, mid_y], 0, 90, fill=fg_col, width=stroke)
                continue
            if ch == "├":
                draw.line([(mid_x, cy), (mid_x, y1)], fill=fg_col, width=stroke)
                draw.line([(mid_x, mid_y), (x1, mid_y)], fill=fg_col, width=stroke)
                continue
            if ch == "┤":
                draw.line([(mid_x, cy), (mid_x, y1)], fill=fg_col, width=stroke)
                draw.line([(cx, mid_y), (mid_x, mid_y)], fill=fg_col, width=stroke)
                continue

            # Crisp vector geometric dots/icons that DejaVu renders unevenly
            if ch == "●":
                rad = int(3.4 * SCALE)
                draw.ellipse([mid_x - rad, mid_y - rad, mid_x + rad, mid_y + rad], fill=fg_col)
                continue
            if ch == "·":
                rad = int(1.5 * SCALE)
                draw.ellipse([mid_x - rad, mid_y - rad, mid_x + rad, mid_y + rad], fill=fg_col)
                continue
            if ch == "◆":
                rad = int(3.8 * SCALE)
                draw.polygon([(mid_x, mid_y - rad), (mid_x + rad, mid_y), (mid_x, mid_y + rad), (mid_x - rad, mid_y)], fill=fg_col)
                continue
            if ch == "⬡" or ch == "⬢":
                rad = int(4.2 * SCALE)
                pts = [
                    (mid_x, mid_y - rad),
                    (mid_x + int(rad * 0.88), mid_y - rad // 2),
                    (mid_x + int(rad * 0.88), mid_y + rad // 2),
                    (mid_x, mid_y + rad),
                    (mid_x - int(rad * 0.88), mid_y + rad // 2),
                    (mid_x - int(rad * 0.88), mid_y - rad // 2),
                ]
                if ch == "⬢":
                    draw.polygon(pts, fill=fg_col)
                else:
                    hex_w = max(1, int(round(1.25 * SCALE)))
                    draw.line(pts + [pts[0]], fill=fg_col, width=hex_w, joint="curve")
                continue
            if 0x2800 <= ord(ch) <= 0x28FF:
                bits = ord(ch) - 0x2800
                dot_r = max(1, int(round(1.25 * SCALE)))
                col_xs = (cx + int(round(CELL_W * 0.30)), cx + int(round(CELL_W * 0.70)))
                row_ys = (
                    cy + int(round(CELL_H * 0.22)),
                    cy + int(round(CELL_H * 0.41)),
                    cy + int(round(CELL_H * 0.60)),
                    cy + int(round(CELL_H * 0.79)),
                )
                bit_coords = (
                    (0x01, 0, 0), (0x02, 0, 1), (0x04, 0, 2), (0x40, 0, 3),
                    (0x08, 1, 0), (0x10, 1, 1), (0x20, 1, 2), (0x80, 1, 3),
                )
                for mask, bc, br in bit_coords:
                    if bits & mask:
                        bx, by = col_xs[bc], row_ys[br]
                        draw.ellipse([bx - dot_r, by - dot_r, bx + dot_r, by + dot_r], fill=fg_col)
                continue
            if ch == "✦" or ch == "✶" or ch == "✷":
                rad = int(4.6 * SCALE)
                ir = int(1.5 * SCALE)
                pts = [
                    (mid_x, mid_y - rad),
                    (mid_x + ir, mid_y - ir),
                    (mid_x + rad, mid_y),
                    (mid_x + ir, mid_y + ir),
                    (mid_x, mid_y + rad),
                    (mid_x - ir, mid_y + ir),
                    (mid_x - rad, mid_y),
                    (mid_x - ir, mid_y - ir),
                ]
                draw.polygon(pts, fill=fg_col)
                continue

            if ch == " ":
                continue

            font = font_bold if is_bold else font_reg
            draw.text((cx, cy + 2 * SCALE), ch, fill=fg_col, font=font)


def build_tmux_bar_ansi(theme_name: str, cols: int, show_activity: bool = True, host: str = "workstation") -> str:
    """Build an ANSI representation of the matching tmux top pill bar."""
    sl.apply_theme(theme_name, caps="round", honor_explicit=True)
    th = sl.THEMES[theme_name]
    pri_k, sec_k, _ = sl.TMUX_THEME_ACCENTS.get(theme_name, ("aqua", "blue", "ok"))
    pri = th[pri_k]
    sec = th[sec_k]

    sess = sl.render_pill(
        f"{sl.fg(pri)}{sl.BOLD}◈ {sl.fg(th['text'])}dev{sl.RESET}",
        th["hero_bg"],
    )
    w0 = sl.render_pill(
        f"{sl.fg(pri)}{sl.BOLD}● 0 {sl.fg(th['text'])}agy{sl.RESET}{sl.fg(sec)}·app{sl.RESET}",
        th["hero_bg"],
    )
    w1 = sl.render_pill(
        f"{sl.fg(pri)}{sl.BOLD}◆ {sl.RESET}{sl.fg(th['muted'])}1 {sl.fg(th['subtext'])}agy{sl.fg(th['muted'])}·bench{sl.RESET}",
        th["pill_bg"],
    )
    w2 = sl.render_pill(
        f"{sl.fg(th['muted'])}2 {sl.fg(th['subtext'])}shell{sl.RESET}",
        th["pill_bg"],
    )

    left = f"{sess} {w0} {w1} {w2}"

    right_parts: list[str] = []
    if show_activity:
        right_parts.append(
            sl.render_pill(
                f"{sl.fg(th['violet'])}{sl.BOLD}⣻ TOOL {sl.RESET}{sl.fg(th['text'])}14s{sl.RESET}",
                th["hero_bg"],
            )
        )
    right_parts.append(
        sl.render_pill(
            f"{sl.fg(pri)}{sl.BOLD}⬡ {sl.fg(sec)}{host}{sl.RESET}",
            th["pill_bg"],
        )
    )
    right_parts.append(
        sl.render_pill(
            f"{sl.fg(th['muted'])}Tue {sl.fg(th['text'])}{sl.BOLD}14:32{sl.RESET}",
            th["hero_bg"],
        )
    )
    right = " ".join(right_parts)
    gap = max(2, cols - sl.visible_len(left) - sl.visible_len(right))
    return f"{left}{' ' * gap}{right}"


def workstation_hw() -> dict[str, Any]:
    return {
        "host": "workstation",
        "cores": 64,
        "cpu_pct": 14.0,
        "cpu_hist": [6.0, 10.0, 18.0, 14.0],
        "load1": 3.2,
        "cpu_temp_c": 52.0,
        "mem": {"total": 256 * 1024**3, "used": 96 * 1024**3, "swap_total": 0, "swap_used": 0},
        "battery": None,
        "gpus": [
            {
                "index": 0,
                "name": "NVIDIA RTX PRO 6000 Blackwell Max-Q Workstation Edition",
                "short": "PRO6K",
                "util": 0.0,
                "mem_used": int(0.1 * 1024**3),
                "mem_total": int(96 * 1024**3),
                "temp_c": 38,
                "power_w": 8.0,
                "power_limit_w": 300.0,
            },
            {
                "index": 1,
                "name": "NVIDIA GB300",
                "short": "GB300",
                "util": 92.0,
                "mem_used": int(214 * 1024**3),
                "mem_total": int(251 * 1024**3),
                "temp_c": 61,
                "power_w": 740.0,
                "power_limit_w": 1300.0,
            },
        ],
        "gpu_hist": {"0": [0.0, 0.0, 0.0, 0.0], "1": [45.0, 78.0, 88.0, 92.0]},
        "host_power_w": 85.0,
        "total_power_w": 833.0,
        "total_power_cap_w": 1900.0,
    }


def laptop_hw(charging: bool = False) -> dict[str, Any]:
    return {
        "host": "macbook",
        "cores": 12,
        "cpu_pct": 18.0 if not charging else 42.0,
        "cpu_hist": [12.0, 18.0],
        "load1": 1.6,
        "cpu_temp_c": None,
        "mem": {"total": 36 * 1024**3, "used": 18 * 1024**3, "swap_total": 0, "swap_used": 0},
        "battery": (
            {"pct": 89.0, "status": "charging", "power_w": 38.0, "time_rem": "0h24m"}
            if charging
            else {"pct": 74.0, "status": "discharging", "power_w": 11.2, "time_rem": "4h20m"}
        ),
        "gpus": [],
        "gpu_hist": {},
        "host_power_w": None,
        "total_power_w": None,
        "total_power_cap_w": None,
    }


def sample_payload(cols: int, state: str = "working") -> dict[str, Any]:
    return {
        "terminal_width": cols,
        "agent_state": state,
        "model": {"id": "Gemini 4 Neon (High)", "display_name": "Gemini 4 Neon (High)"},
        "plan_tier": "Ultra",
        "cycle_mode": "auto",
        "vcs": {"type": "git", "branch": "main", "dirty": True},
        "context_window": {
            "used_percentage": 36.2,
            "context_window_size": 1048576,
            "current_usage": {"input_tokens": 280000, "cache_read_input_tokens": 99000},
        },
        "quota": {
            "gemini-5h": {"remaining_fraction": 0.72, "reset_in_seconds": 11420},
            "gemini-weekly": {"remaining_fraction": 0.89, "reset_in_seconds": 442800},
        },
    }


def _canvas_bg_for_theme(theme_name: str) -> tuple[int, int, int]:
    t = sl.THEMES[theme_name]["track_bg"]
    return (max(8, t[0] - 5), max(8, t[1] - 5), max(10, t[2] - 6))


def render_hero(path: Path) -> None:
    font_reg, font_bold, font_lbl = _load_fonts()
    cols = 132
    theme_name = "obsidian"
    canvas_bg = _canvas_bg_for_theme(theme_name)
    th = sl.THEMES[theme_name]

    tmux_line = build_tmux_bar_ansi(theme_name, cols - 2, show_activity=True, host="workstation")
    sl_lines = sl.render_statusline(
        sample_payload(cols, "tool_use"),
        now=100.3,
        hw_override=workstation_hw(),
        theme=theme_name,
        caps="round",
        honor_explicit=True,
    ).splitlines()

    pad_x = 20 * SCALE
    pad_y = 18 * SCALE
    chrome_h = 28 * SCALE
    mid_gap = 26 * SCALE
    width = pad_x * 2 + (cols - 2) * CELL_W
    height = chrome_h + pad_y * 2 + 4 * CELL_H + mid_gap

    img = Image.new("RGB", (width, height), canvas_bg)
    draw = ImageDraw.Draw(img)

    # Subtle window header chrome
    draw.rectangle([0, 0, width, chrome_h], fill=sl.lerp_rgb(canvas_bg, th["pill_bg"], 0.45))
    dot_y = chrome_h // 2
    for idx, col in enumerate(((255, 95, 86), (255, 189, 46), (39, 201, 63))):
        dx = 16 * SCALE + idx * 16 * SCALE
        r = 5 * SCALE
        draw.ellipse([dx - r, dot_y - r, dx + r, dot_y + r], fill=col)
    draw.text((76 * SCALE, 6 * SCALE), "agy-cockpit — tmux top bar + Antigravity CLI HUD (obsidian)", fill=th["muted"], font=font_lbl)

    # Top tmux bar
    y_tmux = chrome_h + pad_y
    draw_terminal_lines(draw, [tmux_line], pad_x, y_tmux, canvas_bg, th["text"], font_reg, font_bold)

    # Subtle prompt divider hint in center
    y_div = y_tmux + CELL_H + mid_gap // 2
    draw.line([(pad_x, y_div), (width - pad_x, y_div)], fill=sl.lerp_rgb(canvas_bg, th["border"], 0.35), width=SCALE)

    # Bottom 3-line agy HUD
    y_sl = y_tmux + CELL_H + mid_gap
    draw_terminal_lines(draw, sl_lines, pad_x, y_sl, canvas_bg, th["text"], font_reg, font_bold)

    out = img.resize((width // SCALE, height // SCALE), Image.Resampling.LANCZOS)
    out.save(path, optimize=True)


def render_themes_gallery(path: Path) -> None:
    font_reg, font_bold, font_lbl = _load_fonts()
    cols = 132
    order = ("amber", "obsidian", "midnight", "tokyo", "synthwave", "jade", "nord", "catppuccin")
    hw = workstation_hw()

    outer_bg = (9, 10, 14)
    outer_pad = 16 * SCALE
    card_pad_x = 16 * SCALE
    card_pad_y = 12 * SCALE
    title_h = 22 * SCALE
    gap_between_bars = 8 * SCALE
    card_gap = 12 * SCALE

    inner_w = (cols - 2) * CELL_W
    card_w = inner_w + card_pad_x * 2
    card_h = title_h + card_pad_y * 2 + 4 * CELL_H + gap_between_bars

    total_w = card_w + outer_pad * 2
    total_h = outer_pad * 2 + len(order) * card_h + (len(order) - 1) * card_gap

    img = Image.new("RGB", (total_w, total_h), outer_bg)
    draw = ImageDraw.Draw(img)

    for idx, tname in enumerate(order):
        th = sl.THEMES[tname]
        cbg = _canvas_bg_for_theme(tname)
        cx = outer_pad
        cy = outer_pad + idx * (card_h + card_gap)

        draw.rounded_rectangle(
            [cx, cy, cx + card_w, cy + card_h],
            radius=10 * SCALE,
            fill=cbg,
            outline=sl.lerp_rgb(cbg, th["border"], 0.55),
            width=SCALE,
        )

        # Theme title + description
        pri_k = sl.TMUX_THEME_ACCENTS.get(tname, ("aqua", "blue", "ok"))[0]
        title = tname.upper()
        draw.text((cx + card_pad_x, cy + 8 * SCALE), title, fill=th[pri_k], font=font_lbl)
        desc_x = cx + card_pad_x + int(font_lbl.getlength(title)) + 10 * SCALE
        draw.text((desc_x, cy + 8 * SCALE), f"—  {th['desc']}", fill=th["muted"], font=font_lbl)

        tmux_line = build_tmux_bar_ansi(tname, cols - 2, show_activity=(idx % 2 == 0), host="workstation")
        state = "working" if idx % 2 == 0 else "idle"
        sl_lines = sl.render_statusline(
            sample_payload(cols, state),
            now=100.3,
            hw_override=hw,
            theme=tname,
            caps="round",
            honor_explicit=True,
        ).splitlines()

        y_t = cy + title_h + card_pad_y // 2
        draw_terminal_lines(draw, [tmux_line], cx + card_pad_x, y_t, cbg, th["text"], font_reg, font_bold)
        y_s = y_t + CELL_H + gap_between_bars
        draw_terminal_lines(draw, sl_lines, cx + card_pad_x, y_s, cbg, th["text"], font_reg, font_bold)

    out = img.resize((total_w // SCALE, total_h // SCALE), Image.Resampling.LANCZOS)
    out.save(path, optimize=True)


def render_laptop_preview(path: Path) -> None:
    font_reg, font_bold, font_lbl = _load_fonts()
    cols = 128
    cases = [
        ("amber", "idle", False, "Laptop — on battery (amber)"),
        ("nord", "working", True, "Laptop — charging while working (nord)"),
    ]

    outer_bg = (9, 10, 14)
    outer_pad = 16 * SCALE
    card_pad_x = 16 * SCALE
    card_pad_y = 12 * SCALE
    title_h = 22 * SCALE
    card_gap = 12 * SCALE

    inner_w = (cols - 2) * CELL_W
    card_w = inner_w + card_pad_x * 2
    card_h = title_h + card_pad_y * 2 + 3 * CELL_H

    total_w = card_w + outer_pad * 2
    total_h = outer_pad * 2 + len(cases) * card_h + (len(cases) - 1) * card_gap

    img = Image.new("RGB", (total_w, total_h), outer_bg)
    draw = ImageDraw.Draw(img)

    for idx, (tname, state, charging, caption) in enumerate(cases):
        th = sl.THEMES[tname]
        cbg = _canvas_bg_for_theme(tname)
        cx = outer_pad
        cy = outer_pad + idx * (card_h + card_gap)

        draw.rounded_rectangle(
            [cx, cy, cx + card_w, cy + card_h],
            radius=10 * SCALE,
            fill=cbg,
            outline=sl.lerp_rgb(cbg, th["border"], 0.55),
            width=SCALE,
        )
        draw.text((cx + card_pad_x, cy + 8 * SCALE), caption, fill=th["subtext"], font=font_lbl)

        sl_lines = sl.render_statusline(
            sample_payload(cols, state),
            now=100.3,
            hw_override=laptop_hw(charging=charging),
            theme=tname,
            caps="round",
            battery="on",
            honor_explicit=True,
        ).splitlines()
        draw_terminal_lines(draw, sl_lines, cx + card_pad_x, cy + title_h + card_pad_y // 2, cbg, th["text"], font_reg, font_bold)

    out = img.resize((total_w // SCALE, total_h // SCALE), Image.Resampling.LANCZOS)
    out.save(path, optimize=True)


def main() -> None:
    ASSETS.mkdir(parents=True, exist_ok=True)
    render_hero(ASSETS / "hero.png")
    render_themes_gallery(ASSETS / "themes.png")
    render_laptop_preview(ASSETS / "laptop.png")
    for p in sorted(ASSETS.glob("*.png")):
        print(f"Generated {p} ({p.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
