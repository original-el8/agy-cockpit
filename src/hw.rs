//! Local host telemetry: CPU, RAM, hwmon sensors, Linux/macOS battery, and runtime-loaded NVML GPUs.

use std::collections::{BTreeMap, HashMap};
use std::ffi::{CStr, CString, c_char, c_int, c_uint, c_ulonglong, c_void};
use std::fs;
use std::mem::size_of;
use std::path::Path;
#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::json::{self, Json};
use crate::state::{epoch_secs, hw_cache_path};

pub const HW_CACHE_TTL: f64 = 0.75;
pub const SPARK_HISTORY_LEN: usize = 6;

#[derive(Clone, Debug, Default)]
pub struct MemInfo {
    pub total: u64,
    pub used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
}

#[derive(Clone, Debug)]
pub struct BatteryInfo {
    pub pct: f64,
    pub status: String,
    pub power_w: Option<f64>,
    pub time_rem: Option<String>,
}

#[derive(Clone, Debug)]
pub struct GpuInfo {
    pub index: usize,
    pub name: String,
    pub short: String,
    pub util: Option<f64>,
    pub mem_used: Option<u64>,
    pub mem_total: Option<u64>,
    pub temp_c: Option<i64>,
    pub power_w: Option<f64>,
    pub power_limit_w: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct HwSnapshot {
    pub host: String,
    pub cores: usize,
    pub cpu_pct: f64,
    pub cpu_hist: Vec<f64>,
    pub load1: Option<f64>,
    pub cpu_temp_c: Option<f64>,
    pub mem: MemInfo,
    pub battery: Option<BatteryInfo>,
    pub gpus: Vec<GpuInfo>,
    pub gpu_hist: BTreeMap<String, Vec<f64>>,
    pub host_power_w: Option<f64>,
    pub total_power_w: Option<f64>,
    pub total_power_cap_w: Option<f64>,
}

impl HwSnapshot {
    pub fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("host".into(), Json::Str(self.host.clone()));
        m.insert("cores".into(), Json::Num(self.cores as f64));
        m.insert("cpu_pct".into(), Json::Num((self.cpu_pct * 10.0).round() / 10.0));
        m.insert(
            "cpu_hist".into(),
            Json::Arr(self.cpu_hist.iter().map(|v| Json::Num(*v)).collect()),
        );
        m.insert(
            "load1".into(),
            self.load1.map(Json::Num).unwrap_or(Json::Null),
        );
        m.insert(
            "cpu_temp_c".into(),
            self.cpu_temp_c.map(Json::Num).unwrap_or(Json::Null),
        );

        let mut mem_m = BTreeMap::new();
        if self.mem.total > 0 {
            mem_m.insert("total".into(), Json::Num(self.mem.total as f64));
            mem_m.insert("used".into(), Json::Num(self.mem.used as f64));
            mem_m.insert("swap_total".into(), Json::Num(self.mem.swap_total as f64));
            mem_m.insert("swap_used".into(), Json::Num(self.mem.swap_used as f64));
        }
        m.insert("mem".into(), Json::Obj(mem_m));

        m.insert(
            "battery".into(),
            match &self.battery {
                Some(b) => {
                    let mut bm = BTreeMap::new();
                    bm.insert("pct".into(), Json::Num(b.pct));
                    bm.insert("status".into(), Json::Str(b.status.clone()));
                    bm.insert(
                        "power_w".into(),
                        b.power_w.map(Json::Num).unwrap_or(Json::Null),
                    );
                    bm.insert(
                        "time_rem".into(),
                        b.time_rem
                            .as_ref()
                            .map(|s| Json::Str(s.clone()))
                            .unwrap_or(Json::Null),
                    );
                    Json::Obj(bm)
                }
                None => Json::Null,
            },
        );

        let gpu_arr = self
            .gpus
            .iter()
            .map(|g| {
                let mut gm = BTreeMap::new();
                gm.insert("index".into(), Json::Num(g.index as f64));
                gm.insert("name".into(), Json::Str(g.name.clone()));
                gm.insert("short".into(), Json::Str(g.short.clone()));
                gm.insert("util".into(), g.util.map(Json::Num).unwrap_or(Json::Null));
                gm.insert(
                    "mem_used".into(),
                    g.mem_used.map(|v| Json::Num(v as f64)).unwrap_or(Json::Null),
                );
                gm.insert(
                    "mem_total".into(),
                    g.mem_total.map(|v| Json::Num(v as f64)).unwrap_or(Json::Null),
                );
                gm.insert(
                    "temp_c".into(),
                    g.temp_c.map(|v| Json::Num(v as f64)).unwrap_or(Json::Null),
                );
                gm.insert(
                    "power_w".into(),
                    g.power_w.map(Json::Num).unwrap_or(Json::Null),
                );
                gm.insert(
                    "power_limit_w".into(),
                    g.power_limit_w.map(Json::Num).unwrap_or(Json::Null),
                );
                Json::Obj(gm)
            })
            .collect();
        m.insert("gpus".into(), Json::Arr(gpu_arr));

