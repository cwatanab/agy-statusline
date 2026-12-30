use std::borrow::Cow;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::format::sanitize_str;

pub struct SysInfo {
    pub mem_pct: Option<u32>,
    pub load_1m: Option<String>,
}

pub struct PowerInfo {
    pub is_ac: bool,
    pub battery_pct: Option<u32>,
}

/// Zero-process Git branch lookup directly reading .git/HEAD
pub fn git_info<'a>(working_dir: &'a str, parsed_branch: &'a str, parsed_dirty: bool) -> (Cow<'a, str>, bool) {
    if !parsed_branch.is_empty() {
        return (sanitize_str(parsed_branch), parsed_dirty);
    }

    let start_dir = if working_dir.is_empty() { "." } else { working_dir };
    let mut curr = PathBuf::from(start_dir);

    // Search upwards for .git
    for _ in 0..10 {
        let git_path = curr.join(".git");
        if git_path.exists() {
            let head_path = if git_path.is_file() {
                // Worktree / Submodule: .git is a text file containing "gitdir: path"
                if let Ok(content) = fs::read_to_string(&git_path) {
                    if let Some(dir_part) = content.lines().find(|l| l.starts_with("gitdir:")) {
                        let rel_path = dir_part["gitdir:".len()..].trim();
                        let target = curr.join(rel_path);
                        target.join("HEAD")
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                git_path.join("HEAD")
            };

            if let Ok(head_str) = fs::read_to_string(&head_path) {
                let trimmed = head_str.trim();
                if let Some(branch_ref) = trimmed.strip_prefix("ref: refs/heads/") {
                    return (Cow::Owned(sanitize_str(branch_ref).into_owned()), false);
                } else if trimmed.len() >= 7 {
                    return (Cow::Owned(sanitize_str(&trimmed[..7]).into_owned()), false);
                }
            }
            break;
        }

        if !curr.pop() {
            break;
        }
    }

    (Cow::Borrowed(""), false)
}

#[inline]
fn parse_ascii_u64(s: &str) -> u64 {
    let mut val = 0u64;
    for &b in s.as_bytes() {
        if b.is_ascii_digit() {
            val = val.wrapping_mul(10).wrapping_add((b - b'0') as u64);
        } else {
            break;
        }
    }
    val
}

pub fn get_sys_info() -> SysInfo {
    let mut mem_pct = None;
    let mut load_1m = None;

    if cfg!(target_os = "linux") {
        // Stack-buffered read of /proc/meminfo: MemTotal & MemAvailable appear in the first ~150 bytes.
        if let Ok(mut f) = File::open("/proc/meminfo") {
            let mut buf = [0u8; 512];
            if let Ok(n) = f.read(&mut buf) {
                if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                    let mut total = 0u64;
                    let mut avail = 0u64;
                    let mut got_total = false;
                    let mut got_avail = false;
                    for line in text.lines() {
                        if !got_total && line.starts_with("MemTotal:") {
                            if let Some(val) = line["MemTotal:".len()..].split_whitespace().next() {
                                total = parse_ascii_u64(val);
                                got_total = true;
                            }
                        } else if !got_avail && line.starts_with("MemAvailable:") {
                            if let Some(val) = line["MemAvailable:".len()..].split_whitespace().next() {
                                avail = parse_ascii_u64(val);
                                got_avail = true;
                            }
                        }
                        if got_total && got_avail {
                            break;
                        }
                    }
                    if total > 0 {
                        mem_pct = Some((((total.saturating_sub(avail)) * 100) / total) as u32);
                    }
                }
            }
        }

        if let Ok(mut f) = File::open("/proc/loadavg") {
            let mut buf = [0u8; 64];
            if let Ok(n) = f.read(&mut buf) {
                if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                    if let Some(load) = text.split_whitespace().next() {
                        load_1m = Some(load.to_string());
                    }
                }
            }
        }
    }

    SysInfo { mem_pct, load_1m }
}

