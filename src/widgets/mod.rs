//! Modular 3-line HUD widgets and declarative `HudConfig` visibility controls.
//!
//! Layout structure:
//! - Line 1 (`widgets::quota`): Gemini brand + plan tier | 5h & 1w quota gauges
//! - Line 2 (`widgets::session`): agent state | session metadata chips | context window gauge
//! - Line 3 (`widgets::silicon`): host + CPU/RAM/power/battery | GPU or battery gauge pill

pub mod quota;
pub mod session;
pub mod silicon;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::hw::HwSnapshot;
use crate::json::Json;
use crate::state::is_active_state;
use crate::theme::{
    BLOCKS, BOLD, BatteryMode, CapStyle, RESET, Rgb, Theme, bg, fg, lerp_rgb, render_pill,
    sample_gradient, visible_len,
};

pub const WIDGET_CATALOG: &[(&str, &str)] = &[
    ("tier", "Line 1: plan tier wing next to GEMINI badge"),
    ("quota", "Line 1: right-aligned 5h / 1w quota pill"),
    ("model", "Line 2: active model display name"),
    ("vcs", "Line 2: git branch and dirty indicator"),
    ("mode", "Line 2: cycle mode badge (AUTO / PLAN / ACCEPT-EDITS)"),
    ("vim", "Line 2: vim mode indicator"),
    ("subagents", "Line 2: running subagent counter"),
    ("tasks", "Line 2: active task counter"),
    ("artifacts", "Line 2: artifact counter"),
    ("queued", "Line 2: queued input counter"),
    ("sandbox", "Line 2: sandbox status chip"),
    ("ctx", "Line 2: right-aligned context window gauge pill"),
    ("line3", "Line 3: entire local host & silicon telemetry line"),
    ("cpu", "Line 3: CPU percentage readout"),
    ("ram", "Line 3: RAM usage readout"),
    ("power", "Line 3: system wattage readout (or inline battery wattage)"),
    ("battery", "Line 3: laptop battery readout / gauge pill"),
    ("gpu", "Line 3: right-aligned NVIDIA GPU telemetry pill"),
];

#[derive(Clone, Debug, Default)]
pub struct HudConfig {
    pub hidden: BTreeSet<String>,
}

impl HudConfig {
    pub fn from_sources(explicit_hide: &[String], prefs_hide: Option<&str>) -> Self {
        let mut cfg = Self::default();
        if let Some(p) = prefs_hide {
            cfg.apply_hide_csv(p);
        }
        if let Ok(env_h) = env::var("AGY_STATUSLINE_HIDE") {
            cfg.apply_hide_csv(&env_h);
        }
        for spec in explicit_hide {
            cfg.apply_hide_csv(spec);
        }
        cfg
    }

    pub fn apply_hide_csv(&mut self, csv: &str) {
        for raw in csv.split(',') {
            let tok = raw.trim().to_ascii_lowercase();
            if !tok.is_empty() {
                self.hidden.insert(tok);
            }
        }
    }

    pub fn enabled(&self, widget: &str) -> bool {
        !self.hidden.contains(widget)
    }
}

pub fn print_widgets_catalog() {
    println!("HUD widgets (pass to --hide <csv> or AGY_STATUSLINE_HIDE):");
    for (id, desc) in WIDGET_CATALOG {
        println!("  {:<12} {}", id, desc);
    }
}

pub fn fmt_duration(seconds: Option<f64>) -> String {
    let Some(secs) = seconds else {
        return String::new();
    };
    let s = secs.max(0.0) as u64;
    if s < 60 {
        return "<1m".into();
    }
    let days = s / 86400;
    let rem = s % 86400;
    let hours = rem / 3600;
    let mins = (rem % 3600) / 60;
    if days > 0 {
        if hours > 0 {
            format!("{days}d{hours}h")
        } else {
            format!("{days}d")
        }
    } else if hours > 0 {
        if mins > 0 {
            format!("{hours}h{mins:02}m")
        } else {
            format!("{hours}h")
        }
    } else {
        format!("{mins}m")
    }
}

pub fn fmt_tokens(n: f64) -> String {
    if n <= 0.0 {
        return "0".into();
    }
    if n >= 1_000_000.0 {
        format!("{:.1}M", n / 1_000_000.0)
    } else if n >= 1_000.0 {
        format!("{:.0}k", n / 1_000.0)
    } else {
        format!("{}", n as u64)
    }
}