        let mut gh = BTreeMap::new();
        for (k, vals) in &self.gpu_hist {
            gh.insert(
                k.clone(),
                Json::Arr(vals.iter().map(|v| Json::Num(*v)).collect()),
            );
        }
        m.insert("gpu_hist".into(), Json::Obj(gh));
        m.insert(
            "host_power_w".into(),
            self.host_power_w.map(Json::Num).unwrap_or(Json::Null),
        );
        m.insert(
            "total_power_w".into(),
            self.total_power_w.map(Json::Num).unwrap_or(Json::Null),
        );
        m.insert(
            "total_power_cap_w".into(),
            self.total_power_cap_w.map(Json::Num).unwrap_or(Json::Null),
        );
        Json::Obj(m)
    }

    pub fn from_json(v: &Json) -> Option<Self> {
        let obj = v.as_obj()?;
        let host = obj
            .get("host")
            .and_then(Json::as_str)
            .unwrap_or("local")
            .to_string();
        let cores = obj.get("cores").and_then(Json::as_u64).unwrap_or(1) as usize;
        let cpu_pct = obj.get("cpu_pct").and_then(Json::as_f64).unwrap_or(0.0);
        let cpu_hist = obj
            .get("cpu_hist")
            .and_then(Json::as_arr)
            .map(|a| a.iter().filter_map(Json::as_f64).collect())
            .unwrap_or_default();
        let load1 = obj.get("load1").and_then(Json::as_f64);
        let cpu_temp_c = obj.get("cpu_temp_c").and_then(Json::as_f64);

        let mem = obj
            .get("mem")
            .and_then(Json::as_obj)
            .map(|mm| MemInfo {
                total: mm.get("total").and_then(Json::as_u64).unwrap_or(0),
                used: mm.get("used").and_then(Json::as_u64).unwrap_or(0),
                swap_total: mm.get("swap_total").and_then(Json::as_u64).unwrap_or(0),
                swap_used: mm.get("swap_used").and_then(Json::as_u64).unwrap_or(0),
            })
            .unwrap_or_default();

        let battery = obj.get("battery").and_then(Json::as_obj).map(|bm| BatteryInfo {
            pct: bm.get("pct").and_then(Json::as_f64).unwrap_or(0.0),
            status: bm
                .get("status")
                .and_then(Json::as_str)
                .unwrap_or("unknown")
                .to_string(),
            power_w: bm.get("power_w").and_then(Json::as_f64),
            time_rem: bm.get("time_rem").and_then(Json::as_str).map(String::from),
        });

        let gpus = obj
            .get("gpus")
            .and_then(Json::as_arr)
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        let gm = item.as_obj()?;
                        let idx = gm.get("index").and_then(Json::as_u64).unwrap_or(0) as usize;
                        let name = gm
                            .get("name")
                            .and_then(Json::as_str)
                            .unwrap_or("")
                            .to_string();
                        let short = gm
                            .get("short")
                            .and_then(Json::as_str)
                            .map(String::from)
                            .unwrap_or_else(|| short_gpu_name(&name, idx));
                        Some(GpuInfo {
                            index: idx,
                            name,
                            short,
                            util: gm.get("util").and_then(Json::as_f64),
                            mem_used: gm.get("mem_used").and_then(Json::as_u64),
                            mem_total: gm.get("mem_total").and_then(Json::as_u64),
                            temp_c: gm.get("temp_c").and_then(Json::as_i64),
                            power_w: gm.get("power_w").and_then(Json::as_f64),
                            power_limit_w: gm.get("power_limit_w").and_then(Json::as_f64),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut gpu_hist = BTreeMap::new();
        if let Some(gh) = obj.get("gpu_hist").and_then(Json::as_obj) {
            for (k, arr) in gh {
                if let Some(a) = arr.as_arr() {
                    gpu_hist.insert(k.clone(), a.iter().filter_map(Json::as_f64).collect());
                }
            }
        }

        Some(Self {
            host,
            cores,
            cpu_pct,
            cpu_hist,
            load1,
            cpu_temp_c,
            mem,
            battery,
            gpus,
            gpu_hist,
            host_power_w: obj.get("host_power_w").and_then(Json::as_f64),
            total_power_w: obj.get("total_power_w").and_then(Json::as_f64),
            total_power_cap_w: obj.get("total_power_cap_w").and_then(Json::as_f64),
        })
    }
}

pub fn hostname_short() -> String {
    let mut buf = [0u8; 256];
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut c_char, buf.len()) };
    if rc == 0 {
        let cstr = unsafe { CStr::from_ptr(buf.as_ptr() as *const c_char) };
        if let Ok(s) = cstr.to_str() {
            let short = s.split('.').next().unwrap_or(s).trim();
            if !short.is_empty() {
                return short.to_string();
            }
        }
    }
    "local".to_string()
}