// ─── Hardened Atomic Cache Helpers ──────────────────────────────────────────

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static CACHED_UID: OnceLock<u32> = OnceLock::new();

pub fn cache_dir() -> PathBuf {
    if let Ok(dir) = env::var("STATUSLINE_CACHE_DIR") {
        let trimmed = dir.trim_end_matches(['/', '\\']);
        if !trimmed.is_empty() {
            #[cfg(windows)]
            if trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
                return PathBuf::from(format!("{trimmed}\\"));
            }
            return PathBuf::from(trimmed);
        }
        if dir.starts_with('/') {
            return PathBuf::from("/");
        }
    }
    if cfg!(unix) {
        PathBuf::from("/tmp")
    } else {
        env::temp_dir().join("agy-statusline-cache")
    }
}

pub fn cache_uid() -> u32 {
    *CACHED_UID.get_or_init(|| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if let Ok(meta) = fs::metadata("/proc/self") {
                return meta.uid();
            }
            if let Ok(uid_str) = env::var("UID") {
                if let Ok(uid) = uid_str.trim().parse::<u32>() {
                    return uid;
                }
            }
            0
        }
        #[cfg(not(unix))]
        {
            0
        }
    })
}

#[inline]
fn now_epoch() -> Option<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

#[inline]
fn parse_strict_pos_int(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 18 {
        return None;
    }
    let mut val = 0i64;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val * 10 + (b - b'0') as i64;
    }
    Some(val)
}

/// Read a small cache file into a stack buffer only if it is a regular non-symlink file
/// (prevents FIFO hangs, symlink/reparse-point attacks, and avoids heap allocation).
fn read_small_file_no_symlink<'a>(path: &Path, buf: &'a mut [u8]) -> Option<&'a str> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let n = file.read(buf).ok()?;
    if n == buf.len() {
        // Guard against unexpectedly large/corrupted cache files
        let mut extra = [0u8; 1];
        if matches!(file.read(&mut extra), Ok(1..)) {
            return None;
        }
    }
    std::str::from_utf8(&buf[..n]).ok()
}

/// Write cache content atomically via a unique temp file in the same directory and rename.
fn write_cache_atomic(cache_file: &Path, content: &str) {
    if let Some(parent) = cache_file.parent() {
        if !parent.as_os_str().is_empty() {
            match fs::symlink_metadata(parent) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
                        return;
                    }
                }
                Err(_) => {
                    if fs::create_dir_all(parent).is_err() {
                        return;
                    }
                    if let Ok(meta) = fs::symlink_metadata(parent) {
                        if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
                            return;
                        }
                    }
                }
            }
        }
    }

    let pid = std::process::id();
    let base_os = cache_file.as_os_str();
    let mut tmp_path = PathBuf::new();
    let mut created_file = None;

    for _ in 0..8 {
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut candidate = base_os.to_os_string();
        candidate.push(format!(".tmp.{pid}.{seq}"));
        let path = PathBuf::from(candidate);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => {
                tmp_path = path;
                created_file = Some(file);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return,
        }
    }

    let Some(mut file) = created_file else {
        return;
    };

    if file.write_all(content.as_bytes()).is_err() {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return;
    }
    drop(file);

    if fs::rename(&tmp_path, cache_file).is_err() {
        #[cfg(windows)]
        {
            let _ = fs::remove_file(cache_file);
            if fs::rename(&tmp_path, cache_file).is_err() {
                let _ = fs::remove_file(&tmp_path);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = fs::remove_file(&tmp_path);
        }
    }
}