pub fn fmt_gib_pair(used_bytes: u64, total_bytes: u64) -> (String, String) {
    let gib = (1024.0_f64).powi(3);
    let used_g = (used_bytes as f64 / gib).max(0.0);
    let total_g = (total_bytes as f64 / gib).max(0.0);

    let tot_s = if total_g >= 10.0 {
        format!("{:.0}G", total_g)
    } else {
        format!("{:.1}G", total_g)
    };
    let used_s = if used_g < 0.05 {
        "0".into()
    } else if used_g < 10.0 {
        format!("{:.1}", used_g)
    } else {
        format!("{:.0}", used_g)
    };
    (used_s, tot_s)
}

pub fn fmt_watts(watts: f64) -> String {
    if watts >= 1000.0 {
        if watts < 2000.0 {
            format!("{:.2}kW", watts / 1000.0)
        } else {
            format!("{:.1}kW", watts / 1000.0)
        }
    } else {
        format!("{}W", watts.round() as i64)
    }
}

pub fn temp_color(th: &Theme, temp_c: f64) -> Rgb {
    let t = ((temp_c - 32.0) / 56.0).clamp(0.0, 1.0);
    sample_gradient(&th.temp, t)
}

pub fn fast_git_branch(start_dir: Option<&str>) -> String {
    let Some(dir) = start_dir else {
        return String::new();
    };
    if dir.is_empty() {
        return String::new();
    }
    let mut cur = PathBuf::from(dir);
    for _ in 0..12 {
        let git_path = cur.join(".git");
        let head_path = if git_path.is_dir() {
            Some(git_path.join("HEAD"))
        } else if git_path.is_file() {
            fs::read_to_string(&git_path).ok().and_then(|line| {
                let gdir = line.lines().next()?.trim().strip_prefix("gitdir:")?.trim();
                let p = Path::new(gdir);
                if p.is_absolute() {
                    Some(p.join("HEAD"))
                } else {
                    Some(cur.join(p).join("HEAD"))
                }
            })
        } else {
            None
        };

        if let Some(hp) = head_path
            && hp.is_file()
        {
            if let Ok(text) = fs::read_to_string(&hp) {
                let r = text.lines().next().unwrap_or("").trim();
                if let Some(branch) = r.strip_prefix("ref: refs/heads/") {
                    return branch.to_string();
                }
                if let Some(rest) = r.strip_prefix("ref: ") {
                    return rest.rsplit('/').next().unwrap_or(rest).to_string();
                }
                return r.chars().take(7).collect();
            }
            return String::new();
        }
        if !cur.pop() {
            break;
        }
    }
    String::new()
}

pub fn render_gauge(
    th: &Theme,
    used_frac: f64,
    width: usize,
    pace_frac: Option<f64>,
    shimmer_pos: Option<f64>,
) -> String {
    let used_frac = used_frac.clamp(0.0, 1.0);
    let exact_cells = used_frac * width as f64;
    let mut full_cells = exact_cells.floor() as usize;
    let mut rem_eighths = ((exact_cells - full_cells as f64) * 8.0).round() as usize;
    if rem_eighths == 8 {
        full_cells += 1;
        rem_eighths = 0;
    }

    let pace_idx = pace_frac.and_then(|pf| {
        if pf > 0.02 && pf < 0.98 && width > 0 {
            Some(((pf * width as f64) as usize).min(width - 1))
        } else {
            None
        }
    });

    let mut out = bg(th.track_bg);
    for i in 0..width {
        let pos_t = (i as f64 + 0.5) / width as f64;
        let color_t = (used_frac * 0.82).max(pos_t * used_frac);
        let mut cell_col = sample_gradient(&th.usage, color_t);

        if let Some(sp) = shimmer_pos
            && (i < full_cells || (i == full_cells && rem_eighths > 0))
        {
            let dist = (i as f64 - sp).abs();
            if dist < 1.25 {
                let boost = ((dist / 1.25) * (std::f64::consts::PI / 2.0)).cos().powi(2);
                cell_col = lerp_rgb(cell_col, th.specular, boost * 0.55);
            }
        }

        if i < full_cells {
            out.push_str(&fg(cell_col));
            out.push('█');
        } else if i == full_cells && rem_eighths > 0 {
            out.push_str(&fg(cell_col));
            out.push_str(BLOCKS[rem_eighths]);
        } else if pace_idx == Some(i) {
            out.push_str(&fg(th.pace_tick));
            out.push('│');
        } else {
            out.push(' ');
        }
    }
    out.push_str(RESET);
    out
}

