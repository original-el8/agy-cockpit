//! Line 2 widgets: fixed-width agent state badge, modular metadata chips, and context gauge pill.

use std::collections::BTreeMap;

use crate::json::Json;
use crate::state::{
    SPIN_INIT, SPIN_REVIEW, SPIN_THINK, SPIN_TOOL, SPIN_WORK, is_active_state,
};
use crate::theme::{
    BOLD, CapStyle, RESET, Theme, animated_gradient_text, fg, lerp_rgb, pad_ansi_right,
    render_pill, render_split_pill, sample_gradient, visible_len,
};
use crate::widgets::{
    HudConfig, fast_git_branch, fmt_tokens, frame_hud_line, render_gauge, render_rail,
};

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

#[allow(clippy::too_many_arguments)]
pub fn render_line2(
    th: &Theme,
    caps: CapStyle,
    data: &Json,
    model_name: &str,
    state: &str,
    now: f64,
    frame_w: usize,
    ctx_bar_w: usize,
    head_w: usize,
    compact: bool,
    tiny: bool,
    tight: bool,
    show_tokens: bool,
    is_bottom_line: bool,
    cfg: &HudConfig,
) -> String {
    let is_active = is_active_state(state);
    let state_head = render_state_inner(th, state, now, tiny, head_w);
    let mut meta2: Vec<String> = Vec::new();

    if cfg.enabled("model") && !model_name.is_empty() {
        let short_model = if tiny {
            model_name.split('(').next().unwrap_or(model_name).trim()
        } else {
            model_name
        };
        meta2.push(format!("{}{short_model}{RESET}", fg(th.text)));
    }

    if cfg.enabled("vcs")
        && !tiny
        && let Some(vcs) = data.get("vcs").and_then(Json::as_obj)
    {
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

    if cfg.enabled("mode")
        && !tiny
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

    if cfg.enabled("vim")
        && let Some(mode) = data
            .get("vim")
            .and_then(|v| v.get("mode"))
            .and_then(Json::as_str)
        && !mode.is_empty()
    {
        meta2.push(format!("{}{BOLD}{mode}{RESET}", fg(th.violet)));
    }

    if cfg.enabled("subagents")
        && let Some(subs) = data.get("subagents").and_then(Json::as_arr)
    {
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

    if cfg.enabled("tasks") {
        let tasks = data.get("task_count").and_then(Json::as_u64).unwrap_or(0);
        if tasks > 0 {
            meta2.push(format!("{}{tasks} task{RESET}", fg(th.violet)));
        }
    }

    if cfg.enabled("artifacts") && !compact {
        let arts = data.get("artifact_count").and_then(Json::as_u64).unwrap_or(0);
        if arts > 0 {
            meta2.push(format!("{}{arts} art{RESET}", fg(th.subtext)));
        }
    }

    if cfg.enabled("queued") {
        let queued = data
            .get("pending_input_count")
            .and_then(Json::as_u64)
            .unwrap_or(0);
        if queued > 0 {
            meta2.push(format!("{}{queued} queued{RESET}", fg(th.amber)));
        }
    }

    if cfg.enabled("sandbox")
        && data
            .get("sandbox")
            .and_then(|s| s.get("enabled"))
            .and_then(Json::as_bool)
            == Some(true)
    {
        meta2.push(format!("{}sandbox{RESET}", fg(th.ok)));
    }

    let right2_s = if cfg.enabled("ctx") {
        let ctx_shimmer = if is_active {
            Some((now * 3.8).rem_euclid(ctx_bar_w as f64 + 4.0))
        } else {
            None
        };
        render_ctx_pill(
            th,
            caps,
            data.get("context_window").and_then(Json::as_obj),
            ctx_bar_w,
            show_tokens,
            ctx_shimmer,
            tight,
        )
    } else {
        String::new()
    };

    let dot = format!(" {}·{RESET} ", fg(th.sep));
    let (gl, gr) = if is_bottom_line { ("╰─", "─╯") } else { ("├─", "─┤") };
    let rail2_l = render_rail(th, gl, 1, state, now, false);
    let rail2_r = render_rail(th, gr, 1, state, now, false);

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
    frame_hud_line(&left2_s, &right2_s, &rail2_l, &rail2_r, frame_w)
}
