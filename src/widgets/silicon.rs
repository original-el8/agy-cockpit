//! Line 3 widgets: host vitals (CPU/RAM/power/inline battery), NVIDIA GPU pill, and battery gauge pill.

use crate::hw::{BatteryInfo, GpuInfo, HwSnapshot};
use crate::state::is_active_state;
use crate::theme::{
    BLOCKS, BOLD, BatteryMode, CapStyle, RESET, Theme, animated_gradient_text, bg, fg,
    gradient_text, lerp_rgb, pad_ansi_right, render_pill, render_split_pill, sample_gradient,
    visible_len,
};
use crate::widgets::{
    HudConfig, fmt_gib_pair, fmt_watts, frame_hud_line, render_gauge, render_rail, temp_color,
};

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

#[allow(clippy::too_many_arguments)]
fn render_host_vitals(
    th: &Theme,
    hw: &HwSnapshot,
    show_gib: bool,
    show_cpu_temp: bool,
    show_power: bool,
    now: f64,
    alive: bool,
    inline_battery: Option<&BatteryInfo>,
    cfg: &HudConfig,
) -> String {
    let dot = format!(" {}·{RESET} ", fg(th.sep));
    let mut items: Vec<String> = Vec::new();

    if cfg.enabled("cpu") {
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
    }

    if cfg.enabled("ram") && hw.mem.total > 0 {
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
        items.push(render_battery_inline(th, bat, show_power && cfg.enabled("power")));
    } else if show_power
        && cfg.enabled("power")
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

#[allow(clippy::too_many_arguments)]
pub fn render_line3(
    th: &Theme,
    caps: CapStyle,
    hw: &HwSnapshot,
    frame_w: usize,
    state: &str,
    now: f64,
    min_head_w: usize,
    battery_mode: BatteryMode,
    cfg: &HudConfig,
) -> String {
    let show_gpus = cfg.enabled("gpu") && !hw.gpus.is_empty();
    let bat = if battery_mode == BatteryMode::Off || !cfg.enabled("battery") {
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
            if show_gpus { bat } else { None },
            cfg,
        );

        let (left_s, right_s) = if show_gpus {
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
            let rs = if vitals.is_empty() {
                String::new()
            } else {
                render_pill(&vitals, th.pill_bg, caps, None, prof.tight)
            };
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