/// Live-tick a quota reset countdown using an isolated, atomic, self-healing per-UID cache file.
pub fn tick_countdown(val: i64, pool: &str, window: &str) -> i64 {
    let pool_name = if pool.is_empty() { "default" } else { pool };
    let uid = cache_uid();
    let cache_file = cache_dir().join(format!("agy_quota_{pool_name}_{window}_reset_{uid}"));

    if val <= 0 {
        if fs::symlink_metadata(&cache_file).is_ok() {
            let _ = fs::remove_file(&cache_file);
        }
        return -1;
    }

    let Some(now) = now_epoch() else {
        return val;
    };

    let mut buf = [0u8; 64];
    if let Some(raw) = read_small_file_no_symlink(&cache_file, &mut buf) {
        let cached = raw.trim_end_matches(['\r', '\n']);
        if let Some((v_str, t_str)) = cached.split_once(':') {
            if let (Some(orig_val), Some(orig_time)) =
                (parse_strict_pos_int(v_str), parse_strict_pos_int(t_str))
            {
                let elapsed = now.saturating_sub(orig_time);
                let live = orig_val.saturating_sub(elapsed);
                let drift = (val - orig_val).abs();

                if elapsed < 0 || drift > 120 || live <= 0 {
                    write_cache_atomic(&cache_file, &format!("{val}:{now}\n"));
                    return val;
                }
                return live;
            }
        }
    }

    write_cache_atomic(&cache_file, &format!("{val}:{now}\n"));
    val
}

