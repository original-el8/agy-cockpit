//! Native tmux session persistence (`--save-sessions` / `--restore-sessions` + silent auto-save).
//!
//! Saves every non-scratch tmux session, its windows (index, name, layout, active flag), and
//! every pane's working directory to `tmux_sessions.json` so workspaces survive host reboots
//! without requiring external tmux plugin managers.

use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::json::{self, Json};
use crate::state::cache_file_path;

const AUTO_SAVE_INTERVAL_SECS: u64 = 300;
const SEP: &str = "\t";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedPane {
    pub index: usize,
    pub cwd: String,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedWindow {
    pub index: usize,
    pub name: String,
    pub layout: String,
    pub active: bool,
    pub panes: Vec<SavedPane>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedSession {
    pub name: String,
    pub windows: Vec<SavedWindow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub sessions: Vec<SavedSession>,
}

pub fn session_store_path() -> PathBuf {
    cache_file_path("tmux_sessions.json", "agy_tmux_sessions.json")
}

impl SessionSnapshot {
    pub fn to_json(&self) -> Json {
        let mut root = BTreeMap::new();
        let sess_arr = self
            .sessions
            .iter()
            .map(|s| {
                let mut sm = BTreeMap::new();
                sm.insert("name".into(), Json::Str(s.name.clone()));
                let win_arr = s
                    .windows
                    .iter()
                    .map(|w| {
                        let mut wm = BTreeMap::new();
                        wm.insert("index".into(), Json::Num(w.index as f64));
                        wm.insert("name".into(), Json::Str(w.name.clone()));
                        wm.insert("layout".into(), Json::Str(w.layout.clone()));
                        wm.insert("active".into(), Json::Bool(w.active));
                        let pane_arr = w
                            .panes
                            .iter()
                            .map(|p| {
                                let mut pm = BTreeMap::new();
                                pm.insert("index".into(), Json::Num(p.index as f64));
                                pm.insert("cwd".into(), Json::Str(p.cwd.clone()));
                                pm.insert("active".into(), Json::Bool(p.active));
                                Json::Obj(pm)
                            })
                            .collect();
                        wm.insert("panes".into(), Json::Arr(pane_arr));
                        Json::Obj(wm)
                    })
                    .collect();
                sm.insert("windows".into(), Json::Arr(win_arr));
                Json::Obj(sm)
            })
            .collect();
        root.insert("sessions".into(), Json::Arr(sess_arr));
        Json::Obj(root)
    }

    pub fn from_json(v: &Json) -> Option<Self> {
        let arr = v.get("sessions")?.as_arr()?;
        let mut sessions = Vec::new();
        for sv in arr {
            let sm = sv.as_obj()?;
            let name = sm.get("name")?.as_str()?.to_string();
            let mut windows = Vec::new();
            if let Some(warr) = sm.get("windows").and_then(Json::as_arr) {
                for wv in warr {
                    let Some(wm) = wv.as_obj() else { continue };
                    let index = wm.get("index").and_then(Json::as_u64).unwrap_or(0) as usize;
                    let wname = wm
                        .get("name")
                        .and_then(Json::as_str)
                        .unwrap_or("shell")
                        .to_string();
                    let layout = wm
                        .get("layout")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .to_string();
                    let active = wm.get("active").and_then(Json::as_bool).unwrap_or(false);
                    let mut panes = Vec::new();
                    if let Some(parr) = wm.get("panes").and_then(Json::as_arr) {
                        for pv in parr {
                            let Some(pm) = pv.as_obj() else { continue };
                            panes.push(SavedPane {
                                index: pm.get("index").and_then(Json::as_u64).unwrap_or(0) as usize,
                                cwd: pm
                                    .get("cwd")
                                    .and_then(Json::as_str)
                                    .unwrap_or("/")
                                    .to_string(),
                                active: pm.get("active").and_then(Json::as_bool).unwrap_or(false),
                            });
                        }
                    }
                    windows.push(SavedWindow {
                        index,
                        name: wname,
                        layout,
                        active,
                        panes,
                    });
                }
            }
            if !windows.is_empty() {
                sessions.push(SavedSession { name, windows });
            }
        }
        Some(Self { sessions })
    }

    pub fn window_count(&self) -> usize {
        self.sessions.iter().map(|s| s.windows.len()).sum()
    }
}

fn tmux_stdout(args: &[&str]) -> Option<String> {
    let out = Command::new("tmux")
        .args(args)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

pub fn parse_tmux_dump(windows_raw: &str, panes_raw: &str) -> SessionSnapshot {
    let mut pane_map: BTreeMap<(String, usize), Vec<SavedPane>> = BTreeMap::new();
    for line in panes_raw.lines() {
        let parts: Vec<&str> = line.split(SEP).collect();
        if parts.len() < 5 {
            continue;
        }
        let sname = parts[0];
        if sname == "scratch" || sname.is_empty() {
            continue;
        }
        let Ok(widx) = parts[1].parse::<usize>() else {
            continue;
        };
        let pidx = parts[2].parse::<usize>().unwrap_or(0);
        let cwd = parts[3].to_string();
        let active = parts[4] == "1";
        pane_map
            .entry((sname.to_string(), widx))
            .or_default()
            .push(SavedPane {
                index: pidx,
                cwd,
                active,
            });
    }

    let mut sess_order: Vec<String> = Vec::new();
    let mut sess_map: BTreeMap<String, Vec<SavedWindow>> = BTreeMap::new();
    for line in windows_raw.lines() {
        let parts: Vec<&str> = line.split(SEP).collect();
        if parts.len() < 5 {
            continue;
        }
        let sname = parts[0];
        if sname == "scratch" || sname.is_empty() {
            continue;
        }
        let Ok(widx) = parts[1].parse::<usize>() else {
            continue;
        };
        let wname = parts[2].to_string();
        let layout = parts[3].to_string();
        let active = parts[4] == "1";
        let mut panes = pane_map
            .remove(&(sname.to_string(), widx))
            .unwrap_or_default();
        panes.sort_by_key(|p| p.index);
        if !sess_map.contains_key(sname) {
            sess_order.push(sname.to_string());
        }
        sess_map
            .entry(sname.to_string())
            .or_default()
            .push(SavedWindow {
                index: widx,
                name: wname,
                layout,
                active,
                panes,
            });
    }

    let mut sessions = Vec::new();
    for sname in sess_order {
        if let Some(mut wins) = sess_map.remove(&sname) {
            wins.sort_by_key(|w| w.index);
            if !wins.is_empty() {
                sessions.push(SavedSession {
                    name: sname,
                    windows: wins,
                });
            }
        }
    }
    SessionSnapshot { sessions }
}

pub fn save_sessions(display_msg: bool) -> Result<(usize, usize), String> {
    let win_fmt = format!(
        "#{{session_name}}{SEP}#{{window_index}}{SEP}#{{window_name}}{SEP}#{{window_layout}}{SEP}#{{window_active}}"
    );
    let pane_fmt = format!(
        "#{{session_name}}{SEP}#{{window_index}}{SEP}#{{pane_index}}{SEP}#{{pane_current_path}}{SEP}#{{pane_active}}"
    );
    let win_out = tmux_stdout(&["list-windows", "-a", "-F", &win_fmt])
        .ok_or_else(|| "no running tmux server".to_string())?;
    let pane_out = tmux_stdout(&["list-panes", "-a", "-F", &pane_fmt])
        .ok_or_else(|| "failed to list tmux panes".to_string())?;

    let snap = parse_tmux_dump(&win_out, &pane_out);
    if snap.sessions.is_empty() {
        return Err("no non-scratch tmux sessions to save".into());
    }

    let path = session_store_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, snap.to_json().to_json_pretty())
        .map_err(|e| format!("failed to write snapshot: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("failed to commit snapshot: {e}"))?;

    let sc = snap.sessions.len();
    let wc = snap.window_count();
    if display_msg && env::var("TMUX").is_ok_and(|v| !v.is_empty()) {
        let msg = format!(" ✦ Saved {sc} session(s) / {wc} window(s) ");
        let _ = Command::new("tmux")
            .args(["display-message", &msg])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    Ok((sc, wc))
}

/// Silently auto-save tmux sessions at most once every 5 minutes (called cheaply on status ticks).
pub fn maybe_autosave_sessions() {
    if env::var("TMUX").map(|v| v.is_empty()).unwrap_or(true) {
        return;
    }
    let path = session_store_path();
    if let Ok(meta) = fs::metadata(&path)
        && let Ok(modified) = meta.modified()
        && let Ok(elapsed) = SystemTime::now().duration_since(modified)
        && elapsed < Duration::from_secs(AUTO_SAVE_INTERVAL_SECS)
    {
        return;
    }
    let _ = save_sessions(false);
}

fn valid_dir(cwd: &str) -> String {
    if !cwd.is_empty() && std::path::Path::new(cwd).is_dir() {
        cwd.to_string()
    } else {
        env::var("HOME").unwrap_or_else(|_| "/".into())
    }
}

pub fn restore_sessions(display_msg: bool) -> Result<(usize, usize), String> {
    let path = session_store_path();
    let text = fs::read_to_string(&path)
        .map_err(|_| format!("no saved session snapshot at {}", path.display()))?;
    let parsed = json::parse(&text).map_err(|e| format!("corrupt session snapshot: {e}"))?;
    let snap = SessionSnapshot::from_json(&parsed)
        .ok_or_else(|| "invalid session snapshot schema".to_string())?;
    if snap.sessions.is_empty() {
        return Err("snapshot contains zero sessions".into());
    }

    let existing: HashSet<String> = tmux_stdout(&["list-sessions", "-F", "#{session_name}"])
        .unwrap_or_default()
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut restored_sessions = 0usize;
    let mut restored_windows = 0usize;

    for sess in &snap.sessions {
        if existing.contains(&sess.name) {
            continue;
        }
        let Some(first_w) = sess.windows.first() else {
            continue;
        };
        let first_cwd = first_w
            .panes
            .first()
            .map(|p| valid_dir(&p.cwd))
            .unwrap_or_else(|| valid_dir(""));

        let ok = Command::new("tmux")
            .args([
                "new-session",
                "-d",
                "-s",
                &sess.name,
                "-n",
                &first_w.name,
                "-c",
                &first_cwd,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            continue;
        }
        restored_sessions += 1;

        for (wi, win) in sess.windows.iter().enumerate() {
            let target_w = format!("{}:{}", sess.name, win.index);
            if wi == 0 {
                // Move initial window to its saved index if base-index differs
                let cur_idx = tmux_stdout(&[
                    "list-windows",
                    "-t",
                    &sess.name,
                    "-F",
                    "#{window_index}",
                ])
                .and_then(|s| s.lines().next()?.trim().parse::<usize>().ok())
                .unwrap_or(0);
                if cur_idx != win.index {
                    let _ = Command::new("tmux")
                        .args(["move-window", "-s", &format!("{}:{cur_idx}", sess.name), "-t", &target_w])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            } else {
                let w_cwd = win
                    .panes
                    .first()
                    .map(|p| valid_dir(&p.cwd))
                    .unwrap_or_else(|| valid_dir(""));
                let _ = Command::new("tmux")
                    .args([
                        "new-window",
                        "-d",
                        "-t",
                        &target_w,
                        "-n",
                        &win.name,
                        "-c",
                        &w_cwd,
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            restored_windows += 1;

            // Recreate additional panes in this window
            for pane in win.panes.iter().skip(1) {
                let p_cwd = valid_dir(&pane.cwd);
                let _ = Command::new("tmux")
                    .args(["split-window", "-d", "-t", &target_w, "-c", &p_cwd])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }

            if !win.layout.is_empty() {
                let _ = Command::new("tmux")
                    .args(["select-layout", "-t", &target_w, &win.layout])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }

            if let Some(active_p) = win.panes.iter().find(|p| p.active) {
                let _ = Command::new("tmux")
                    .args(["select-pane", "-t", &format!("{target_w}.{}", active_p.index)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }

        if let Some(active_w) = sess.windows.iter().find(|w| w.active) {
            let _ = Command::new("tmux")
                .args(["select-window", "-t", &format!("{}:{}", sess.name, active_w.index)])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    if display_msg && env::var("TMUX").is_ok_and(|v| !v.is_empty()) {
        let msg = if restored_sessions > 0 {
            format!(" ✦ Restored {restored_sessions} session(s) / {restored_windows} window(s) ")
        } else {
            " ✦ All saved tmux sessions are already running ".to_string()
        };
        let _ = Command::new("tmux")
            .args(["display-message", &msg])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    Ok((restored_sessions, restored_windows))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tmux_dump_skips_scratch_and_roundtrips_json() {
        let wins = format!(
            "dev{SEP}0{SEP}agy{SEP}bb62,160x48,0,0{{80x48,0,0,0,79x48,81,0,1}}{SEP}1\n\
             dev{SEP}1{SEP}shell{SEP}b25d,160x48,0,0,2{SEP}0\n\
             scratch{SEP}0{SEP}bash{SEP}b25d,120x30,0,0,3{SEP}1\n"
        );
        let panes = format!(
            "dev{SEP}0{SEP}0{SEP}/tmp{SEP}1\n\
             dev{SEP}0{SEP}1{SEP}/var{SEP}0\n\
             dev{SEP}1{SEP}0{SEP}/tmp{SEP}1\n\
             scratch{SEP}0{SEP}0{SEP}/tmp{SEP}1\n"
        );
        let snap = parse_tmux_dump(&wins, &panes);
        assert_eq!(snap.sessions.len(), 1);
        assert_eq!(snap.sessions[0].name, "dev");
        assert_eq!(snap.sessions[0].windows.len(), 2);
        assert_eq!(snap.sessions[0].windows[0].panes.len(), 2);
        assert_eq!(snap.sessions[0].windows[0].panes[1].cwd, "/var");

        let serialized = snap.to_json().to_json_pretty();
        let reparsed = SessionSnapshot::from_json(&json::parse(&serialized).unwrap()).unwrap();
        assert_eq!(snap, reparsed);
    }
}
