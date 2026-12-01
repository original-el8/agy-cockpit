#!/usr/bin/env python3
"""Antigravity CLI custom statusline — themed animated pill-deck Gemini & silicon HUD."""

from __future__ import annotations

import ctypes
import datetime
import json
import math
import os
import re
import shlex
import socket
import subprocess
import sys
import time
import unicodedata
from typing import Any

# ─── ANSI TrueColor Helpers ──────────────────────────────────────────────────
RESET = "\033[0m"
BOLD = "\033[1m"
DIM = "\033[2m"

# 1/8th-cell Unicode sub-blocks for ultra-smooth horizontal progress bars
BLOCKS = (" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█")
# 8-level vertical Unicode blocks for live rolling sparklines & load meters
SPARKS = ("▁", "▂", "▃", "▄", "▅", "▆", "▇", "█")

ANSI_RE = re.compile(r"\033\[[0-9;]*m")

RGB = tuple[int, int, int]

# ─── Curated Coherent Themes ─────────────────────────────────────────────────
# Every theme uses a strict 3-elevation monochrome surface family:
#   track_bg (inset OLED well) < pill_bg (uniform data pill) < hero_bg (anchor/active pill)
# Semantic color lives cleanly on foregrounds, gauges, and crisp left-edge accent strips (▐),
# eliminating clashing multi-colored pill backgrounds.

DEFAULT_THEME = "midnight"
DEFAULT_CAPS = "round"
DEFAULT_BATTERY_MODE = "auto"

BATTERY_MODES = frozenset({"auto", "on", "off"})

CAP_STYLES: dict[str, tuple[str, str]] = {
    "round": ("\ue0b6", "\ue0b4"),  # Powerline rounded semicircle pill caps ( ... )
    "block": ("▐", "▌"),            # Pure-Unicode beveled half-block fallback
}

THEMES: dict[str, dict[str, Any]] = {
    "midnight": {
        "desc": "Deep cobalt-slate glass with ice-cyan, violet & gold (colorblind-friendly)",
        "border": (66, 84, 122),
        "sep": (76, 94, 134),
        "muted": (128, 146, 182),
        "subtext": (176, 196, 230),
        "text": (230, 244, 255),
        "specular": (246, 252, 255),
        "track_bg": (14, 19, 32),
        "pill_bg": (25, 34, 56),
        "hero_bg": (36, 49, 80),
        "pace_tick": (110, 134, 178),
        "idle_bar": (58, 76, 114),
        "ok": (94, 234, 212),        # cool ice-teal (ready/ok)
        "aqua": (56, 217, 245),      # electric ice cyan
        "cyan": (56, 189, 248),      # sky cyan
        "blue": (108, 168, 255),     # cobalt ice
        "violet": (167, 139, 250),   # soft electric violet
        "amber": (251, 191, 36),     # warm gold
        "coral": (251, 113, 133),    # vibrant rose-coral
        "crimson": (244, 63, 94),    # alert crimson
        "gemini": ((96, 165, 250), (138, 148, 255), (174, 140, 252), (56, 217, 245)),
        "gemini_think": ((167, 139, 250), (212, 152, 255), (251, 191, 36), (56, 217, 245)),
        "gemini_tool": ((147, 112, 255), (96, 165, 250), (56, 217, 245), (94, 234, 212)),
        "silicon": ((94, 234, 212), (56, 217, 245), (108, 168, 255)),
        "usage": (
            (0.00, (94, 234, 212)),
            (0.32, (56, 200, 248)),
            (0.58, (118, 160, 255)),
            (0.76, (251, 191, 36)),
            (0.90, (251, 113, 133)),
            (1.00, (244, 63, 94)),
        ),
        "temp": (
            (0.00, (56, 189, 248)),
            (0.35, (94, 234, 212)),
            (0.62, (168, 212, 255)),
            (0.76, (251, 191, 36)),
            (0.90, (251, 113, 133)),
            (1.00, (244, 63, 94)),
        ),
    },
    "obsidian": {
        "desc": "Neutral carbon-graphite glass with silver, ice-cyan & amber accents",
        "border": (82, 88, 102),
        "sep": (92, 98, 114),
        "muted": (140, 148, 164),
        "subtext": (188, 196, 210),
        "text": (238, 242, 248),
        "specular": (252, 254, 255),
        "track_bg": (17, 19, 24),
        "pill_bg": (31, 35, 43),
        "hero_bg": (44, 49, 60),
        "pace_tick": (122, 130, 146),
        "idle_bar": (70, 76, 90),
        "ok": (94, 234, 212),
        "aqua": (86, 216, 240),
        "cyan": (96, 196, 248),
        "blue": (128, 178, 255),
        "violet": (180, 156, 252),
        "amber": (250, 196, 68),
        "coral": (250, 118, 136),
        "crimson": (244, 68, 96),
        "gemini": ((128, 178, 255), (164, 164, 255), (192, 156, 252), (86, 216, 240)),
        "gemini_think": ((180, 156, 252), (220, 168, 255), (250, 196, 68), (86, 216, 240)),
        "gemini_tool": ((162, 134, 252), (128, 178, 255), (86, 216, 240), (94, 234, 212)),
        "silicon": ((200, 214, 232), (128, 206, 244), (94, 234, 212)),
        "usage": (
            (0.00, (108, 228, 214)),
            (0.35, (86, 202, 245)),
            (0.60, (148, 172, 255)),
            (0.78, (250, 196, 68)),
            (0.90, (250, 118, 136)),
            (1.00, (244, 68, 96)),
        ),
        "temp": (
            (0.00, (96, 196, 248)),
            (0.35, (108, 228, 214)),
            (0.62, (192, 210, 232)),
            (0.76, (250, 196, 68)),
            (0.90, (250, 118, 136)),
            (1.00, (244, 68, 96)),
        ),
    },
    "tokyo": {
        "desc": "Tokyo Night violet-indigo glass with neon magenta, hyper-blue & spring-teal",
        "border": (86, 95, 137),
        "sep": (98, 108, 152),
        "muted": (138, 148, 194),
        "subtext": (182, 192, 232),
        "text": (212, 224, 255),
        "specular": (244, 248, 255),
        "track_bg": (22, 22, 34),
        "pill_bg": (38, 42, 66),
        "hero_bg": (56, 62, 96),
        "pace_tick": (122, 134, 184),
        "idle_bar": (72, 80, 118),
        "ok": (115, 218, 202),       # spring teal (#73daca)
        "aqua": (125, 207, 255),     # neon sky (#7dcfff)
        "cyan": (42, 195, 222),      # laser cyan (#2ac3de)
        "blue": (122, 162, 247),     # hyper blue (#7aa2f7)
        "violet": (210, 130, 255),   # vivid magenta-purple
        "amber": (255, 158, 100),    # neon tangerine (#ff9e64)
        "coral": (247, 118, 142),    # sakura pink (#f7768e)
        "crimson": (255, 76, 120),   # hot crimson
        "gemini": ((210, 130, 255), (187, 154, 247), (122, 162, 247), (115, 218, 202)),
        "gemini_think": ((247, 118, 142), (210, 130, 255), (255, 158, 100), (125, 207, 255)),
        "gemini_tool": ((210, 130, 255), (247, 118, 142), (125, 207, 255), (115, 218, 202)),
        "silicon": ((115, 218, 202), (125, 207, 255), (210, 130, 255)),
        "usage": (
            (0.00, (115, 218, 202)),
            (0.32, (125, 207, 255)),
            (0.58, (187, 154, 247)),
            (0.76, (255, 158, 100)),
            (0.90, (247, 118, 142)),
            (1.00, (255, 76, 120)),
        ),
        "temp": (
            (0.00, (125, 207, 255)),
            (0.35, (115, 218, 202)),
            (0.62, (187, 154, 247)),
            (0.76, (255, 158, 100)),
            (0.90, (247, 118, 142)),
            (1.00, (255, 76, 120)),
        ),
    },
    "synthwave": {
        "desc": "Outrun plum-violet glass with hot neon magenta, laser cyan & sunset gold",
        "border": (112, 72, 148),
        "sep": (128, 84, 166),
        "muted": (168, 132, 202),
        "subtext": (212, 184, 238),
        "text": (248, 234, 255),
        "specular": (255, 248, 255),
        "track_bg": (24, 14, 36),
        "pill_bg": (44, 25, 66),
        "hero_bg": (64, 36, 94),
        "pace_tick": (146, 102, 186),
        "idle_bar": (86, 52, 120),
        "ok": (0, 245, 212),         # laser cyan-mint
        "aqua": (56, 238, 255),      # electric cyan
        "cyan": (0, 224, 255),
        "blue": (142, 168, 255),
        "violet": (255, 92, 214),    # hot neon magenta
        "amber": (255, 198, 56),     # sunset gold
        "coral": (255, 102, 146),    # neon rose
        "crimson": (255, 46, 108),   # laser red-pink
        "gemini": ((255, 92, 214), (212, 116, 255), (56, 238, 255), (0, 245, 212)),
        "gemini_think": ((255, 198, 56), (255, 102, 146), (255, 92, 214), (56, 238, 255)),
        "gemini_tool": ((255, 92, 214), (255, 198, 56), (0, 245, 212), (56, 238, 255)),
        "silicon": ((0, 245, 212), (56, 238, 255), (255, 92, 214)),
        "usage": (
            (0.00, (0, 245, 212)),
            (0.32, (56, 238, 255)),
            (0.58, (255, 92, 214)),
            (0.76, (255, 198, 56)),
            (0.90, (255, 102, 146)),
            (1.00, (255, 46, 108)),
        ),
        "temp": (
            (0.00, (56, 238, 255)),
            (0.35, (0, 245, 212)),
            (0.62, (212, 146, 255)),
            (0.76, (255, 198, 56)),
            (0.90, (255, 102, 146)),
            (1.00, (255, 46, 108)),
        ),
    },
    "jade": {
        "desc": "Deep emerald-pine glass with luminous jade, seafoam & warm gold",
        "border": (56, 102, 92),
        "sep": (68, 118, 106),
        "muted": (118, 164, 152),
        "subtext": (168, 212, 198),
        "text": (228, 250, 242),
        "specular": (244, 255, 250),
        "track_bg": (11, 23, 21),
        "pill_bg": (21, 41, 37),
        "hero_bg": (31, 60, 54),
        "pace_tick": (94, 144, 132),
        "idle_bar": (46, 82, 74),
        "ok": (74, 238, 166),        # luminous emerald
        "aqua": (94, 242, 212),      # seafoam aqua
        "cyan": (86, 216, 238),      # crisp teal-cyan
        "blue": (122, 214, 236),
        "violet": (166, 238, 142),   # electric lime-jade
        "amber": (251, 196, 56),     # warm gold
        "coral": (251, 126, 118),    # warm coral
        "crimson": (244, 72, 94),    # alert crimson
        "gemini": ((74, 238, 166), (94, 242, 212), (86, 216, 238), (166, 238, 142)),
        "gemini_think": ((251, 196, 56), (166, 238, 142), (94, 242, 212), (86, 216, 238)),
        "gemini_tool": ((166, 238, 142), (74, 238, 166), (94, 242, 212), (251, 196, 56)),
        "silicon": ((166, 238, 142), (74, 238, 166), (94, 242, 212)),
        "usage": (
            (0.00, (74, 238, 166)),
            (0.32, (94, 242, 212)),
            (0.58, (166, 238, 142)),
            (0.76, (251, 196, 56)),
            (0.90, (251, 126, 118)),
            (1.00, (244, 72, 94)),
        ),
        "temp": (
            (0.00, (86, 216, 238)),
            (0.35, (94, 242, 212)),
            (0.62, (166, 238, 142)),
            (0.76, (251, 196, 56)),
            (0.90, (251, 126, 118)),
            (1.00, (244, 72, 94)),
        ),
    },
    "nord": {
        "desc": "Arctic polar-slate glass with frost cyan, glacier blue & aurora hues",
        "border": (78, 88, 110),
        "sep": (90, 102, 126),
        "muted": (136, 150, 174),
        "subtext": (184, 196, 216),
        "text": (232, 236, 244),
        "specular": (246, 249, 254),
        "track_bg": (28, 33, 44),
        "pill_bg": (42, 49, 64),
        "hero_bg": (55, 64, 82),
        "pace_tick": (120, 134, 160),
        "idle_bar": (74, 84, 106),
        "ok": (143, 188, 187),
        "aqua": (136, 192, 208),
        "cyan": (129, 161, 193),
        "blue": (129, 161, 193),
        "violet": (180, 142, 173),
        "amber": (235, 203, 139),
        "coral": (208, 135, 112),
        "crimson": (191, 97, 106),
        "gemini": ((129, 161, 193), (154, 152, 184), (180, 142, 173), (136, 192, 208)),
        "gemini_think": ((180, 142, 173), (235, 203, 139), (136, 192, 208), (143, 188, 187)),
        "gemini_tool": ((180, 142, 173), (129, 161, 193), (136, 192, 208), (143, 188, 187)),
        "silicon": ((143, 188, 187), (136, 192, 208), (129, 161, 193)),
        "usage": (
            (0.00, (143, 188, 187)),
            (0.32, (136, 192, 208)),
            (0.58, (129, 161, 193)),
            (0.76, (235, 203, 139)),
            (0.90, (208, 135, 112)),
            (1.00, (191, 97, 106)),
        ),
        "temp": (
            (0.00, (136, 192, 208)),
            (0.35, (143, 188, 187)),
            (0.62, (182, 194, 212)),
            (0.76, (235, 203, 139)),
            (0.90, (208, 135, 112)),
            (1.00, (191, 97, 106)),
        ),
    },
    "catppuccin": {
        "desc": "Catppuccin Mocha velvet glass with sapphire, lavender, mauve & peach",
        "border": (90, 94, 118),
        "sep": (102, 108, 134),
        "muted": (150, 156, 184),
        "subtext": (190, 198, 226),
        "text": (208, 218, 246),
        "specular": (242, 246, 255),
        "track_bg": (22, 22, 35),
        "pill_bg": (38, 39, 58),
        "hero_bg": (52, 54, 78),
        "pace_tick": (130, 136, 162),
        "idle_bar": (74, 78, 100),
        "ok": (148, 226, 213),
        "aqua": (137, 220, 235),
        "cyan": (116, 199, 236),
        "blue": (137, 180, 250),
        "violet": (203, 166, 247),
        "amber": (249, 226, 175),
        "coral": (250, 179, 135),
        "crimson": (243, 139, 168),
        "gemini": ((137, 180, 250), (180, 190, 254), (203, 166, 247), (137, 220, 235)),
        "gemini_think": ((203, 166, 247), (249, 226, 175), (250, 179, 135), (137, 220, 235)),
        "gemini_tool": ((203, 166, 247), (137, 180, 250), (116, 199, 236), (148, 226, 213)),
        "silicon": ((148, 226, 213), (137, 220, 235), (137, 180, 250)),
        "usage": (
            (0.00, (148, 226, 213)),
            (0.32, (116, 199, 236)),
            (0.58, (180, 190, 254)),
            (0.76, (249, 226, 175)),
            (0.90, (250, 179, 135)),
            (1.00, (243, 139, 168)),
        ),
        "temp": (
            (0.00, (116, 199, 236)),
            (0.35, (148, 226, 213)),
            (0.62, (186, 194, 222)),
            (0.76, (249, 226, 175)),
            (0.90, (250, 179, 135)),
            (1.00, (243, 139, 168)),
        ),
    },
    "amber": {
        "desc": "Avionics flight-deck charcoal with warm amber-gold, ivory & cool ice",
        "border": (100, 90, 76),
        "sep": (112, 100, 84),
        "muted": (156, 144, 128),
        "subtext": (204, 192, 174),
        "text": (246, 238, 224),
        "specular": (255, 250, 238),
        "track_bg": (19, 17, 15),
        "pill_bg": (36, 33, 28),
        "hero_bg": (50, 45, 38),
        "pace_tick": (140, 126, 106),
        "idle_bar": (80, 72, 62),
        "ok": (124, 212, 226),
        "aqua": (246, 192, 86),
        "cyan": (110, 202, 238),
        "blue": (132, 196, 240),
        "violet": (232, 162, 114),
        "amber": (248, 184, 62),
        "coral": (242, 122, 92),
        "crimson": (238, 78, 86),
        "gemini": ((248, 184, 62), (242, 152, 84), (246, 212, 136), (124, 212, 226)),
        "gemini_think": ((246, 212, 136), (248, 184, 62), (242, 122, 92), (124, 212, 226)),
        "gemini_tool": ((242, 152, 84), (248, 184, 62), (110, 202, 238), (124, 212, 226)),
        "silicon": ((246, 212, 136), (248, 184, 62), (232, 162, 114)),
        "usage": (
            (0.00, (124, 212, 226)),
            (0.35, (236, 206, 138)),
            (0.62, (248, 184, 62)),
            (0.80, (242, 128, 82)),
            (0.92, (240, 96, 90)),
            (1.00, (238, 68, 84)),
        ),
        "temp": (
            (0.00, (110, 202, 238)),
            (0.35, (158, 216, 218)),
            (0.62, (236, 206, 138)),
            (0.76, (248, 184, 62)),
            (0.90, (242, 122, 92)),
            (1.00, (238, 68, 84)),
        ),
    },
}