fn read_proc_stat() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let rest = line.strip_prefix("cpu ")?;
    let nums: Vec<u64> = rest
        .split_whitespace()
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    let total: u64 = nums.iter().sum();
    Some((idle, total))
}

fn read_load1() -> Option<f64> {
    let mut avg = [0.0f64; 3];
    let n = unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) };
    if n >= 1 { Some(avg[0]) } else { None }
}

fn cpu_count() -> usize {
    let n = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
    if n > 0 { n as usize } else { 1 }
}

fn read_meminfo() -> MemInfo {
    #[cfg(target_os = "macos")]
    {
        return read_meminfo_macos();
    }
    #[cfg(not(target_os = "macos"))]
    {
        let Ok(text) = fs::read_to_string("/proc/meminfo") else {
            return MemInfo::default();
        };
        let mut vals: HashMap<&str, u64> = HashMap::new();
        for line in text.lines() {
            for key in [
                "MemTotal:",
                "MemAvailable:",
                "MemFree:",
                "Buffers:",
                "Cached:",
                "SwapTotal:",
                "SwapFree:",
            ] {
                if let Some(rest) = line.strip_prefix(key) {
                    if let Some(kb) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                        vals.insert(&key[..key.len() - 1], kb * 1024);
                    }
                    break;
                }
            }
        }
        let total = vals.get("MemTotal").copied().unwrap_or(0);
        if total == 0 {
            return MemInfo::default();
        }
        let avail = vals.get("MemAvailable").copied().unwrap_or_else(|| {
            vals.get("MemFree").copied().unwrap_or(0)
                + vals.get("Buffers").copied().unwrap_or(0)
                + vals.get("Cached").copied().unwrap_or(0)
        });
        let used = total.saturating_sub(avail);
        let swap_total = vals.get("SwapTotal").copied().unwrap_or(0);
        let swap_used = swap_total.saturating_sub(vals.get("SwapFree").copied().unwrap_or(swap_total));
        MemInfo {
            total,
            used,
            swap_total,
            swap_used,
        }
    }
}

#[cfg(target_os = "macos")]
fn read_meminfo_macos() -> MemInfo {
    let total = Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    if total == 0 {
        return MemInfo::default();
    }
    let vm = Command::new("vm_stat")
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    let mut page_size: u64 = 16384;
    let mut pages: HashMap<String, u64> = HashMap::new();
    for line in vm.lines() {
        if let Some(idx) = line.find("page size of ") {
            let tail = &line[idx + "page size of ".len()..];
            if let Some(ps) = tail.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                page_size = ps;
            }
        } else if let Some((k, v)) = line.split_once(':') {
            let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<u64>() {
                pages.insert(k.trim().to_ascii_lowercase(), n);
            }
        }
    }
    let active = pages.get("pages active").copied().unwrap_or(0);
    let wired = pages.get("pages wired down").copied().unwrap_or(0);
    let compressed = pages
        .get("pages occupied by compressor")
        .copied()
        .unwrap_or(0);
    let used = total.min((active + wired + compressed).saturating_mul(page_size));
    MemInfo {
        total,
        used,
        swap_total: 0,
        swap_used: 0,
    }
}

fn read_battery() -> Option<BatteryInfo> {
    #[cfg(target_os = "macos")]
    {
        return read_battery_macos();
    }
    #[cfg(not(target_os = "macos"))]
    {
        read_battery_linux()
    }
}

