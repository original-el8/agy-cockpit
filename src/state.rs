//! Configuration paths, persisted preferences, settings.json sync, and tmux agent activity tracking.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::json::{self, Json};
use crate::theme::{
    BatteryMode, CapStyle, Theme, default_theme, find_theme, rgb_hex,
};

pub const ACTIVE_STATES: &[&str] = &[
    "working",
    "thinking",
    "tool_use",
    "reviewing",
    "authenticating",
    "initializing",
];

pub const SPIN_WORK: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
pub const SPIN_THINK: &[&str] = &["⠋", "⠙", "⠚", "⠞", "⠖", "⠦", "⠴", "⠲", "⠳", "⠓"];
pub const SPIN_TOOL: &[&str] = &["⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"];
pub const SPIN_REVIEW: &[&str] = &["◈", "◇", "◆", "◇"];
pub const SPIN_INIT: &[&str] = &["◇", "◈", "◆", "◈"];

pub fn is_active_state(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    ACTIVE_STATES.contains(&lower.as_str())
}

pub fn home_dir() -> PathBuf {
    env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/tmp"))
}

pub fn config_dir() -> PathBuf {
    if let Ok(v) = env::var("AGY_CONFIG_DIR") {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            if let Some(rest) = trimmed.strip_prefix("~/") {
                return home_dir().join(rest);
            }
            return PathBuf::from(trimmed);
        }
    }
    home_dir().join(".gemini/antigravity-cli")
}

pub fn prefs_path() -> PathBuf {
    config_dir().join("statusline_prefs.json")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn cache_file_path(filename: &str, tmp_fallback: &str) -> PathBuf {
    let base = config_dir().join("cache");
    if base.is_dir() {
        return base.join(filename);
    }
    let uid = unsafe { libc::getuid() };
    PathBuf::from(format!("/tmp/{tmp_fallback}_{uid}"))
}

pub fn tmux_sync_state_path() -> PathBuf {
    cache_file_path("statusline_tmux_state", "agy_statusline_tmux_state")
}

pub fn agent_state_path() -> PathBuf {
    cache_file_path("statusline_agent_state.json", "agy_statusline_agent_state.json")
}

pub fn hw_cache_path() -> PathBuf {
    cache_file_path("statusline_hw.json", "agy_statusline_hw.json")
}

pub fn self_bin_cmd() -> String {
    if let Ok(exe) = env::current_exe()
        && let Some(s) = exe.to_str()
    {
        if let Ok(home) = env::var("HOME")
            && let Some(rest) = s.strip_prefix(&home)
        {
            return format!("~{rest}");
        }
        return s.to_string();
    }
    "~/.local/bin/agy-cockpit".to_string()
}

pub fn load_prefs() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(prefs_path())
        && let Ok(Json::Obj(map)) = json::parse(&text)
    {
        for (k, v) in map {
            if let Some(s) = v.as_str() {
                out.insert(k, s.to_string());
            }
        }
        return out;
    }
    let legacy = config_dir().join("statusline_theme");
    if let Ok(text) = fs::read_to_string(legacy) {
        let saved = text.lines().next().unwrap_or("").trim().to_ascii_lowercase();
        if find_theme(&saved).is_some() {
            out.insert("theme".into(), saved);
        }
    }
    out
}

pub fn save_prefs(updates: &[(&str, &str)]) -> BTreeMap<String, String> {
    let mut prefs = load_prefs();
    for (k, v) in updates {
        prefs.insert((*k).to_string(), (*v).to_string());
    }
    let path = prefs_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut obj = BTreeMap::new();
    for (k, v) in &prefs {
        obj.insert(k.clone(), Json::Str(v.clone()));
    }
    let body = Json::Obj(obj).to_json_pretty();
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    if fs::write(&tmp, body).is_ok() {
        let _ = fs::rename(&tmp, &path);
    }
    prefs
}