def _config_dir() -> str:
    env_dir = os.environ.get("AGY_CONFIG_DIR", "").strip()
    if env_dir:
        return os.path.expanduser(env_dir)
    default_dir = os.path.expanduser("~/.gemini/antigravity-cli")
    if os.path.isdir(default_dir):
        return default_dir
    return os.path.dirname(os.path.abspath(__file__))


def _prefs_path() -> str:
    return os.path.join(_config_dir(), "statusline_prefs.json")


def _load_prefs() -> dict[str, str]:
    try:
        with open(_prefs_path(), "r", encoding="utf-8") as f:
            data = json.load(f)
        if isinstance(data, dict):
            return {str(k): str(v) for k, v in data.items()}
    except (OSError, json.JSONDecodeError):
        pass
    legacy = os.path.join(_config_dir(), "statusline_theme")
    try:
        with open(legacy, "r", encoding="utf-8") as f:
            saved = f.readline().strip().lower()
        if saved in THEMES:
            return {"theme": saved}
    except OSError:
        pass
    return {}


def _save_prefs(updates: dict[str, str]) -> dict[str, str]:
    prefs = _load_prefs()
    prefs.update(updates)
    path = _prefs_path()
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = f"{path}.{os.getpid()}.tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(prefs, f, indent=2)
    os.replace(tmp, path)
    return prefs


def _settings_path() -> str:
    return os.path.join(_config_dir(), "settings.json")


def _read_settings_cli_flags() -> tuple[str | None, str | None]:
    """Extract --theme / --caps from settings.json statusLine.command if present."""
    try:
        with open(_settings_path(), "r", encoding="utf-8") as f:
            cfg = json.load(f)
        sl = cfg.get("statusLine") if isinstance(cfg, dict) else None
        cmd = sl.get("command") if isinstance(sl, dict) else None
        if not isinstance(cmd, str) or "statusline.py" not in cmd:
            return None, None
        tokens = shlex.split(cmd)
        th: str | None = None
        cp: str | None = None
        for i, tok in enumerate(tokens):
            if tok == "--theme" and i + 1 < len(tokens) and tokens[i + 1].lower() in THEMES:
                th = tokens[i + 1].lower()
            elif tok == "--caps" and i + 1 < len(tokens) and tokens[i + 1].lower() in CAP_STYLES:
                cp = tokens[i + 1].lower()
        return th, cp
    except (OSError, json.JSONDecodeError, ValueError):
        return None, None


def _update_settings_cli_flag(flag: str, value: str) -> None:
    """If settings.json pins flag on statusline.py, update it in place so agy stays in sync."""
    path = _settings_path()
    try:
        with open(path, "r", encoding="utf-8") as f:
            cfg = json.load(f)
        if not isinstance(cfg, dict):
            return
        sl = cfg.get("statusLine")
        if not isinstance(sl, dict):
            return
        cmd = sl.get("command")
        if not isinstance(cmd, str) or "statusline.py" not in cmd:
            return
        tokens = shlex.split(cmd)
        if flag not in tokens:
            return
        idx = tokens.index(flag)
        if idx + 1 < len(tokens):
            if tokens[idx + 1] == value:
                return
            tokens[idx + 1] = value
        else:
            tokens.append(value)
        sl["command"] = " ".join(tokens)
        tmp = f"{path}.{os.getpid()}.tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(cfg, f, indent=2)
            f.write("\n")
        os.replace(tmp, path)
    except (OSError, json.JSONDecodeError, ValueError):
        pass


def _prefs_newer_than_settings() -> bool:
    """Return True if statusline_prefs.json was updated more recently than settings.json."""
    try:
        p_mt = os.path.getmtime(_prefs_path())
    except OSError:
        return False
    try:
        s_mt = os.path.getmtime(_settings_path())
    except OSError:
        return True
    return p_mt >= s_mt


def resolve_theme_name(
    explicit: str | None = None,
    include_settings: bool = False,
    honor_explicit: bool = False,
) -> str:
    # For interactive previews (--demo / --themes / --sync-tmux), explicit flag always wins
    if honor_explicit and explicit and explicit.lower() in THEMES:
        return explicit.lower()

    # If --set-theme (e.g. tmux Ctrl-b T) was used more recently than /statusline in settings.json,
    # let statusline_prefs.json override a stale cached --theme flag in a running agy process.
    if not honor_explicit and _prefs_newer_than_settings():
        saved = _load_prefs().get("theme", "").strip().lower()
        if saved in THEMES:
            return saved

    if explicit and explicit.lower() in THEMES:
        return explicit.lower()
    env = os.environ.get("AGY_STATUSLINE_THEME", "").strip().lower()
    if env in THEMES:
        return env
    if include_settings:
        st_theme, _ = _read_settings_cli_flags()
        if st_theme:
            return st_theme
    saved = _load_prefs().get("theme", "").strip().lower()
    if saved in THEMES:
        return saved
    return DEFAULT_THEME


def resolve_cap_style(
    explicit: str | None = None,
    include_settings: bool = False,
    honor_explicit: bool = False,
) -> str:
    if honor_explicit and explicit and explicit.lower() in CAP_STYLES:
        return explicit.lower()

    if not honor_explicit and _prefs_newer_than_settings():
        saved = _load_prefs().get("caps", "").strip().lower()
        if saved in CAP_STYLES:
            return saved

    if explicit and explicit.lower() in CAP_STYLES:
        return explicit.lower()
    env = os.environ.get("AGY_STATUSLINE_CAPS", "").strip().lower()
    if env in CAP_STYLES:
        return env
    if include_settings:
        _, st_caps = _read_settings_cli_flags()
        if st_caps:
            return st_caps
    saved = _load_prefs().get("caps", "").strip().lower()
    if saved in CAP_STYLES:
        return saved
    return DEFAULT_CAPS


def resolve_battery_mode(
    explicit: str | None = None,
    include_settings: bool = False,
    honor_explicit: bool = False,
) -> str:
    if honor_explicit and explicit and explicit.lower() in BATTERY_MODES:
        return explicit.lower()
    if not honor_explicit and _prefs_newer_than_settings():
        saved = _load_prefs().get("battery", "").strip().lower()
        if saved in BATTERY_MODES:
            return saved
    if explicit and explicit.lower() in BATTERY_MODES:
        return explicit.lower()
    env = os.environ.get("AGY_STATUSLINE_BATTERY", "").strip().lower()
    if env in BATTERY_MODES:
        return env
    if include_settings:
        try:
            with open(_settings_path(), "r", encoding="utf-8") as f:
                cfg = json.load(f)
            cmd = (cfg.get("statusLine") or {}).get("command", "")
            tokens = shlex.split(cmd) if isinstance(cmd, str) else []
            for i, tok in enumerate(tokens):
                if tok == "--battery" and i + 1 < len(tokens) and tokens[i + 1].lower() in BATTERY_MODES:
                    return tokens[i + 1].lower()
        except (OSError, json.JSONDecodeError, ValueError):
            pass
    saved = _load_prefs().get("battery", "").strip().lower()
    if saved in BATTERY_MODES:
        return saved
    return DEFAULT_BATTERY_MODE


# Active theme palette globals (bound via apply_theme())
T: dict[str, Any] = THEMES[DEFAULT_THEME]
CAP_LEFT, CAP_RIGHT = CAP_STYLES[DEFAULT_CAPS]
CAPS_NAME = DEFAULT_CAPS
C_BORDER: RGB = T["border"]
C_SEP: RGB = T["sep"]
C_MUTED: RGB = T["muted"]
C_SUBTEXT: RGB = T["subtext"]
C_TEXT: RGB = T["text"]
C_SPECULAR: RGB = T["specular"]
C_TRACK_BG: RGB = T["track_bg"]
C_PILL_BG: RGB = T["pill_bg"]
C_PILL_HERO: RGB = T["hero_bg"]
C_PACE_TICK: RGB = T["pace_tick"]
C_IDLE_BAR: RGB = T["idle_bar"]
C_OK: RGB = T["ok"]
C_AQUA: RGB = T["aqua"]
C_CYAN: RGB = T["cyan"]
C_BLUE: RGB = T["blue"]
C_VIOLET: RGB = T["violet"]
C_AMBER: RGB = T["amber"]
C_CORAL: RGB = T["coral"]
C_CRIMSON: RGB = T["crimson"]
GEMINI_STOPS: tuple[RGB, ...] = T["gemini"]
GEMINI_THINK_STOPS: tuple[RGB, ...] = T["gemini_think"]
GEMINI_TOOL_STOPS: tuple[RGB, ...] = T["gemini_tool"]
SILICON_STOPS: tuple[RGB, ...] = T["silicon"]
USAGE_STOPS: tuple[tuple[float, RGB], ...] = T["usage"]
TEMP_STOPS: tuple[tuple[float, RGB], ...] = T["temp"]


def apply_theme(name: str | None = None, caps: str | None = None, honor_explicit: bool = False) -> str:
    global T, CAP_LEFT, CAP_RIGHT, CAPS_NAME
    global C_BORDER, C_SEP, C_MUTED, C_SUBTEXT, C_TEXT, C_SPECULAR
    global C_TRACK_BG, C_PILL_BG, C_PILL_HERO, C_PACE_TICK, C_IDLE_BAR
    global C_OK, C_AQUA, C_CYAN, C_BLUE, C_VIOLET, C_AMBER, C_CORAL, C_CRIMSON
    global GEMINI_STOPS, GEMINI_THINK_STOPS, GEMINI_TOOL_STOPS, SILICON_STOPS
    global USAGE_STOPS, TEMP_STOPS

    resolved = resolve_theme_name(name, honor_explicit=honor_explicit)
    CAPS_NAME = resolve_cap_style(caps, honor_explicit=honor_explicit)
    CAP_LEFT, CAP_RIGHT = CAP_STYLES[CAPS_NAME]
    T = THEMES[resolved]
    C_BORDER = T["border"]
    C_SEP = T["sep"]
    C_MUTED = T["muted"]
    C_SUBTEXT = T["subtext"]
    C_TEXT = T["text"]
    C_SPECULAR = T["specular"]
    C_TRACK_BG = T["track_bg"]
    C_PILL_BG = T["pill_bg"]
    C_PILL_HERO = T["hero_bg"]
    C_PACE_TICK = T["pace_tick"]
    C_IDLE_BAR = T["idle_bar"]
    C_OK = T["ok"]
    C_AQUA = T["aqua"]
    C_CYAN = T["cyan"]
    C_BLUE = T["blue"]
    C_VIOLET = T["violet"]
    C_AMBER = T["amber"]
    C_CORAL = T["coral"]
    C_CRIMSON = T["crimson"]
    GEMINI_STOPS = T["gemini"]
    GEMINI_THINK_STOPS = T["gemini_think"]
    GEMINI_TOOL_STOPS = T["gemini_tool"]
    SILICON_STOPS = T["silicon"]
    USAGE_STOPS = T["usage"]
    TEMP_STOPS = T["temp"]
    return resolved


# Animation frames (all verified 1-cell Unicode: eaw N/A, zero emoji width jitter)
STAR_WORK_FRAMES = ("✦", "✧", "✶", "✷", "✸", "✷", "✶", "✧")
STAR_THINK_FRAMES = ("✦", "◈", "◇", "◈")
STAR_TOOL_FRAMES = ("✦", "❖", "✶", "✧")
STAR_INIT_FRAMES = ("◇", "◈", "✦", "◈")

SPIN_WORK = ("⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏")
SPIN_THINK = ("⠋", "⠙", "⠚", "⠞", "⠖", "⠦", "⠴", "⠲", "⠳", "⠓")
SPIN_TOOL = ("⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷")
SPIN_REVIEW = ("◈", "◇", "◆", "◇")
SPIN_INIT = ("◇", "◈", "◆", "◈")

ACTIVE_STATES = frozenset({
    "working",
    "thinking",
    "tool_use",
    "reviewing",
    "authenticating",
    "initializing",
})

FIVE_HOURS_SECS = 5 * 3600
ONE_WEEK_SECS = 7 * 86400
HW_CACHE_TTL = 0.75
SPARK_HISTORY_LEN = 6


def fg(rgb: RGB) -> str:
    return f"\033[38;2;{rgb[0]};{rgb[1]};{rgb[2]}m"


def bg(rgb: RGB) -> str:
    return f"\033[48;2;{rgb[0]};{rgb[1]};{rgb[2]}m"


def rgb_hex(rgb: RGB) -> str:
    return f"#{rgb[0]:02X}{rgb[1]:02X}{rgb[2]:02X}"


# Signature tmux primary/secondary/copy accents per theme
TMUX_THEME_ACCENTS: dict[str, tuple[str, str, str]] = {
    "midnight": ("aqua", "blue", "ok"),
    "obsidian": ("aqua", "subtext", "ok"),
    "tokyo": ("blue", "violet", "ok"),
    "synthwave": ("violet", "ok", "aqua"),
    "jade": ("ok", "aqua", "cyan"),
    "nord": ("aqua", "blue", "ok"),
    "catppuccin": ("violet", "blue", "ok"),
    "amber": ("amber", "violet", "ok"),
}


def _agent_state_path() -> str:
    base = os.path.join(_config_dir(), "cache")
    if os.path.isdir(base) and os.access(base, os.W_OK):
        return os.path.join(base, "statusline_agent_state.json")
    uid = os.getuid() if hasattr(os, "getuid") else 0
    return f"/tmp/agy_statusline_agent_state_{uid}.json"


def _pid_alive(pid: int) -> bool:
    if pid <= 1:
        return False
    return os.path.exists(f"/proc/{pid}")


def _ancestor_agent_pid() -> int:
    """Walk up past short-lived `sh -c` wrappers to find the persistent parent agent PID."""
    pid = os.getppid()
    for _ in range(4):
        if pid <= 1:
            break
        try:
            with open(f"/proc/{pid}/comm", "r", encoding="utf-8") as f:
                comm = f.readline().strip().lower()
            if comm not in ("sh", "bash", "dash", "zsh"):
                return pid
            with open(f"/proc/{pid}/stat", "r", encoding="utf-8") as f:
                stat = f.readline()
            rparen = stat.rfind(")")
            if rparen < 0:
                break
            fields = stat[rparen + 2 :].split()
            if len(fields) < 2:
                break
            pid = int(fields[1])
        except (OSError, ValueError):
            break
    return pid


def _set_tmux_window_busy(pane_id: str, busy: bool) -> None:
    """Set or clear the per-window @agy_busy user option for pane_id's tmux window."""
    if not pane_id or not pane_id.startswith("%") or not os.environ.get("TMUX"):
        return
    if busy:
        cmd = ["tmux", "set-option", "-wq", "-t", pane_id, "@agy_busy", "1"]
    else:
        cmd = ["tmux", "set-option", "-wuq", "-t", pane_id, "@agy_busy"]
    try:
        subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=0.5)
    except (OSError, subprocess.SubprocessError):
        pass


def _record_agent_state(state: str, now: float) -> None:
    """Record live agent state per tmux pane and mirror busy state onto its window tab."""
    if not os.environ.get("TMUX"):
        return
    pane_id = os.environ.get("TMUX_PANE") or "default"
    s = (state or "idle").lower()
    path = _agent_state_path()

    store: dict[str, Any] = {}
    try:
        with open(path, "r", encoding="utf-8") as f:
            loaded = json.load(f)
        if isinstance(loaded, dict):
            store = loaded
    except (OSError, json.JSONDecodeError):
        store = {}

    panes = store.get("panes")
    if not isinstance(panes, dict):
        panes = {}

    prev = panes.get(pane_id) if isinstance(panes.get(pane_id), dict) else {}
    prev_state = str(prev.get("state") or "idle").lower()
    prev_active = prev_state in ACTIVE_STATES
    cur_active = s in ACTIVE_STATES

    if cur_active:
        since = float(prev.get("since")) if (prev_active and isinstance(prev.get("since"), (int, float))) else now
        state_since = float(prev.get("state_since")) if (prev_state == s and isinstance(prev.get("state_since"), (int, float))) else now
        panes[pane_id] = {
            "state": s,
            "since": since,
            "state_since": state_since,
            "updated_at": now,
            "ppid": _ancestor_agent_pid(),
        }
        if not prev_active:
            _set_tmux_window_busy(pane_id, True)
    else:
        panes.pop(pane_id, None)
        if prev_active:
            _set_tmux_window_busy(pane_id, False)

    # Prune exited agy processes or stale entries (> 30m)
    pruned: dict[str, Any] = {}
    for k, entry in panes.items():
        if not isinstance(entry, dict):
            continue
        upd = entry.get("updated_at")
        stale = not isinstance(upd, (int, float)) or (now - upd) > 1800
        ppid = entry.get("ppid")
        dead = isinstance(ppid, int) and not _pid_alive(ppid)
        if stale or dead:
            _set_tmux_window_busy(k, False)
            continue
        pruned[k] = entry

    try:
        tmp = f"{path}.{os.getpid()}.tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump({"panes": pruned}, f)
        os.replace(tmp, path)
    except OSError:
        pass


