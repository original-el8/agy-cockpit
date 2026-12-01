//! Line 1 widgets: Gemini brand split-pill, bucket matching, and unified 5h / 1w quota pill.

use std::collections::BTreeMap;

use crate::json::Json;
use crate::state::is_active_state;
use crate::theme::{
    BOLD, CapStyle, RESET, Rgb, Theme, animated_gradient_text, bg, fg, gradient_text, lerp_rgb,
    pad_ansi_right, render_pill, render_split_pill, sample_gradient, visible_len,
};
use crate::widgets::{HudConfig, fmt_duration, frame_hud_line, render_gauge, render_rail};

const FIVE_HOURS_SECS: f64 = 5.0 * 3600.0;
const ONE_WEEK_SECS: f64 = 7.0 * 86400.0;

const STAR_WORK_FRAMES: &[&str] = &["✦", "✧", "✶", "✷", "✸", "✷", "✶", "✧"];
const STAR_THINK_FRAMES: &[&str] = &["✦", "◈", "◇", "◈"];
const STAR_TOOL_FRAMES: &[&str] = &["✦", "❖", "✶", "✧"];
const STAR_INIT_FRAMES: &[&str] = &["◇", "◈", "✦", "◈"];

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

#[allow(clippy::too_many_arguments)]
pub fn render_line1(
    th: &Theme,
    caps: CapStyle,
    data: &Json,
    quota: &BTreeMap<String, Json>,
    model_name: &str,
    state: &str,
    now: f64,
    frame_w: usize,
    q_bar_w: usize,
    brand_text: &str,
    head_w: usize,
    compact: bool,
    tiny: bool,
    tight: bool,
    cfg: &HudConfig,
) -> String {
    let is_active = is_active_state(state);
    let tier = if cfg.enabled("tier") {
        data.get("plan_tier").and_then(Json::as_str)
    } else {
        None
    };
    let mut left1_s = render_gemini_pill(th, caps, brand_text, state, now, tier, compact, tight, head_w);

    let right1_s = if cfg.enabled("quota") {
        let (five_h, weekly) = find_gemini_buckets(quota, model_name, now);
        let five_h_bucket = five_h.map(|(_, b)| b);
        let weekly_bucket = weekly.map(|(_, b)| b);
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
        render_quota_group_pill(th, caps, &q_slots, compact, tight)
    } else {
        String::new()
    };

    let rail1_l = render_rail(th, "╭─", 0, state, now, false);
    let rail1_r = render_rail(th, "─╮", 0, state, now, false);
    if visible_len(&frame_hud_line(&left1_s, &right1_s, &rail1_l, &rail1_r, frame_w)) > frame_w {
        left1_s = render_gemini_pill(th, caps, brand_text, state, now, None, true, true, 0);
    }
    frame_hud_line(&left1_s, &right1_s, &rail1_l, &rail1_r, frame_w)
}