#[cfg(not(target_os = "linux"))]
fn find_executable_in_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn get_tailscale_ip() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let sys_net = Path::new("/sys/class/net");
        if sys_net.is_dir() && !sys_net.join("tailscale0").is_dir() {
            return None;
        }
    }

    let now = now_epoch();
    let ts_cache = cache_dir().join(format!("agy_ts_ip_{}", cache_uid()));

    let mut buf = [0u8; 64];
    if let (Some(now_sec), Some(raw)) = (now, read_small_file_no_symlink(&ts_cache, &mut buf)) {
        let cached = raw.trim_end_matches(['\r', '\n']);
        if let Some((ip_part, ts_str)) = cached.split_once(':') {
            if ip_part.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                if let Some(ts_time) = parse_strict_pos_int(ts_str) {
                    let age = now_sec.saturating_sub(ts_time);
                    if (0..=60).contains(&age) {
                        return if ip_part.is_empty() {
                            None
                        } else {
                            Some(ip_part.to_string())
                        };
                    }
                }
            }
        }
    }

    let mut ts_ip = String::new();
    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = Command::new("ip")
            .args(["-4", "-o", "addr", "show", "dev", "tailscale0"])
            .output()
        {
            if output.status.success() {
                if let Ok(stdout) = std::str::from_utf8(&output.stdout) {
                    let mut tokens = stdout.split_whitespace();
                    while let Some(tok) = tokens.next() {
                        if tok == "inet" {
                            if let Some(cidr) = tokens.next() {
                                let ip = cidr.split('/').next().unwrap_or("");
                                if !ip.is_empty() && ip.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                                    ts_ip.push_str(ip);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        let names: &[&str] = if cfg!(windows) {
            &["tailscale.exe", "tailscale"]
        } else {
            &["tailscale"]
        };
        if let Some(exe) = find_executable_in_path(names) {
            if let Ok(output) = Command::new(exe).args(["ip", "-4"]).output() {
                if output.status.success() {
                    if let Ok(stdout) = std::str::from_utf8(&output.stdout) {
                        if let Some(first) = stdout.split_whitespace().next() {
                            if !first.is_empty() && first.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                                ts_ip.push_str(first);
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(now_sec) = now {
        write_cache_atomic(&ts_cache, &format!("{ts_ip}:{now_sec}\n"));
    }

    if ts_ip.is_empty() {
        None
    } else {
        Some(ts_ip)
    }
}

pub fn get_host_info() -> Option<String> {
    let mut hostname = String::new();

    if cfg!(target_os = "linux") {
        if let Ok(mut f) = File::open("/proc/sys/kernel/hostname") {
            let mut buf = [0u8; 256];
            if let Ok(n) = f.read(&mut buf) {
                if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                    hostname.push_str(text.trim());
                }
            }
        }
    }

    if hostname.is_empty() {
        if let Ok(h) = env::var("HOSTNAME").or_else(|_| env::var("COMPUTERNAME")) {
            hostname.push_str(h.trim());
        }
    }

    if hostname.is_empty() {
        return None;
    }

    if let Some(ts_ip) = get_tailscale_ip() {
        hostname.push_str(" (");
        hostname.push_str(&ts_ip);
        hostname.push(')');
    }

    Some(hostname)
}

#[inline]
fn read_small_trimmed<'a>(path: &Path, buf: &'a mut [u8; 64]) -> Option<&'a str> {
    let mut f = File::open(path).ok()?;
    let n = f.read(buf).ok()?;
    std::str::from_utf8(&buf[..n]).ok().map(str::trim)
}

pub fn get_power_info() -> Option<PowerInfo> {
    let env_dir = env::var("STATUSLINE_POWER_SUPPLY_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let is_linux = cfg!(target_os = "linux");

    if is_linux || env_dir.is_some() {
        let default_path = PathBuf::from("/sys/class/power_supply");
        let power_dir = env_dir.map(PathBuf::from).unwrap_or(default_path);

        if power_dir.is_dir() {
            let mut ac_connected = false;
            let mut has_sys_battery = false;
            let mut has_ac_adapter = false;
            let mut sys_bat_cap = None;
            let mut sbuf = [0u8; 64];

            if let Ok(entries) = fs::read_dir(&power_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let file_name = entry.file_name();
                    let dev_name = file_name.to_string_lossy();

                    // Skip peripheral devices (mice, keyboards, controllers)
                    if read_small_trimmed(&path.join("scope"), &mut sbuf) == Some("Device") {
                        continue;
                    }
                    if dev_name.starts_with("hidpp_")
                        || dev_name.contains("mouse")
                        || dev_name.contains("keyboard")
                    {
                        continue;
                    }

                    let mut type_buf = [0u8; 64];
                    let psy_type = read_small_trimmed(&path.join("type"), &mut type_buf).unwrap_or("");

                    // Check for AC / Mains / USB chargers
                    if psy_type == "Mains"
                        || dev_name.starts_with("AC")
                        || dev_name.starts_with("ACAD")
                        || dev_name.starts_with("ADP")
                        || dev_name.starts_with("Mains")
                    {
                        has_ac_adapter = true;
                        if read_small_trimmed(&path.join("online"), &mut sbuf) == Some("1") {
                            ac_connected = true;
                        }
                    } else if psy_type == "USB" {
                        if !dev_name.contains("ucsi-source")
                            && read_small_trimmed(&path.join("online"), &mut sbuf) == Some("1")
                        {
                            ac_connected = true;
                            has_ac_adapter = true;
                        }
                    } else if psy_type == "Battery" || psy_type == "UPS" || dev_name.starts_with("BAT") {
                        has_sys_battery = true;
                        if sys_bat_cap.is_none() {
                            if let Some(cap_str) = read_small_trimmed(&path.join("capacity"), &mut sbuf) {
                                sys_bat_cap = cap_str.parse::<u32>().ok();
                            }
                        }
                        if let Some(s) = read_small_trimmed(&path.join("status"), &mut sbuf) {
                            if s == "Charging" || s == "Full" || s == "Not charging" {
                                ac_connected = true;
                            }
                        }
                    }
                }
            }

            // Desktop / server without system battery and without laptop AC adapter
            if !has_sys_battery && !has_ac_adapter {
                ac_connected = true;
            }

            if ac_connected {
                return Some(PowerInfo {
                    is_ac: true,
                    battery_pct: None,
                });
            } else if has_sys_battery {
                return Some(PowerInfo {
                    is_ac: false,
                    battery_pct: sys_bat_cap,
                });
            }
        }
    }
    None
}
