"""Unit tests for agy-cockpit statusline rendering, themes, and width balance."""

from __future__ import annotations

import importlib.util
import os
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPEC = importlib.util.spec_from_file_location("statusline", ROOT / "statusline.py")
assert SPEC and SPEC.loader
sl = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(sl)


def _sample_hw() -> dict:
    return {
        "host": "workstation",
        "cores": 64,
        "cpu_pct": 28.0,
        "cpu_hist": [10.0, 22.0, 31.0, 28.0],
        "load1": 4.2,
        "cpu_temp_c": 56.0,
        "mem": {
            "total": 256 * 1024**3,
            "used": 96 * 1024**3,
            "swap_total": 0,
            "swap_used": 0,
        },
        "gpus": [
            {
                "index": 0,
                "name": "NVIDIA RTX PRO 6000 Blackwell Max-Q Workstation Edition",
                "short": "PRO6K",
                "util": 12.0,
                "mem_used": int(18.5 * 1024**3),
                "mem_total": int(96 * 1024**3),
                "temp_c": 48,
                "power_w": 92.0,
                "power_limit_w": 300.0,
            },
            {
                "index": 1,
                "name": "NVIDIA GB300",
                "short": "GB300",
                "util": 88.0,
                "mem_used": int(210 * 1024**3),
                "mem_total": int(251 * 1024**3),
                "temp_c": 71,
                "power_w": 940.0,
                "power_limit_w": 1300.0,
            },
        ],
        "gpu_hist": {"0": [2.0, 8.0, 12.0, 12.0], "1": [40.0, 72.0, 85.0, 88.0]},
        "host_power_w": 95.0,
        "total_power_w": 1127.0,
        "total_power_cap_w": 1900.0,
    }


