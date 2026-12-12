//! Command-line detectors: graphics APIs, libc, weather, and the user command.

use std::fs;
use std::io::Read;
use std::process::{Command, Stdio};

use super::cmd;
use super::format;
use super::parse;
use super::platform;
use super::sysfs;

pub(crate) fn run_user_command(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    if cfg!(target_os = "windows") {
        cmd::run_combined("cmd", &["/C", text])
    } else {
        cmd::run_combined("sh", &["-c", text])
    }
}

pub(crate) fn libc() -> String {
    let getconf = if crate::util::command_exists("getconf") {
        cmd::run_out("getconf", &["GNU_LIBC_VERSION"])
    } else {
        String::new()
    };
    let ldd = if crate::util::command_exists("ldd") {
        cmd::run_combined("ldd", &["--version"])
    } else {
        String::new()
    };
    let libc = parse::parse_libc(&getconf, &ldd);
    if !libc.is_empty() {
        libc
    } else {
        platform::libc()
    }
}

pub(crate) fn login_manager() -> String {
    let target = super::state::sys_path(&["etc", "systemd", "system", "display-manager.service"]);
    if let Ok(dest) = fs::read_link(&target) {
        let dest = dest.to_string_lossy();
        if !dest.is_empty() {
            let base = dest
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(dest.as_ref())
                .trim_end_matches(".service");
            if !base.is_empty() {
                return base.to_string();
            }
        }
    }
    let mut running = std::collections::HashSet::new();
    for proc in sysfs::read_procs() {
        running.insert(proc.name);
    }
    for name in [
        "sddm", "gdm", "gdm3", "lightdm", "greetd", "lxdm", "slim", "xdm",
    ] {
        if running.contains(name) {
            return name.to_string();
        }
    }
    platform::login_manager()
}

pub(crate) fn player() -> String {
    if crate::util::command_exists("playerctl") {
        let list = cmd::run_out("playerctl", &["-l"]);
        let mut lines = Vec::new();
        for name in list.split('\n') {
            let name = name.trim();
            if name.is_empty() || name.contains("No players") {
                continue;
            }
            let status = cmd::run_out("playerctl", &["-p", name, "status"])
                .trim()
                .to_string();
            if !status.is_empty() {
                lines.push(format!("{name} ({status})"));
            } else {
                lines.push(name.to_string());
            }
        }
        if !lines.is_empty() {
            return format::join_lines(lines);
        }
    }
    let names: Vec<String> = sysfs::read_procs()
        .into_iter()
        .map(|proc| proc.name)
        .collect();
    let found = players_from_names(&names);
    if !found.is_empty() {
        found
    } else {
        platform::player()
    }
}

pub(crate) fn players_from_names(names: &[String]) -> String {
    const KNOWN: &[(&str, &str)] = &[
        ("spotify", "Spotify"),
        ("vlc", "VLC"),
        ("mpv", "mpv"),
        ("rhythmbox", "Rhythmbox"),
        ("clementine", "Clementine"),
        ("strawberry", "Strawberry"),
        ("cmus", "cmus"),
        ("elisa", "Elisa"),
        ("music", "Music"),
        ("itunes", "iTunes"),
    ];
    let mut found = Vec::new();
    for name in names {
        let mut base = name.to_lowercase();
        if let Some(i) = base.rfind(['/', '\\']) {
            base = base[i + 1..].to_string();
        }
        if let Some(stripped) = base.strip_suffix(".exe") {
            base = stripped.to_string();
        }
        if let Some((_, label)) = KNOWN.iter().find(|(key, _)| *key == base) {
            found.push((*label).to_string());
        }
    }
    format::join_lines(found)
}

pub(crate) fn opengl() -> String {
    if !crate::util::command_exists("glxinfo") {
        return String::new();
    }
    let text = cmd::run_combined("glxinfo", &["-B"]);
    let mut renderer = String::new();
    let mut version = String::new();
    for line in text.split('\n') {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("OpenGL renderer string:") {
            renderer = value.trim().to_string();
        }
        if let Some(value) = line.strip_prefix("OpenGL version string:") {
            version = value.trim().to_string();
        }
    }
    if !renderer.is_empty() && !version.is_empty() {
        format!("{renderer} ({version})")
    } else {
        renderer
    }
}

pub(crate) fn vulkan() -> String {
    if !crate::util::command_exists("vulkaninfo") {
        return String::new();
    }
    let text = cmd::run_combined("vulkaninfo", &["--summary"]);
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let trim = line.trim();
        if let Some(name) = trim.strip_prefix("deviceName") {
            let name = name.trim_start_matches(['=', ' ']).trim();
            if !name.is_empty() {
                lines.push(name.to_string());
            }
        }
    }
    format::join_lines(lines)
}