def fmt_elapsed_compact(seconds: float) -> str:
    s = int(max(0, seconds))
    if s < 60:
        return f"{s}s"
    m, rem = divmod(s, 60)
    if m < 60:
        return f"{m}m{rem:02d}s"
    h, m = divmod(m, 60)
    return f"{h}h{m:02d}m"


def render_tmux_activity_pill(current_pane: str = "", now: float | None = None) -> str:
    """Render a live ticking tmux top-bar activity pill strictly for the focused pane."""
    if now is None:
        now = time.time()
    path = _agent_state_path()
    try:
        with open(path, "r", encoding="utf-8") as f:
            store = json.load(f)
    except (OSError, json.JSONDecodeError):
        return ""

    panes = store.get("panes") if isinstance(store, dict) else None
    if not isinstance(panes, dict) or not panes:
        return ""

    # Prune any dead/stale background panes so their window tab markers clear promptly
    live_panes: dict[str, dict[str, Any]] = {}
    changed = False
    for pid_key, entry in panes.items():
        if not isinstance(entry, dict):
            changed = True
            continue
        st = str(entry.get("state") or "").lower()
        upd = entry.get("updated_at")
        ppid = entry.get("ppid")
        if (
            st not in ACTIVE_STATES
            or not isinstance(upd, (int, float))
            or (now - upd) > 1800
            or (isinstance(ppid, int) and not _pid_alive(ppid))
        ):
            _set_tmux_window_busy(pid_key, False)
            changed = True
            continue
        live_panes[pid_key] = entry

    if changed:
        try:
            tmp = f"{path}.{os.getpid()}.tmp"
            with open(tmp, "w", encoding="utf-8") as f:
                json.dump({"panes": live_panes}, f)
            os.replace(tmp, path)
        except OSError:
            pass

    if not current_pane or current_pane not in live_panes:
        return ""

    chosen = live_panes[current_pane]

    tkey = resolve_theme_name(include_settings=True)
    ckey = resolve_cap_style(include_settings=True)
    th = THEMES[tkey]
    cap_l, cap_r = CAP_STYLES[ckey]
    hero = rgb_hex(th["hero_bg"])
    text = rgb_hex(th["text"])

    st = str(chosen.get("state") or "working").lower()
    step = int(now)  # Advances cleanly on every 1-second tmux status-interval tick
    if st == "tool_use":
        icon = SPIN_TOOL[step % len(SPIN_TOOL)]
        lbl = "TOOL"
        accent = rgb_hex(th["violet"])
    elif st == "thinking":
        icon = SPIN_THINK[step % len(SPIN_THINK)]
        lbl = "THINK"
        accent = rgb_hex(th["amber"])
    elif st == "reviewing":
        icon = SPIN_REVIEW[step % len(SPIN_REVIEW)]
        lbl = "REVIEW"
        accent = rgb_hex(th["amber"])
    elif st in ("authenticating", "initializing"):
        icon = SPIN_INIT[step % len(SPIN_INIT)]
        lbl = "AUTH" if st == "authenticating" else "INIT"
        accent = rgb_hex(th["cyan"])
    else:
        icon = SPIN_WORK[step % len(SPIN_WORK)]
        lbl = "WORK"
        accent = rgb_hex(th["aqua"])

    since = float(chosen.get("since") or now)
    elapsed = fmt_elapsed_compact(now - since)

    return (
        f"#[fg={hero}]#[bg=default]{cap_l}"
        f"#[fg={accent}]#[bg={hero}]#[bold] {icon} {lbl} "
        f"#[fg={text}]#[nobold]{elapsed} "
        f"#[fg={hero}]#[bg=default]{cap_r} "
    )


def _tmux_sync_state_path() -> str:
    base = os.path.join(_config_dir(), "cache")
    if os.path.isdir(base) and os.access(base, os.W_OK):
        return os.path.join(base, "statusline_tmux_state")
    uid = os.getuid() if hasattr(os, "getuid") else 0
    return f"/tmp/agy_statusline_tmux_state_{uid}"


def sync_tmux_theme(
    theme_name: str,
    caps_name: str = DEFAULT_CAPS,
    force: bool = False,
) -> bool:
    """Sync the running tmux server's top pill bar, borders & menus to match theme_name."""
    if not os.environ.get("TMUX"):
        return False

    tkey = theme_name if theme_name in THEMES else DEFAULT_THEME
    ckey = caps_name if caps_name in CAP_STYLES else DEFAULT_CAPS
    stamp = f"{tkey}:{ckey}:{os.environ.get('TMUX', '')}"
    state_path = _tmux_sync_state_path()

    if not force:
        try:
            with open(state_path, "r", encoding="utf-8") as f:
                if f.readline().strip() == stamp:
                    return True
        except OSError:
            pass

    th = THEMES[tkey]
    cap_l, cap_r = CAP_STYLES[ckey]
    pri_k, sec_k, copy_k = TMUX_THEME_ACCENTS.get(tkey, ("aqua", "blue", "ok"))

    track = rgb_hex(th["track_bg"])
    pill = rgb_hex(th["pill_bg"])
    hero = rgb_hex(th["hero_bg"])
    border = rgb_hex(th["border"])
    inactive_border = rgb_hex(lerp_rgb(th["track_bg"], th["border"], 0.45))
    muted = rgb_hex(th["muted"])
    sub = rgb_hex(th["subtext"])
    text = rgb_hex(th["text"])
    primary = rgb_hex(th[pri_k])
    secondary = rgb_hex(th[sec_k])
    copy_col = rgb_hex(th[copy_k])
    sync_col = rgb_hex(th["coral"])
    home_dir = os.path.expanduser("~")

    status_left = (
        f"#{{?client_prefix,"
        f"#[fg={primary}]#[bg=default]{cap_l}#[fg={track}]#[bg={primary}]#[bold] ▸ PREFIX #[nobold]#[fg={primary}]#[bg=default]{cap_r},"
        f"#{{?pane_in_mode,"
        f"#[fg={copy_col}]#[bg=default]{cap_l}#[fg={track}]#[bg={copy_col}]#[bold] ◈ COPY #[nobold]#[fg={copy_col}]#[bg=default]{cap_r},"
        f"#{{?pane_synchronized,"
        f"#[fg={sync_col}]#[bg=default]{cap_l}#[fg={track}]#[bg={sync_col}]#[bold] ↯ SYNC #[nobold]#[fg={sync_col}]#[bg=default]{cap_r},"
        f"#[fg={hero}]#[bg=default]{cap_l}#[fg={primary}]#[bg={hero}]#[bold] ◈ #[fg={text}]#S #[nobold]#[fg={hero}]#[bg=default]{cap_r}}}}}}} "
    )

    dir_cond = (
        f"#{{?#{{||:#{{==:#W,agy}},#{{||:#{{==:#W,bash}},#{{==:#W,zsh}}}}}},"
        f"#[fg={muted}]·#{{?#{{==:#{{pane_current_path}},{home_dir}}},~,#{{b:pane_current_path}}}},}}"
    )
    dir_cond_active = (
        f"#{{?#{{||:#{{==:#W,agy}},#{{||:#{{==:#W,bash}},#{{==:#W,zsh}}}}}},"
        f"#[fg={secondary}]#[nobold]·#{{?#{{==:#{{pane_current_path}},{home_dir}}},~,#{{b:pane_current_path}}}},}}"
    )

    win_fmt = (
        f"#[fg={pill}]#[bg=default]{cap_l}"
        f"#{{?@agy_busy,#[fg={primary}]#[bg={pill}]#[bold] ◆ #[nobold]#[fg={muted}]#I ,#[fg={muted}]#[bg={pill}] #I }}"
        f"#[fg={sub}]#[bg={pill}]#W{dir_cond}"
        f"#{{?window_zoomed_flag, #[fg={secondary}]⊕,}} "
        f"#[fg={pill}]#[bg=default]{cap_r}"
    )

    win_cur_fmt = (
        f"#[fg={hero}]#[bg=default]{cap_l}"
        f"#[fg={primary}]#[bg={hero}]#[bold] ● #I "
        f"#[fg={text}]#[bg={hero}]#[bold]#W{dir_cond_active}"
        f"#{{?window_zoomed_flag, #[fg={copy_col}]#[bold]⊕,}} "
        f"#[nobold]#[fg={hero}]#[bg=default]{cap_r}"
    )

    status_right = (
        f"#(~/.gemini/antigravity-cli/statusline.py --tmux-activity #{{pane_id}})"
        f"#[fg={pill}]#[bg=default]{cap_l}#[fg={primary}]#[bg={pill}]#[bold] ⬡ #[fg={secondary}]#h #[nobold]#[fg={pill}]#[bg=default]{cap_r} "
        f"#[fg={hero}]#[bg=default]{cap_l}#[fg={muted}]#[bg={hero}] %a #[fg={text}]#[bold]%H:%M #[nobold]#[fg={hero}]#[bg=default]{cap_r}"
    )

    settings: list[tuple[str, str]] = [
        ("status-interval", "1"),
        ("status-style", f"bg=default,fg={sub}"),
        ("status-left", status_left),
        ("window-status-format", win_fmt),
        ("window-status-current-format", win_cur_fmt),
        ("window-status-activity-style", f"fg={primary},bg=default"),
        ("window-status-bell-style", f"fg={sync_col},bg=default,bold"),
        ("status-right", status_right),
        ("pane-border-style", f"fg={inactive_border}"),
        ("pane-active-border-style", f"fg={primary}"),
        ("message-style", f"bg={hero},fg={primary},bold"),
        ("message-command-style", f"bg={pill},fg={copy_col},bold"),
        ("mode-style", f"bg={hero},fg={primary},bold"),
        ("menu-style", f"bg={pill},fg={text}"),
        ("menu-selected-style", f"bg={primary},fg={track},bold"),
        ("menu-border-style", f"fg={border},bg={pill}"),
        ("popup-border-style", f"fg={border}"),
        ("clock-mode-colour", primary),
    ]

    # Apply every option in a single fast tmux invocation
    cmd: list[str] = ["tmux"]
    for idx, (opt, val) in enumerate(settings):
        if idx > 0:
            cmd.append(";")
        cmd.extend(["set-option", "-g", opt, val])

    try:
        res = subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=1.5)
        if res.returncode != 0:
            return False
    except (OSError, subprocess.SubprocessError):
        return False

    try:
        tmp = f"{state_path}.{os.getpid()}.tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            f.write(f"{stamp}\n")
        os.replace(tmp, state_path)
    except OSError:
        pass
    return True


def visible_len(s: str) -> int:
    """Display column width of an ANSI-styled string."""
    plain = ANSI_RE.sub("", s)
    width = 0
    for ch in plain:
        if unicodedata.combining(ch):
            continue
        width += 2 if unicodedata.east_asian_width(ch) in ("W", "F") else 1
    return width


def lerp_rgb(a: RGB, b: RGB, t: float) -> RGB:
    t = max(0.0, min(1.0, t))
    return (
        int(round(a[0] + (b[0] - a[0]) * t)),
        int(round(a[1] + (b[1] - a[1]) * t)),
        int(round(a[2] + (b[2] - a[2]) * t)),
    )


def render_pill(
    content: str,
    pill_bg: RGB | None = None,
    accent: RGB | None = None,
    tight: bool = False,
) -> str:
    """Wrap content in a smooth Powerline rounded pill ( ... ) or beveled block capsule."""
    surface = C_PILL_BG if pill_bg is None else pill_bg
    bg_seq = bg(surface)
    body = content.replace(RESET, f"{RESET}{bg_seq}")
    pad = "" if tight else " "
    if CAPS_NAME == "round":
        return f"{fg(surface)}{CAP_LEFT}{RESET}{bg_seq}{pad}{body}{pad}{RESET}{fg(surface)}{CAP_RIGHT}{RESET}"
    left_col = accent if accent is not None else surface
    return f"{fg(left_col)}{CAP_LEFT}{RESET}{bg_seq}{pad}{body}{pad}{RESET}{fg(surface)}{CAP_RIGHT}{RESET}"


def render_split_pill(
    head: str,
    tail: str,
    head_bg: RGB | None = None,
    tail_bg: RGB | None = None,
    tight: bool = False,
) -> str:
    """Two-tone compound pill:  head  tail  (round) or ▐ head │ tail ▌ (block).

    Keeps a deliberate 2-surface grammar: lighter hero_bg for left anchor headers and
    uniform pill_bg for all secondary metadata and right-side telemetry modules.
    """
    h_surf = C_PILL_HERO if head_bg is None else head_bg
    t_surf = C_PILL_BG if tail_bg is None else tail_bg
    if not tail:
        return render_pill(head, h_surf, tight=tight)

    h_bg = bg(h_surf)
    t_bg = bg(t_surf)
    h_body = head.replace(RESET, f"{RESET}{h_bg}")
    t_body = tail.replace(RESET, f"{RESET}{t_bg}")
    pad = "" if tight else " "

    if CAPS_NAME == "round":
        sep = f"{RESET}{fg(h_surf)}{t_bg}\ue0b0{RESET}{t_bg}"
        return (
            f"{fg(h_surf)}{CAP_LEFT}{RESET}{h_bg}{pad}{h_body}{pad}"
            f"{sep}{pad}{t_body}{pad}{RESET}{fg(t_surf)}{CAP_RIGHT}{RESET}"
        )

    sep = f"{RESET}{t_bg} {fg(C_SEP)}│{RESET}{t_bg} "
    return (
        f"{fg(h_surf)}{CAP_LEFT}{RESET}{h_bg}{pad}{h_body}{pad}"
        f"{sep}{t_body}{pad}{RESET}{fg(t_surf)}{CAP_RIGHT}{RESET}"
    )


def sample_gradient(stops: tuple[tuple[float, RGB], ...], t: float) -> RGB:
    t = max(0.0, min(1.0, t))
    for i in range(len(stops) - 1):
        t0, c0 = stops[i]
        t1, c1 = stops[i + 1]
        if t <= t1:
            span = t1 - t0
            local = 0.0 if span <= 0 else (t - t0) / span
            return lerp_rgb(c0, c1, local)
    return stops[-1][1]


def sample_loop_palette(stops: tuple[RGB, ...], phase: float) -> RGB:
    """Sample a closed periodic RGB loop seamlessly at any phase."""
    m = len(stops)
    pos = (phase % 1.0) * m
    i0 = int(pos) % m
    i1 = (i0 + 1) % m
    return lerp_rgb(stops[i0], stops[i1], pos - int(pos))


def gradient_text(text: str, stops: tuple[RGB, ...], bold: bool = True) -> str:
    if not text:
        return ""
    n = max(1, len(text) - 1)
    m = len(stops) - 1
    out = [BOLD if bold else ""]
    for idx, ch in enumerate(text):
        pos = (idx / n) * m
        i0 = min(m - 1, int(pos))
        frac = pos - i0
        col = lerp_rgb(stops[i0], stops[i0 + 1], frac)
        out.append(f"{fg(col)}{ch}")
    out.append(RESET)
    return "".join(out)


def animated_gradient_text(
    text: str,
    stops: tuple[RGB, ...],
    now: float,
    speed: float = 0.45,
    glint: bool = True,
    glint_color: RGB | None = None,
    bold: bool = True,
) -> str:
    """Render text with a flowing aurora palette and a sweeping specular highlight."""
    if not text:
        return ""
    spec = C_SPECULAR if glint_color is None else glint_color
    n = len(text)
    cycle_len = n + 4.5
    glint_pos = (now * 3.4) % cycle_len

    out = [BOLD if bold else ""]
    for idx, ch in enumerate(text):
        phase = (idx / max(1.0, n * 1.15)) - (now * speed)
        col = sample_loop_palette(stops, phase)
        if glint:
            dist = abs(idx - glint_pos)
            if dist < 1.35:
                boost = math.cos((dist / 1.35) * (math.pi / 2.0)) ** 2
                col = lerp_rgb(col, spec, boost * 0.82)
        out.append(f"{fg(col)}{ch}")
    out.append(RESET)
    return "".join(out)