#[cfg(not(target_os = "macos"))]
fn read_battery_linux() -> Option<BatteryInfo> {
    let root = Path::new("/sys/class/power_supply");
    let mut entries: Vec<_> = fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut bats: Vec<BatteryInfo> = Vec::new();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        let bdir = entry.path();
        if let Ok(t) = fs::read_to_string(bdir.join("type")) {
            if t.trim().to_ascii_lowercase() != "battery" {
                continue;
            }
        } else if !name.to_ascii_uppercase().starts_with("BAT") {
            continue;
        }

        let cap_pct = match fs::read_to_string(bdir.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
        {
            Some(v) => v.clamp(0.0, 100.0),
            None => continue,
        };

        let status = fs::read_to_string(bdir.join("status"))
            .ok()
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_else(|| "unknown".into());

        let power_w = fs::read_to_string(bdir.join("power_now"))
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .filter(|&uw| uw.abs() > 0)
            .map(|uw| (uw.abs() as f64) / 1_000_000.0)
            .or_else(|| {
                let ua = fs::read_to_string(bdir.join("current_now"))
                    .ok()?
                    .trim()
                    .parse::<i64>()
                    .ok()?
                    .abs();
                let uv = fs::read_to_string(bdir.join("voltage_now"))
                    .ok()?
                    .trim()
                    .parse::<i64>()
                    .ok()?
                    .abs();
                if ua > 0 && uv > 0 {
                    Some((ua as f64 * uv as f64) / 1_000_000_000_000.0)
                } else {
                    None
                }
            })
            .map(|w| (w * 10.0).round() / 10.0);

        bats.push(BatteryInfo {
            pct: cap_pct,
            status,
            power_w,
            time_rem: None,
        });
    }

    if bats.is_empty() {
        return None;
    }

    let avg_pct = bats.iter().map(|b| b.pct).sum::<f64>() / bats.len() as f64;
    let agg_status = if bats.iter().any(|b| b.status == "charging") {
        "charging".into()
    } else if bats.iter().any(|b| b.status == "discharging") {
        "discharging".into()
    } else if bats.iter().any(|b| b.status == "full") {
        "full".into()
    } else {
        bats[0].status.clone()
    };
    let pw_sum: Vec<f64> = bats.iter().filter_map(|b| b.power_w).collect();
    let power_w = if pw_sum.is_empty() {
        None
    } else {
        Some((pw_sum.iter().sum::<f64>() * 10.0).round() / 10.0)
    };
    Some(BatteryInfo {
        pct: (avg_pct * 10.0).round() / 10.0,
        status: agg_status,
        power_w,
        time_rem: None,
    })
}