pub(crate) fn opencl() -> String {
    if !crate::util::command_exists("clinfo") {
        return String::new();
    }
    let text = cmd::run_combined("clinfo", &[]);
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let trim = line.trim();
        let Some(name) = trim.strip_prefix("Device Name") else {
            continue;
        };
        let name = name.trim();
        if !name.is_empty() {
            lines.push(name.to_string());
        }
    }
    format::join_lines(lines)
}

pub(crate) fn codec() -> String {
    if !crate::util::command_exists("vainfo") {
        return String::new();
    }
    let text = cmd::run_combined("vainfo", &[]);
    let mut driver = String::new();
    let mut api = String::new();
    for line in text.split('\n') {
        let trim = line.trim();
        if let Some(value) = trim.strip_prefix("vainfo: Driver version:") {
            driver = value.trim().to_string();
        }
        if let Some(value) = trim.strip_prefix("vainfo: VA-API version:") {
            api = value.trim().to_string();
        }
    }
    if !driver.is_empty() && !api.is_empty() {
        format!("{driver} (VA-API {api})")
    } else if !driver.is_empty() {
        driver
    } else {
        String::new()
    }
}

pub(crate) fn zpool() -> String {
    if !crate::util::command_exists("zpool") {
        return String::new();
    }
    let text = cmd::run_out("zpool", &["list", "-H", "-o", "name,health,size,alloc"]);
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3 {
            continue;
        }
        let alloc = if fields.len() >= 4 {
            format!(", {} used", fields[3])
        } else {
            String::new()
        };
        lines.push(format!(
            "{} {} ({}{alloc})",
            fields[0], fields[1], fields[2]
        ));
    }
    format::join_lines(lines)
}

pub(crate) fn weather(location: &str, format_spec: &str) -> String {
    let mut format_spec = format_spec.trim().to_string();
    if format_spec.is_empty() {
        format_spec = "%t - %C (%l)".to_string();
    }
    format_spec = format_spec.replace('+', " ");
    let mut path = "/".to_string();
    let location = location.trim();
    if !location.is_empty() {
        path.push_str(&path_escape(location));
    }
    let endpoint = format!(
        "https://wttr.in{path}?format={}",
        query_escape(&format_spec)
    );
    let (status, body) = http_get(&endpoint);
    if status == 0 || status >= 400 {
        return String::new();
    }
    let text = String::from_utf8_lossy(&body).trim().to_string();
    if text.to_lowercase().contains("<html") {
        String::new()
    } else {
        text
    }
}

fn http_get(url: &str) -> (u16, Vec<u8>) {
    if !crate::util::command_exists("curl") {
        return (0, Vec::new());
    }
    let path = std::env::temp_dir().join(format!(
        "tintfetch-wttr-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let output = Command::new("curl")
        .args(["-sS", "--max-time", "3", "-A", "curl/0.0.0", "-L", "-o"])
        .arg(&path)
        .args(["-w", "%{http_code}"])
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    let Ok(output) = output else {
        let _ = fs::remove_file(&path);
        return (0, Vec::new());
    };
    let code = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u16>()
        .unwrap_or(0);
    let mut body = Vec::new();
    if let Ok(file) = fs::File::open(&path) {
        let _ = file.take(4096).read_to_end(&mut body);
    }
    let _ = fs::remove_file(&path);
    if !output.status.success() && code == 0 {
        return (0, Vec::new());
    }
    (code, body)
}

fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

fn query_escape(value: &str) -> String {
    let mut out = String::new();
    for &b in value.as_bytes() {
        if is_unreserved(b) {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn path_escape(value: &str) -> String {
    let mut out = String::new();
    for &b in value.as_bytes() {
        if is_unreserved(b) || matches!(b, b'$' | b'&' | b'+' | b':' | b'=' | b'@') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub(crate) fn terminal_theme() -> String {
    parse::color_fg_bg(&crate::util::env("COLORFGBG"))
}

pub(crate) fn date_time() -> String {
    #[cfg(unix)]
    {
        unix_date_time()
    }
    #[cfg(target_os = "windows")]
    {
        windows_date_time()
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        String::new()
    }
}

#[cfg(unix)]
fn unix_date_time() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if !ok {
        return String::new();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

#[cfg(target_os = "windows")]
fn windows_date_time() -> String {
    let mut st = [0u16; 8];
    unsafe {
        crate::util::win_call("kernel32.dll", "GetLocalTime", &[st.as_mut_ptr() as usize]);
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st[0], st[1], st[3], st[4], st[5], st[6]
    )
}