fn split_shell_tokens(cmd: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut esc = false;
    for ch in cmd.chars() {
        if esc {
            cur.push(ch);
            esc = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            esc = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                cur.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            continue;
        }
        if ch.is_whitespace() {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

pub fn read_settings_cli_flags() -> (Option<String>, Option<String>, Option<String>) {
    let text = match fs::read_to_string(settings_path()) {
        Ok(t) => t,
        Err(_) => return (None, None, None),
    };
    let parsed = match json::parse(&text) {
        Ok(v) => v,
        Err(_) => return (None, None, None),
    };
    let cmd = match parsed
        .get("statusLine")
        .and_then(|sl| sl.get("command"))
        .and_then(Json::as_str)
    {
        Some(c) if c.contains("agy-cockpit") || c.contains("statusline") => c,
        _ => return (None, None, None),
    };
    let tokens = split_shell_tokens(cmd);
    let mut th = None;
    let mut cp = None;
    let mut bat = None;
    for i in 0..tokens.len() {
        if i + 1 >= tokens.len() {
            break;
        }
        match tokens[i].as_str() {
            "--theme" if find_theme(&tokens[i + 1]).is_some() => {
                th = Some(tokens[i + 1].to_ascii_lowercase());
            }
            "--caps" if CapStyle::parse(&tokens[i + 1]).is_some() => {
                cp = Some(tokens[i + 1].to_ascii_lowercase());
            }
            "--battery" if BatteryMode::parse(&tokens[i + 1]).is_some() => {
                bat = Some(tokens[i + 1].to_ascii_lowercase());
            }
            _ => {}
        }
    }
    (th, cp, bat)
}

pub fn update_settings_cli_flag(flag: &str, value: &str) {
    let path = settings_path();
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => return,
    };
    let mut cfg = match json::parse(&text) {
        Ok(v) => v,
        Err(_) => return,
    };
    let cmd = match cfg
        .get("statusLine")
        .and_then(|sl| sl.get("command"))
        .and_then(Json::as_str)
    {
        Some(c) if c.contains("agy-cockpit") || c.contains("statusline") => c.to_string(),
        _ => return,
    };
    let mut tokens = split_shell_tokens(&cmd);
    let Some(idx) = tokens.iter().position(|t| t == flag) else {
        return;
    };
    if idx + 1 < tokens.len() {
        if tokens[idx + 1] == value {
            return;
        }
        tokens[idx + 1] = value.to_string();
    } else {
        tokens.push(value.to_string());
    }
    let new_cmd = tokens.join(" ");
    if let Some(obj) = cfg.as_obj_mut()
        && let Some(sl) = obj.get_mut("statusLine").and_then(Json::as_obj_mut)
    {
        sl.insert("command".into(), Json::Str(new_cmd));
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    if fs::write(&tmp, cfg.to_json_pretty()).is_ok() {
        let _ = fs::rename(&tmp, &path);
    }
}

pub fn prefs_newer_than_settings() -> bool {
    let p_mt = match fs::metadata(prefs_path()).and_then(|m| m.modified()) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let s_mt = match fs::metadata(settings_path()).and_then(|m| m.modified()) {
        Ok(t) => t,
        Err(_) => return true,
    };
    p_mt >= s_mt
}

pub fn resolve_theme(
    explicit: Option<&str>,
    include_settings: bool,
    honor_explicit: bool,
) -> &'static Theme {
    if honor_explicit
        && let Some(name) = explicit
        && let Some(t) = find_theme(name)
    {
        return t;
    }
    if !honor_explicit && prefs_newer_than_settings() {
        if let Some(saved) = load_prefs().get("theme")
            && let Some(t) = find_theme(saved)
        {
            return t;
        }
    }
    if let Some(name) = explicit
        && let Some(t) = find_theme(name)
    {
        return t;
    }
    if let Ok(v) = env::var("AGY_STATUSLINE_THEME")
        && let Some(t) = find_theme(&v)
    {
        return t;
    }
    if include_settings
        && let (Some(st_t), _, _) = read_settings_cli_flags()
        && let Some(t) = find_theme(&st_t)
    {
        return t;
    }
    if let Some(saved) = load_prefs().get("theme")
        && let Some(t) = find_theme(saved)
    {
        return t;
    }
    default_theme()
}

pub fn resolve_caps(
    explicit: Option<&str>,
    include_settings: bool,
    honor_explicit: bool,
) -> CapStyle {
    if honor_explicit
        && let Some(s) = explicit
        && let Some(c) = CapStyle::parse(s)
    {
        return c;
    }
    if !honor_explicit && prefs_newer_than_settings() {
        if let Some(saved) = load_prefs().get("caps")
            && let Some(c) = CapStyle::parse(saved)
        {
            return c;
        }
    }
    if let Some(s) = explicit
        && let Some(c) = CapStyle::parse(s)
    {
        return c;
    }
    if let Ok(v) = env::var("AGY_STATUSLINE_CAPS")
        && let Some(c) = CapStyle::parse(&v)
    {
        return c;
    }
    if include_settings
        && let (_, Some(st_c), _) = read_settings_cli_flags()
        && let Some(c) = CapStyle::parse(&st_c)
    {
        return c;
    }
    if let Some(saved) = load_prefs().get("caps")
        && let Some(c) = CapStyle::parse(saved)
    {
        return c;
    }
    CapStyle::Round
}

pub fn resolve_battery_mode(
    explicit: Option<&str>,
    include_settings: bool,
    honor_explicit: bool,
) -> BatteryMode {
    if honor_explicit
        && let Some(s) = explicit
        && let Some(b) = BatteryMode::parse(s)
    {
        return b;
    }
    if !honor_explicit && prefs_newer_than_settings() {
        if let Some(saved) = load_prefs().get("battery")
            && let Some(b) = BatteryMode::parse(saved)
        {
            return b;
        }
    }
    if let Some(s) = explicit
        && let Some(b) = BatteryMode::parse(s)
    {
        return b;
    }
    if let Ok(v) = env::var("AGY_STATUSLINE_BATTERY")
        && let Some(b) = BatteryMode::parse(&v)
    {
        return b;
    }
    if include_settings
        && let (_, _, Some(st_b)) = read_settings_cli_flags()
        && let Some(b) = BatteryMode::parse(&st_b)
    {
        return b;
    }
    if let Some(saved) = load_prefs().get("battery")
        && let Some(b) = BatteryMode::parse(saved)
    {
        return b;
    }
    BatteryMode::Auto
}

pub fn epoch_secs() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn pid_alive(pid: i64) -> bool {
    if pid <= 1 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }
}

fn ancestor_agent_pid() -> i64 {
    #[allow(unused_mut)]
    let mut pid = unsafe { libc::getppid() } as i64;
    #[cfg(target_os = "linux")]
    {
        for _ in 0..4 {
            if pid <= 1 {
                break;
            }
            let Ok(comm) = fs::read_to_string(format!("/proc/{pid}/comm")) else {
                break;
            };
            let c = comm.trim().to_ascii_lowercase();
            if !matches!(c.as_str(), "sh" | "bash" | "dash" | "zsh") {
                return pid;
            }
            let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
                break;
            };
            let Some(rparen) = stat.rfind(')') else {
                break;
            };
            let rest = stat.get(rparen + 2..).unwrap_or("");
            let mut fields = rest.split_whitespace();
            let _state = fields.next();
            let Some(ppid_s) = fields.next() else {
                break;
            };
            match ppid_s.parse::<i64>() {
                Ok(next_pid) => pid = next_pid,
                Err(_) => break,
            }
        }
    }
    pid
}

