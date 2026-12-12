//! Disk usage lines.

use crate::util::{self, OFF};

pub(crate) struct DiskReport<'a> {
    pub show: &'a str,
    pub subtitle: &'a str,
    pub percent: &'a str,
    pub display: &'a str,
    pub bar_width: i32,
    pub bar_filled: &'a str,
    pub bar_empty: &'a str,
}

pub(crate) fn disk(report: &DiskReport<'_>) -> String {
    let mut mounts = parse_show_list(report.show);
    if mounts.is_empty() {
        mounts.push("/".into());
    }
    if let Some(text) = windows_disk_report(&mounts, report) {
        return text;
    }
    let mut lines = Vec::new();
    for mount in &mounts {
        let mount = local_mount(mount);
        let Some((used, total, percent)) = df_bytes(&mount) else {
            continue;
        };
        if total <= 0 {
            continue;
        }
        let mut text = format!("{} / {}", human_bytes(used), human_bytes(total));
        if report.percent != OFF {
            text.push_str(&format!(" ({percent}%)"));
        }
        if report.display == "bar" || report.display == "infobar" || report.display == "barinfo" {
            let bar = disk_bar(used, total, report);
            text = match report.display {
                "bar" => bar,
                "barinfo" => format!("{bar} {text}"),
                _ => format!("{text} {bar}"),
            };
        }
        let label = disk_label(&mount, report.subtitle);
        if !label.is_empty() {
            text = format!("{label} {text}");
        }
        lines.push(text);
    }
    lines.join("\n")
}

pub(crate) fn parse_show_list(show: &str) -> Vec<String> {
    let show = show.trim().trim_matches(|c| c == '(' || c == ')');
    if show.is_empty() {
        return Vec::new();
    }
    let mut mounts = Vec::new();
    for field in show.split_whitespace() {
        let field = field.trim_matches(|c| c == '"' || c == '\'').trim();
        if !field.is_empty() {
            mounts.push(field.to_string());
        }
    }
    mounts
}

fn disk_label(mount: &str, subtitle: &str) -> String {
    match subtitle {
        "none" | OFF => String::new(),
        "dir" => {
            if mount == "/" {
                return "(/)".into();
            }
            let trimmed = mount.trim_end_matches('/');
            let name = trimmed.rsplit('/').next().unwrap_or(trimmed);
            format!("({name})")
        }
        _ => format!("({mount})"),
    }
}

pub(crate) fn parse_df_posix(line: &str) -> Result<(i64, i64, i64, i32), String> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let mut pct = None;
    for (i, field) in fields.iter().enumerate() {
        if field.ends_with('%') {
            pct = Some(i);
            break;
        }
    }
    let Some(pct) = pct else {
        return Err("unexpected df columns".into());
    };
    if pct < 3 {
        return Err("unexpected df columns".into());
    }
    let total: i64 = fields[pct - 3]
        .parse()
        .map_err(|_| "unexpected df columns".to_string())?;
    let used: i64 = fields[pct - 2]
        .parse()
        .map_err(|_| "unexpected df columns".to_string())?;
    let avail: i64 = fields[pct - 1]
        .parse()
        .map_err(|_| "unexpected df columns".to_string())?;
    let percent: i32 = fields[pct]
        .trim_end_matches('%')
        .parse()
        .map_err(|_| "unexpected df columns".to_string())?;
    Ok((used, total, avail, percent))
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn container_usage(
    mount: &str,
    mut used: i64,
    total: i64,
    avail: i64,
    data_volume: bool,
) -> (i64, i32) {
    if data_volume
        && mount == "/"
        && total > avail
        && avail >= 0
        && used >= 0
        && (used as u64).wrapping_add(avail as u64) < total as u64
    {
        used = total - avail;
    }
    if used < 0 {
        used = 0;
    }
    if total <= 0 || used <= 0 {
        return (used, 0);
    }
    if used > total {
        used = total;
    }
    let percent = ((used as u64) * 100 / (total as u64)) as i32;
    (used, percent)
}

pub(crate) fn human_bytes(n: i64) -> String {
    let units = ["B", "K", "M", "G", "T", "P"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{n}{}", units[0]);
    }
    if value >= 100.0 || value == (value as i64) as f64 {
        format!("{value:.0}{}", units[unit])
    } else {
        format!("{value:.1}{}", units[unit])
    }
}

fn disk_bar(used: i64, total: i64, report: &DiskReport<'_>) -> String {
    let mut width = report.bar_width;
    if width <= 0 {
        width = 15;
    }
    let mut filled = if total == 0 {
        0
    } else {
        ((used as f64) / (total as f64) * (width as f64)) as i32
    };
    if filled > width {
        filled = width;
    }
    if filled < 0 {
        filled = 0;
    }
    let on = if report.bar_filled.is_empty() {
        "="
    } else {
        report.bar_filled
    };
    let off = if report.bar_empty.is_empty() {
        "-"
    } else {
        report.bar_empty
    };
    format!(
        "[{}{}]",
        on.repeat(filled as usize),
        off.repeat((width - filled) as usize)
    )
}

#[cfg(not(windows))]
fn local_mount(mount: &str) -> String {
    mount.to_string()
}

#[cfg(not(windows))]
fn windows_disk_report(_mounts: &[String], _report: &DiskReport<'_>) -> Option<String> {
    None
}