pub fn render_rail(
    th: &Theme,
    glyph: &str,
    line_idx: usize,
    state: &str,
    now: f64,
    hw_hot: bool,
) -> String {
    let s = state.to_ascii_lowercase();
    if is_active_state(&s) || s == "error" {
        let accent = th.state_accent(&s);
        let wave = 0.5 + 0.5 * ((now * 4.2) - (line_idx as f64 * 1.15)).sin();
        let col = lerp_rgb(th.border, accent, 0.25 + 0.65 * wave);
        return format!("{}{}{}", fg(col), glyph, RESET);
    }
    if line_idx == 2 && hw_hot {
        let wave = 0.5 + 0.5 * (now * 3.0).sin();
        let col = lerp_rgb(th.border, th.aqua, 0.20 + 0.45 * wave);
        return format!("{}{}{}", fg(col), glyph, RESET);
    }
    format!("{}{}{}", fg(th.border), glyph, RESET)
}

pub fn frame_hud_line(
    left_str: &str,
    right_str: &str,
    rail_l: &str,
    rail_r: &str,
    frame_w: usize,
) -> String {
    let rl_w = visible_len(rail_l);
    let rr_w = visible_len(rail_r);
    let l_w = visible_len(left_str);
    let r_w = visible_len(right_str);

    if !left_str.is_empty() && !right_str.is_empty() {
        let gap = frame_w.saturating_sub(rl_w + rr_w + l_w + r_w + 2).max(1);
        format!("{rail_l} {left_str}{}{right_str} {rail_r}", " ".repeat(gap))
    } else if !left_str.is_empty() {
        let gap = frame_w.saturating_sub(rl_w + rr_w + l_w + 2);
        format!("{rail_l} {left_str}{} {rail_r}", " ".repeat(gap))
    } else if !right_str.is_empty() {
        let gap = frame_w.saturating_sub(rl_w + rr_w + r_w + 2);
        format!("{rail_l} {}{right_str} {rail_r}", " ".repeat(gap))
    } else {
        let gap = frame_w.saturating_sub(rl_w + rr_w);
        format!("{rail_l}{}{rail_r}", " ".repeat(gap))
    }
}

pub fn render_statusline(
    data: &Json,
    now: f64,
    hw: Option<&HwSnapshot>,
    th: &Theme,
    caps: CapStyle,
    battery_mode: BatteryMode,
    cfg: &HudConfig,
) -> String {
    let cols = data
        .get("terminal_width")
        .and_then(Json::as_i64)
        .filter(|&c| c > 0)
        .unwrap_or(100) as usize;
    let frame_w = cols.saturating_sub(2).max(44);

    let state = data
        .get("agent_state")
        .and_then(Json::as_str)
        .unwrap_or("idle");
    let model = data.get("model").and_then(Json::as_obj);
    let model_name = model
        .and_then(|m| m.get("display_name").or_else(|| m.get("id")))
        .and_then(Json::as_str)
        .unwrap_or("");

    let (q_bar_w, ctx_bar_w, compact, tiny, tight, show_tokens, brand_text) = if cols >= 120 {
        (10usize, 8usize, false, false, false, true, "✦ GEMINI")
    } else if cols >= 92 {
        (8, 6, false, false, true, false, "✦ GEMINI")
    } else if cols >= 70 {
        (5, 5, true, false, true, false, "✦ GEM")
    } else {
        (4, 4, true, true, true, false, "✦")
    };

    let show_line3 = cfg.enabled("line3") && hw.is_some();
    let host_len = if show_line3 {
        hw.map(|h| {
            let name = if h.host.is_empty() { "local" } else { h.host.as_str() };
            name.chars().count() + 2
        })
        .unwrap_or(8)
    } else {
        8
    };
    let brand_len = brand_text.chars().count();
    let head_w = if !compact && !tiny && host_len <= 14 {
        brand_len.max(8).max(host_len)
    } else if !compact {
        brand_len.max(8)
    } else {
        0
    };

    let empty_map = BTreeMap::new();
    let quota_map = data
        .get("quota")
        .and_then(Json::as_obj)
        .unwrap_or(&empty_map);

    let line1 = quota::render_line1(
        th,
        caps,
        data,
        quota_map,
        model_name,
        state,
        now,
        frame_w,
        q_bar_w,
        brand_text,
        head_w,
        compact,
        tiny,
        tight,
        cfg,
    );

    let line2 = session::render_line2(
        th,
        caps,
        data,
        model_name,
        state,
        now,
        frame_w,
        ctx_bar_w,
        head_w,
        compact,
        tiny,
        tight,
        show_tokens,
        !show_line3,
        cfg,
    );

    if !show_line3 {
        return format!("{line1}\n{line2}\n");
    }

    let line3 = silicon::render_line3(
        th,
        caps,
        hw.unwrap(),
        frame_w,
        state,
        now,
        head_w,
        battery_mode,
        cfg,
    );
    format!("{line1}\n{line2}\n{line3}\n")
}