fn set_tmux_window_busy(pane_id: &str, busy: bool) {
    if !pane_id.starts_with('%') || env::var("TMUX").map(|v| v.is_empty()).unwrap_or(true) {
        return;
    }
    let mut cmd = Command::new("tmux");
    if busy {
        cmd.args(["set-option", "-wq", "-t", pane_id, "@agy_busy", "1"]);
    } else {
        cmd.args(["set-option", "-wuq", "-t", pane_id, "@agy_busy"]);
    }
    let _ = cmd.stdout(Stdio::null()).stderr(Stdio::null()).status();
}

pub fn record_agent_state(state: &str, now: f64) {
    if env::var("TMUX").map(|v| v.is_empty()).unwrap_or(true) {
        return;
    }
    let pane_id = env::var("TMUX_PANE").unwrap_or_else(|_| "default".into());
    let s = if state.is_empty() {
        "idle".to_string()
    } else {
        state.to_ascii_lowercase()
    };
    let path = agent_state_path();

    let mut panes: BTreeMap<String, Json> = fs::read_to_string(&path)
        .ok()
        .and_then(|t| json::parse(&t).ok())
        .and_then(|v| v.get("panes").and_then(Json::as_obj).cloned())
        .unwrap_or_default();

    let prev = panes.get(&pane_id).and_then(Json::as_obj).cloned();
    let prev_state = prev
        .as_ref()
        .and_then(|m| m.get("state"))
        .and_then(Json::as_str)
        .unwrap_or("idle")
        .to_ascii_lowercase();
    let prev_active = is_active_state(&prev_state);
    let cur_active = is_active_state(&s);

    if cur_active {
        let since = if prev_active {
            prev.as_ref()
                .and_then(|m| m.get("since"))
                .and_then(Json::as_f64)
                .unwrap_or(now)
        } else {
            now
        };
        let state_since = if prev_state == s {
            prev.as_ref()
                .and_then(|m| m.get("state_since"))
                .and_then(Json::as_f64)
                .unwrap_or(now)
        } else {
            now
        };
        let mut entry = BTreeMap::new();
        entry.insert("state".into(), Json::Str(s));
        entry.insert("since".into(), Json::Num(since));
        entry.insert("state_since".into(), Json::Num(state_since));
        entry.insert("updated_at".into(), Json::Num(now));
        entry.insert("ppid".into(), Json::Num(ancestor_agent_pid() as f64));
        panes.insert(pane_id.clone(), Json::Obj(entry));
        if !prev_active {
            set_tmux_window_busy(&pane_id, true);
        }
    } else {
        panes.remove(&pane_id);
        if prev_active {
            set_tmux_window_busy(&pane_id, false);
        }
    }

    let mut pruned = BTreeMap::new();
    for (k, v) in panes {
        let Some(m) = v.as_obj() else {
            continue;
        };
        let upd = m.get("updated_at").and_then(Json::as_f64);
        let stale = upd.map(|u| (now - u) > 1800.0).unwrap_or(true);
        let dead = m
            .get("ppid")
            .and_then(Json::as_i64)
            .map(|p| !pid_alive(p))
            .unwrap_or(false);
        if stale || dead {
            set_tmux_window_busy(&k, false);
            continue;
        }
        pruned.insert(k, v);
    }

    let mut root = BTreeMap::new();
    root.insert("panes".into(), Json::Obj(pruned));
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    if fs::write(&tmp, Json::Obj(root).to_json_string()).is_ok() {
        let _ = fs::rename(&tmp, &path);
    }
}