def _sample_payload(cols: int = 160, state: str = "working") -> dict:
    return {
        "terminal_width": cols,
        "agent_state": state,
        "model": {"id": "Gemini 4 Neon (High)", "display_name": "Gemini 4 Neon (High)"},
        "plan_tier": "Ultra",
        "cycle_mode": "auto",
        "vcs": {"type": "git", "branch": "main", "dirty": True},
        "subagents": [{"name": "scout", "status": "running"}],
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


class StatuslineTests(unittest.TestCase):
    def test_gpu_short_names(self) -> None:
        self.assertEqual(
            sl.short_gpu_name("NVIDIA RTX PRO 6000 Blackwell Max-Q Workstation Edition", 0),
            "PRO6K",
        )
        self.assertEqual(sl.short_gpu_name("NVIDIA GB300", 1), "GB300")
        self.assertEqual(sl.short_gpu_name("NVIDIA GB10", 0), "GB10")
        self.assertEqual(sl.short_gpu_name("NVIDIA H100 80GB HBM3", 0), "H100")
        self.assertEqual(sl.short_gpu_name("NVIDIA GeForce RTX 4090", 0), "4090")

    def test_all_themes_and_cap_styles_render_three_balanced_lines(self) -> None:
        hw = _sample_hw()
        payload = _sample_payload(cols=160, state="working")
        expected_w = 158
        for theme_name in sl.THEMES:
            for caps in sl.CAP_STYLES:
                out = sl.render_statusline(
                    payload,
                    now=100.3,
                    hw_override=hw,
                    theme=theme_name,
                    caps=caps,
                    honor_explicit=True,
                )
                lines = out.splitlines()
                self.assertEqual(len(lines), 3, f"{theme_name}/{caps}")
                plain = [sl.ANSI_RE.sub("", ln) for ln in lines]
                self.assertTrue(plain[0].startswith("╭─") and plain[0].endswith("─╮"))
                self.assertTrue(plain[1].startswith("├─") and plain[1].endswith("─┤"))
                self.assertTrue(plain[2].startswith("╰─") and plain[2].endswith("─╯"))
                for idx, ln in enumerate(lines):
                    self.assertEqual(
                        sl.visible_len(ln),
                        expected_w,
                        f"Line {idx + 1} width mismatch for {theme_name}/{caps}",
                    )

    def test_responsive_widths_never_overflow(self) -> None:
        hw = _sample_hw()
        for cols in (180, 160, 140, 120, 100, 84, 72, 64):
            payload = _sample_payload(cols=cols, state="working")
            out = sl.render_statusline(
                payload,
                now=100.6,
                hw_override=hw,
                theme="amber",
                caps="round",
                honor_explicit=True,
            )
            lines = out.splitlines()
            self.assertEqual(len(lines), 3)
            frame_w = max(44, cols - 2)
            for idx, ln in enumerate(lines):
                self.assertLessEqual(
                    sl.visible_len(ln),
                    frame_w,
                    f"Overflow on L{idx + 1} at cols={cols}: {sl.visible_len(ln)} > {frame_w}",
                )

    def test_empty_payload_and_cpu_only_host(self) -> None:
        cpu_only = {
            "host": "cpu-node",
            "cores": 16,
            "cpu_pct": 14.0,
            "cpu_hist": [8.0, 12.0, 14.0],
            "load1": 1.1,
            "cpu_temp_c": 45.0,
            "mem": {"total": 64 * 1024**3, "used": 24 * 1024**3, "swap_total": 0, "swap_used": 0},
            "gpus": [],
            "gpu_hist": {},
            "host_power_w": None,
            "total_power_w": None,
            "total_power_cap_w": None,
        }
        out = sl.render_statusline(
            {"terminal_width": 120},
            now=100.0,
            hw_override=cpu_only,
            theme="midnight",
            honor_explicit=True,
        )
        lines = out.splitlines()
        self.assertEqual(len(lines), 3)
        for ln in lines:
            self.assertEqual(sl.visible_len(ln), 118)

    def test_zero_layout_shift_across_states(self) -> None:
        hw = _sample_hw()
        chevron_cols: set[tuple[int, int, int]] = set()
        for state in ("idle", "working", "thinking", "tool_use", "reviewing", "error"):
            out = sl.render_statusline(
                _sample_payload(cols=160, state=state),
                now=100.3,
                hw_override=hw,
                theme="amber",
                caps="round",
                honor_explicit=True,
            )
            plain = [sl.ANSI_RE.sub("", ln) for ln in out.splitlines()]
            cols_found = tuple(ln.index("\ue0b0") for ln in plain)
            self.assertEqual(len(set(cols_found)), 1, f"Chevrons misaligned in state={state}: {cols_found}")
            chevron_cols.add(cols_found)
        self.assertEqual(len(chevron_cols), 1, f"Pill widths shifted across states: {chevron_cols}")

    def test_tmux_activity_pill_renders_active_and_clears_on_idle(self) -> None:
        import tempfile

        with tempfile.TemporaryDirectory() as tmpdir:
            old_cfg = os.environ.get("AGY_CONFIG_DIR")
            old_tmux = os.environ.get("TMUX")
            old_pane = os.environ.get("TMUX_PANE")
            os.makedirs(os.path.join(tmpdir, "cache"), exist_ok=True)
            os.environ["AGY_CONFIG_DIR"] = tmpdir
            os.environ["TMUX"] = "/tmp/tmux-test,1,0"
            os.environ["TMUX_PANE"] = "%9"
            try:
                sl._record_agent_state("tool_use", 1000.0)
                pill_same = sl.render_tmux_activity_pill(current_pane="%9", now=1014.0)
                self.assertIn("TOOL", pill_same)
                self.assertIn("14s", pill_same)

                # Unfocused panes do not show another pane's activity in their own top-right bar
                pill_other = sl.render_tmux_activity_pill(current_pane="%2", now=1015.0)
                self.assertEqual(pill_other, "")

                sl._record_agent_state("idle", 1016.0)
                self.assertEqual(sl.render_tmux_activity_pill(current_pane="%9", now=1017.0), "")
            finally:
                for k, v in (("AGY_CONFIG_DIR", old_cfg), ("TMUX", old_tmux), ("TMUX_PANE", old_pane)):
                    if v is None:
                        os.environ.pop(k, None)
                    else:
                        os.environ[k] = v

    def test_laptop_battery_gauge_and_opt_out(self) -> None:
        laptop_hw = {
            "host": "macbook",
            "cores": 12,
            "cpu_pct": 18.0,
            "cpu_hist": [12.0, 18.0],
            "load1": 1.4,
            "cpu_temp_c": None,
            "mem": {"total": 36 * 1024**3, "used": 18 * 1024**3, "swap_total": 0, "swap_used": 0},
            "battery": {"pct": 74.0, "status": "discharging", "power_w": 11.2, "time_rem": "4h20m"},
            "gpus": [],
            "gpu_hist": {},
            "host_power_w": None,
            "total_power_w": None,
            "total_power_cap_w": None,
        }
        out_on = sl.render_statusline(
            _sample_payload(cols=140, state="idle"),
            now=100.0,
            hw_override=laptop_hw,
            theme="obsidian",
            battery="auto",
            honor_explicit=True,
        )
        lines_on = out_on.splitlines()
        self.assertEqual(len(lines_on), 3)
        plain3 = sl.ANSI_RE.sub("", lines_on[2])
        self.assertIn("74%", plain3)
        self.assertIn("4h20m", plain3)
        self.assertEqual(sl.visible_len(lines_on[2]), 138)

        out_off = sl.render_statusline(
            _sample_payload(cols=140, state="idle"),
            now=100.0,
            hw_override=laptop_hw,
            theme="obsidian",
            battery="off",
            honor_explicit=True,
        )
        plain3_off = sl.ANSI_RE.sub("", out_off.splitlines()[2])
        self.assertNotIn("74%", plain3_off)
        self.assertNotIn("BAT", plain3_off)

    def test_find_gemini_buckets_excludes_other_vendors(self) -> None:
        quota = {
            "claude-5h": {"remaining_fraction": 0.1, "reset_in_seconds": 3600},
            "gemini-5h": {"remaining_fraction": 0.8, "reset_in_seconds": 7200},
            "gemini-weekly": {"remaining_fraction": 0.9, "reset_in_seconds": 400000},
        }
        five_h, weekly = sl.find_gemini_buckets(quota, active_model="Gemini 4 Neon")
        self.assertIsNotNone(five_h)
        self.assertIsNotNone(weekly)
        self.assertEqual(five_h[0], "gemini-5h")
        self.assertEqual(weekly[0], "gemini-weekly")


if __name__ == "__main__":
    unittest.main()