#[cfg(target_os = "macos")]
fn read_battery_macos() -> Option<BatteryInfo> {
    let out = Command::new("pmset")
        .args(["-g", "batt"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let Some(pct_idx) = line.find("%;") else {
            continue;
        };
        let prefix = &line[..pct_idx];
        let digits: String = prefix
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        let pct = digits.parse::<f64>().ok()?.clamp(0.0, 100.0);
        let after = &line[pct_idx + 2..];
        let mut parts = after.split(';');
        let raw_st = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let status = if raw_st.contains("discharging") {
            "discharging"
        } else if raw_st.contains("charging") && !raw_st.contains("not charging") {
            "charging"
        } else if raw_st.contains("charged") || raw_st.contains("finishing charge") {
            "full"
        } else {
            "ac"
        }
        .to_string();

        let rem_raw = parts.next().unwrap_or("").trim();
        let time_rem = rem_raw
            .split_whitespace()
            .next()
            .and_then(|tok| tok.split_once(':'))
            .and_then(|(h, m)| Some((h.parse::<u32>().ok()?, m.parse::<u32>().ok()?)))
            .map(|(h, m)| {
                if h > 0 {
                    format!("{h}h{m:02}m")
                } else {
                    format!("{m}m")
                }
            });

        return Some(BatteryInfo {
            pct,
            status,
            power_w: None,
            time_rem,
        });
    }
    None
}

fn read_hwmon_sensors() -> (Option<f64>, Option<f64>, Option<f64>) {
    let hwmon_root = Path::new("/sys/class/hwmon");
    let Ok(rd) = fs::read_dir(hwmon_root) else {
        return (None, None, None);
    };
    let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());

    let mut cpu_temp_prio: Vec<(u8, f64)> = Vec::new();
    let mut acpi_temps: Vec<f64> = Vec::new();
    let mut grace_power: Option<(f64, Option<f64>)> = None;
    let mut cpu_plus_io = 0.0f64;
    let mut cpu_plus_io_seen = false;

    for entry in entries {
        let hdir = entry.path();
        let Ok(drv_raw) = fs::read_to_string(hdir.join("name")) else {
            continue;
        };
        let drv = drv_raw.trim().to_ascii_lowercase();

        let temp_prio = match drv.as_str() {
            "coretemp" | "k10temp" | "zenpower" => Some(3u8),
            "cpu_thermal" | "soc_thermal" => Some(2u8),
            _ => None,
        };
        if let Some(p) = temp_prio {
            if let Ok(mc) = fs::read_to_string(hdir.join("temp1_input"))
                .ok()
                .and_then(|s| s.trim().parse::<i64>().ok())
                .ok_or(())
                && mc > 0
                && mc < 150_000
            {
                cpu_temp_prio.push((p, mc as f64 / 1000.0));
            }
        } else if drv.starts_with("acpitz") {
            if let Some(mc) = fs::read_to_string(hdir.join("temp1_input"))
                .ok()
                .and_then(|s| s.trim().parse::<i64>().ok())
                && mc > 0
                && mc < 150_000
            {
                acpi_temps.push(mc as f64 / 1000.0);
            }
        } else if drv == "power_meter"
            && let Some(uw) = fs::read_to_string(hdir.join("power1_average"))
                .ok()
                .and_then(|s| s.trim().parse::<i64>().ok())
        {
            let watts = uw as f64 / 1_000_000.0;
            let oem = fs::read_to_string(hdir.join("power1_oem_info"))
                .ok()
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let cap_w = fs::read_to_string(hdir.join("power1_cap"))
                .ok()
                .and_then(|s| s.trim().parse::<i64>().ok())
                .filter(|&c| c > 0 && c < 10_000_000_000)
                .map(|c| c as f64 / 1_000_000.0);

            if oem.contains("grace")
                || (oem.contains("socket") && !oem.contains("cpu") && !oem.contains("sysio"))
            {
                grace_power = Some(match grace_power {
                    None => (watts, cap_w),
                    Some((pw, cw)) => {
                        let merged_cap = match (cw, cap_w) {
                            (Some(a), Some(b)) => Some(a + b),
                            (Some(a), None) => Some(a),
                            (None, Some(b)) => Some(b),
                            (None, None) => None,
                        };
                        (pw + watts, merged_cap)
                    }
                });
            } else if oem.contains("cpu") || oem.contains("sysio") {
                cpu_plus_io += watts;
                cpu_plus_io_seen = true;
            }
        }
    }

    let cpu_temp = if !cpu_temp_prio.is_empty() {
        cpu_temp_prio.sort_by(|a, b| b.0.cmp(&a.0));
        Some(cpu_temp_prio[0].1)
    } else {
        acpi_temps.into_iter().reduce(f64::max)
    };

    let (host_power, host_cap) = if let Some((pw, cw)) = grace_power {
        (Some(pw), cw)
    } else if cpu_plus_io_seen {
        (Some(cpu_plus_io), None)
    } else {
        (None, None)
    };

    (cpu_temp, host_power, host_cap)
}

/// Turn a verbose NVIDIA GPU product name into a crisp 4–6 character callsign.
pub fn short_gpu_name(raw_name: &str, index: usize) -> String {
    let u = raw_name.trim().to_ascii_uppercase();
    let tokens: Vec<&str> = u
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|s| !s.is_empty())
        .collect();

    // Datacenter / Grace-Blackwell / Hopper / Ampere model codes
    for &tok in &tokens {
        if tok == "L40" || tok == "L40S" || tok == "L4" || tok == "T4" || tok == "V100" {
            return tok.to_string();
        }
        if let Some(rest) = tok.strip_prefix("GB")
            && (2..=3).contains(&rest.len())
            && rest.chars().all(|c| c.is_ascii_digit())
        {
            return tok.to_string();
        }
        if (tok.starts_with('B') || tok.starts_with('H') || tok.starts_with('A'))
            && tok.len() == 4
            && tok[1..].chars().all(|c| c.is_ascii_digit())
        {
            return tok.to_string();
        }
    }

    // RTX PRO 6000 -> PRO6K, RTX A6000 -> A6K, RTX 6000 -> RTX6K, RTX 5090 Ti -> 5090Ti
    for i in 0..tokens.len() {
        if tokens[i] == "RTX" {
            if tokens.get(i + 1) == Some(&"PRO")
                && let Some(num) = tokens.get(i + 2)
                && num.len() == 4
                && num.ends_with("000")
                && num.chars().all(|c| c.is_ascii_digit())
            {
                return format!("PRO{}K", &num[..1]);
            }
            if let Some(next) = tokens.get(i + 1) {
                if let Some(num) = next.strip_prefix('A')
                    && num.len() == 4
                    && num.ends_with("000")
                    && num.chars().all(|c| c.is_ascii_digit())
                {
                    return format!("A{}K", &num[..1]);
                }
                if next.len() == 4
                    && next.ends_with("000")
                    && next.chars().all(|c| c.is_ascii_digit())
                {
                    return format!("RTX{}K", &next[..1]);
                }
            }
        }
        if (tokens[i] == "RTX" || tokens[i] == "GTX")
            && let Some(num) = tokens.get(i + 1)
            && num.len() == 4
            && num.chars().all(|c| c.is_ascii_digit())
        {
            let suffix = match tokens.get(i + 2).copied() {
                Some("SUPER") => "S",
                Some("TI") => "Ti",
                _ => "",
            };
            return format!("{num}{suffix}");
        }
    }

    for &tok in &tokens {
        if matches!(
            tok,
            "NVIDIA"
                | "GEFORCE"
                | "TESLA"
                | "QUADRO"
                | "WORKSTATION"
                | "EDITION"
                | "BLACKWELL"
                | "MAX-Q"
                | "MAX"
                | "Q"
                | "LAPTOP"
                | "GPU"
        ) {
            continue;
        }
        return tok.chars().take(6).collect();
    }
    format!("GPU{index}")
}