pub fn fmt_elapsed_compact(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s < 60 {
        return format!("{s}s");
    }
    let m = s / 60;
    let rem = s % 60;
    if m < 60 {
        return format!("{m}m{rem:02}s");
    }
    let h = m / 60;
    let m2 = m % 60;
    format!("{h}h{m2:02}m")
}

pub fn render_tmux_activity_pill(current_pane: &str, now: f64) -> String {
    let path = agent_state_path();
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => return String::new(),
    };
    let panes = match json::parse(&text)
        .ok()
        .and_then(|v| v.get("panes").and_then(Json::as_obj).cloned())
    {
        Some(p) if !p.is_empty() => p,
        _ => return String::new(),
    };

    let mut live_panes = BTreeMap::new();
    let mut changed = false;
    for (k, v) in panes {
        let Some(m) = v.as_obj() else {
            changed = true;
            continue;
        };
        let st = m
            .get("state")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let upd = m.get("updated_at").and_then(Json::as_f64);
        let dead = m
            .get("ppid")
            .and_then(Json::as_i64)
            .map(|p| !pid_alive(p))
            .unwrap_or(false);
        if !is_active_state(&st) || upd.map(|u| (now - u) > 1800.0).unwrap_or(true) || dead {
            set_tmux_window_busy(&k, false);
            changed = true;
            continue;
        }
        live_panes.insert(k, v);
    }

    if changed {
        let mut root = BTreeMap::new();
        root.insert("panes".into(), Json::Obj(live_panes.clone()));
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        if fs::write(&tmp, Json::Obj(root).to_json_string()).is_ok() {
            let _ = fs::rename(&tmp, &path);
        }
    }

    if current_pane.is_empty() {
        return String::new();
    }
    let Some(chosen) = live_panes.get(current_pane).and_then(Json::as_obj) else {
        return String::new();
    };

    let th = resolve_theme(None, true, false);
    let caps = resolve_caps(None, true, false);
    let (cap_l, cap_r) = caps.caps();
    let hero = rgb_hex(th.hero_bg);
    let text_col = rgb_hex(th.text);

    let st = chosen
        .get("state")
        .and_then(Json::as_str)
        .unwrap_or("working")
        .to_ascii_lowercase();
    let step = (now.max(0.0) as usize) % 10_000;
    let (icon, lbl, accent) = match st.as_str() {
        "tool_use" => (SPIN_TOOL[step % SPIN_TOOL.len()], "TOOL", rgb_hex(th.violet)),
        "thinking" => (SPIN_THINK[step % SPIN_THINK.len()], "THINK", rgb_hex(th.amber)),
        "reviewing" => (SPIN_REVIEW[step % SPIN_REVIEW.len()], "REVIEW", rgb_hex(th.amber)),
        "authenticating" => (SPIN_INIT[step % SPIN_INIT.len()], "AUTH", rgb_hex(th.cyan)),
        "initializing" => (SPIN_INIT[step % SPIN_INIT.len()], "INIT", rgb_hex(th.cyan)),
        _ => (SPIN_WORK[step % SPIN_WORK.len()], "WORK", rgb_hex(th.aqua)),
    };

    let since = chosen.get("since").and_then(Json::as_f64).unwrap_or(now);
    let elapsed = fmt_elapsed_compact(now - since);

    format!(
        "#[fg={hero}]#[bg=default]{cap_l}\
#[fg={accent}]#[bg={hero}]#[bold] {icon} {lbl} \
#[fg={text_col}]#[nobold]{elapsed} \
#[fg={hero}]#[bg=default]{cap_r} "
    )
}
