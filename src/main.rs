//! `agy-cockpit` — Modular 24-bit TrueColor pill-deck statusline for Antigravity CLI & tmux.

mod hw;
mod json;
mod session_store;
mod state;
mod theme;
mod widgets;

use std::collections::BTreeMap;
use std::env;
use std::io::{self, Read, Write};
use std::process;
use std::thread;
use std::time::Duration;

use crate::hw::{HwSnapshot, collect_local_hw};
use crate::json::Json;
use crate::state::{
    epoch_secs, load_prefs, record_agent_state, render_tmux_activity_pill, resolve_battery_mode,
    resolve_caps, resolve_theme, save_prefs, self_bin_cmd, tmux_sync_state_path,
    update_settings_cli_flag,
};
use crate::theme::{
    BOLD, BatteryMode, CapStyle, RESET, THEMES, find_theme, sync_tmux_theme,
};
use crate::widgets::{
    HudConfig, print_widgets_catalog, render_statusline, render_tmux_bar_ansi, sample_payload,
};

fn terminal_cols() -> usize {
    let mut ws = libc::winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let rc = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
    if rc == 0 && ws.ws_col > 0 {
        ws.ws_col as usize
    } else {
        160
    }
}

fn print_help() {
    let names = THEMES.iter().map(|t| t.name).collect::<Vec<_>>().join(", ");
    println!(
        "\
agy-cockpit {} — Modular 24-bit TrueColor pill-deck statusline for Antigravity CLI & tmux

USAGE:
  agy-cockpit [OPTIONS]          Read Antigravity statusline JSON from stdin and render 3-line HUD

OPTIONS:
  --theme <NAME>                 Override theme ({names})
  --caps <round|block>           Override pill endcap style (default: round)
  --battery <auto|on|off>        Configure laptop battery telemetry (default: auto)
  --hide <CSV>                   Hide specific HUD widgets (e.g. vcs,artifacts,power,line3)
  --set-theme <NAME>             Persist active theme and sync running tmux server
  --set-caps <round|block>       Persist pill endcap style and sync running tmux server
  --set-battery <auto|on|off>    Persist laptop battery mode
  --set-hide <CSV>               Persist hidden widgets (pass \"\" or \"none\" to clear)
  --list-widgets                 List all toggleable HUD widget IDs
  --themes, --list-themes        Preview all themes live in the terminal
  --demo                         Watch animated agent state cycle in the terminal
  --tmux-activity [PANE_ID]      Render live 1s tmux top-bar activity pill for focused pane
  --sync-tmux                    Push active theme/caps to running tmux server
  --save-sessions                Save all tmux sessions, layouts, and pane paths to disk
  --restore-sessions             Restore saved tmux sessions, layouts, and pane paths
  --quiet                        Suppress preview output on --set-* commands
  -h, --help                     Show this help message",
        env!("CARGO_PKG_VERSION")
    );
}

fn resolve_hud_config(explicit_hide: &[String], honor_explicit: bool) -> HudConfig {
    let prefs = load_prefs();
    let prefs_hide = if honor_explicit {
        None
    } else {
        prefs.get("hide").map(String::as_str)
    };
    HudConfig::from_sources(explicit_hide, prefs_hide)
}

fn print_themes(caps_arg: Option<&str>, hide_args: &[String]) {
    let active = resolve_theme(None, false, false).name;
    let active_caps = resolve_caps(caps_arg, false, caps_arg.is_some());
    let bat_mode = resolve_battery_mode(None, false, false);
    let hud_cfg = resolve_hud_config(hide_args, false);
    let cols = terminal_cols();
    let hw = collect_local_hw();
    let now = epoch_secs();
    let payload = sample_payload(cols, "working");

    let mut out = io::stdout().lock();
    for th in THEMES {
        let marker = if th.name == active { " (active)" } else { "" };
        let _ = writeln!(out, "\n{BOLD}{}{marker}{RESET} — {}", th.name, th.desc);
        let _ = write!(
            out,
            "{}",
            render_statusline(&payload, now, Some(&hw), th, active_caps, bat_mode, &hud_cfg)
        );
    }
    let bin = self_bin_cmd();
    let _ = writeln!(
        out,
        "\nCaps: {BOLD}{}{RESET} (round | block)\n\
         Switch theme: {BOLD}{bin} --set-theme <name>{RESET}\n\
         Switch caps : {BOLD}{bin} --set-caps <round|block>{RESET}",
        active_caps.name()
    );
}

fn cmd_set_theme(name: &str, quiet: bool) {
    let Some(th) = find_theme(name) else {
        let valid = THEMES.iter().map(|t| t.name).collect::<Vec<_>>().join(", ");
        eprintln!("Unknown theme '{name}'. Available themes: {valid}");
        process::exit(2);
    };
    update_settings_cli_flag("--theme", th.name);
    save_prefs(&[("theme", th.name)]);
    let caps = resolve_caps(None, true, false);
    let bat_mode = resolve_battery_mode(None, true, false);
    let hud_cfg = resolve_hud_config(&[], false);
    let synced = sync_tmux_theme(th, caps, &tmux_sync_state_path(), &self_bin_cmd(), true);
    if !quiet {
        let extra = if synced { " + tmux synced" } else { "" };
        println!("Active statusline theme set to '{}' ({}){extra}.", th.name, th.desc);
        let hw = collect_local_hw();
        print!(
            "{}",
            render_statusline(
                &sample_payload(160, "working"),
                epoch_secs(),
                Some(&hw),
                th,
                caps,
                bat_mode,
                &hud_cfg
            )
        );
    }
}

fn cmd_set_caps(style: &str, quiet: bool) {
    let Some(caps) = CapStyle::parse(style) else {
        eprintln!("Unknown cap style '{style}'. Available styles: round, block");
        process::exit(2);
    };
    update_settings_cli_flag("--caps", caps.name());
    save_prefs(&[("caps", caps.name())]);
    let th = resolve_theme(None, true, false);
    let bat_mode = resolve_battery_mode(None, true, false);
    let hud_cfg = resolve_hud_config(&[], false);
    let synced = sync_tmux_theme(th, caps, &tmux_sync_state_path(), &self_bin_cmd(), true);
    if !quiet {
        let extra = if synced { " + tmux synced" } else { "" };
        println!("Active pill cap style set to '{}'{extra}.", caps.name());
        let hw = collect_local_hw();
        print!(
            "{}",
            render_statusline(
                &sample_payload(160, "working"),
                epoch_secs(),
                Some(&hw),
                th,
                caps,
                bat_mode,
                &hud_cfg
            )
        );
    }
}

fn cmd_set_battery(mode: &str, quiet: bool) {
    let Some(bat) = BatteryMode::parse(mode) else {
        eprintln!("Unknown battery mode '{mode}'. Available modes: auto, on, off");
        process::exit(2);
    };
    update_settings_cli_flag("--battery", bat.name());
    save_prefs(&[("battery", bat.name())]);
    if !quiet {
        println!("Battery display mode set to '{}'.", bat.name());
    }
}

fn cmd_set_hide(csv: &str, quiet: bool) {
    let normalized = if csv.trim().eq_ignore_ascii_case("none") {
        ""
    } else {
        csv.trim()
    };
    save_prefs(&[("hide", normalized)]);
    if !quiet {
        if normalized.is_empty() {
            println!("Cleared hidden HUD widgets (all widgets visible).");
        } else {
            println!("Hidden HUD widgets set to '{}'.", normalized);
        }
    }
}

fn run_demo(
    theme_arg: Option<&str>,
    caps_arg: Option<&str>,
    battery_arg: Option<&str>,
    hide_args: &[String],
) {
    let th = resolve_theme(theme_arg, false, theme_arg.is_some());
    let caps = resolve_caps(caps_arg, false, caps_arg.is_some());
    let bat_mode = resolve_battery_mode(battery_arg, false, battery_arg.is_some());
    let hud_cfg = resolve_hud_config(hide_args, false);
    let cols = terminal_cols();
    let states = ["working", "thinking", "tool_use", "reviewing", "idle"];

    let mut out = io::stdout();
    let _ = write!(out, "\x1b[?25l");
    let _ = out.flush();

    for (s_idx, st) in states.iter().enumerate() {
        let payload = sample_payload(cols, st);
        for i in 0..10 {
            let hw = collect_local_hw();
            let rendered = render_statusline(&payload, epoch_secs(), Some(&hw), th, caps, bat_mode, &hud_cfg);
            if i > 0 || s_idx > 0 {
                let _ = write!(out, "\x1b[3A\x1b[J");
            }
            let _ = write!(out, "{rendered}");
            let _ = out.flush();
            thread::sleep(Duration::from_millis(280));
        }
    }
    let _ = write!(out, "\x1b[?25h");
    let _ = out.flush();
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut theme_arg: Option<String> = None;
    let mut caps_arg: Option<String> = None;
    let mut battery_arg: Option<String> = None;
    let mut hide_args: Vec<String> = Vec::new();
    let mut now_override: Option<f64> = None;
    let mut hw_json_arg: Option<String> = None;
    let mut quiet = false;
    let mut no_sync = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "--quiet" => quiet = true,
            "--no-sync" => no_sync = true,
            "--theme" if i + 1 < args.len() => {
                theme_arg = Some(args[i + 1].clone());
                i += 1;
            }
            "--caps" if i + 1 < args.len() => {
                caps_arg = Some(args[i + 1].clone());
                i += 1;
            }
            "--battery" if i + 1 < args.len() => {
                battery_arg = Some(args[i + 1].clone());
                i += 1;
            }
            "--hide" if i + 1 < args.len() => {
                hide_args.push(args[i + 1].clone());
                i += 1;
            }
            "--now" if i + 1 < args.len() => {
                now_override = args[i + 1].parse::<f64>().ok();
                i += 1;
            }
            "--hw-json" if i + 1 < args.len() => {
                hw_json_arg = Some(args[i + 1].clone());
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    if args.iter().any(|a| a == "--list-widgets") {
        print_widgets_catalog();
        return;
    }

    if args.iter().any(|a| a == "--themes" || a == "--list-themes") {
        print_themes(caps_arg.as_deref(), &hide_args);
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--tmux-activity") {
        let pane = args
            .get(pos + 1)
            .filter(|s| !s.starts_with('-'))
            .map(String::as_str)
            .unwrap_or("");
        let now = now_override.unwrap_or_else(epoch_secs);
        print!("{}", render_tmux_activity_pill(pane, now));
        session_store::maybe_autosave_sessions();
        return;
    }

    if args.iter().any(|a| a == "--save-sessions") {
        match session_store::save_sessions(true) {
            Ok((sc, wc)) => {
                if !quiet {
                    println!("Saved {sc} tmux session(s) / {wc} window(s).");
                }
            }
            Err(e) => {
                if !quiet {
                    eprintln!("agy-cockpit --save-sessions: {e}");
                }
                process::exit(1);
            }
        }
        return;
    }

    if args.iter().any(|a| a == "--restore-sessions") {
        match session_store::restore_sessions(true) {
            Ok((sc, wc)) => {
                if !quiet {
                    println!("Restored {sc} tmux session(s) / {wc} window(s).");
                }
            }
            Err(e) => {
                if !quiet {
                    eprintln!("agy-cockpit --restore-sessions: {e}");
                }
                process::exit(1);
            }
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--tmux-bar-preview") {
        let cols = args
            .get(pos + 1)
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(130);
        let active = args.iter().any(|a| a == "--active");
        let host = args
            .iter()
            .position(|a| a == "--host")
            .and_then(|p| args.get(p + 1))
            .map(String::as_str)
            .unwrap_or("workstation");
        let th = resolve_theme(theme_arg.as_deref(), false, true);
        let caps = resolve_caps(caps_arg.as_deref(), false, true);
        println!("{}", render_tmux_bar_ansi(th, caps, cols, active, host));
        return;
    }

    if args.iter().any(|a| a == "--sync-tmux") {
        let th = resolve_theme(theme_arg.as_deref(), true, theme_arg.is_some());
        let caps = resolve_caps(caps_arg.as_deref(), true, caps_arg.is_some());
        sync_tmux_theme(th, caps, &tmux_sync_state_path(), &self_bin_cmd(), true);
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--set-theme") {
        let Some(val) = args.get(pos + 1) else {
            eprintln!("Usage: agy-cockpit --set-theme <name>");
            process::exit(2);
        };
        cmd_set_theme(val, quiet);
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--set-caps") {
        let Some(val) = args.get(pos + 1) else {
            eprintln!("Usage: agy-cockpit --set-caps <round|block>");
            process::exit(2);
        };
        cmd_set_caps(val, quiet);
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--set-battery") {
        let Some(val) = args.get(pos + 1) else {
            eprintln!("Usage: agy-cockpit --set-battery <auto|on|off>");
            process::exit(2);
        };
        cmd_set_battery(val, quiet);
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--set-hide") {
        let val = args.get(pos + 1).map(String::as_str).unwrap_or("");
        cmd_set_hide(val, quiet);
        return;
    }

    if args.iter().any(|a| a == "--demo") {
        run_demo(
            theme_arg.as_deref(),
            caps_arg.as_deref(),
            battery_arg.as_deref(),
            &hide_args,
        );
        return;
    }

    let mut raw = String::new();
    let _ = io::stdin().read_to_string(&mut raw);
    let data = if raw.trim().is_empty() {
        Json::Obj(BTreeMap::new())
    } else {
        json::parse(&raw).unwrap_or_else(|_| Json::Obj(BTreeMap::new()))
    };

    let honor_explicit = now_override.is_some() || hw_json_arg.is_some() || no_sync;
    let th = resolve_theme(theme_arg.as_deref(), false, honor_explicit);
    let caps = resolve_caps(caps_arg.as_deref(), false, honor_explicit);
    let bat_mode = resolve_battery_mode(battery_arg.as_deref(), false, honor_explicit);
    let hud_cfg = resolve_hud_config(&hide_args, honor_explicit);
    let now = now_override.unwrap_or_else(epoch_secs);

    if !no_sync && hw_json_arg.is_none() {
        sync_tmux_theme(th, caps, &tmux_sync_state_path(), &self_bin_cmd(), false);
        let st = data.get("agent_state").and_then(Json::as_str).unwrap_or("idle");
        record_agent_state(st, now);
    }

    let hw = match hw_json_arg {
        Some(ref s) if s == "none" => None,
        Some(ref s) => json::parse(s).ok().and_then(|v| HwSnapshot::from_json(&v)),
        None => Some(collect_local_hw()),
    };

    print!(
        "{}",
        render_statusline(&data, now, hw.as_ref(), th, caps, bat_mode, &hud_cfg)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hw::{BatteryInfo, GpuInfo, MemInfo, short_gpu_name};
    use crate::theme::{strip_ansi, visible_len};
    use crate::widgets::quota::find_gemini_buckets;

    fn fake_hw_dual_gpu() -> HwSnapshot {
        let gib = 1024u64 * 1024 * 1024;
        HwSnapshot {
            host: "workstation".into(),
            cores: 64,
            cpu_pct: 14.0,
            cpu_hist: vec![10.0, 14.0],
            load1: Some(2.4),
            cpu_temp_c: Some(50.0),
            mem: MemInfo {
                total: 256 * gib,
                used: 96 * gib,
                swap_total: 0,
                swap_used: 0,
            },
            battery: None,
            gpus: vec![
                GpuInfo {
                    index: 0,
                    name: "NVIDIA RTX PRO 6000 Blackwell Max-Q Workstation Edition".into(),
                    short: "PRO6K".into(),
                    util: Some(0.0),
                    mem_used: Some(gib / 10),
                    mem_total: Some(96 * gib),
                    temp_c: Some(38),
                    power_w: Some(8.0),
                    power_limit_w: Some(300.0),
                },
                GpuInfo {
                    index: 1,
                    name: "NVIDIA GB300".into(),
                    short: "GB300".into(),
                    util: Some(92.0),
                    mem_used: Some(214 * gib),
                    mem_total: Some(251 * gib),
                    temp_c: Some(61),
                    power_w: Some(740.0),
                    power_limit_w: Some(1300.0),
                },
            ],
            gpu_hist: BTreeMap::new(),
            host_power_w: Some(85.0),
            total_power_w: Some(833.0),
            total_power_cap_w: Some(1900.0),
        }
    }

    #[test]
    fn all_themes_and_cap_styles_render_three_balanced_lines() {
        let hw = fake_hw_dual_gpu();
        let payload = sample_payload(160, "working");
        let cfg = HudConfig::default();
        assert!(THEMES.iter().any(|t| t.name == "synthwave"));
        assert!(THEMES.iter().any(|t| t.name == "cyberpunk"));
        for th in THEMES {
            for caps in [CapStyle::Round, CapStyle::Block] {
                let out = render_statusline(&payload, 100.2, Some(&hw), th, caps, BatteryMode::Auto, &cfg);
                let lines: Vec<&str> = out.lines().collect();
                assert_eq!(lines.len(), 3, "theme={} caps={}", th.name, caps.name());
                assert!(strip_ansi(lines[0]).starts_with("╭─"));
                assert!(strip_ansi(lines[0]).ends_with("─╮"));
                assert!(strip_ansi(lines[1]).starts_with("├─"));
                assert!(strip_ansi(lines[1]).ends_with("─┤"));
                assert!(strip_ansi(lines[2]).starts_with("╰─"));
                assert!(strip_ansi(lines[2]).ends_with("─╯"));
                for line in lines {
                    assert_eq!(visible_len(line), 158, "theme={}", th.name);
                }
            }
        }
    }

    #[test]
    fn zero_layout_shift_across_states() {
        let hw = fake_hw_dual_gpu();
        let th = find_theme("cyberpunk").unwrap();
        let cfg = HudConfig::default();
        let mut widths = Vec::new();
        for st in ["idle", "working", "thinking", "tool_use", "reviewing", "authenticating", "error"] {
            let out = render_statusline(&sample_payload(150, st), 100.3, Some(&hw), th, CapStyle::Round, BatteryMode::Auto, &cfg);
            let lines: Vec<&str> = out.lines().collect();
            let plain1 = strip_ansi(lines[1]);
            let chev = plain1.find('\u{e0b0}').expect("chevron on line 2");
            widths.push(plain1[..chev].chars().count());
        }
        assert!(widths.windows(2).all(|w| w[0] == w[1]), "header widths shifted: {widths:?}");
    }

    #[test]
    fn responsive_widths_never_overflow() {
        let hw = fake_hw_dual_gpu();
        let th = find_theme("obsidian").unwrap();
        let cfg = HudConfig::default();
        for w in [64usize, 78, 96, 120, 160] {
            let out = render_statusline(&sample_payload(w, "tool_use"), 100.3, Some(&hw), th, CapStyle::Round, BatteryMode::Auto, &cfg);
            for line in out.lines() {
                assert!(
                    visible_len(line) <= w.saturating_sub(2).max(44),
                    "overflow at width {w}: got {}",
                    visible_len(line)
                );
            }
        }
    }

    #[test]
    fn laptop_battery_gauge_inline_and_opt_out() {
        let gib = 1024u64 * 1024 * 1024;
        let laptop = HwSnapshot {
            host: "macbook".into(),
            cores: 12,
            cpu_pct: 18.0,
            mem: MemInfo { total: 36 * gib, used: 18 * gib, swap_total: 0, swap_used: 0 },
            battery: Some(BatteryInfo {
                pct: 74.0,
                status: "discharging".into(),
                power_w: Some(11.2),
                time_rem: Some("4h20m".into()),
            }),
            ..Default::default()
        };
        let th = find_theme("amber").unwrap();
        let cfg = HudConfig::default();
        let payload = sample_payload(132, "idle");

        let out_auto = render_statusline(&payload, 100.0, Some(&laptop), th, CapStyle::Round, BatteryMode::Auto, &cfg);
        let l3 = strip_ansi(out_auto.lines().nth(2).unwrap());
        assert!(l3.contains("BAT") && l3.contains("74%↓") && l3.contains("11W") && l3.contains("4h20m"));

        let out_off = render_statusline(&payload, 100.0, Some(&laptop), th, CapStyle::Round, BatteryMode::Off, &cfg);
        let l3_off = strip_ansi(out_off.lines().nth(2).unwrap());
        assert!(!l3_off.contains("BAT") && !l3_off.contains("74%"));

        let mut rtx_laptop = laptop.clone();
        rtx_laptop.gpus.push(GpuInfo {
            index: 0,
            name: "NVIDIA GeForce RTX 5090 Laptop GPU".into(),
            short: "5090".into(),
            util: Some(45.0),
            mem_used: Some(12 * gib),
            mem_total: Some(24 * gib),
            temp_c: Some(64),
            power_w: Some(95.0),
            power_limit_w: Some(150.0),
        });
        let out_rtx = render_statusline(&payload, 100.0, Some(&rtx_laptop), th, CapStyle::Round, BatteryMode::Auto, &cfg);
        let l3_rtx = strip_ansi(out_rtx.lines().nth(2).unwrap());
        assert!(l3_rtx.contains("BAT 74%↓ 11W") && l3_rtx.contains("5090") && l3_rtx.contains("12/24G"));
    }

    #[test]
    fn hud_config_hides_widgets_and_collapses_line3_cleanly() {
        let hw = fake_hw_dual_gpu();
        let th = find_theme("cyberpunk").unwrap();
        let payload = sample_payload(140, "working");

        let mut cfg = HudConfig::default();
        cfg.apply_hide_csv("vcs,mode,line3");
        let out = render_statusline(&payload, 100.0, Some(&hw), th, CapStyle::Round, BatteryMode::Auto, &cfg);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        let l2 = strip_ansi(lines[1]);
        assert!(l2.starts_with("╰─") && l2.ends_with("─╯"));
        assert!(!l2.contains("main*"));
        assert!(!l2.contains("AUTO"));
    }

    #[test]
    fn gpu_short_names_and_gemini_bucket_filtering() {
        assert_eq!(short_gpu_name("NVIDIA RTX PRO 6000 Blackwell Max-Q Workstation Edition", 0), "PRO6K");
        assert_eq!(short_gpu_name("NVIDIA GB300", 1), "GB300");
        assert_eq!(short_gpu_name("NVIDIA GB10", 0), "GB10");
        assert_eq!(short_gpu_name("NVIDIA GeForce RTX 5090 Laptop GPU", 0), "5090");
        assert_eq!(short_gpu_name("NVIDIA GeForce RTX 4080 SUPER", 0), "4080S");

        let q = json::parse(
            r#"{
                "claude-5h": {"remaining_fraction": 0.10, "reset_in_seconds": 3600},
                "gemini-pro-5h": {"remaining_fraction": 0.80, "reset_in_seconds": 7200},
                "gemini-weekly": {"remaining_fraction": 0.90, "reset_in_seconds": 300000}
            }"#,
        )
        .unwrap();
        let (five, week) = find_gemini_buckets(q.as_obj().unwrap(), "Gemini 4 Neon", 100.0);
        assert_eq!(five.unwrap().0, "gemini-pro-5h");
        assert_eq!(week.unwrap().0, "gemini-weekly");
    }

    #[test]
    fn empty_payload_and_cpu_only_host() {
        let gib = 1024u64 * 1024 * 1024;
        let cpu_only = HwSnapshot {
            host: "cpuhost".into(),
            cores: 8,
            cpu_pct: 5.0,
            mem: MemInfo { total: 32 * gib, used: 8 * gib, swap_total: 0, swap_used: 0 },
            ..Default::default()
        };
        let th = find_theme("midnight").unwrap();
        let cfg = HudConfig::default();
        let empty = Json::Obj(BTreeMap::new());
        let out = render_statusline(&empty, 100.0, Some(&cpu_only), th, CapStyle::Round, BatteryMode::Auto, &cfg);
        assert_eq!(out.lines().count(), 3);
    }
}
