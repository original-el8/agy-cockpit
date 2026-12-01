//! 3-line balanced pill-deck HUD renderer (Gemini quotas, session telemetry, local silicon & battery).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::hw::{BatteryInfo, GpuInfo, HwSnapshot};
use crate::json::Json;
use crate::state::{
    SPIN_INIT, SPIN_REVIEW, SPIN_THINK, SPIN_TOOL, SPIN_WORK, is_active_state,
};
use crate::theme::{
    BLOCKS, BOLD, BatteryMode, CapStyle, RESET, Rgb, Theme, animated_gradient_text, bg, fg,
    gradient_text, lerp_rgb, pad_ansi_right, render_pill, render_split_pill, sample_gradient,
    visible_len,
};

const FIVE_HOURS_SECS: f64 = 5.0 * 3600.0;
const ONE_WEEK_SECS: f64 = 7.0 * 86400.0;

const STAR_WORK_FRAMES: &[&str] = &["✦", "✧", "✶", "✷", "✸", "✷", "✶", "✧"];
const STAR_THINK_FRAMES: &[&str] = &["✦", "◈", "◇", "◈"];
const STAR_TOOL_FRAMES: &[&str] = &["✦", "❖", "✶", "✧"];
const STAR_INIT_FRAMES: &[&str] = &["◇", "◈", "✦", "◈"];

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

/// Pure-Rust ISO-8601 UTC timestamp parser (e.g. `2026-12-01T19:30:00Z` or `+00:00`).
fn parse_iso8601_epoch(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.len() < 19 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    let hour: i64 = s.get(11..13)?.parse().ok()?;
    let min: i64 = s.get(14..16)?.parse().ok()?;
    let sec: i64 = s.get(17..19)?.parse().ok()?;

    let rest = &s[19..];
    let mut tz_offset_s: i64 = 0;
    if let Some(idx) = rest.find(['+', '-']) {
        let sign: i64 = if rest.as_bytes()[idx] == b'-' { -1 } else { 1 };
        let tz = &rest[idx + 1..];
        let (th, tm) = if let Some((a, b)) = tz.split_once(':') {
            (a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)
        } else if tz.len() >= 4 {
            (tz[0..2].parse::<i64>().ok()?, tz[2..4].parse::<i64>().ok()?)
        } else {
            (0, 0)
        };
        tz_offset_s = sign * (th * 3600 + tm * 60);
    }

    // Howard Hinnant's days-from-civil algorithm
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy as u64;
    let days = era * 146_097 + doe as i64 - 719_468;
    let secs = days * 86400 + hour * 3600 + min * 60 + sec - tz_offset_s;
    Some(secs as f64)
}