pub fn sample_payload(cols: usize, state: &str) -> Json {
    let src = format!(
        r#"{{
            "terminal_width": {cols},
            "agent_state": "{state}",
            "model": {{"display_name": "Gemini 4 Neon (High)"}},
            "plan_tier": "Ultra",
            "cycle_mode": "auto",
            "vcs": {{"type": "git", "branch": "main", "dirty": true}},
            "context_window": {{
                "used_percentage": 36.2,
                "context_window_size": 1048576,
                "current_usage": {{"input_tokens": 280000, "cache_read_input_tokens": 99000}}
            }},
            "quota": {{
                "gemini-5h": {{"remaining_fraction": 0.72, "reset_in_seconds": 11420}},
                "gemini-weekly": {{"remaining_fraction": 0.89, "reset_in_seconds": 442800}}
            }}
        }}"#
    );
    crate::json::parse(&src).expect("valid sample payload")
}

/// Build an ANSI preview of the matching tmux top pill bar (used by preview screenshot scripts).
pub fn render_tmux_bar_ansi(
    th: &Theme,
    caps: CapStyle,
    cols: usize,
    show_activity: bool,
    host: &str,
) -> String {
    let (pri_s, sec_s, _) = th.tmux_accents;
    let pri = th.slot(pri_s);
    let sec = th.slot(sec_s);

    let sess = render_pill(
        &format!("{}{BOLD}◈ {}dev{RESET}", fg(pri), fg(th.text)),
        th.hero_bg,
        caps,
        None,
        false,
    );
    let w0 = render_pill(
        &format!(
            "{}{BOLD}● 0 {}agy{RESET}{}·app{RESET}",
            fg(pri),
            fg(th.text),
            fg(sec)
        ),
        th.hero_bg,
        caps,
        None,
        false,
    );
    let w1 = render_pill(
        &format!(
            "{}{BOLD}◆ {RESET}{}1 {}agy{}·bench{RESET}",
            fg(pri),
            fg(th.muted),
            fg(th.subtext),
            fg(th.muted)
        ),
        th.pill_bg,
        caps,
        None,
        false,
    );
    let w2 = render_pill(
        &format!("{}2 {}shell{RESET}", fg(th.muted), fg(th.subtext)),
        th.pill_bg,
        caps,
        None,
        false,
    );

    let left = format!("{sess} {w0} {w1} {w2}");
    let mut right_parts = Vec::new();
    if show_activity {
        right_parts.push(render_pill(
            &format!("{}{BOLD}⣻ TOOL {RESET}{}14s{RESET}", fg(th.violet), fg(th.text)),
            th.hero_bg,
            caps,
            None,
            false,
        ));
    }
    right_parts.push(render_pill(
        &format!("{}{BOLD}⬡ {}{host}{RESET}", fg(pri), fg(sec)),
        th.pill_bg,
        caps,
        None,
        false,
    ));
    right_parts.push(render_pill(
        &format!("{}Tue {}{BOLD}14:32{RESET}", fg(th.muted), fg(th.text)),
        th.hero_bg,
        caps,
        None,
        false,
    ));
    let right = right_parts.join(" ");
    let gap = cols.saturating_sub(visible_len(&left) + visible_len(&right)).max(2);
    format!("{left}{}{right}", " ".repeat(gap))
}