def state_accent(state: str) -> RGB:
    s = (state or "idle").lower()
    return {
        "idle": C_OK,
        "working": C_AQUA,
        "thinking": C_AMBER,
        "tool_use": C_VIOLET,
        "reviewing": C_AMBER,
        "authenticating": C_CYAN,
        "initializing": C_BLUE,
        "error": C_CRIMSON,
    }.get(s, C_AQUA)


def render_rail(glyph: str, line_idx: int, state: str, now: float, hw_hot: bool = False) -> str:
    """Render the structural left rail (╭─ / ├─ / ╰─), pulsing down the spine when active."""
    s = (state or "idle").lower()
    if s in ACTIVE_STATES or s == "error":
        accent = state_accent(s)
        wave = 0.5 + 0.5 * math.sin((now * 4.2) - (line_idx * 1.15))
        col = lerp_rgb(C_BORDER, accent, 0.25 + 0.65 * wave)
        return f"{fg(col)}{glyph}{RESET}"
    if line_idx == 2 and hw_hot:
        wave = 0.5 + 0.5 * math.sin(now * 3.0)
        col = lerp_rgb(C_BORDER, C_AQUA, 0.20 + 0.45 * wave)
        return f"{fg(col)}{glyph}{RESET}"
    return f"{fg(C_BORDER)}{glyph}{RESET}"


def render_arrow_stream(state: str, now: float, count: int = 3) -> str:
    """Render chasing kinetic arrows / scanner chevrons tuned to ~300ms TUI refreshes."""
    s = (state or "idle").lower()
    accent = state_accent(s)

    if s == "thinking":
        pulse = 0.5 + 0.5 * math.sin(now * 4.2)
        wing_col = lerp_rgb(C_BORDER, C_VIOLET, 0.25 + 0.75 * pulse)
        core_col = lerp_rgb(C_AMBER, C_SPECULAR, pulse * 0.65)
        l_ch = "‹" if pulse < 0.55 else "◃"
        r_ch = "›" if pulse < 0.55 else "▹"
        c_ch = "◇" if pulse < 0.35 else ("◈" if pulse < 0.75 else "◆")
        return f"{fg(wing_col)}{l_ch}{fg(core_col)}{BOLD}{c_ch}{RESET}{fg(wing_col)}{r_ch}{RESET}"

    if s == "reviewing":
        step = int(now * 3.0) % 2
        c0 = lerp_rgb(C_AMBER, C_SPECULAR, 0.55) if step == 0 else C_MUTED
        c1 = lerp_rgb(C_CYAN, C_SPECULAR, 0.55) if step == 1 else C_MUTED
        return f"{fg(c0)}{BOLD if step == 0 else ''}◂{RESET}{fg(c1)}{BOLD if step == 1 else ''}▸{RESET}"

    if s == "error":
        blink = 0.5 + 0.5 * math.sin(now * 5.5)
        col = lerp_rgb(C_CORAL, C_CRIMSON, blink)
        return f"{fg(col)}{BOLD}‹!›{RESET}"

    active_idx = int(now * 3.3) % count
    trail_idx = (active_idx - 1) % count
    pulse = 0.5 + 0.5 * math.sin(now * 6.0)
    lead_ch = "»" if s == "tool_use" else "▸"
    mid_ch = "▸" if s == "tool_use" else "›"
    tail_ch = "›"

    out: list[str] = []
    for i in range(count):
        if i == active_idx:
            col = lerp_rgb(accent, C_SPECULAR, 0.55 + 0.30 * pulse)
            out.append(f"{fg(col)}{BOLD}{lead_ch}{RESET}")
        elif i == trail_idx:
            col = lerp_rgb(C_SUBTEXT, accent, 0.85)
            out.append(f"{fg(col)}{mid_ch}{RESET}")
        else:
            col = lerp_rgb(C_BORDER, accent, 0.28)
            out.append(f"{fg(col)}{tail_ch}{RESET}")
    return "".join(out)


def pad_ansi_right(text: str, width: int) -> str:
    """Right-pad an ANSI-styled string with spaces to at least `width` visible columns."""
    v = visible_len(text)
    if v >= width:
        return text
    return text + (" " * (width - v))


def render_gemini_pill(
    brand_text: str,
    state: str,
    now: float,
    tier: str | None = None,
    compact: bool = False,
    tight: bool = False,
    min_head_w: int = 0,
) -> str:
    """Render Line 1's left split-pill:  ✦ GEMINI  TIER  (fixed width across all states)."""
    s = (state or "idle").lower()
    is_active = s in ACTIVE_STATES or s == "error"

    tier_tail = ""
    if isinstance(tier, str) and tier.strip() and not compact:
        t_col = lerp_rgb(C_AQUA, C_SPECULAR, 0.25 + 0.25 * math.sin(now * 3.5)) if is_active else C_SUBTEXT
        tier_tail = f"{fg(t_col)}{BOLD}{tier.strip().upper()}{RESET}"

    if not is_active:
        head = pad_ansi_right(gradient_text(brand_text, GEMINI_STOPS, bold=True), min_head_w)
        return render_split_pill(head, tier_tail, C_PILL_HERO, C_PILL_BG, tight=tight)

    word = brand_text[1:] if brand_text.startswith("✦") else brand_text
    pulse = 0.5 + 0.5 * math.sin(now * 4.6)

    if s == "thinking":
        star = STAR_THINK_FRAMES[int(now * 3.2) % len(STAR_THINK_FRAMES)]
        stops = GEMINI_THINK_STOPS
        star_col = lerp_rgb(C_AMBER, C_SPECULAR, pulse)
    elif s == "tool_use":
        star = STAR_TOOL_FRAMES[int(now * 3.4) % len(STAR_TOOL_FRAMES)]
        stops = GEMINI_TOOL_STOPS
        star_col = lerp_rgb(C_VIOLET, C_AQUA, pulse)
    elif s == "error":
        star = "✕"
        stops = (C_CORAL, C_CRIMSON, C_AMBER)
        star_col = C_CRIMSON
    elif s in ("authenticating", "initializing"):
        star = STAR_INIT_FRAMES[int(now * 3.0) % len(STAR_INIT_FRAMES)]
        stops = GEMINI_STOPS
        star_col = C_CYAN
    else:
        star = STAR_WORK_FRAMES[int(now * 3.3) % len(STAR_WORK_FRAMES)]
        stops = GEMINI_STOPS
        star_col = lerp_rgb(C_AQUA, C_SPECULAR, pulse)

    star_str = f"{fg(star_col)}{BOLD}{star}{RESET}"
    word_str = animated_gradient_text(word, stops, now, speed=0.52, glint=True, bold=True) if word else ""
    head = pad_ansi_right(f"{star_str}{word_str}", min_head_w)

    return render_split_pill(head, tier_tail, C_PILL_HERO, C_PILL_BG, tight=tight)


def fmt_duration(seconds: float | int | None) -> str:
    if seconds is None:
        return ""
    s = int(max(0, seconds))
    if s < 60:
        return "<1m"
    days, rem = divmod(s, 86400)
    hours, rem = divmod(rem, 3600)
    mins = rem // 60
    if days > 0:
        return f"{days}d{hours}h" if hours else f"{days}d"
    if hours > 0:
        return f"{hours}h{mins:02d}m" if mins else f"{hours}h"
    return f"{mins}m"


def get_reset_seconds(bucket: dict[str, Any]) -> float | None:
    val = bucket.get("reset_in_seconds")
    if isinstance(val, (int, float)) and val > 0:
        return float(val)
    ts = bucket.get("reset_time")
    if isinstance(ts, str) and ts:
        try:
            dt = datetime.datetime.fromisoformat(ts.replace("Z", "+00:00"))
            now = datetime.datetime.now(datetime.timezone.utc)
            return max(0.0, (dt - now).total_seconds())
        except ValueError:
            return None
    if isinstance(val, (int, float)) and val == 0:
        return 0.0
    return None


def fmt_tokens(n: int | float | None) -> str:
    if not n or n <= 0:
        return "0"
    if n >= 1_000_000:
        return f"{n / 1_000_000:.1f}M"
    if n >= 1_000:
        return f"{n / 1_000:.0f}k"
    return str(int(n))


def fmt_gib_pair(used_bytes: int, total_bytes: int) -> tuple[str, str]:
    """Return compact (used_str, total_str) formatted in GiB."""
    gib = 1024.0 ** 3
    used_g = max(0.0, used_bytes / gib)
    total_g = max(0.0, total_bytes / gib)

    tot_s = f"{total_g:.0f}G" if total_g >= 10.0 else f"{total_g:.1f}G"
    if used_g < 0.05:
        used_s = "0"
    elif used_g < 10.0:
        used_s = f"{used_g:.1f}"
    else:
        used_s = f"{used_g:.0f}"
    return used_s, tot_s


def fmt_watts(watts: float) -> str:
    if watts >= 1000.0:
        return f"{watts / 1000.0:.2f}kW" if watts < 2000.0 else f"{watts / 1000.0:.1f}kW"
    return f"{int(round(watts))}W"


def temp_color(temp_c: float) -> RGB:
    t = max(0.0, min(1.0, (temp_c - 32.0) / 56.0))
    return sample_gradient(TEMP_STOPS, t)


def fast_git_branch(start_dir: str | None) -> str:
    """Read current git branch directly from .git/HEAD without spawning git."""
    if not start_dir:
        return ""
    cur = os.path.abspath(start_dir)
    for _ in range(12):
        git_path = os.path.join(cur, ".git")
        head_path = ""
        if os.path.isdir(git_path):
            head_path = os.path.join(git_path, "HEAD")
        elif os.path.isfile(git_path):
            try:
                with open(git_path, "r", encoding="utf-8") as f:
                    line = f.readline().strip()
                if line.startswith("gitdir:"):
                    gdir = line.split(":", 1)[1].strip()
                    if not os.path.isabs(gdir):
                        gdir = os.path.normpath(os.path.join(cur, gdir))
                    head_path = os.path.join(gdir, "HEAD")
            except OSError:
                return ""
        if head_path and os.path.isfile(head_path):
            try:
                with open(head_path, "r", encoding="utf-8") as f:
                    ref = f.readline().strip()
                if ref.startswith("ref: refs/heads/"):
                    return ref[len("ref: refs/heads/"):]
                if ref.startswith("ref: "):
                    return ref.rsplit("/", 1)[-1]
                return ref[:7]
            except OSError:
                return ""
        parent = os.path.dirname(cur)
        if parent == cur:
            break
        cur = parent
    return ""


def render_gauge(
    used_frac: float,
    width: int = 12,
    pace_frac: float | None = None,
    shimmer_pos: float | None = None,
) -> str:
    """Render an 8-level sub-character TrueColor gradient bar on an inset dark OLED track."""
    used_frac = max(0.0, min(1.0, used_frac))
    exact_cells = used_frac * width
    full_cells = int(math.floor(exact_cells))
    rem_eighths = int(round((exact_cells - full_cells) * 8))
    if rem_eighths == 8:
        full_cells += 1
        rem_eighths = 0

    pace_idx: int | None = None
    if pace_frac is not None and 0.02 < pace_frac < 0.98:
        pace_idx = min(width - 1, max(0, int(pace_frac * width)))

    parts = [bg(C_TRACK_BG)]
    for i in range(width):
        pos_t = (i + 0.5) / width
        color_t = max(used_frac * 0.82, pos_t * used_frac)
        cell_col = sample_gradient(USAGE_STOPS, color_t)

        if shimmer_pos is not None and (i < full_cells or (i == full_cells and rem_eighths > 0)):
            dist = abs(i - shimmer_pos)
            if dist < 1.25:
                boost = math.cos((dist / 1.25) * (math.pi / 2.0)) ** 2
                cell_col = lerp_rgb(cell_col, C_SPECULAR, boost * 0.55)

        if i < full_cells:
            parts.append(f"{fg(cell_col)}█")
        elif i == full_cells and rem_eighths > 0:
            parts.append(f"{fg(cell_col)}{BLOCKS[rem_eighths]}")
        else:
            if pace_idx is not None and i == pace_idx:
                parts.append(f"{fg(C_PACE_TICK)}│")
            else:
                parts.append(" ")
    parts.append(RESET)
    return "".join(parts)


def render_sparkline(samples: list[float], width: int = 4) -> str:
    """Render an inset rolling vertical sparkline (values 0..100)."""
    if width <= 0:
        return ""
    tail = samples[-width:] if samples else []
    pad = width - len(tail)

    parts = [bg(C_TRACK_BG)]
    if pad > 0:
        parts.append(f"{fg(C_BORDER)}{'·' * pad}")
    for val in tail:
        frac = max(0.0, min(1.0, float(val) / 100.0))
        if frac < 0.02:
            parts.append(f"{fg(C_IDLE_BAR)}▁")
        else:
            idx = min(7, max(0, int(round(frac * 7))))
            col = sample_gradient(USAGE_STOPS, frac)
            parts.append(f"{fg(col)}{SPARKS[idx]}")
    parts.append(RESET)
    return "".join(parts)


def render_meter_cell(pct: float) -> str:
    """Single-cell vertical load meter on inset OLED track."""
    frac = max(0.0, min(1.0, pct / 100.0))
    if frac < 0.02:
        return f"{bg(C_TRACK_BG)}{fg(C_IDLE_BAR)}▁{RESET}"
    idx = min(7, max(0, int(round(frac * 7))))
    col = sample_gradient(USAGE_STOPS, frac)
    return f"{bg(C_TRACK_BG)}{fg(col)}{SPARKS[idx]}{RESET}"


# ─── Local Hardware Telemetry (Pure Stdlib + Direct ctypes NVML) ─────────────


def _hw_cache_path() -> str:
    base = os.path.join(_config_dir(), "cache")
    if os.path.isdir(base) and os.access(base, os.W_OK):
        return os.path.join(base, "statusline_hw.json")
    uid = os.getuid() if hasattr(os, "getuid") else 0
    return f"/tmp/agy_statusline_hw_{uid}.json"


def _read_proc_stat() -> tuple[int, int] | None:
    try:
        with open("/proc/stat", "r", encoding="utf-8") as f:
            line = f.readline()
        if not line.startswith("cpu "):
            return None
        nums = [int(x) for x in line.split()[1:]]
        if len(nums) < 4:
            return None
        idle = nums[3] + (nums[4] if len(nums) > 4 else 0)
        return idle, sum(nums)
    except OSError:
        return None


def _read_battery_linux() -> dict[str, Any] | None:
    """Read laptop battery status from /sys/class/power_supply/BAT* (Linux)."""
    root = "/sys/class/power_supply"
    if not os.path.isdir(root):
        return None
    try:
        entries = sorted(os.listdir(root))
    except OSError:
        return None

    bats: list[dict[str, Any]] = []
    for name in entries:
        bdir = os.path.join(root, name)
        try:
            with open(os.path.join(bdir, "type"), "r", encoding="utf-8") as f:
                if f.readline().strip().lower() != "battery":
                    continue
        except OSError:
            if not name.upper().startswith("BAT"):
                continue

        cap_pct: float | None = None
        try:
            with open(os.path.join(bdir, "capacity"), "r", encoding="utf-8") as f:
                cap_pct = float(f.readline().strip())
        except (OSError, ValueError):
            pass

        if cap_pct is None:
            continue

        status = "unknown"
        try:
            with open(os.path.join(bdir, "status"), "r", encoding="utf-8") as f:
                status = f.readline().strip().lower()
        except OSError:
            pass

        power_w: float | None = None
        try:
            with open(os.path.join(bdir, "power_now"), "r", encoding="utf-8") as f:
                uw = abs(int(f.readline().strip()))
            if uw > 0:
                power_w = uw / 1_000_000.0
        except (OSError, ValueError):
            try:
                with open(os.path.join(bdir, "current_now"), "r", encoding="utf-8") as f:
                    ua = abs(int(f.readline().strip()))
                with open(os.path.join(bdir, "voltage_now"), "r", encoding="utf-8") as f:
                    uv = abs(int(f.readline().strip()))
                if ua > 0 and uv > 0:
                    power_w = (ua * uv) / 1_000_000_000_000.0
            except (OSError, ValueError):
                pass

        bats.append({
            "pct": max(0.0, min(100.0, cap_pct)),
            "status": status,
            "power_w": round(power_w, 1) if power_w is not None else None,
            "time_rem": None,
        })

    if not bats:
        return None

    avg_pct = sum(b["pct"] for b in bats) / len(bats)
    statuses = {b["status"] for b in bats}
    if "charging" in statuses:
        agg_status = "charging"
    elif "discharging" in statuses:
        agg_status = "discharging"
    elif "full" in statuses:
        agg_status = "full"
    else:
        agg_status = bats[0]["status"]
    pw_vals = [b["power_w"] for b in bats if isinstance(b.get("power_w"), (int, float))]
    return {
        "pct": round(avg_pct, 1),
        "status": agg_status,
        "power_w": round(sum(pw_vals), 1) if pw_vals else None,
        "time_rem": None,
    }