#[repr(C)]
#[derive(Default)]
struct NvmlUtil {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
#[derive(Default)]
struct NvmlMemV1 {
    total: c_ulonglong,
    free: c_ulonglong,
    used: c_ulonglong,
}

#[repr(C)]
#[derive(Default)]
struct NvmlMemV2 {
    version: c_uint,
    total: c_ulonglong,
    reserved: c_ulonglong,
    free: c_ulonglong,
    used: c_ulonglong,
}

type FnInit = unsafe extern "C" fn() -> c_int;
type FnShutdown = unsafe extern "C" fn() -> c_int;
type FnGetCount = unsafe extern "C" fn(*mut c_uint) -> c_int;
type FnGetHandle = unsafe extern "C" fn(c_uint, *mut *mut c_void) -> c_int;
type FnGetName = unsafe extern "C" fn(*mut c_void, *mut c_char, c_uint) -> c_int;
type FnGetUtil = unsafe extern "C" fn(*mut c_void, *mut NvmlUtil) -> c_int;
type FnGetMemV1 = unsafe extern "C" fn(*mut c_void, *mut NvmlMemV1) -> c_int;
type FnGetMemV2 = unsafe extern "C" fn(*mut c_void, *mut NvmlMemV2) -> c_int;
type FnGetTemp = unsafe extern "C" fn(*mut c_void, c_uint, *mut c_uint) -> c_int;
type FnGetUint = unsafe extern "C" fn(*mut c_void, *mut c_uint) -> c_int;

unsafe fn load_sym<T>(lib: *mut c_void, name: &str) -> Option<T> {
    let cname = CString::new(name).ok()?;
    let ptr = unsafe { libc::dlsym(lib, cname.as_ptr()) };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { std::mem::transmute_copy(&ptr) })
    }
}