#[cfg(not(windows))]
fn df_bytes(path: &str) -> Option<(i64, i64, i32)> {
    let out = util::command_output("df", &["-k", "-P", path]).ok()?;
    let text = String::from_utf8_lossy(&out);
    let text = text.trim();
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.len() < 2 {
        return None;
    }
    let (mut used, mut total, mut avail, percent) = parse_df_posix(lines[lines.len() - 1]).ok()?;
    used *= 1024;
    total *= 1024;
    avail *= 1024;
    if let Some((adjusted, pct)) = apply_container_usage(path, used, total, avail) {
        return Some((adjusted, total, pct));
    }
    Some((used, total, percent))
}

#[cfg(target_os = "macos")]
fn apply_container_usage(path: &str, used: i64, total: i64, avail: i64) -> Option<(i64, i32)> {
    let data = path == "/"
        && std::fs::metadata("/System/Volumes/Data")
            .map(|m| m.is_dir())
            .unwrap_or(false);
    Some(container_usage(path, used, total, avail, data))
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn apply_container_usage(_path: &str, _used: i64, _total: i64, _avail: i64) -> Option<(i64, i32)> {
    None
}

#[cfg(windows)]
fn local_mount(mount: &str) -> String {
    if mount == "/" {
        let drive = util::env("SystemDrive");
        if drive.is_empty() {
            "C:".into()
        } else {
            drive
        }
    } else {
        mount.to_string()
    }
}

#[cfg(windows)]
fn windows_disk_report(mounts: &[String], report: &DiskReport<'_>) -> Option<String> {
    let vols = list_windows_volumes(mounts);
    let mut lines = Vec::new();
    for vol in vols {
        if vol.total <= 0 {
            continue;
        }
        let mut text = format!(
            "{} / {}",
            super::mem::flexible_bytes(vol.used),
            super::mem::flexible_bytes(vol.total)
        );
        if report.percent != OFF {
            text.push_str(&format!(" ({}%)", vol.percent));
        }
        let label = disk_label(&vol.mount, report.subtitle);
        if !label.is_empty() {
            text = format!("{label} {text}");
        }
        if !vol.fs.is_empty() {
            text.push_str(" - ");
            text.push_str(&vol.fs);
        }
        lines.push(text);
    }
    Some(lines.join("\n"))
}

#[cfg(windows)]
struct WinVolume {
    mount: String,
    used: i64,
    total: i64,
    percent: i32,
    fs: String,
}

#[cfg(windows)]
fn list_windows_volumes(mounts: &[String]) -> Vec<WinVolume> {
    if mounts.is_empty() || (mounts.len() == 1 && mounts[0] == "/") {
        return fixed_windows_volumes();
    }
    let mut vols = Vec::new();
    for mount in mounts {
        let mount = local_mount(mount);
        if let Some(vol) = volume_info(&mount) {
            vols.push(vol);
        }
    }
    vols
}

#[cfg(windows)]
fn fixed_windows_volumes() -> Vec<WinVolume> {
    let mask = unsafe { util::win_call("kernel32.dll", "GetLogicalDrives", &[]) };
    let mut vols = Vec::new();
    for i in 0..26 {
        if mask & (1usize << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i as u8) as char);
        let kind = drive_type(&root);
        if kind != 3 && kind != 2 {
            continue;
        }
        if let Some(vol) = volume_info(&root) {
            vols.push(vol);
        }
    }
    vols
}

#[cfg(windows)]
fn drive_type(root: &str) -> usize {
    let wide = util::utf16z(root);
    unsafe { util::win_call("kernel32.dll", "GetDriveTypeW", &[wide.as_ptr() as usize]) }
}

#[cfg(windows)]
fn volume_info(root: &str) -> Option<WinVolume> {
    let mut root = root.to_string();
    if !root.ends_with('\\') && !root.ends_with('/') {
        root.push('\\');
    }
    let path = root.trim_end_matches('\\').to_string();
    let (used, total, percent) = df_bytes(&path)?;
    if total <= 0 {
        return None;
    }
    Some(WinVolume {
        fs: volume_fs(&root),
        mount: root,
        used,
        total,
        percent,
    })
}

#[cfg(windows)]
fn volume_fs(root: &str) -> String {
    let wide = util::utf16z(root);
    let mut fs = vec![0u16; 64];
    let r = unsafe {
        util::win_call(
            "kernel32.dll",
            "GetVolumeInformationW",
            &[
                wide.as_ptr() as usize,
                0,
                0,
                0,
                0,
                0,
                fs.as_mut_ptr() as usize,
                fs.len(),
            ],
        )
    };
    if r == 0 {
        return String::new();
    }
    let end = fs.iter().position(|&c| c == 0).unwrap_or(fs.len());
    String::from_utf16_lossy(&fs[..end])
}

#[cfg(windows)]
fn df_bytes(path: &str) -> Option<(i64, i64, i32)> {
    if path.is_empty() {
        return None;
    }
    let mut path = path.to_string();
    if !path.ends_with('\\') && !path.ends_with('/') {
        path.push('\\');
    }
    let wide = util::utf16z(&path);
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    let r = unsafe {
        util::win_call(
            "kernel32.dll",
            "GetDiskFreeSpaceExW",
            &[
                wide.as_ptr() as usize,
                &mut free_avail as *mut u64 as usize,
                &mut total as *mut u64 as usize,
                &mut total_free as *mut u64 as usize,
            ],
        )
    };
    if r == 0 || total == 0 {
        return None;
    }
    let used = (total - total_free) as i64;
    let percent = (used * 100 / total as i64) as i32;
    Some((used, total as i64, percent))
}