pub fn get_reset_seconds(bucket: &BTreeMap<String, Json>, now: f64) -> Option<f64> {
    if let Some(val) = bucket.get("reset_in_seconds").and_then(Json::as_f64)
        && val > 0.0
    {
        return Some(val);
    }
    if let Some(ts) = bucket.get("reset_time").and_then(Json::as_str)
        && !ts.is_empty()
        && let Some(target) = parse_iso8601_epoch(ts)
    {
        return Some((target - now).max(0.0));
    }
    if let Some(val) = bucket.get("reset_in_seconds").and_then(Json::as_f64)
        && val == 0.0
    {
        return Some(0.0);
    }
    None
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

fn temp_color(th: &Theme, temp_c: f64) -> Rgb {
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

fn render_rail(th: &Theme, glyph: &str, line_idx: usize, state: &str, now: f64, hw_hot: bool) -> String {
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

fn render_gemini_pill(
    th: &Theme,
    caps: CapStyle,
    brand_text: &str,
    state: &str,
    now: f64,
    tier: Option<&str>,
    compact: bool,
    tight: bool,
    min_head_w: usize,
) -> String {
    let s = state.to_ascii_lowercase();
    let is_active = is_active_state(&s) || s == "error";

    let tier_tail = match tier {
        Some(t) if !t.trim().is_empty() && !compact => {
            let t_col = if is_active {
                lerp_rgb(th.aqua, th.specular, 0.25 + 0.25 * (now * 3.5).sin())
            } else {
                th.subtext
            };
            format!("{}{}{}{}", fg(t_col), BOLD, t.trim().to_ascii_uppercase(), RESET)
        }
        _ => String::new(),
    };

    if !is_active {
        let head = pad_ansi_right(&gradient_text(brand_text, &th.gemini, true), min_head_w);
        return render_split_pill(&head, &tier_tail, th.hero_bg, th.pill_bg, th.sep, caps, tight);
    }

    let word = brand_text.strip_prefix('✦').unwrap_or(brand_text);
    let pulse = 0.5 + 0.5 * (now * 4.6).sin();
    let (star, stops, star_col): (&str, &[Rgb], Rgb) = match s.as_str() {
        "thinking" => (
            STAR_THINK_FRAMES[((now * 3.2).max(0.0) as usize) % STAR_THINK_FRAMES.len()],
            &th.gemini_think,
            lerp_rgb(th.amber, th.specular, pulse),
        ),
        "tool_use" => (
            STAR_TOOL_FRAMES[((now * 3.4).max(0.0) as usize) % STAR_TOOL_FRAMES.len()],
            &th.gemini_tool,
            lerp_rgb(th.violet, th.aqua, pulse),
        ),
        "error" => ("✕", &[th.coral, th.crimson, th.amber], th.crimson),
        "authenticating" | "initializing" => (
            STAR_INIT_FRAMES[((now * 3.0).max(0.0) as usize) % STAR_INIT_FRAMES.len()],
            &th.gemini,
            th.cyan,
        ),
        _ => (
            STAR_WORK_FRAMES[((now * 3.3).max(0.0) as usize) % STAR_WORK_FRAMES.len()],
            &th.gemini,
            lerp_rgb(th.aqua, th.specular, pulse),
        ),
    };

    let star_str = format!("{}{}{}{}", fg(star_col), BOLD, star, RESET);
    let word_str = if word.is_empty() {
        String::new()
    } else {
        animated_gradient_text(word, stops, th.specular, now, 0.52, true, true)
    };
    let head = pad_ansi_right(&format!("{star_str}{word_str}"), min_head_w);
    render_split_pill(&head, &tier_tail, th.hero_bg, th.pill_bg, th.sep, caps, tight)
}

fn bucket_priority(key: &str, active_model: &str) -> i32 {
    let k = key.to_ascii_lowercase();
    let m = active_model.to_ascii_lowercase();
    let mut score = 0;
    if k.contains("gemini") {
        score += 10;
    }
    if m.contains("flash") && k.contains("flash") {
        score += 20;
    } else if !m.contains("flash")
        && (k.contains("pro") || matches!(k.as_str(), "gemini" | "gemini-5h" | "gemini-weekly"))
    {
        score += 15;
    }
    if matches!(
        k.as_str(),
        "gemini-5h" | "gemini-weekly" | "gemini_5h" | "gemini_weekly"
    ) {
        score += 25;
    }
    score
}

pub fn find_gemini_buckets<'a>(
    quota: &'a BTreeMap<String, Json>,
    active_model: &str,
    now: f64,
) -> (
    Option<(&'a str, &'a BTreeMap<String, Json>)>,
    Option<(&'a str, &'a BTreeMap<String, Json>)>,
) {
    if quota.is_empty() {
        return (None, None);
    }
    const EXCLUDED: &[&str] = &["claude", "gpt", "openai", "anthropic", "o1", "o3", "o4"];
    const GEMINI_TOKENS: &[&str] = &["gemini", "pro", "flash", "neon", "carbon", "hydrogen", "argon"];
    const WEEKLY_TOKENS: &[&str] = &["week", "1w", "7d"];
    const FIVE_H_TOKENS: &[&str] = &["5h", "5-h", "5_h", "5hr", "five", "short", "session", "hour", "rolling"];

    let mut candidates: Vec<(&str, &BTreeMap<String, Json>, Option<f64>, bool)> = Vec::new();
    for (raw_key, val) in quota {
        let Some(entry) = val.as_obj() else {
            continue;
        };
        let k = raw_key.to_ascii_lowercase();
        if EXCLUDED.iter().any(|v| k.contains(v)) {
            continue;
        }
        let is_explicit = GEMINI_TOKENS.iter().any(|t| k.contains(t));
        candidates.push((raw_key.as_str(), entry, get_reset_seconds(entry, now), is_explicit));
    }

    if candidates.iter().any(|c| c.3) {
        candidates.retain(|c| c.3);
    }

    let mut five_h_matches: Vec<(i32, &str, &BTreeMap<String, Json>)> = Vec::new();
    let mut weekly_matches: Vec<(i32, &str, &BTreeMap<String, Json>)> = Vec::new();
    let mut unclassified: Vec<(&str, &BTreeMap<String, Json>, Option<f64>)> = Vec::new();

    for (raw_key, entry, reset_s, _) in candidates {
        let k = raw_key.to_ascii_lowercase();
        let prio = bucket_priority(raw_key, active_model);
        if WEEKLY_TOKENS.iter().any(|t| k.contains(t)) {
            weekly_matches.push((prio, raw_key, entry));
        } else if FIVE_H_TOKENS.iter().any(|t| k.contains(t)) {
            five_h_matches.push((prio, raw_key, entry));
        } else {
            unclassified.push((raw_key, entry, reset_s));
        }
    }

    five_h_matches.sort_by(|a, b| b.0.cmp(&a.0));
    weekly_matches.sort_by(|a, b| b.0.cmp(&a.0));

    let mut five_h = five_h_matches.first().map(|x| (x.1, x.2));
    let mut weekly = weekly_matches.first().map(|x| (x.1, x.2));

    if !unclassified.is_empty() {
        unclassified.sort_by(|a, b| {
            let pa = bucket_priority(a.0, active_model);
            let pb = bucket_priority(b.0, active_model);
            pb.cmp(&pa).then_with(|| {
                a.2.unwrap_or(0.0)
                    .partial_cmp(&b.2.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        for (raw_key, entry, reset_s) in unclassified {
            if reset_s.map(|r| r > 21600.0).unwrap_or(false) && weekly.is_none() {
                weekly = Some((raw_key, entry));
            } else if reset_s.map(|r| r <= 21600.0).unwrap_or(true) && five_h.is_none() {
                five_h = Some((raw_key, entry));
            }
        }
    }

    (five_h, weekly)
}

fn render_quota_slot_inner(
    th: &Theme,
    label: &str,
    bucket: Option<&BTreeMap<String, Json>>,
    window_seconds: f64,
    bar_width: usize,
    compact: bool,
    show_timer: bool,
    shimmer_pos: Option<f64>,
    now: f64,
) -> (String, Option<Rgb>, bool) {
    let lbl = format!("{}{}{}{}", fg(th.subtext), BOLD, label, RESET);
    let Some(bucket) = bucket else {
        let dots = "·".repeat(bar_width);
        let empty = format!("{}{}{}{}", bg(th.track_bg), fg(th.border), dots, RESET);
        return (
            format!("{lbl} {empty} {}--%{RESET}", fg(th.muted)),
            None,
            false,
        );
    };

    if bucket.get("disabled").and_then(Json::as_bool) == Some(true) {
        return (format!("{lbl} {}off{RESET}", fg(th.muted)), None, false);
    }

    let reset_s = get_reset_seconds(bucket, now);
    let rem_opt = bucket.get("remaining_fraction").and_then(Json::as_f64);
    let rem = match rem_opt {
        Some(v) => v.clamp(0.0, 1.0),
        None => {
            if let Some(amt) = bucket.get("remaining_amount").and_then(Json::as_f64) {
                return (
                    format!("{lbl} {}{BOLD}{amt}{RESET}", fg(th.text)),
                    None,
                    false,
                );
            }
            if reset_s.map(|r| r > 0.0).unwrap_or(false) {
                0.0
            } else {
                return (format!("{lbl} {}n/a{RESET}", fg(th.muted)), None, false);
            }
        }
    };

    let used = 1.0 - rem;
    let used_pct = (used * 100.0).round() as i64;

    let mut pace_frac = None;
    let mut hot_pace = false;
    if let Some(rs) = reset_s
        && rs > 0.0
        && window_seconds > 0.0
    {
        let elapsed = (1.0 - (rs / window_seconds)).clamp(0.0, 1.0);
        pace_frac = Some(elapsed);
        if used >= 0.20 && elapsed > 0.05 && used > (elapsed * 1.35 + 0.08) {
            hot_pace = true;
        }
    }

    let bar = render_gauge(th, used, bar_width, pace_frac, shimmer_pos);
    let pct_col = sample_gradient(&th.usage, used);

    let pct_str = if rem <= 0.005 {
        format!("{}{BOLD}LIMIT{RESET}", fg(th.crimson))
    } else {
        format!("{}{BOLD}{used_pct:>3}%{RESET}", fg(pct_col))
    };

    let cue = if rem <= 0.20 && rem > 0.005 && !compact {
        format!("{}{BOLD}!{RESET}", fg(th.coral))
    } else if hot_pace && !compact {
        format!("{}▲{RESET}", fg(th.amber))
    } else {
        String::new()
    };

    let mut timer_str = String::new();
    if show_timer
        && let Some(rs) = reset_s
        && rs > 0.0
    {
        let dur = fmt_duration(Some(rs));
        if !dur.is_empty() {
            let sp = if compact { "" } else { " " };
            timer_str = format!(" {}↻{sp}{}{dur}{RESET}", fg(th.muted), fg(th.subtext));
        }
    }

    let critical = rem <= 0.005;
    let accent = if critical {
        Some(th.crimson)
    } else if rem <= 0.20 {
        Some(th.coral)
    } else if hot_pace {
        Some(th.amber)
    } else {
        None
    };

    (format!("{lbl} {bar} {pct_str}{cue}{timer_str}"), accent, critical)
}

fn render_quota_group_pill(
    th: &Theme,
    caps: CapStyle,
    slots: &[(String, Option<Rgb>, bool)],
    compact: bool,
    tight: bool,
) -> String {
    let sep = if compact {
        format!(" {}│{RESET} ", fg(th.sep))
    } else {
        format!("  {}│{RESET}  ", fg(th.sep))
    };
    let body = slots
        .iter()
        .map(|s| s.0.as_str())
        .collect::<Vec<_>>()
        .join(&sep);
    let accent = slots.iter().find_map(|s| s.1);
    render_pill(&body, th.pill_bg, caps, accent, tight)
}

fn render_state_inner(
    th: &Theme,
    state: &str,
    now: f64,
    compact: bool,
    min_head_w: usize,
) -> String {
    let s = if state.is_empty() {
        "idle".to_string()
    } else {
        state.to_ascii_lowercase()
    };
    let step = (now * 3.3).max(0.0) as usize;
    let accent = th.state_accent(&s);
    let pulse = 0.5 + 0.5 * (now * 4.4).sin();

    match s.as_str() {
        "idle" => {
            if compact {
                format!("{}{BOLD}●{RESET}", fg(th.ok))
            } else {
                pad_ansi_right(&format!("{}{BOLD}● READY{RESET}", fg(th.ok)), min_head_w)
            }
        }
        "working" => {
            let icon = SPIN_WORK[step % SPIN_WORK.len()];
            let col = lerp_rgb(th.aqua, th.specular, 0.25 + 0.55 * pulse);
            if compact {
                format!("{}{BOLD}{icon}{RESET}", fg(col))
            } else {
                let lbl = animated_gradient_text(
                    "WORK",
                    &[th.aqua, th.cyan, th.ok],
                    th.specular,
                    now,
                    0.6,
                    true,
                    true,
                );
                pad_ansi_right(&format!("{}{BOLD}{icon}{RESET} {lbl}", fg(col)), min_head_w)
            }
        }
        "thinking" => {
            let icon = SPIN_THINK[step % SPIN_THINK.len()];
            let col = lerp_rgb(th.amber, th.specular, 0.25 + 0.55 * pulse);
            if compact {
                format!("{}{BOLD}{icon}{RESET}", fg(col))
            } else {
                let lbl = animated_gradient_text(
                    "THINK",
                    &[th.amber, th.violet, th.cyan],
                    th.specular,
                    now,
                    0.5,
                    true,
                    true,
                );
                pad_ansi_right(&format!("{}{BOLD}{icon}{RESET} {lbl}", fg(col)), min_head_w)
            }
        }
        "tool_use" => {
            let icon = SPIN_TOOL[step % SPIN_TOOL.len()];
            let col = lerp_rgb(th.violet, th.specular, 0.35 + 0.55 * pulse);
            if compact {
                format!("{}{BOLD}{icon}{RESET}", fg(col))
            } else {
                let lbl = animated_gradient_text(
                    "TOOL",
                    &[th.violet, th.amber, th.aqua],
                    th.specular,
                    now,
                    0.65,
                    true,
                    true,
                );
                pad_ansi_right(&format!("{}{BOLD}{icon}{RESET} {lbl}", fg(col)), min_head_w)
            }
        }
        "reviewing" => {
            let icon = SPIN_REVIEW[step % SPIN_REVIEW.len()];
            let col = lerp_rgb(th.amber, th.specular, 0.25 + 0.45 * pulse);
            if compact {
                format!("{}{BOLD}{icon}{RESET}", fg(col))
            } else {
                pad_ansi_right(&format!("{}{BOLD}{icon} REVIEW{RESET}", fg(col)), min_head_w)
            }
        }
        "authenticating" | "initializing" => {
            let icon = SPIN_INIT[step % SPIN_INIT.len()];
            let col = lerp_rgb(accent, th.specular, 0.25 + 0.45 * pulse);
            let label = if s == "authenticating" { "AUTH" } else { "INIT" };
            if compact {
                format!("{}{BOLD}{icon}{RESET}", fg(col))
            } else {
                pad_ansi_right(&format!("{}{BOLD}{icon} {label}{RESET}", fg(col)), min_head_w)
            }
        }
        "error" => {
            let col = lerp_rgb(th.coral, th.crimson, pulse);
            if compact {
                format!("{}{BOLD}✕{RESET}", fg(col))
            } else {
                pad_ansi_right(&format!("{}{BOLD}✕ ERROR{RESET}", fg(col)), min_head_w)
            }
        }
        other => {
            if compact {
                format!("{}{BOLD}●{RESET}", fg(th.subtext))
            } else {
                pad_ansi_right(
                    &format!("{}{BOLD}● {}{RESET}", fg(th.subtext), other.to_ascii_uppercase()),
                    min_head_w,
                )
            }
        }
    }
}

fn render_ctx_pill(
    th: &Theme,
    caps: CapStyle,
    ctx: Option<&BTreeMap<String, Json>>,
    bar_width: usize,
    show_tokens: bool,
    shimmer_pos: Option<f64>,
    tight: bool,
) -> String {
    let Some(ctx) = ctx else {
        return String::new();
    };
    let Some(used_pct) = ctx.get("used_percentage").and_then(Json::as_f64) else {
        return String::new();
    };
    let used_frac = (used_pct / 100.0).clamp(0.0, 1.0);
    let bar = render_gauge(th, used_frac, bar_width, None, shimmer_pos);
    let pct_col = sample_gradient(&th.usage, used_frac);
    let pct_txt = if used_pct >= 10.0 {
        format!("{:.0}%", used_pct)
    } else {
        format!("{:.1}%", used_pct)
    };

    let mut tok_suffix = String::new();
    if show_tokens {
        let win_size = ctx
            .get("context_window_size")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let cur = ctx.get("current_usage").and_then(Json::as_obj);
        let cur_in = cur
            .and_then(|c| c.get("input_tokens"))
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let cur_cache = cur
            .and_then(|c| c.get("cache_read_input_tokens"))
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let mut used_toks = cur_in + cur_cache;
        if used_toks <= 0.0 && win_size > 0.0 {
            used_toks = (win_size * used_frac).floor();
        }
        if win_size > 0.0 && used_toks > 0.0 {
            tok_suffix = format!(
                " {}({}/{}){RESET}",
                fg(th.muted),
                fmt_tokens(used_toks),
                fmt_tokens(win_size)
            );
        }
    }

    let accent = if used_frac >= 0.80 { Some(pct_col) } else { None };
    let inner = format!(
        "{}ctx{RESET} {bar} {}{BOLD}{pct_txt}{RESET}{tok_suffix}",
        fg(th.muted),
        fg(pct_col)
    );
    render_pill(&inner, th.pill_bg, caps, accent, tight)
}

fn render_gpu_entry(
    th: &Theme,
    gpu: &GpuInfo,
    vram_bar_w: usize,
    show_temp: bool,
    show_power: bool,
    now: f64,
    short_mode: bool,
) -> (String, bool) {
    let util_f = gpu.util.unwrap_or(0.0);
    let util_frac = (util_f / 100.0).clamp(0.0, 1.0);

    let (has_vram, vram_frac) = match (gpu.mem_used, gpu.mem_total) {
        (Some(u), Some(t)) if t > 0 => (true, (u as f64 / t as f64).clamp(0.0, 1.0)),
        _ => (false, 0.0),
    };

    let computing = util_f >= 10.0;
    let loaded = vram_frac >= 0.05;
    let active = computing || loaded;
    let name_txt = if short_mode {
        format!("G{}", gpu.index)
    } else if !gpu.short.is_empty() {
        gpu.short.clone()
    } else {
        format!("GPU{}", gpu.index)
    };

    let lbl = if computing && !short_mode {
        let pulse = 0.5 + 0.5 * (now * (3.5 + util_frac * 3.5)).sin();
        let arrow_ch = if util_f >= 75.0 { "»" } else { "▸" };
        let therm = sample_gradient(&th.usage, util_frac);
        let a_col = lerp_rgb(therm, th.specular, pulse * 0.65);
        let hot_stops = if util_f >= 70.0 {
            [th.amber, th.coral, th.crimson]
        } else {
            [th.aqua, th.cyan, th.ok]
        };
        format!(
            "{}{BOLD}{arrow_ch}{RESET}{}",
            fg(a_col),
            animated_gradient_text(
                &name_txt,
                &hot_stops,
                th.specular,
                now,
                0.45 + util_frac * 0.4,
                true,
                true
            )
        )
    } else if active {
        format!("{}{BOLD}{name_txt}{RESET}", fg(th.text))
    } else {
        format!("{}{BOLD}{name_txt}{RESET}", fg(th.muted))
    };

    let mut pieces = vec![lbl];

    if gpu.util.is_some() {
        if util_f >= 1.0 {
            let u_col = sample_gradient(&th.usage, util_frac);
            pieces.push(format!("{}{BOLD}{}%{RESET}", fg(u_col), util_f.round() as i64));
        } else {
            pieces.push(format!("{}0%{RESET}", fg(th.muted)));
        }
    }

    if has_vram
        && let (Some(mu), Some(mt)) = (gpu.mem_used, gpu.mem_total)
    {
        if vram_bar_w > 0 && active {
            let v_shimmer = if computing {
                Some((now * (2.5 + util_frac * 3.0)).rem_euclid(vram_bar_w as f64 + 3.0))
            } else {
                None
            };
            pieces.push(render_gauge(th, vram_frac, vram_bar_w, None, v_shimmer));
        }
        let (used_s, tot_s) = fmt_gib_pair(mu, mt);
        let v_col = if loaded {
            sample_gradient(&th.usage, vram_frac)
        } else {
            th.muted
        };
        let b = if loaded { BOLD } else { "" };
        if short_mode {
            pieces.push(format!("{}{b}{used_s}G{RESET}", fg(v_col)));
        } else {
            pieces.push(format!(
                "{}{b}{used_s}{RESET}{}/{tot_s}{RESET}",
                fg(v_col),
                fg(th.muted)
            ));
        }
    }

    if let Some(tc) = gpu.temp_c
        && ((show_temp && active) || tc >= 70)
    {
        let tcol = temp_color(th, tc as f64);
        let hot = if tc >= 83 {
            format!("{}{BOLD}!{RESET}", fg(th.crimson))
        } else {
            String::new()
        };
        pieces.push(format!("{}{tc}°{RESET}{hot}", fg(tcol)));
    }

    if let Some(pw) = gpu.power_w
        && show_power
        && computing
    {
        let pl = gpu.power_limit_w.unwrap_or(0.0);
        let p_frac = if pl > 0.0 {
            (pw / pl).clamp(0.0, 1.0)
        } else {
            0.35
        };
        let p_col = if p_frac >= 0.40 {
            sample_gradient(&th.usage, p_frac)
        } else {
            th.muted
        };
        pieces.push(format!("{}{}{RESET}", fg(p_col), fmt_watts(pw)));
    }

    (pieces.join(" "), computing)
}

fn render_battery_inline(th: &Theme, bat: &BatteryInfo, show_details: bool) -> String {
    let pct = bat.pct.clamp(0.0, 100.0);
    let st = bat.status.to_ascii_lowercase();
    let (col, arrow) = if st == "charging" {
        (th.ok, "↑")
    } else if matches!(st.as_str(), "full" | "not charging" | "ac") {
        (th.subtext, "")
    } else if pct <= 15.0 {
        (th.crimson, "↓!")
    } else if pct <= 30.0 {
        (th.amber, "↓")
    } else {
        (if pct >= 70.0 { th.ok } else { th.subtext }, "↓")
    };

    let b = if pct <= 30.0 || st == "charging" { BOLD } else { "" };
    let mut txt = format!(
        "{}BAT{RESET} {}{b}{}%{arrow}{RESET}",
        fg(th.muted),
        fg(col),
        pct.round() as i64
    );
    if show_details {
        if let Some(pw) = bat.power_w
            && pw > 0.5
        {
            txt.push_str(&format!(" {}{:.0}W{RESET}", fg(th.muted), pw));
        } else if let Some(ref rem) = bat.time_rem
            && !rem.is_empty()
        {
            txt.push_str(&format!(" {}{rem}{RESET}", fg(th.muted)));
        }
    }
    txt
}

fn render_battery_gauge_pill(
    th: &Theme,
    caps: CapStyle,
    bat: &BatteryInfo,
    bar_w: usize,
    tight: bool,
) -> String {
    let pct = bat.pct.clamp(0.0, 100.0);
    let frac = pct / 100.0;
    let st = bat.status.to_ascii_lowercase();

    let bat_col = if st == "charging" {
        th.ok
    } else {
        sample_gradient(&th.usage, 1.0 - frac)
    };
    let (sym, suffix_arrow) = if st == "charging" {
        (format!("{}{BOLD}↯{RESET}", fg(th.ok)), format!("{}↑{RESET}", fg(th.ok)))
    } else if matches!(st.as_str(), "full" | "not charging" | "ac") {
        (format!("{}●{RESET}", fg(th.subtext)), String::new())
    } else if pct <= 15.0 {
        (
            format!("{}{BOLD}!{RESET}", fg(th.crimson)),
            format!("{}↓{RESET}", fg(th.crimson)),
        )
    } else {
        (
            format!("{}BAT{RESET}", fg(th.muted)),
            format!("{}↓{RESET}", fg(bat_col)),
        )
    };

    let mut bar = String::new();
    if bar_w > 0 {
        bar.push_str(&bg(th.track_bg));
        let exact = frac * bar_w as f64;
        let mut full_c = exact.floor() as usize;
        let mut rem_8 = ((exact - full_c as f64) * 8.0).round() as usize;
        if rem_8 == 8 {
            full_c += 1;
            rem_8 = 0;
        }
        for i in 0..bar_w {
            if i < full_c {
                bar.push_str(&fg(bat_col));
                bar.push('█');
            } else if i == full_c && rem_8 > 0 {
                bar.push_str(&fg(bat_col));
                bar.push_str(BLOCKS[rem_8]);
            } else {
                bar.push(' ');
            }
        }
        bar.push_str(RESET);
    }

    let mut pieces = vec![sym];
    if !bar.is_empty() {
        pieces.push(bar);
    }
    pieces.push(format!(
        "{}{BOLD}{:>3}%{RESET}{suffix_arrow}",
        fg(bat_col),
        pct.round() as i64
    ));
    if let Some(pw) = bat.power_w
        && pw > 0.5
    {
        pieces.push(format!("{}{:.0}W{RESET}", fg(th.muted), pw));
    }
    if let Some(ref rem) = bat.time_rem
        && !rem.is_empty()
    {
        pieces.push(format!("{}{rem}{RESET}", fg(th.subtext)));
    }
    render_pill(&pieces.join(" "), th.pill_bg, caps, None, tight)
}

fn render_host_vitals(
    th: &Theme,
    hw: &HwSnapshot,
    show_gib: bool,
    show_cpu_temp: bool,
    show_power: bool,
    now: f64,
    alive: bool,
    inline_battery: Option<&BatteryInfo>,
) -> String {
    let dot = format!(" {}·{RESET} ", fg(th.sep));
    let mut items: Vec<String> = Vec::new();

    let cpu_pct = hw.cpu_pct;
    let cpu_frac = (cpu_pct / 100.0).clamp(0.0, 1.0);
    let c_col = if cpu_pct >= 15.0 {
        sample_gradient(&th.usage, cpu_frac)
    } else {
        th.subtext
    };
    let cb = if cpu_pct >= 15.0 { BOLD } else { "" };
    let mut c_txt = format!(
        "{}CPU{RESET} {}{cb}{}%{RESET}",
        fg(th.muted),
        fg(c_col),
        cpu_pct.round() as i64
    );
    if let Some(ct) = hw.cpu_temp_c
        && (show_cpu_temp || ct >= 78.0)
    {
        c_txt.push_str(&format!(
            " {}{}°{RESET}",
            fg(temp_color(th, ct)),
            ct.round() as i64
        ));
    }
    items.push(c_txt);

    if hw.mem.total > 0 {
        let m_frac = (hw.mem.used as f64 / hw.mem.total as f64).clamp(0.0, 1.0);
        let m_col = if m_frac >= 0.55 {
            sample_gradient(&th.usage, m_frac)
        } else {
            th.subtext
        };
        let mb = if m_frac >= 0.55 { BOLD } else { "" };
        let mut m_txt = if show_gib {
            let (us, ts) = fmt_gib_pair(hw.mem.used, hw.mem.total);
            format!(
                "{}RAM{RESET} {}{mb}{us}{RESET}{}/{ts}{RESET}",
                fg(th.muted),
                fg(m_col),
                fg(th.muted)
            )
        } else {
            format!(
                "{}RAM{RESET} {}{mb}{}%{RESET}",
                fg(th.muted),
                fg(m_col),
                (m_frac * 100.0).round() as i64
            )
        };
        if hw.mem.swap_total > 0 && (hw.mem.swap_used as f64 / hw.mem.swap_total as f64) >= 0.05 {
            let (su, _) = fmt_gib_pair(hw.mem.swap_used, hw.mem.swap_total);
            m_txt.push_str(&format!(" {}sw:{su}G{RESET}", fg(th.amber)));
        }
        items.push(m_txt);
    }

    if let Some(bat) = inline_battery {
        items.push(render_battery_inline(th, bat, show_power));
    } else if show_power
        && let Some(pw) = hw.total_power_w
        && pw > 0.0
    {
        let p_frac = match hw.total_power_cap_w {
            Some(cap) if cap > 0.0 => (pw / cap).clamp(0.0, 1.0),
            _ => (pw / 1200.0).clamp(0.0, 1.0),
        };
        let bolt_base = if p_frac < 0.70 {
            th.amber
        } else {
            sample_gradient(&th.usage, p_frac)
        };
        let bolt_col = if alive || pw >= 400.0 {
            lerp_rgb(bolt_base, th.specular, 0.35 + 0.35 * (now * 4.4).sin())
        } else {
            bolt_base
        };
        let val_col = if p_frac >= 0.30 {
            sample_gradient(&th.usage, p_frac)
        } else {
            th.subtext
        };
        let vb = if p_frac >= 0.30 { BOLD } else { "" };
        items.push(format!(
            "{}{BOLD}↯{RESET} {}{vb}{}{RESET}",
            fg(bolt_col),
            fg(val_col),
            fmt_watts(pw)
        ));
    }

    items.join(&dot)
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

#[derive(Clone, Copy)]
enum HostMode {
    Full,
    Icon,
    None,
}

#[derive(Clone, Copy)]
struct LocalProfile {
    host: HostMode,
    tight: bool,
    vbar: usize,
    g_temp: bool,
    g_pwr: bool,
    gib: bool,
    c_temp: bool,
    pwr: bool,
    g_short: bool,
}

const LOCAL_PROFILES: &[LocalProfile] = &[
    LocalProfile { host: HostMode::Full, tight: false, vbar: 6, g_temp: true, g_pwr: false, gib: true, c_temp: false, pwr: true, g_short: false },
    LocalProfile { host: HostMode::Full, tight: true,  vbar: 5, g_temp: true, g_pwr: false, gib: true, c_temp: false, pwr: true, g_short: false },
    LocalProfile { host: HostMode::Full, tight: true,  vbar: 0, g_temp: true, g_pwr: false, gib: true, c_temp: false, pwr: true, g_short: false },
    LocalProfile { host: HostMode::Icon, tight: true,  vbar: 0, g_temp: true, g_pwr: false, gib: true, c_temp: false, pwr: true, g_short: false },
    LocalProfile { host: HostMode::None, tight: true,  vbar: 0, g_temp: false, g_pwr: false, gib: true, c_temp: false, pwr: false, g_short: false },
    LocalProfile { host: HostMode::None, tight: true,  vbar: 0, g_temp: false, g_pwr: false, gib: false, c_temp: false, pwr: false, g_short: true },
];

fn render_local_line(
    th: &Theme,
    caps: CapStyle,
    hw: &HwSnapshot,
    frame_w: usize,
    state: &str,
    now: f64,
    min_head_w: usize,
    battery_mode: BatteryMode,
) -> String {
    let bat = if battery_mode == BatteryMode::Off {
        None
    } else {
        hw.battery.as_ref()
    };
    let host = if hw.host.is_empty() { "local" } else { hw.host.as_str() };
    let max_gpu_util = hw
        .gpus
        .iter()
        .filter_map(|g| g.util)
        .fold(0.0f64, f64::max);
    let total_pw = hw.total_power_w.unwrap_or(0.0);
    let agent_active = is_active_state(state);
    let hw_hot = max_gpu_util >= 15.0 || total_pw >= 400.0;
    let silicon_alive = agent_active || hw_hot;

    let rail3_l = render_rail(th, "╰─", 2, state, now, hw_hot);
    let rail3_r = render_rail(th, "─╯", 2, state, now, hw_hot);
    let hex_ch = if silicon_alive && (((now * 2.5).max(0.0) as usize) % 2 == 1) {
        "⬢"
    } else {
        "⬡"
    };

    let mut rendered = String::new();
    for prof in LOCAL_PROFILES {
        let host_head = match prof.host {
            HostMode::Full => {
                let raw = if silicon_alive {
                    let pulse = 0.5 + 0.5 * (now * 3.8).sin();
                    let h_col = lerp_rgb(th.aqua, th.specular, 0.30 + 0.45 * pulse);
                    format!(
                        "{}{BOLD}{hex_ch}{RESET} {}",
                        fg(h_col),
                        animated_gradient_text(host, &th.silicon, th.specular, now, 0.35, hw_hot, true)
                    )
                } else {
                    gradient_text(&format!("⬡ {host}"), &th.silicon, true)
                };
                pad_ansi_right(&raw, min_head_w)
            }
            HostMode::Icon => format!("{}{BOLD}{hex_ch}{RESET}", fg(th.aqua)),
            HostMode::None => String::new(),
        };

        let vitals = render_host_vitals(
            th,
            hw,
            prof.gib,
            prof.c_temp,
            prof.pwr,
            now,
            silicon_alive,
            if !hw.gpus.is_empty() { bat } else { None },
        );

        let (left_s, right_s) = if !hw.gpus.is_empty() {
            let ls = if !host_head.is_empty() {
                render_split_pill(&host_head, &vitals, th.hero_bg, th.pill_bg, th.sep, caps, prof.tight)
            } else {
                render_pill(&vitals, th.pill_bg, caps, None, prof.tight)
            };
            let g_entries: Vec<String> = hw
                .gpus
                .iter()
                .map(|g| {
                    render_gpu_entry(th, g, prof.vbar, prof.g_temp, prof.g_pwr, now, prof.g_short).0
                })
                .collect();
            let sep = if prof.tight {
                format!(" {}│{RESET} ", fg(th.sep))
            } else {
                format!("  {}│{RESET}  ", fg(th.sep))
            };
            let rs = render_pill(&g_entries.join(&sep), th.pill_bg, caps, None, prof.tight);
            (ls, rs)
        } else if let Some(b) = bat {
            let ls = if !host_head.is_empty() {
                render_split_pill(&host_head, &vitals, th.hero_bg, th.pill_bg, th.sep, caps, prof.tight)
            } else {
                render_pill(&vitals, th.pill_bg, caps, None, prof.tight)
            };
            let bar_w = if prof.vbar > 0 { prof.vbar + 2 } else { 0 };
            let rs = render_battery_gauge_pill(th, caps, b, bar_w, prof.tight);
            (ls, rs)
        } else {
            let ls = if !host_head.is_empty() {
                render_pill(&host_head, th.hero_bg, caps, None, prof.tight)
            } else {
                String::new()
            };
            let rs = render_pill(&vitals, th.pill_bg, caps, None, prof.tight);
            (ls, rs)
        };

        let candidate = frame_hud_line(&left_s, &right_s, &rail3_l, &rail3_r, frame_w);
        let fits = visible_len(&candidate) <= frame_w;
        rendered = candidate;
        if fits {
            break;
        }
    }
    rendered
}

pub fn render_statusline(
    data: &Json,
    now: f64,
    hw: Option<&HwSnapshot>,
    th: &Theme,
    caps: CapStyle,
    battery_mode: BatteryMode,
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
    let is_active = is_active_state(state);

    let model = data.get("model").and_then(Json::as_obj);
    let model_name = model
        .and_then(|m| m.get("display_name").or_else(|| m.get("id")))
        .and_then(Json::as_str)
        .unwrap_or("");

    let empty_map = BTreeMap::new();
    let quota = data
        .get("quota")
        .and_then(Json::as_obj)
        .unwrap_or(&empty_map);
    let (five_h, weekly) = find_gemini_buckets(quota, model_name, now);
    let five_h_bucket = five_h.map(|(_, b)| b);
    let weekly_bucket = weekly.map(|(_, b)| b);

    let (q_bar_w, ctx_bar_w, compact, tiny, tight, show_tokens, brand_text) = if cols >= 120 {
        (10usize, 8usize, false, false, false, true, "✦ GEMINI")
    } else if cols >= 92 {
        (8, 6, false, false, true, false, "✦ GEMINI")
    } else if cols >= 70 {
        (5, 5, true, false, true, false, "✦ GEM")
    } else {
        (4, 4, true, true, true, false, "✦")
    };

    let host_len = hw
        .map(|h| {
            let name = if h.host.is_empty() { "local" } else { h.host.as_str() };
            name.chars().count() + 2
        })
        .unwrap_or(8);
    let brand_len = brand_text.chars().count();
    let head_w = if !compact && !tiny && host_len <= 14 {
        brand_len.max(8).max(host_len)
    } else if !compact {
        brand_len.max(8)
    } else {
        0
    };

    // ─── Line 1: Left Split-Pill (✦ GEMINI  TIER) | Right Unified Quota Pill ─
    let tier = data.get("plan_tier").and_then(Json::as_str);
    let mut left1_s = render_gemini_pill(th, caps, brand_text, state, now, tier, compact, tight, head_w);

    let q_shimmer = if is_active {
        Some((now * 4.0).rem_euclid(q_bar_w as f64 + 6.0))
    } else {
        None
    };
    let mut q_slots = Vec::new();
    if quota.is_empty() {
        q_slots.push(render_quota_slot_inner(th, "5h", None, FIVE_HOURS_SECS, q_bar_w, compact, !tiny, None, now));
        q_slots.push(render_quota_slot_inner(th, "1w", None, ONE_WEEK_SECS, q_bar_w, compact, !tiny, None, now));
    } else if five_h_bucket.is_some() && weekly_bucket.is_some() {
        q_slots.push(render_quota_slot_inner(th, "5h", five_h_bucket, FIVE_HOURS_SECS, q_bar_w, compact, !tiny, q_shimmer, now));
        q_slots.push(render_quota_slot_inner(th, "1w", weekly_bucket, ONE_WEEK_SECS, q_bar_w, compact, !tiny, None, now));
    } else if five_h_bucket.is_some() {
        q_slots.push(render_quota_slot_inner(th, "5h", five_h_bucket, FIVE_HOURS_SECS, q_bar_w + 4, compact, !tiny, q_shimmer, now));
    } else if weekly_bucket.is_some() {
        q_slots.push(render_quota_slot_inner(th, "1w", weekly_bucket, ONE_WEEK_SECS, q_bar_w + 4, compact, !tiny, q_shimmer, now));
    } else {
        q_slots.push(render_quota_slot_inner(th, "5h", None, FIVE_HOURS_SECS, q_bar_w, compact, !tiny, None, now));
        q_slots.push(render_quota_slot_inner(th, "1w", None, ONE_WEEK_SECS, q_bar_w, compact, !tiny, None, now));
    }

    let right1_s = render_quota_group_pill(th, caps, &q_slots, compact, tight);
    let rail1_l = render_rail(th, "╭─", 0, state, now, false);
    let rail1_r = render_rail(th, "─╮", 0, state, now, false);
    if visible_len(&frame_hud_line(&left1_s, &right1_s, &rail1_l, &rail1_r, frame_w)) > frame_w {
        left1_s = render_gemini_pill(th, caps, brand_text, state, now, None, true, true, 0);
    }
    let line1 = frame_hud_line(&left1_s, &right1_s, &rail1_l, &rail1_r, frame_w);

    // ─── Line 2: Left Split-Pill (State  Session Meta) | Right Context Pill ─
    let state_head = render_state_inner(th, state, now, tiny, head_w);
    let mut meta2: Vec<String> = Vec::new();

    if !model_name.is_empty() {
        let short_model = if tiny {
            model_name.split('(').next().unwrap_or(model_name).trim()
        } else {
            model_name
        };
        meta2.push(format!("{}{short_model}{RESET}", fg(th.text)));
    }

    if !tiny && let Some(vcs) = data.get("vcs").and_then(Json::as_obj) {
        let mut branch = vcs
            .get("branch")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string();
        if branch.is_empty() && vcs.get("type").and_then(Json::as_str) == Some("git") {
            let cwd = data
                .get("workspace")
                .and_then(|w| w.get("current_dir"))
                .and_then(Json::as_str)
                .or_else(|| data.get("cwd").and_then(Json::as_str));
            branch = fast_git_branch(cwd);
        }
        if !branch.is_empty() {
            let dirty = if vcs.get("dirty").and_then(Json::as_bool) == Some(true) {
                "*"
            } else {
                ""
            };
            let b_col = if !dirty.is_empty() { th.coral } else { th.blue };
            meta2.push(format!("{}{branch}{}{dirty}{RESET}", fg(b_col), fg(th.amber)));
        }
    }

    if !tiny
        && let Some(cm) = data.get("cycle_mode").and_then(Json::as_str)
        && !cm.is_empty()
    {
        let mc = match cm {
            "plan" => th.cyan,
            "auto" => th.ok,
            "accept-edits" => th.amber,
            _ => th.violet,
        };
        meta2.push(format!("{}{BOLD}{}{RESET}", fg(mc), cm.to_ascii_uppercase()));
    }

    if let Some(mode) = data
        .get("vim")
        .and_then(|v| v.get("mode"))
        .and_then(Json::as_str)
        && !mode.is_empty()
    {
        meta2.push(format!("{}{BOLD}{mode}{RESET}", fg(th.violet)));
    }

    if let Some(subs) = data.get("subagents").and_then(Json::as_arr) {
        let running = subs
            .iter()
            .filter(|s| s.get("status").and_then(Json::as_str) == Some("running"))
            .count();
        if running > 0 {
            let arr = if (((now * 3.3).max(0.0) as usize) % 2) == 0 {
                "▸"
            } else {
                "»"
            };
            meta2.push(format!("{}{BOLD}{arr}{running} sub{RESET}", fg(th.cyan)));
        }
    }

    let tasks = data.get("task_count").and_then(Json::as_u64).unwrap_or(0);
    if tasks > 0 {
        meta2.push(format!("{}{tasks} task{RESET}", fg(th.violet)));
    }

    let arts = data.get("artifact_count").and_then(Json::as_u64).unwrap_or(0);
    if arts > 0 && !compact {
        meta2.push(format!("{}{arts} art{RESET}", fg(th.subtext)));
    }

    let queued = data
        .get("pending_input_count")
        .and_then(Json::as_u64)
        .unwrap_or(0);
    if queued > 0 {
        meta2.push(format!("{}{queued} queued{RESET}", fg(th.amber)));
    }

    if data
        .get("sandbox")
        .and_then(|s| s.get("enabled"))
        .and_then(Json::as_bool)
        == Some(true)
    {
        meta2.push(format!("{}sandbox{RESET}", fg(th.ok)));
    }

    let ctx_shimmer = if is_active {
        Some((now * 3.8).rem_euclid(ctx_bar_w as f64 + 4.0))
    } else {
        None
    };
    let right2_s = render_ctx_pill(
        th,
        caps,
        data.get("context_window").and_then(Json::as_obj),
        ctx_bar_w,
        show_tokens,
        ctx_shimmer,
        tight,
    );

    let dot = format!(" {}·{RESET} ", fg(th.sep));
    let rail2_l = render_rail(th, "├─", 1, state, now, false);
    let rail2_r = render_rail(th, "─┤", 1, state, now, false);

    let join_left2 = |items: &[String]| {
        render_split_pill(&state_head, &items.join(&dot), th.hero_bg, th.pill_bg, th.sep, caps, tight)
    };
    let mut left2_s = join_left2(&meta2);
    while !meta2.is_empty()
        && visible_len(&frame_hud_line(&left2_s, &right2_s, &rail2_l, &rail2_r, frame_w)) > frame_w
    {
        meta2.pop();
        left2_s = join_left2(&meta2);
    }

    let Some(hw) = hw else {
        let rail2_end_l = render_rail(th, "╰─", 1, state, now, false);
        let rail2_end_r = render_rail(th, "─╯", 1, state, now, false);
        let line2 = frame_hud_line(&left2_s, &right2_s, &rail2_end_l, &rail2_end_r, frame_w);
        return format!("{line1}\n{line2}\n");
    };

    let line2 = frame_hud_line(&left2_s, &right2_s, &rail2_l, &rail2_r, frame_w);
    let line3 = render_local_line(th, caps, hw, frame_w, state, now, head_w, battery_mode);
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