fn query_nvml_gpus() -> Vec<GpuInfo> {
    let mut lib: *mut c_void = std::ptr::null_mut();
    for lib_name in ["libnvidia-ml.so.1", "libnvidia-ml.so"] {
        if let Ok(cname) = CString::new(lib_name) {
            let ptr = unsafe { libc::dlopen(cname.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
            if !ptr.is_null() {
                lib = ptr;
                break;
            }
        }
    }
    if lib.is_null() {
        return Vec::new();
    }

    let mut gpus = Vec::new();
    unsafe {
        let Some(init_fn) = load_sym::<FnInit>(lib, "nvmlInit_v2") else {
            libc::dlclose(lib);
            return gpus;
        };
        let Some(shutdown_fn) = load_sym::<FnShutdown>(lib, "nvmlShutdown") else {
            libc::dlclose(lib);
            return gpus;
        };
        let Some(get_count) = load_sym::<FnGetCount>(lib, "nvmlDeviceGetCount_v2") else {
            libc::dlclose(lib);
            return gpus;
        };
        let Some(get_handle) = load_sym::<FnGetHandle>(lib, "nvmlDeviceGetHandleByIndex_v2") else {
            libc::dlclose(lib);
            return gpus;
        };
        let Some(get_name) = load_sym::<FnGetName>(lib, "nvmlDeviceGetName") else {
            libc::dlclose(lib);
            return gpus;
        };
        let get_util = load_sym::<FnGetUtil>(lib, "nvmlDeviceGetUtilizationRates");
        let get_mem_v2 = load_sym::<FnGetMemV2>(lib, "nvmlDeviceGetMemoryInfo_v2");
        let get_mem_v1 = load_sym::<FnGetMemV1>(lib, "nvmlDeviceGetMemoryInfo");
        let get_temp = load_sym::<FnGetTemp>(lib, "nvmlDeviceGetTemperature");
        let get_power = load_sym::<FnGetUint>(lib, "nvmlDeviceGetPowerUsage");
        let get_power_lim = load_sym::<FnGetUint>(lib, "nvmlDeviceGetEnforcedPowerLimit");

        if init_fn() != 0 {
            libc::dlclose(lib);
            return gpus;
        }

        let mut count: c_uint = 0;
        if get_count(&mut count) == 0 && count > 0 {
            for i in 0..count.min(8) {
                let mut handle: *mut c_void = std::ptr::null_mut();
                if get_handle(i, &mut handle) != 0 || handle.is_null() {
                    continue;
                }
                let mut name_buf = [0 as c_char; 96];
                let raw_name = if get_name(handle, name_buf.as_mut_ptr(), 96) == 0 {
                    CStr::from_ptr(name_buf.as_ptr())
                        .to_string_lossy()
                        .into_owned()
                } else {
                    format!("GPU{i}")
                };

                let util = get_util.and_then(|f| {
                    let mut u = NvmlUtil::default();
                    if f(handle, &mut u) == 0 {
                        Some(u.gpu as f64)
                    } else {
                        None
                    }
                });

                let mut mem_used = None;
                let mut mem_total = None;
                if let Some(f) = get_mem_v2 {
                    let mut m2 = NvmlMemV2 {
                        version: (2 << 24) | (size_of::<NvmlMemV2>() as c_uint),
                        ..Default::default()
                    };
                    if f(handle, &mut m2) == 0 && m2.total > 0 {
                        mem_used = Some(m2.used);
                        mem_total = Some(m2.total);
                    }
                }
                if mem_total.is_none()
                    && let Some(f) = get_mem_v1
                {
                    let mut m1 = NvmlMemV1::default();
                    if f(handle, &mut m1) == 0 && m1.total > 0 {
                        mem_used = Some(m1.used);
                        mem_total = Some(m1.total);
                    }
                }

                let temp_c = get_temp.and_then(|f| {
                    let mut t: c_uint = 0;
                    if f(handle, 0, &mut t) == 0 {
                        Some(t as i64)
                    } else {
                        None
                    }
                });

                let power_w = get_power.and_then(|f| {
                    let mut p: c_uint = 0;
                    if f(handle, &mut p) == 0 {
                        Some(p as f64 / 1000.0)
                    } else {
                        None
                    }
                });

                let power_limit_w = get_power_lim.and_then(|f| {
                    let mut pl: c_uint = 0;
                    if f(handle, &mut pl) == 0 && pl > 0 {
                        Some(pl as f64 / 1000.0)
                    } else {
                        None
                    }
                });

                let idx = i as usize;
                gpus.push(GpuInfo {
                    index: idx,
                    short: short_gpu_name(&raw_name, idx),
                    name: raw_name,
                    util,
                    mem_used,
                    mem_total,
                    temp_c,
                    power_w,
                    power_limit_w,
                });
            }
        }

        let _ = shutdown_fn();
        libc::dlclose(lib);
    }

    let mut counts: HashMap<String, usize> = HashMap::new();
    for g in &gpus {
        *counts.entry(g.short.clone()).or_insert(0) += 1;
    }
    for g in &mut gpus {
        if counts.get(&g.short).copied().unwrap_or(0) > 1 {
            g.short = format!("{}:{}", g.short, g.index);
        }
    }
    gpus
}

pub fn collect_local_hw() -> HwSnapshot {
    let now = epoch_secs();
    let cache_path = hw_cache_path();

    let prev = fs::read_to_string(&cache_path)
        .ok()
        .and_then(|t| json::parse(&t).ok());

    if let Some(ref p) = prev
        && let Some(ts) = p.get("ts").and_then(Json::as_f64)
        && (now - ts) >= 0.0
        && (now - ts) < HW_CACHE_TTL
        && let Some(snap_v) = p.get("snapshot")
        && let Some(snap) = HwSnapshot::from_json(snap_v)
    {
        return snap;
    }

    let mut stat_now = read_proc_stat();
    let mut cpu_pct: Option<f64> = None;
    let prev_stat = prev.as_ref().and_then(|p| p.get("cpu_stat")).and_then(Json::as_arr);
    if let (Some((idle_n, tot_n)), Some(ps)) = (stat_now, prev_stat)
        && ps.len() == 2
        && let (Some(idle_p), Some(tot_p)) = (ps[0].as_u64(), ps[1].as_u64())
    {
        let d_idle = idle_n.saturating_sub(idle_p);
        let d_tot = tot_n.saturating_sub(tot_p);
        if d_tot > 0 && idle_n >= idle_p {
            cpu_pct = Some((100.0 * (1.0 - d_idle as f64 / d_tot as f64)).clamp(0.0, 100.0));
        }
    } else if let Some((idle1, tot1)) = stat_now {
        thread::sleep(Duration::from_millis(20));
        if let Some((idle2, tot2)) = read_proc_stat() {
            let d_idle = idle2.saturating_sub(idle1);
            let d_tot = tot2.saturating_sub(tot1);
            if d_tot > 0 && idle2 >= idle1 {
                cpu_pct = Some((100.0 * (1.0 - d_idle as f64 / d_tot as f64)).clamp(0.0, 100.0));
            }
            stat_now = Some((idle2, tot2));
        }
    }

    let cores = cpu_count();
    let load1 = read_load1();
    let cpu_pct = cpu_pct.unwrap_or_else(|| {
        load1
            .map(|l| ((l / cores as f64) * 100.0).clamp(0.0, 100.0))
            .unwrap_or(0.0)
    });

    let mem = read_meminfo();
    let (cpu_temp_c, host_power_w, host_power_cap_w) = read_hwmon_sensors();
    let battery = read_battery();
    let gpus = query_nvml_gpus();
    let host = hostname_short();

    let prev_snap = prev
        .as_ref()
        .and_then(|p| p.get("snapshot"))
        .and_then(HwSnapshot::from_json);

    let mut cpu_hist = prev_snap
        .as_ref()
        .map(|s| s.cpu_hist.clone())
        .unwrap_or_default();
    cpu_hist.push((cpu_pct * 10.0).round() / 10.0);
    if cpu_hist.len() > SPARK_HISTORY_LEN {
        cpu_hist = cpu_hist[cpu_hist.len() - SPARK_HISTORY_LEN..].to_vec();
    }

    let mut gpu_hist = BTreeMap::new();
    for g in &gpus {
        let key = g.index.to_string();
        let mut hist = prev_snap
            .as_ref()
            .and_then(|s| s.gpu_hist.get(&key).cloned())
            .unwrap_or_default();
        if let Some(u) = g.util {
            hist.push((u * 10.0).round() / 10.0);
        }
        if hist.len() > SPARK_HISTORY_LEN {
            hist = hist[hist.len() - SPARK_HISTORY_LEN..].to_vec();
        }
        gpu_hist.insert(key, hist);
    }

    let mut power_parts: Vec<f64> = gpus.iter().filter_map(|g| g.power_w).collect();
    if let Some(hp) = host_power_w {
        power_parts.push(hp);
    }
    let total_power_w = if power_parts.is_empty() {
        None
    } else {
        Some((power_parts.iter().sum::<f64>() * 10.0).round() / 10.0)
    };

    let mut cap_parts: Vec<f64> = gpus.iter().filter_map(|g| g.power_limit_w).collect();
    if let Some(hc) = host_power_cap_w {
        cap_parts.push(hc);
    }
    let total_power_cap_w = if cap_parts.is_empty() {
        None
    } else {
        Some((cap_parts.iter().sum::<f64>() * 10.0).round() / 10.0)
    };

    let snapshot = HwSnapshot {
        host,
        cores,
        cpu_pct: (cpu_pct * 10.0).round() / 10.0,
        cpu_hist,
        load1: load1.map(|l| (l * 100.0).round() / 100.0),
        cpu_temp_c: cpu_temp_c.map(|t| (t * 10.0).round() / 10.0),
        mem,
        battery,
        gpus,
        gpu_hist,
        host_power_w: host_power_w.map(|w| (w * 10.0).round() / 10.0),
        total_power_w,
        total_power_cap_w,
    };

    let mut payload = BTreeMap::new();
    payload.insert("ts".into(), Json::Num(now));
    payload.insert(
        "cpu_stat".into(),
        match stat_now {
            Some((i, t)) => Json::Arr(vec![Json::Num(i as f64), Json::Num(t as f64)]),
            None => Json::Null,
        },
    );
    payload.insert("snapshot".into(), snapshot.to_json());
    if let Some(parent) = cache_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = cache_path.with_extension(format!("{}.tmp", std::process::id()));
    if fs::write(&tmp, Json::Obj(payload).to_json_string()).is_ok() {
        let _ = fs::rename(&tmp, &cache_path);
    }

    snapshot
}