def _read_battery_macos() -> dict[str, Any] | None:
    """Read laptop battery status via `pmset -g batt` on macOS."""
    if sys.platform != "darwin":
        return None
    try:
        res = subprocess.run(
            ["pmset", "-g", "batt"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=0.6,
        )
        if res.returncode != 0:
            return None
        out = res.stdout
    except (OSError, subprocess.SubprocessError):
        return None

    m = re.search(r"(\d+)%;\s*([^;]+);(?:\s*(\d+:\d+)\s+remaining)?", out)
    if not m:
        return None
    pct = max(0.0, min(100.0, float(m.group(1))))
    raw_st = m.group(2).strip().lower()
    if "discharging" in raw_st:
        st = "discharging"
    elif "charging" in raw_st and "not charging" not in raw_st:
        st = "charging"
    elif "charged" in raw_st or "finishing charge" in raw_st:
        st = "full"
    else:
        st = "ac"
    time_rem = m.group(3)
    if time_rem:
        h_s, m_s = time_rem.split(":")
        h_i, m_i = int(h_s), int(m_s)
        time_rem = f"{h_i}h{m_i:02d}m" if h_i > 0 else f"{m_i}m"
    return {
        "pct": pct,
        "status": st,
        "power_w": None,
        "time_rem": time_rem,
    }


def _read_battery() -> dict[str, Any] | None:
    if sys.platform == "darwin":
        return _read_battery_macos()
    return _read_battery_linux()


def _read_meminfo_macos() -> dict[str, int]:
    """Read RAM usage on macOS via sysctl + vm_stat."""
    if sys.platform != "darwin":
        return {}
    try:
        tot_s = subprocess.check_output(["sysctl", "-n", "hw.memsize"], text=True, timeout=0.5).strip()
        total = int(tot_s)
        vm = subprocess.check_output(["vm_stat"], text=True, timeout=0.5)
        ps_m = re.search(r"page size of (\d+) bytes", vm)
        page_size = int(ps_m.group(1)) if ps_m else 16384
        pages: dict[str, int] = {}
        for line in vm.splitlines():
            if ":" in line:
                k, v = line.split(":", 1)
                digits = re.sub(r"[^\d]", "", v)
                if digits:
                    pages[k.strip().lower()] = int(digits)
        active = pages.get("pages active", 0)
        wired = pages.get("pages wired down", 0)
        compressed = pages.get("pages occupied by compressor", 0)
        used = min(total, (active + wired + compressed) * page_size)
        return {"total": total, "used": used, "swap_total": 0, "swap_used": 0}
    except (OSError, subprocess.SubprocessError, ValueError):
        return {}


def _read_meminfo() -> dict[str, int]:
    if sys.platform == "darwin":
        return _read_meminfo_macos()
    want = ("MemTotal:", "MemAvailable:", "MemFree:", "Buffers:", "Cached:", "SwapTotal:", "SwapFree:")
    vals: dict[str, int] = {}
    try:
        with open("/proc/meminfo", "r", encoding="utf-8") as f:
            for line in f:
                for key in want:
                    if line.startswith(key):
                        parts = line.split()
                        if len(parts) >= 2:
                            vals[key[:-1]] = int(parts[1]) * 1024
                        break
                if len(vals) == len(want):
                    break
    except OSError:
        return {}

    total = vals.get("MemTotal", 0)
    if total <= 0:
        return {}
    avail = vals.get("MemAvailable")
    if avail is None:
        avail = vals.get("MemFree", 0) + vals.get("Buffers", 0) + vals.get("Cached", 0)
    used = max(0, total - avail)
    swap_total = vals.get("SwapTotal", 0)
    swap_used = max(0, swap_total - vals.get("SwapFree", swap_total))
    return {
        "total": total,
        "used": used,
        "swap_total": swap_total,
        "swap_used": swap_used,
    }


def _read_hwmon_sensors() -> tuple[float | None, float | None, float | None]:
    hwmon_root = "/sys/class/hwmon"
    if not os.path.isdir(hwmon_root):
        return None, None, None

    cpu_temp_priority: list[tuple[int, float]] = []
    acpi_temps: list[float] = []
    grace_power: tuple[float, float | None] | None = None
    cpu_plus_io_power = 0.0
    cpu_plus_io_seen = False

    preferred_temp_drivers = {
        "coretemp": 3,
        "k10temp": 3,
        "zenpower": 3,
        "cpu_thermal": 2,
        "soc_thermal": 2,
    }

    try:
        entries = sorted(os.listdir(hwmon_root))
    except OSError:
        return None, None, None

    for entry in entries:
        hdir = os.path.join(hwmon_root, entry)
        try:
            with open(os.path.join(hdir, "name"), "r", encoding="utf-8") as f:
                drv = f.readline().strip().lower()
        except OSError:
            continue

        if drv in preferred_temp_drivers:
            try:
                with open(os.path.join(hdir, "temp1_input"), "r", encoding="utf-8") as f:
                    mc = int(f.readline().strip())
                if 0 < mc < 150000:
                    cpu_temp_priority.append((preferred_temp_drivers[drv], mc / 1000.0))
            except (OSError, ValueError):
                pass
        elif drv.startswith("acpitz"):
            try:
                with open(os.path.join(hdir, "temp1_input"), "r", encoding="utf-8") as f:
                    mc = int(f.readline().strip())
                if 0 < mc < 150000:
                    acpi_temps.append(mc / 1000.0)
            except (OSError, ValueError):
                pass
        elif drv == "power_meter":
            try:
                with open(os.path.join(hdir, "power1_average"), "r", encoding="utf-8") as f:
                    uw = int(f.readline().strip())
                watts = uw / 1_000_000.0
                oem = ""
                oem_path = os.path.join(hdir, "power1_oem_info")
                if os.path.isfile(oem_path):
                    with open(oem_path, "r", encoding="utf-8") as f:
                        oem = f.readline().strip().lower()
                cap_w: float | None = None
                cap_path = os.path.join(hdir, "power1_cap")
                if os.path.isfile(cap_path):
                    with open(cap_path, "r", encoding="utf-8") as f:
                        cap_uw = int(f.readline().strip())
                    if 0 < cap_uw < 10_000_000_000:
                        cap_w = cap_uw / 1_000_000.0

                if "grace" in oem or ("socket" in oem and "cpu" not in oem and "sysio" not in oem):
                    if grace_power is None:
                        grace_power = (watts, cap_w)
                    else:
                        grace_power = (
                            grace_power[0] + watts,
                            (grace_power[1] or 0.0) + (cap_w or 0.0) if (grace_power[1] or cap_w) else None,
                        )
                elif "cpu" in oem or "sysio" in oem:
                    cpu_plus_io_power += watts
                    cpu_plus_io_seen = True
            except (OSError, ValueError):
                pass

    cpu_temp: float | None = None
    if cpu_temp_priority:
        cpu_temp_priority.sort(key=lambda x: x[0], reverse=True)
        cpu_temp = cpu_temp_priority[0][1]
    elif acpi_temps:
        cpu_temp = max(acpi_temps)

    host_power: float | None = None
    host_cap: float | None = None
    if grace_power is not None:
        host_power, host_cap = grace_power
    elif cpu_plus_io_seen:
        host_power = cpu_plus_io_power

    return cpu_temp, host_power, host_cap


def short_gpu_name(raw_name: str, index: int) -> str:
    """Turn a verbose NVIDIA GPU product name into a crisp 4-6 char callsign."""
    u = raw_name.strip().upper()

    m = re.search(r"\b(GB\d{2,3}|B\d{3}|H\d{3}|A\d{3}|L40S?|L4|T4|V100)\b", u)
    if m:
        return m.group(1)

    m = re.search(r"\bRTX\s+PRO\s+(\d)000\b", u)
    if m:
        return f"PRO{m.group(1)}K"

    m = re.search(r"\bRTX\s+A(\d)000\b", u)
    if m:
        return f"A{m.group(1)}K"
    m = re.search(r"\bRTX\s+(\d)000\b", u)
    if m:
        return f"RTX{m.group(1)}K"

    m = re.search(r"\b(?:RTX|GTX)\s+(\d{4})(?:\s*(TI|SUPER))?\b", u)
    if m:
        suffix = "S" if m.group(2) == "SUPER" else ("Ti" if m.group(2) == "TI" else "")
        return f"{m.group(1)}{suffix}"

    cleaned = re.sub(
        r"\b(NVIDIA|GEFORCE|TESLA|QUADRO|WORKSTATION|EDITION|BLACKWELL|MAX-Q|LAPTOP|GPU)\b",
        "",
        u,
    )
    tokens = [t for t in cleaned.split() if t]
    if tokens:
        return tokens[0][:6]
    return f"GPU{index}"


def _query_nvml_gpus() -> list[dict[str, Any]]:
    """Query NVIDIA GPUs directly via libnvidia-ml.so.1 (fast, no subprocess)."""
    class NvmlUtil(ctypes.Structure):
        _fields_ = [("gpu", ctypes.c_uint), ("memory", ctypes.c_uint)]

    class NvmlMemV1(ctypes.Structure):
        _fields_ = [
            ("total", ctypes.c_ulonglong),
            ("free", ctypes.c_ulonglong),
            ("used", ctypes.c_ulonglong),
        ]

    class NvmlMemV2(ctypes.Structure):
        _fields_ = [
            ("version", ctypes.c_uint),
            ("total", ctypes.c_ulonglong),
            ("reserved", ctypes.c_ulonglong),
            ("free", ctypes.c_ulonglong),
            ("used", ctypes.c_ulonglong),
        ]

    nvml = None
    for lib_name in ("libnvidia-ml.so.1", "libnvidia-ml.so"):
        try:
            nvml = ctypes.CDLL(lib_name)
            break
        except OSError:
            continue
    if nvml is None:
        return []

    inited = False
    gpus: list[dict[str, Any]] = []
    try:
        if nvml.nvmlInit_v2() != 0:
            return []
        inited = True

        count = ctypes.c_uint(0)
        if nvml.nvmlDeviceGetCount_v2(ctypes.byref(count)) != 0 or count.value == 0:
            return []

        has_mem_v2 = hasattr(nvml, "nvmlDeviceGetMemoryInfo_v2")
        for i in range(min(count.value, 8)):
            handle = ctypes.c_void_p()
            if nvml.nvmlDeviceGetHandleByIndex_v2(i, ctypes.byref(handle)) != 0:
                continue

            name_buf = ctypes.create_string_buffer(96)
            raw_name = (
                name_buf.value.decode("utf-8", errors="replace")
                if nvml.nvmlDeviceGetName(handle, name_buf, 96) == 0
                else f"GPU{i}"
            )

            util_pct: float | None = None
            u = NvmlUtil()
            if nvml.nvmlDeviceGetUtilizationRates(handle, ctypes.byref(u)) == 0:
                util_pct = float(u.gpu)

            mem_used: int | None = None
            mem_total: int | None = None
            if has_mem_v2:
                m2 = NvmlMemV2()
                m2.version = (2 << 24) | ctypes.sizeof(NvmlMemV2)
                if nvml.nvmlDeviceGetMemoryInfo_v2(handle, ctypes.byref(m2)) == 0 and m2.total > 0:
                    mem_used = int(m2.used)
                    mem_total = int(m2.total)
            if mem_total is None:
                m1 = NvmlMemV1()
                if nvml.nvmlDeviceGetMemoryInfo(handle, ctypes.byref(m1)) == 0 and m1.total > 0:
                    mem_used = int(m1.used)
                    mem_total = int(m1.total)

            temp_c: int | None = None
            t_val = ctypes.c_uint(0)
            if nvml.nvmlDeviceGetTemperature(handle, 0, ctypes.byref(t_val)) == 0:
                temp_c = int(t_val.value)

            power_w: float | None = None
            p_val = ctypes.c_uint(0)
            if nvml.nvmlDeviceGetPowerUsage(handle, ctypes.byref(p_val)) == 0:
                power_w = p_val.value / 1000.0

            power_limit_w: float | None = None
            pl_val = ctypes.c_uint(0)
            if hasattr(nvml, "nvmlDeviceGetEnforcedPowerLimit"):
                if nvml.nvmlDeviceGetEnforcedPowerLimit(handle, ctypes.byref(pl_val)) == 0 and pl_val.value > 0:
                    power_limit_w = pl_val.value / 1000.0

            gpus.append({
                "index": i,
                "name": raw_name,
                "short": short_gpu_name(raw_name, i),
                "util": util_pct,
                "mem_used": mem_used,
                "mem_total": mem_total,
                "temp_c": temp_c,
                "power_w": power_w,
                "power_limit_w": power_limit_w,
            })
    except Exception:
        return gpus
    finally:
        if inited:
            try:
                nvml.nvmlShutdown()
            except Exception:
                pass

    counts: dict[str, int] = {}
    for g in gpus:
        s = g["short"]
        counts[s] = counts.get(s, 0) + 1
    for g in gpus:
        if counts.get(g["short"], 0) > 1:
            g["short"] = f"{g['short']}:{g['index']}"

    return gpus


def collect_local_hw() -> dict[str, Any]:
    """Collect local CPU, RAM, GPU, thermal, and power telemetry with short-TTL caching."""
    now = time.time()
    cache_path = _hw_cache_path()
    prev: dict[str, Any] = {}
    try:
        with open(cache_path, "r", encoding="utf-8") as f:
            loaded = json.load(f)
        if isinstance(loaded, dict):
            prev = loaded
    except (OSError, json.JSONDecodeError):
        prev = {}

    prev_ts = prev.get("ts")
    if isinstance(prev_ts, (int, float)) and 0 <= (now - prev_ts) < HW_CACHE_TTL and "snapshot" in prev:
        return prev["snapshot"]

    stat_now = _read_proc_stat()
    cpu_pct: float | None = None
    prev_stat = prev.get("cpu_stat")
    if stat_now and isinstance(prev_stat, list) and len(prev_stat) == 2:
        d_idle = stat_now[0] - int(prev_stat[0])
        d_total = stat_now[1] - int(prev_stat[1])
        if d_total > 0 and d_idle >= 0:
            cpu_pct = max(0.0, min(100.0, 100.0 * (1.0 - d_idle / d_total)))
    elif stat_now:
        time.sleep(0.02)
        stat_now2 = _read_proc_stat()
        if stat_now2:
            d_idle = stat_now2[0] - stat_now[0]
            d_total = stat_now2[1] - stat_now[1]
            if d_total > 0 and d_idle >= 0:
                cpu_pct = max(0.0, min(100.0, 100.0 * (1.0 - d_idle / d_total)))
            stat_now = stat_now2

    if cpu_pct is None:
        try:
            load1 = os.getloadavg()[0]
            cores = os.cpu_count() or 1
            cpu_pct = max(0.0, min(100.0, (load1 / cores) * 100.0))
        except OSError:
            cpu_pct = 0.0

    mem = _read_meminfo()
    cpu_temp, host_power_w, host_power_cap_w = _read_hwmon_sensors()
    battery = _read_battery()
    gpus = _query_nvml_gpus()

    try:
        load1 = os.getloadavg()[0]
    except OSError:
        load1 = None

    host = socket.gethostname().split(".")[0]

    prev_snap = prev.get("snapshot") if isinstance(prev.get("snapshot"), dict) else {}
    cpu_hist = list(prev_snap.get("cpu_hist") or [])
    cpu_hist.append(round(cpu_pct, 1))
    cpu_hist = cpu_hist[-SPARK_HISTORY_LEN:]

    prev_gpu_hist = prev_snap.get("gpu_hist") if isinstance(prev_snap.get("gpu_hist"), dict) else {}
    gpu_hist: dict[str, list[float]] = {}
    for g in gpus:
        key = str(g["index"])
        hist = list(prev_gpu_hist.get(key) or [])
        if g["util"] is not None:
            hist.append(round(float(g["util"]), 1))
        gpu_hist[key] = hist[-SPARK_HISTORY_LEN:]

    total_power_w: float | None = None
    total_power_cap_w: float | None = None
    power_parts = [g["power_w"] for g in gpus if isinstance(g.get("power_w"), (int, float))]
    if host_power_w is not None:
        power_parts.append(host_power_w)
    if power_parts:
        total_power_w = sum(power_parts)

    cap_parts = [g["power_limit_w"] for g in gpus if isinstance(g.get("power_limit_w"), (int, float))]
    if host_power_cap_w is not None:
        cap_parts.append(host_power_cap_w)
    if cap_parts:
        total_power_cap_w = sum(cap_parts)

    snapshot: dict[str, Any] = {
        "host": host,
        "cores": os.cpu_count() or 1,
        "cpu_pct": round(cpu_pct, 1),
        "cpu_hist": cpu_hist,
        "load1": round(load1, 2) if load1 is not None else None,
        "cpu_temp_c": round(cpu_temp, 1) if cpu_temp is not None else None,
        "mem": mem,
        "battery": battery,
        "gpus": gpus,
        "gpu_hist": gpu_hist,
        "host_power_w": round(host_power_w, 1) if host_power_w is not None else None,
        "total_power_w": round(total_power_w, 1) if total_power_w is not None else None,
        "total_power_cap_w": round(total_power_cap_w, 1) if total_power_cap_w is not None else None,
    }

    payload = {
        "ts": now,
        "cpu_stat": list(stat_now) if stat_now else None,
        "snapshot": snapshot,
    }
    try:
        tmp_path = f"{cache_path}.{os.getpid()}.tmp"
        with open(tmp_path, "w", encoding="utf-8") as f:
            json.dump(payload, f)
        os.replace(tmp_path, cache_path)
    except OSError:
        pass

    return snapshot


# ─── Quota & Session Pill Renderers (Lines 1 & 2) ────────────────────────────


def _bucket_priority(key: str, active_model: str) -> int:
    k = key.lower()
    m = active_model.lower()
    score = 0
    if "gemini" in k:
        score += 10
    if "flash" in m and "flash" in k:
        score += 20
    elif "flash" not in m and ("pro" in k or k in ("gemini", "gemini-5h", "gemini-weekly")):
        score += 15
    if k in ("gemini-5h", "gemini-weekly", "gemini_5h", "gemini_weekly"):
        score += 25
    return score


def find_gemini_buckets(
    quota: dict[str, Any],
    active_model: str = "",
) -> tuple[tuple[str, dict[str, Any]] | None, tuple[str, dict[str, Any]] | None]:
    if not isinstance(quota, dict) or not quota:
        return None, None

    excluded_vendors = ("claude", "gpt", "openai", "anthropic", "o1", "o3", "o4")
    gemini_tokens = ("gemini", "pro", "flash", "neon", "carbon", "hydrogen", "argon")
    weekly_tokens = ("week", "1w", "7d")
    five_h_tokens = ("5h", "5-h", "5_h", "5hr", "five", "short", "session", "hour", "rolling")

    candidates: list[tuple[str, dict[str, Any], float | None, bool]] = []
    for raw_key, entry in quota.items():
        if not isinstance(entry, dict):
            continue
        k = raw_key.lower()
        if any(v in k for v in excluded_vendors):
            continue
        is_explicit_gemini = any(t in k for t in gemini_tokens)
        candidates.append((raw_key, entry, get_reset_seconds(entry), is_explicit_gemini))

    if any(c[3] for c in candidates):
        candidates = [c for c in candidates if c[3]]

    five_h_matches: list[tuple[int, str, dict[str, Any]]] = []
    weekly_matches: list[tuple[int, str, dict[str, Any]]] = []
    unclassified: list[tuple[str, dict[str, Any], float | None]] = []

    for raw_key, entry, reset_s, _ in candidates:
        k = raw_key.lower()
        prio = _bucket_priority(raw_key, active_model)
        if any(t in k for t in weekly_tokens):
            weekly_matches.append((prio, raw_key, entry))
        elif any(t in k for t in five_h_tokens):
            five_h_matches.append((prio, raw_key, entry))
        else:
            unclassified.append((raw_key, entry, reset_s))

    five_h_matches.sort(key=lambda x: x[0], reverse=True)
    weekly_matches.sort(key=lambda x: x[0], reverse=True)

    five_h = (five_h_matches[0][1], five_h_matches[0][2]) if five_h_matches else None
    weekly = (weekly_matches[0][1], weekly_matches[0][2]) if weekly_matches else None

    if unclassified:
        unclassified.sort(
            key=lambda x: (_bucket_priority(x[0], active_model), -(x[2] or 0.0)),
            reverse=True,
        )
        for raw_key, entry, reset_s in unclassified:
            if reset_s is not None and reset_s > 21600 and weekly is None:
                weekly = (raw_key, entry)
            elif (reset_s is None or reset_s <= 21600) and five_h is None:
                five_h = (raw_key, entry)

    return five_h, weekly


def render_quota_slot_inner(
    label: str,
    bucket: dict[str, Any] | None,
    window_seconds: float,
    bar_width: int,
    compact: bool = False,
    show_timer: bool = True,
    shimmer_pos: float | None = None,
) -> tuple[str, RGB | None, bool]:
    """Return (formatted_slot_str, alert_accent_or_None, is_critical)."""
    lbl = f"{fg(C_SUBTEXT)}{BOLD}{label}{RESET}"
    if bucket is None:
        empty = f"{bg(C_TRACK_BG)}{fg(C_BORDER)}{'·' * bar_width}{RESET}"
        return f"{lbl} {empty} {fg(C_MUTED)}--%{RESET}", None, False

    if bucket.get("disabled"):
        return f"{lbl} {fg(C_MUTED)}off{RESET}", None, False

    rem = bucket.get("remaining_fraction")
    reset_s = get_reset_seconds(bucket)

    if not isinstance(rem, (int, float)):
        rem_amt = bucket.get("remaining_amount")
        if isinstance(rem_amt, (int, float)):
            return f"{lbl} {fg(C_TEXT)}{BOLD}{rem_amt:g}{RESET}", None, False
        if reset_s is not None and reset_s > 0:
            rem = 0.0
        else:
            return f"{lbl} {fg(C_MUTED)}n/a{RESET}", None, False

    rem = max(0.0, min(1.0, float(rem)))
    used = 1.0 - rem
    used_pct = round(used * 100)

    pace_frac: float | None = None
    hot_pace = False
    if reset_s is not None and reset_s > 0 and window_seconds > 0:
        elapsed = max(0.0, min(1.0, 1.0 - (reset_s / window_seconds)))
        pace_frac = elapsed
        if used >= 0.20 and elapsed > 0.05 and used > (elapsed * 1.35 + 0.08):
            hot_pace = True

    bar = render_gauge(used, width=bar_width, pace_frac=pace_frac, shimmer_pos=shimmer_pos)
    pct_col = sample_gradient(USAGE_STOPS, used)

    if rem <= 0.005:
        pct_str = f"{fg(C_CRIMSON)}{BOLD}LIMIT{RESET}"
    else:
        pct_str = f"{fg(pct_col)}{BOLD}{used_pct:>3d}%{RESET}"

    if rem <= 0.20 and rem > 0.005 and not compact:
        cue = f"{fg(C_CORAL)}{BOLD}!{RESET}"
    elif hot_pace and not compact:
        cue = f"{fg(C_AMBER)}▲{RESET}"
    else:
        cue = ""

    timer_str = ""
    if show_timer and reset_s is not None and reset_s > 0:
        dur = fmt_duration(reset_s)
        if dur:
            space = " " if not compact else ""
            timer_str = f" {fg(C_MUTED)}↻{space}{fg(C_SUBTEXT)}{dur}{RESET}"

    critical = rem <= 0.005
    accent: RGB | None = C_CRIMSON if critical else (C_CORAL if rem <= 0.20 else (C_AMBER if hot_pace else None))
    return f"{lbl} {bar} {pct_str}{cue}{timer_str}", accent, critical


def render_quota_group_pill(
    slots: list[tuple[str, RGB | None, bool]],
    compact: bool = False,
    tight: bool = False,
) -> str:
    """Combine quota slots into one uniform C_PILL_BG right-aligned telemetry pill."""
    sep = f" {fg(C_SEP)}│{RESET} " if compact else f"  {fg(C_SEP)}│{RESET}  "
    body = sep.join(s[0] for s in slots)
    accent = next((s[1] for s in slots if s[1] is not None), None)
    return render_pill(body, C_PILL_BG, accent=accent, tight=tight)


def render_state_inner(state: str, now: float, compact: bool = False, min_head_w: int = 0) -> str:
    """Render fixed-width agent state header (glowing animated icon + label, zero width shift)."""
    s = (state or "idle").lower()
    step = int(now * 3.3)
    accent = state_accent(s)
    pulse = 0.5 + 0.5 * math.sin(now * 4.4)

    if s == "idle":
        out = f"{fg(C_OK)}{BOLD}●{RESET}" if compact else f"{fg(C_OK)}{BOLD}● READY{RESET}"
        return out if compact else pad_ansi_right(out, min_head_w)

    if s == "working":
        icon = SPIN_WORK[step % len(SPIN_WORK)]
        col = lerp_rgb(C_AQUA, C_SPECULAR, 0.25 + 0.55 * pulse)
        if compact:
            return f"{fg(col)}{BOLD}{icon}{RESET}"
        lbl = animated_gradient_text("WORK", (C_AQUA, C_CYAN, C_OK), now, speed=0.6, glint=True)
        return pad_ansi_right(f"{fg(col)}{BOLD}{icon}{RESET} {lbl}", min_head_w)
    if s == "thinking":
        icon = SPIN_THINK[step % len(SPIN_THINK)]
        col = lerp_rgb(C_AMBER, C_SPECULAR, 0.25 + 0.55 * pulse)
        if compact:
            return f"{fg(col)}{BOLD}{icon}{RESET}"
        lbl = animated_gradient_text("THINK", (C_AMBER, C_VIOLET, C_CYAN), now, speed=0.5, glint=True)
        return pad_ansi_right(f"{fg(col)}{BOLD}{icon}{RESET} {lbl}", min_head_w)
    if s == "tool_use":
        icon = SPIN_TOOL[step % len(SPIN_TOOL)]
        col = lerp_rgb(C_VIOLET, C_SPECULAR, 0.35 + 0.55 * pulse)
        if compact:
            return f"{fg(col)}{BOLD}{icon}{RESET}"
        lbl = animated_gradient_text("TOOL", (C_VIOLET, C_AMBER, C_AQUA), now, speed=0.65, glint=True)
        return pad_ansi_right(f"{fg(col)}{BOLD}{icon}{RESET} {lbl}", min_head_w)
    if s == "reviewing":
        icon = SPIN_REVIEW[step % len(SPIN_REVIEW)]
        col = lerp_rgb(C_AMBER, C_SPECULAR, 0.25 + 0.45 * pulse)
        out = f"{fg(col)}{BOLD}{icon}{RESET}" if compact else f"{fg(col)}{BOLD}{icon} REVIEW{RESET}"
        return out if compact else pad_ansi_right(out, min_head_w)
    if s in ("authenticating", "initializing"):
        icon = SPIN_INIT[step % len(SPIN_INIT)]
        col = lerp_rgb(accent, C_SPECULAR, 0.25 + 0.45 * pulse)
        label = "AUTH" if s == "authenticating" else "INIT"
        out = f"{fg(col)}{BOLD}{icon}{RESET}" if compact else f"{fg(col)}{BOLD}{icon} {label}{RESET}"
        return out if compact else pad_ansi_right(out, min_head_w)
    if s == "error":
        col = lerp_rgb(C_CORAL, C_CRIMSON, pulse)
        out = f"{fg(col)}{BOLD}✕{RESET}" if compact else f"{fg(col)}{BOLD}✕ ERROR{RESET}"
        return out if compact else pad_ansi_right(out, min_head_w)
    out = f"{fg(C_SUBTEXT)}{BOLD}●{RESET}" if compact else f"{fg(C_SUBTEXT)}{BOLD}● {s.upper()}{RESET}"
    return out if compact else pad_ansi_right(out, min_head_w)


def render_ctx_pill(
    ctx: dict[str, Any] | None,
    bar_width: int,
    show_tokens: bool,
    shimmer_pos: float | None = None,
    tight: bool = False,
) -> str:
    if not isinstance(ctx, dict):
        return ""
    used_pct = ctx.get("used_percentage")
    if not isinstance(used_pct, (int, float)):
        return ""
    used_frac = max(0.0, min(1.0, float(used_pct) / 100.0))
    bar = render_gauge(used_frac, width=bar_width, shimmer_pos=shimmer_pos)
    pct_col = sample_gradient(USAGE_STOPS, used_frac)
    pct_txt = f"{used_pct:.0f}%" if used_pct >= 10 else f"{used_pct:.1f}%"

    tok_suffix = ""
    if show_tokens:
        win_size = ctx.get("context_window_size") or 0
        cur = ctx.get("current_usage")
        cur_in = cur.get("input_tokens", 0) if isinstance(cur, dict) else 0
        cur_cache = cur.get("cache_read_input_tokens", 0) if isinstance(cur, dict) else 0
        used_toks = cur_in + cur_cache
        if used_toks <= 0 and win_size:
            used_toks = int(win_size * used_frac)
        if win_size > 0 and used_toks > 0:
            tok_suffix = f" {fg(C_MUTED)}({fmt_tokens(used_toks)}/{fmt_tokens(win_size)}){RESET}"

    accent = pct_col if used_frac >= 0.80 else None
    inner = f"{fg(C_MUTED)}ctx{RESET} {bar} {fg(pct_col)}{BOLD}{pct_txt}{RESET}{tok_suffix}"
    return render_pill(inner, C_PILL_BG, accent=accent, tight=tight)


# ─── Local Silicon Telemetry Pill Renderer (Line 3) ──────────────────────────


def _render_cpu_inner(
    hw: dict[str, Any],
    spark_w: int,
    bar_w: int,
    show_temp: bool,
    show_load: bool,
) -> str:
    cpu_pct = float(hw.get("cpu_pct") or 0.0)
    cpu_frac = max(0.0, min(1.0, cpu_pct / 100.0))
    pct_col = sample_gradient(USAGE_STOPS, cpu_frac)
    lbl = f"{fg(C_SUBTEXT)}{BOLD}CPU{RESET}"

    pieces = [lbl]
    if spark_w > 1:
        pieces.append(render_sparkline(hw.get("cpu_hist") or [cpu_pct], width=spark_w))
    elif spark_w == 1:
        pieces.append(render_meter_cell(cpu_pct))
    elif bar_w > 0:
        pieces.append(render_gauge(cpu_frac, width=bar_w))

    pieces.append(f"{fg(pct_col)}{BOLD}{int(round(cpu_pct))}%{RESET}")

    temp = hw.get("cpu_temp_c")
    if isinstance(temp, (int, float)) and (show_temp or temp >= 78.0):
        tcol = temp_color(temp)
        hot = f"{fg(C_CRIMSON)}{BOLD}!{RESET}" if temp >= 85.0 else ""
        pieces.append(f"{fg(tcol)}{int(round(temp))}°{RESET}{hot}")

    load1 = hw.get("load1")
    if show_load and isinstance(load1, (int, float)):
        pieces.append(f"{fg(C_MUTED)}L{load1:.1f}{RESET}")

    return " ".join(pieces)


def _render_mem_inner(
    hw: dict[str, Any],
    bar_w: int,
    show_gib: bool,
    show_pct: bool,
) -> str:
    mem = hw.get("mem") or {}
    total = mem.get("total") or 0
    used = mem.get("used") or 0
    if total <= 0:
        return ""

    frac = max(0.0, min(1.0, used / total))
    col = sample_gradient(USAGE_STOPS, frac)
    lbl = f"{fg(C_SUBTEXT)}{BOLD}MEM{RESET}"

    pieces = [lbl]
    if bar_w > 0:
        pieces.append(render_gauge(frac, width=bar_w))

    if show_gib:
        used_s, tot_s = fmt_gib_pair(used, total)
        val_txt = f"{fg(col)}{BOLD}{used_s}{RESET}{fg(C_MUTED)}/{tot_s}{RESET}"
        if show_pct:
            val_txt += f" {fg(C_MUTED)}({int(round(frac * 100))}%){RESET}"
        pieces.append(val_txt)
    else:
        pieces.append(f"{fg(col)}{BOLD}{int(round(frac * 100))}%{RESET}")

    swap_total = mem.get("swap_total") or 0
    swap_used = mem.get("swap_used") or 0
    if swap_total > 0 and (swap_used / swap_total) >= 0.05:
        s_used, _ = fmt_gib_pair(swap_used, swap_total)
        pieces.append(f"{fg(C_AMBER)}sw:{s_used}G{RESET}")

    return " ".join(pieces)


def _render_gpu_entry(
    gpu: dict[str, Any],
    vram_bar_w: int,
    show_temp: bool,
    show_power: bool,
    now: float,
    short_mode: bool = False,
) -> tuple[str, bool]:
    """Render one GPU readout for the unified right-side GPU pill.

    Idle GPUs stay visually quiet (no empty bar noise) so active/loaded GPUs stand out immediately.
    """
    util = gpu.get("util")
    util_f = float(util) if isinstance(util, (int, float)) else 0.0
    util_frac = max(0.0, min(1.0, util_f / 100.0))

    mem_used = gpu.get("mem_used")
    mem_total = gpu.get("mem_total")
    has_vram = isinstance(mem_used, int) and isinstance(mem_total, int) and mem_total > 0
    vram_frac = max(0.0, min(1.0, mem_used / mem_total)) if has_vram else 0.0

    computing = util_f >= 10.0
    loaded = vram_frac >= 0.05
    active = computing or loaded
    name_txt = f"G{gpu['index']}" if short_mode else str(gpu.get("short") or f"GPU{gpu['index']}")

    if computing and not short_mode:
        pulse = 0.5 + 0.5 * math.sin(now * (3.5 + util_frac * 3.5))
        arrow_ch = "»" if util_f >= 75.0 else "▸"
        therm = sample_gradient(USAGE_STOPS, util_frac)
        a_col = lerp_rgb(therm, C_SPECULAR, pulse * 0.65)
        hot_stops = (C_AMBER, C_CORAL, C_CRIMSON) if util_f >= 70.0 else (C_AQUA, C_CYAN, C_OK)
        lbl = f"{fg(a_col)}{BOLD}{arrow_ch}{RESET}{animated_gradient_text(name_txt, hot_stops, now, speed=0.45 + util_frac * 0.4, glint=True)}"
    elif active:
        lbl = f"{fg(C_TEXT)}{BOLD}{name_txt}{RESET}"
    else:
        lbl = f"{fg(C_MUTED)}{BOLD}{name_txt}{RESET}"

    pieces = [lbl]

    if util is not None:
        if util_f >= 1.0:
            u_col = sample_gradient(USAGE_STOPS, util_frac)
            pieces.append(f"{fg(u_col)}{BOLD}{int(round(util_f))}%{RESET}")
        else:
            pieces.append(f"{fg(C_MUTED)}0%{RESET}")

    if has_vram:
        # Show the VRAM bar only on active/loaded GPUs so idle GPUs stay visually serene
        if vram_bar_w > 0 and active:
            v_shimmer = ((now * (2.5 + util_frac * 3.0)) % (vram_bar_w + 3.0)) if computing else None
            pieces.append(render_gauge(vram_frac, width=vram_bar_w, shimmer_pos=v_shimmer))
        used_s, tot_s = fmt_gib_pair(mem_used, mem_total)
        v_col = sample_gradient(USAGE_STOPS, vram_frac) if loaded else C_MUTED
        if short_mode:
            pieces.append(f"{fg(v_col)}{BOLD if loaded else ''}{used_s}G{RESET}")
        else:
            pieces.append(f"{fg(v_col)}{BOLD if loaded else ''}{used_s}{RESET}{fg(C_MUTED)}/{tot_s}{RESET}")

    temp_c = gpu.get("temp_c")
    if isinstance(temp_c, (int, float)) and ((show_temp and active) or temp_c >= 70):
        tcol = temp_color(temp_c)
        hot = f"{fg(C_CRIMSON)}{BOLD}!{RESET}" if temp_c >= 83 else ""
        pieces.append(f"{fg(tcol)}{int(round(temp_c))}°{RESET}{hot}")

    power_w = gpu.get("power_w")
    power_lim = gpu.get("power_limit_w") or 0.0
    if isinstance(power_w, (int, float)) and show_power and computing:
        p_frac = max(0.0, min(1.0, power_w / power_lim)) if power_lim > 0 else 0.35
        p_col = sample_gradient(USAGE_STOPS, p_frac) if p_frac >= 0.40 else C_MUTED
        pieces.append(f"{fg(p_col)}{fmt_watts(power_w)}{RESET}")

    return " ".join(pieces), computing


def _render_battery_inline(bat: dict[str, Any], show_details: bool = True) -> str:
    """Compact battery readout for left host vitals when GPUs occupy the right pill."""
    pct = max(0.0, min(100.0, float(bat.get("pct") or 0.0)))
    st = str(bat.get("status") or "").lower()
    # Low battery = warm/alert color; healthy/charging = cool ok/subtext
    if st == "charging":
        col = C_OK
        arrow = "↑"
    elif st in ("full", "not charging", "ac"):
        col = C_SUBTEXT
        arrow = ""
    elif pct <= 15.0:
        col = C_CRIMSON
        arrow = "↓!"
    elif pct <= 30.0:
        col = C_AMBER
        arrow = "↓"
    else:
        col = C_OK if pct >= 70.0 else C_SUBTEXT
        arrow = "↓"

    txt = f"{fg(C_MUTED)}BAT{RESET} {fg(col)}{BOLD if (pct <= 30.0 or st == 'charging') else ''}{int(round(pct))}%{arrow}{RESET}"
    if show_details:
        pw = bat.get("power_w")
        rem = bat.get("time_rem")
        if isinstance(pw, (int, float)) and pw > 0.5:
            txt += f" {fg(C_MUTED)}{pw:.0f}W{RESET}"
        elif isinstance(rem, str) and rem:
            txt += f" {fg(C_MUTED)}{rem}{RESET}"
    return txt


def _render_battery_gauge_pill(bat: dict[str, Any], bar_w: int, tight: bool = False) -> str:
    """Full right-aligned battery gauge pill for laptops without discrete GPUs."""
    pct = max(0.0, min(100.0, float(bat.get("pct") or 0.0)))
    frac = pct / 100.0
    st = str(bat.get("status") or "").lower()

    # Invert thermal ramp for battery: 100% full = cool ok, 10% empty = crimson
    bat_col = C_OK if st == "charging" else sample_gradient(USAGE_STOPS, 1.0 - frac)
    if st == "charging":
        sym = f"{fg(C_OK)}{BOLD}↯{RESET}"
        suffix_arrow = f"{fg(C_OK)}↑{RESET}"
    elif st in ("full", "not charging", "ac"):
        sym = f"{fg(C_SUBTEXT)}●{RESET}"
        suffix_arrow = ""
    elif pct <= 15.0:
        sym = f"{fg(C_CRIMSON)}{BOLD}!{RESET}"
        suffix_arrow = f"{fg(C_CRIMSON)}↓{RESET}"
    else:
        sym = f"{fg(C_MUTED)}BAT{RESET}"
        suffix_arrow = f"{fg(bat_col)}↓{RESET}"

    # Render bar with full-is-healthy color
    bar_parts = [bg(C_TRACK_BG)]
    exact = frac * bar_w
    full_c = int(math.floor(exact))
    rem_8 = int(round((exact - full_c) * 8))
    if rem_8 == 8:
        full_c += 1
        rem_8 = 0
    for i in range(bar_w):
        if i < full_c:
            bar_parts.append(f"{fg(bat_col)}█")
        elif i == full_c and rem_8 > 0:
            bar_parts.append(f"{fg(bat_col)}{BLOCKS[rem_8]}")
        else:
            bar_parts.append(" ")
    bar_parts.append(RESET)
    bar = "".join(bar_parts) if bar_w > 0 else ""

    pieces = [sym]
    if bar:
        pieces.append(bar)
    pieces.append(f"{fg(bat_col)}{BOLD}{int(round(pct)):>3d}%{RESET}{suffix_arrow}")

    pw = bat.get("power_w")
    rem = bat.get("time_rem")
    if isinstance(pw, (int, float)) and pw > 0.5:
        pieces.append(f"{fg(C_MUTED)}{pw:.0f}W{RESET}")
    if isinstance(rem, str) and rem:
        pieces.append(f"{fg(C_SUBTEXT)}{rem}{RESET}")

    return render_pill(" ".join(pieces), C_PILL_BG, tight=tight)


def _render_host_vitals(
    hw: dict[str, Any],
    show_gib: bool,
    show_cpu_temp: bool,
    show_power: bool,
    now: float,
    alive: bool,
    inline_battery: dict[str, Any] | None = None,
) -> str:
    """Render clean host vitals (CPU · RAM · optional BAT / ↯ power) for Line 3's left detail wing."""
    dot = f" {fg(C_SEP)}·{RESET} "
    items: list[str] = []

    cpu_pct = float(hw.get("cpu_pct") or 0.0)
    cpu_frac = max(0.0, min(1.0, cpu_pct / 100.0))
    c_col = sample_gradient(USAGE_STOPS, cpu_frac) if cpu_pct >= 15.0 else C_SUBTEXT
    c_txt = f"{fg(C_MUTED)}CPU{RESET} {fg(c_col)}{BOLD if cpu_pct >= 15.0 else ''}{int(round(cpu_pct))}%{RESET}"
    ctemp = hw.get("cpu_temp_c")
    if isinstance(ctemp, (int, float)) and (show_cpu_temp or ctemp >= 78.0):
        c_txt += f" {fg(temp_color(ctemp))}{int(round(ctemp))}°{RESET}"
    items.append(c_txt)

    mem = hw.get("mem") or {}
    total = mem.get("total") or 0
    used = mem.get("used") or 0
    if total > 0:
        m_frac = max(0.0, min(1.0, used / total))
        m_col = sample_gradient(USAGE_STOPS, m_frac) if m_frac >= 0.55 else C_SUBTEXT
        if show_gib:
            us, ts = fmt_gib_pair(used, total)
            m_txt = f"{fg(C_MUTED)}RAM{RESET} {fg(m_col)}{BOLD if m_frac >= 0.55 else ''}{us}{RESET}{fg(C_MUTED)}/{ts}{RESET}"
        else:
            m_txt = f"{fg(C_MUTED)}RAM{RESET} {fg(m_col)}{BOLD if m_frac >= 0.55 else ''}{int(round(m_frac * 100))}%{RESET}"
        swap_total = mem.get("swap_total") or 0
        swap_used = mem.get("swap_used") or 0
        if swap_total > 0 and (swap_used / swap_total) >= 0.05:
            su, _ = fmt_gib_pair(swap_used, swap_total)
            m_txt += f" {fg(C_AMBER)}sw:{su}G{RESET}"
        items.append(m_txt)

    if inline_battery is not None:
        items.append(_render_battery_inline(inline_battery, show_details=show_power))
    else:
        pw = hw.get("total_power_w")
        if show_power and isinstance(pw, (int, float)) and pw > 0:
            cap = hw.get("total_power_cap_w")
            p_frac = max(0.0, min(1.0, pw / cap)) if (isinstance(cap, (int, float)) and cap > 0) else min(1.0, pw / 1200.0)
            bolt_base = C_AMBER if p_frac < 0.70 else sample_gradient(USAGE_STOPS, p_frac)
            bolt_col = lerp_rgb(bolt_base, C_SPECULAR, 0.35 + 0.35 * math.sin(now * 4.4)) if (alive or pw >= 400.0) else bolt_base
            val_col = sample_gradient(USAGE_STOPS, p_frac) if p_frac >= 0.30 else C_SUBTEXT
            items.append(f"{fg(bolt_col)}{BOLD}↯{RESET} {fg(val_col)}{BOLD if p_frac >= 0.30 else ''}{fmt_watts(pw)}{RESET}")

    return dot.join(items)


def frame_hud_line(
    left_str: str,
    right_str: str,
    rail_l: str,
    rail_r: str,
    frame_w: int,
) -> str:
    """Assemble a clean full-width HUD line with generous negative space and mirrored end-caps."""
    rl_w = visible_len(rail_l)
    rr_w = visible_len(rail_r)
    l_w = visible_len(left_str)
    r_w = visible_len(right_str)

    if left_str and right_str:
        gap = max(1, frame_w - rl_w - rr_w - l_w - r_w - 2)
        return f"{rail_l} {left_str}{' ' * gap}{right_str} {rail_r}"
    if left_str:
        gap = max(0, frame_w - rl_w - rr_w - l_w - 2)
        return f"{rail_l} {left_str}{' ' * gap} {rail_r}"
    if right_str:
        gap = max(0, frame_w - rl_w - rr_w - r_w - 2)
        return f"{rail_l} {' ' * gap}{right_str} {rail_r}"
    return f"{rail_l}{' ' * max(0, frame_w - rl_w - rr_w)}{rail_r}"


def render_local_line(
    hw: dict[str, Any],
    frame_w: int,
    state: str,
    now: float,
    min_head_w: int = 0,
    battery_mode: str = DEFAULT_BATTERY_MODE,
) -> str:
    """Render Line 3: left host split-pill (⬡ host  CPU · RAM · ↯) | right unified GPU or battery pill."""
    gpus: list[dict[str, Any]] = hw.get("gpus") or []
    raw_bat = hw.get("battery") if isinstance(hw.get("battery"), dict) else None
    bat = raw_bat if (battery_mode != "off" and raw_bat is not None) else None
    host = str(hw.get("host") or "local")

    max_gpu_util = max((float(g.get("util") or 0.0) for g in gpus), default=0.0)
    total_pw = float(hw.get("total_power_w") or 0.0)
    agent_active = (state or "idle").lower() in ACTIVE_STATES
    hw_hot = max_gpu_util >= 15.0 or total_pw >= 400.0
    silicon_alive = agent_active or hw_hot

    rail3_l = render_rail("╰─", 2, state, now, hw_hot=hw_hot)
    rail3_r = render_rail("─╯", 2, state, now, hw_hot=hw_hot)
    hex_ch = "⬢" if (silicon_alive and (int(now * 2.5) % 2 == 1)) else "⬡"

    profiles = [
        # Spacious full layout: host pill + CPU/RAM/Power text | unified GPU pill with 6-cell bars & temps
        {"host": "full", "tight": False, "vbar": 6, "g_temp": True, "g_pwr": False, "gib": True, "c_temp": False, "pwr": True, "g_short": False},
        # Balanced: tight pill padding, 5-cell VRAM bar on active GPU
        {"host": "full", "tight": True, "vbar": 5, "g_temp": True, "g_pwr": False, "gib": True, "c_temp": False, "pwr": True, "g_short": False},
        # Medium: drop GPU VRAM bar, keep crisp numbers & temps
        {"host": "full", "tight": True, "vbar": 0, "g_temp": True, "g_pwr": False, "gib": True, "c_temp": False, "pwr": True, "g_short": False},
        # Compact: icon host + vitals + GPUs
        {"host": "icon", "tight": True, "vbar": 0, "g_temp": True, "g_pwr": False, "gib": True, "c_temp": False, "pwr": True, "g_short": False},
        # Tight: no power, no temps
        {"host": "none", "tight": True, "vbar": 0, "g_temp": False, "g_pwr": False, "gib": True, "c_temp": False, "pwr": False, "g_short": False},
        # Ultra-tiny fallback
        {"host": "none", "tight": True, "vbar": 0, "g_temp": False, "g_pwr": False, "gib": False, "c_temp": False, "pwr": False, "g_short": True},
    ]

    rendered = ""
    for prof in profiles:
        tight = prof["tight"]

        if prof["host"] == "full":
            if silicon_alive:
                pulse = 0.5 + 0.5 * math.sin(now * 3.8)
                h_col = lerp_rgb(C_AQUA, C_SPECULAR, 0.30 + 0.45 * pulse)
                host_head = f"{fg(h_col)}{BOLD}{hex_ch}{RESET} " + animated_gradient_text(
                    host, SILICON_STOPS, now, speed=0.35, glint=hw_hot, bold=True
                )
            else:
                host_head = gradient_text(f"⬡ {host}", SILICON_STOPS, bold=True)
            host_head = pad_ansi_right(host_head, min_head_w)
        elif prof["host"] == "icon":
            host_head = f"{fg(C_AQUA)}{BOLD}{hex_ch}{RESET}"
        else:
            host_head = ""

        vitals = _render_host_vitals(
            hw,
            show_gib=prof["gib"],
            show_cpu_temp=prof["c_temp"],
            show_power=prof["pwr"],
            now=now,
            alive=silicon_alive,
            inline_battery=bat if gpus else None,
        )

        if gpus:
            left_s = (
                render_split_pill(host_head, vitals, C_PILL_HERO, C_PILL_BG, tight=tight)
                if host_head
                else render_pill(vitals, C_PILL_BG, tight=tight)
            )
            g_entries = [
                _render_gpu_entry(
                    g,
                    vram_bar_w=prof["vbar"],
                    show_temp=prof["g_temp"],
                    show_power=prof["g_pwr"],
                    now=now,
                    short_mode=prof["g_short"],
                )
                for g in gpus
            ]
            sep = f" {fg(C_SEP)}│{RESET} " if tight else f"  {fg(C_SEP)}│{RESET}  "
            right_s = render_pill(
                sep.join(txt for txt, _ in g_entries),
                C_PILL_BG,
                tight=tight,
            )
        elif bat is not None:
            # Laptop without discrete NVIDIA GPU: host + CPU/RAM on left, full battery gauge pill on right
            left_s = (
                render_split_pill(host_head, vitals, C_PILL_HERO, C_PILL_BG, tight=tight)
                if host_head
                else render_pill(vitals, C_PILL_BG, tight=tight)
            )
            right_s = _render_battery_gauge_pill(bat, bar_w=prof["vbar"] + 2 if prof["vbar"] else 0, tight=tight)
        else:
            # CPU-only desktop/server: hero host pill on left, uniform C_PILL_BG vitals pill on right
            left_s = render_pill(host_head, C_PILL_HERO, tight=tight) if host_head else ""
            right_s = render_pill(vitals, C_PILL_BG, tight=tight)

        candidate = frame_hud_line(left_s, right_s, rail3_l, rail3_r, frame_w)
        rendered = candidate
        if visible_len(candidate) <= frame_w:
            break

    return rendered


def render_statusline(
    data: dict[str, Any],
    now: float | None = None,
    hw_override: dict[str, Any] | None = None,
    theme: str | None = None,
    caps: str | None = None,
    battery: str | None = None,
    auto_sync_tmux: bool = False,
    honor_explicit: bool = False,
) -> str:
    """Render the calm, scannable 3-line cockpit HUD (left compound pills, right gauge pills)."""
    resolved_theme = apply_theme(theme, caps=caps, honor_explicit=honor_explicit)
    bat_mode = resolve_battery_mode(battery, honor_explicit=honor_explicit)
    if auto_sync_tmux:
        sync_tmux_theme(resolved_theme, CAPS_NAME, force=False)
        _record_agent_state(str(data.get("agent_state") or "idle"), now if now is not None else time.time())

    if now is None:
        now = time.time()

    cols = data.get("terminal_width")
    if not isinstance(cols, int) or cols <= 0:
        cols = 100
    frame_w = max(44, cols - 2)

    state = str(data.get("agent_state") or "idle")
    is_active = state.lower() in ACTIVE_STATES

    model = data.get("model") if isinstance(data.get("model"), dict) else {}
    model_name = str(model.get("display_name") or model.get("id") or "")

    quota = data.get("quota") if isinstance(data.get("quota"), dict) else {}
    five_h, weekly = find_gemini_buckets(quota, active_model=model_name)
    five_h_bucket = five_h[1] if five_h else None
    weekly_bucket = weekly[1] if weekly else None

    if cols >= 120:
        q_bar_w = 10
        ctx_bar_w = 8
        compact = False
        tiny = False
        tight = False
        show_tokens = True
        brand_text = "✦ GEMINI"
    elif cols >= 92:
        q_bar_w = 8
        ctx_bar_w = 6
        compact = False
        tiny = False
        tight = True
        show_tokens = False
        brand_text = "✦ GEMINI"
    elif cols >= 70:
        q_bar_w = 5
        ctx_bar_w = 5
        compact = True
        tiny = False
        tight = True
        show_tokens = False
        brand_text = "✦ GEM"
    else:
        q_bar_w = 4
        ctx_bar_w = 4
        compact = True
        tiny = True
        tight = True
        show_tokens = False
        brand_text = "✦"

    # Pre-fetch local hardware so all 3 left header pills can share one exact aligned width
    try:
        hw: dict[str, Any] | None = hw_override if hw_override is not None else collect_local_hw()
    except Exception:
        hw = None

    host_len = (len(str(hw.get("host") or "local")) + 2) if isinstance(hw, dict) else 8
    head_w = max(len(brand_text), 8, host_len) if (not compact and not tiny and host_len <= 14) else (max(len(brand_text), 8) if not compact else 0)

    # ─── Line 1: Left Split-Pill (✦ GEMINI  TIER) | Right Unified Quota Pill ─
    tier = data.get("plan_tier")
    left1_s = render_gemini_pill(
        brand_text,
        state,
        now,
        tier=tier if isinstance(tier, str) else None,
        compact=compact,
        tight=tight,
        min_head_w=head_w,
    )

    q_shimmer = ((now * 4.0) % (q_bar_w + 6.0)) if is_active else None
    q_slots: list[tuple[str, RGB | None, bool]] = []
    if not quota:
        q_slots.append(render_quota_slot_inner("5h", None, FIVE_HOURS_SECS, q_bar_w, compact=compact, show_timer=not tiny))
        q_slots.append(render_quota_slot_inner("1w", None, ONE_WEEK_SECS, q_bar_w, compact=compact, show_timer=not tiny))
    elif five_h_bucket is not None and weekly_bucket is not None:
        q_slots.append(render_quota_slot_inner("5h", five_h_bucket, FIVE_HOURS_SECS, q_bar_w, compact=compact, show_timer=not tiny, shimmer_pos=q_shimmer))
        q_slots.append(render_quota_slot_inner("1w", weekly_bucket, ONE_WEEK_SECS, q_bar_w, compact=compact, show_timer=not tiny))
    elif five_h_bucket is not None:
        q_slots.append(render_quota_slot_inner("5h", five_h_bucket, FIVE_HOURS_SECS, q_bar_w + 4, compact=compact, show_timer=not tiny, shimmer_pos=q_shimmer))
    elif weekly_bucket is not None:
        q_slots.append(render_quota_slot_inner("1w", weekly_bucket, ONE_WEEK_SECS, q_bar_w + 4, compact=compact, show_timer=not tiny, shimmer_pos=q_shimmer))
    else:
        q_slots.append(render_quota_slot_inner("5h", None, FIVE_HOURS_SECS, q_bar_w, compact=compact, show_timer=not tiny))
        q_slots.append(render_quota_slot_inner("1w", None, ONE_WEEK_SECS, q_bar_w, compact=compact, show_timer=not tiny))

    right1_s = render_quota_group_pill(q_slots, compact=compact, tight=tight)
    rail1_l = render_rail("╭─", 0, state, now)
    rail1_r = render_rail("─╮", 0, state, now)
    if visible_len(frame_hud_line(left1_s, right1_s, rail1_l, rail1_r, frame_w)) > frame_w:
        left1_s = render_gemini_pill(brand_text, state, now, tier=None, compact=True, tight=True)
    line1 = frame_hud_line(left1_s, right1_s, rail1_l, rail1_r, frame_w)

    # ─── Line 2: Left Split-Pill (State  Session Meta) | Right Context Pill ─
    state_head = render_state_inner(state, now, compact=tiny, min_head_w=head_w)
    meta2: list[str] = []

    if model_name:
        short_model = model_name if not tiny else model_name.split("(")[0].strip()
        meta2.append(f"{fg(C_TEXT)}{short_model}{RESET}")

    vcs = data.get("vcs")
    if isinstance(vcs, dict) and not tiny:
        branch = vcs.get("branch") or ""
        if not branch and vcs.get("type") == "git":
            ws = data.get("workspace") if isinstance(data.get("workspace"), dict) else {}
            branch = fast_git_branch(ws.get("current_dir") or data.get("cwd"))
        if branch:
            dirty = "*" if vcs.get("dirty") else ""
            b_col = C_CORAL if dirty else C_BLUE
            meta2.append(f"{fg(b_col)}{branch}{fg(C_AMBER)}{dirty}{RESET}")

    cycle_mode = data.get("cycle_mode")
    if isinstance(cycle_mode, str) and cycle_mode and not tiny:
        mode_colors = {
            "plan": C_CYAN,
            "auto": C_OK,
            "accept-edits": C_AMBER,
        }
        mc = mode_colors.get(cycle_mode, C_VIOLET)
        meta2.append(f"{fg(mc)}{BOLD}{cycle_mode.upper()}{RESET}")

    vim = data.get("vim")
    if isinstance(vim, dict) and vim.get("mode"):
        meta2.append(f"{fg(C_VIOLET)}{BOLD}{vim['mode']}{RESET}")

    subagents = data.get("subagents")
    if isinstance(subagents, list):
        running_subs = sum(
            1 for s in subagents if isinstance(s, dict) and s.get("status") == "running"
        )
        if running_subs:
            sub_arr = "▸" if (int(now * 3.3) % 2 == 0) else "»"
            meta2.append(f"{fg(C_CYAN)}{BOLD}{sub_arr}{running_subs} sub{RESET}")
    tasks = data.get("task_count") or 0
    if tasks:
        meta2.append(f"{fg(C_VIOLET)}{tasks} task{RESET}")
    arts = data.get("artifact_count") or 0
    if arts and not compact:
        meta2.append(f"{fg(C_SUBTEXT)}{arts} art{RESET}")
    queued = data.get("pending_input_count") or 0
    if queued:
        meta2.append(f"{fg(C_AMBER)}{queued} queued{RESET}")
    sandbox = data.get("sandbox")
    if isinstance(sandbox, dict) and sandbox.get("enabled"):
        meta2.append(f"{fg(C_OK)}sandbox{RESET}")

    ctx_shimmer = ((now * 3.8) % (ctx_bar_w + 4.0)) if is_active else None
    right2_s = render_ctx_pill(
        data.get("context_window"),
        ctx_bar_w,
        show_tokens=show_tokens,
        shimmer_pos=ctx_shimmer,
        tight=tight,
    )

    dot = f" {fg(C_SEP)}·{RESET} "
    rail2_l = render_rail("├─", 1, state, now)
    rail2_r = render_rail("─┤", 1, state, now)

    def _join_left2(items: list[str]) -> str:
        return render_split_pill(state_head, dot.join(items), C_PILL_HERO, C_PILL_BG, tight=tight)

    left2_s = _join_left2(meta2)
    while meta2 and visible_len(frame_hud_line(left2_s, right2_s, rail2_l, rail2_r, frame_w)) > frame_w:
        meta2.pop()
        left2_s = _join_left2(meta2)
    line2 = frame_hud_line(left2_s, right2_s, rail2_l, rail2_r, frame_w)

    # ─── Line 3: Left Split-Pill (⬡ host  Vitals) | Right Unified GPU Pill ──
    if hw is None:
        rail2_end_l = render_rail("╰─", 1, state, now)
        rail2_end_r = render_rail("─╯", 1, state, now)
        line2 = frame_hud_line(left2_s, right2_s, rail2_end_l, rail2_end_r, frame_w)
        return f"{line1}\n{line2}\n"

    line3 = render_local_line(hw, frame_w, state, now, min_head_w=head_w, battery_mode=bat_mode)
    return f"{line1}\n{line2}\n{line3}\n"


def _sample_payload(cols: int = 160, state: str = "working") -> dict[str, Any]:
    return {
        "terminal_width": cols,
        "agent_state": state,
        "model": {"display_name": "Gemini 4 Neon (High)"},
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


def _print_themes(caps: str | None = None) -> None:
    """Preview every built-in theme live in the current terminal."""
    active = resolve_theme_name()
    active_caps = resolve_cap_style(caps)
    try:
        cols = os.get_terminal_size().columns
    except OSError:
        cols = 160
    hw = collect_local_hw()
    now = time.time()
    for name, cfg in THEMES.items():
        marker = " (active)" if name == active else ""
        sys.stdout.write(f"\n{BOLD}{name}{marker}{RESET} — {cfg['desc']}\n")
        sys.stdout.write(
            render_statusline(
                _sample_payload(cols, "working"),
                now=now,
                hw_override=hw,
                theme=name,
                caps=active_caps,
                honor_explicit=True,
            )
        )
    sys.stdout.write(
        f"\nCaps: {BOLD}{active_caps}{RESET} ({' | '.join(CAP_STYLES)})\n"
        f"Switch theme: {BOLD}~/.gemini/antigravity-cli/statusline.py --set-theme <name>{RESET}\n"
        f"Switch caps : {BOLD}~/.gemini/antigravity-cli/statusline.py --set-caps <round|block>{RESET}\n"
    )


def _set_theme(name: str, quiet: bool = False) -> None:
    key = name.strip().lower()
    if key not in THEMES:
        valid = ", ".join(THEMES)
        sys.stderr.write(f"Unknown theme '{name}'. Available themes: {valid}\n")
        sys.exit(2)
    # Update settings.json first, then write statusline_prefs.json AFTER so prefs mtime >= settings mtime
    _update_settings_cli_flag("--theme", key)
    _save_prefs({"theme": key})
    caps = resolve_cap_style(include_settings=True)
    synced = sync_tmux_theme(key, caps, force=True)
    if not quiet:
        extra = " + tmux synced" if synced else ""
        sys.stdout.write(f"Active statusline theme set to '{key}' ({THEMES[key]['desc']}){extra}.\n")
        sys.stdout.write(render_statusline(_sample_payload(160, "working"), theme=key, caps=caps, honor_explicit=True))


def _set_caps(style: str, quiet: bool = False) -> None:
    key = style.strip().lower()
    if key not in CAP_STYLES:
        valid = ", ".join(CAP_STYLES)
        sys.stderr.write(f"Unknown cap style '{style}'. Available styles: {valid}\n")
        sys.exit(2)
    _update_settings_cli_flag("--caps", key)
    _save_prefs({"caps": key})
    theme = resolve_theme_name(include_settings=True)
    synced = sync_tmux_theme(theme, key, force=True)
    if not quiet:
        extra = " + tmux synced" if synced else ""
        sys.stdout.write(f"Active pill cap style set to '{key}'{extra}.\n")
        sys.stdout.write(render_statusline(_sample_payload(160, "working"), theme=theme, caps=key, honor_explicit=True))


def _set_battery_mode(mode: str, quiet: bool = False) -> None:
    key = mode.strip().lower()
    if key not in BATTERY_MODES:
        sys.stderr.write(f"Unknown battery mode '{mode}'. Available modes: auto, on, off\n")
        sys.exit(2)
    _update_settings_cli_flag("--battery", key)
    _save_prefs({"battery": key})
    if not quiet:
        sys.stdout.write(f"Battery display mode set to '{key}'.\n")


def _run_demo(theme: str | None = None, caps: str | None = None) -> None:
    """Interactive live terminal preview cycling through states (run with --demo)."""
    states = ("working", "thinking", "tool_use", "reviewing", "idle")
    try:
        cols = os.get_terminal_size().columns
    except OSError:
        cols = 160
    sample = _sample_payload(cols, "working")
    try:
        sys.stdout.write("\033[?25l")
        for st in states:
            sample["agent_state"] = st
            for i in range(10):
                out = render_statusline(sample, now=time.time(), theme=theme, caps=caps, honor_explicit=True)
                if i > 0 or st != states[0]:
                    sys.stdout.write("\033[3A\033[J")
                sys.stdout.write(out)
                sys.stdout.flush()
                time.sleep(0.28)
    except KeyboardInterrupt:
        pass
    finally:
        sys.stdout.write("\033[?25h")
        sys.stdout.flush()


def main() -> None:
    args = sys.argv[1:]
    theme_arg: str | None = None
    caps_arg: str | None = None
    battery_arg: str | None = None
    quiet = "--quiet" in args

    if "--theme" in args:
        idx = args.index("--theme")
        if idx + 1 < len(args):
            theme_arg = args[idx + 1]

    if "--caps" in args:
        idx = args.index("--caps")
        if idx + 1 < len(args):
            caps_arg = args[idx + 1]

    if "--battery" in args:
        idx = args.index("--battery")
        if idx + 1 < len(args):
            battery_arg = args[idx + 1]

    if "--themes" in args or "--list-themes" in args:
        _print_themes(caps=caps_arg)
        return

    if "--tmux-activity" in args:
        idx = args.index("--tmux-activity")
        cur_pane = args[idx + 1] if (idx + 1 < len(args) and not args[idx + 1].startswith("-")) else ""
        sys.stdout.write(render_tmux_activity_pill(current_pane=cur_pane))
        return

    if "--sync-tmux" in args:
        t = resolve_theme_name(theme_arg, include_settings=True, honor_explicit=bool(theme_arg))
        c = resolve_cap_style(caps_arg, include_settings=True, honor_explicit=bool(caps_arg))
        sync_tmux_theme(t, c, force=True)
        return

    if "--set-theme" in args:
        idx = args.index("--set-theme")
        if idx + 1 >= len(args):
            sys.stderr.write(f"Usage: {sys.argv[0]} --set-theme <{'|'.join(THEMES)}>\n")
            sys.exit(2)
        _set_theme(args[idx + 1], quiet=quiet)
        return

    if "--set-caps" in args:
        idx = args.index("--set-caps")
        if idx + 1 >= len(args):
            sys.stderr.write(f"Usage: {sys.argv[0]} --set-caps <{'|'.join(CAP_STYLES)}>\n")
            sys.exit(2)
        _set_caps(args[idx + 1], quiet=quiet)
        return

    if "--set-battery" in args:
        idx = args.index("--set-battery")
        if idx + 1 >= len(args):
            sys.stderr.write(f"Usage: {sys.argv[0]} --set-battery <auto|on|off>\n")
            sys.exit(2)
        _set_battery_mode(args[idx + 1], quiet=quiet)
        return

    if "--demo" in args:
        _run_demo(theme=theme_arg, caps=caps_arg)
        return

    raw = sys.stdin.read()
    try:
        data: dict[str, Any] = json.loads(raw) if raw.strip() else {}
    except json.JSONDecodeError:
        data = {}

    sys.stdout.write(
        render_statusline(
            data,
            theme=theme_arg,
            caps=caps_arg,
            battery=battery_arg,
            auto_sync_tmux=True,
        )
    )


if __name__ == "__main__":
    main()
