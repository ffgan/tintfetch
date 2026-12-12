//! Uptime formatting.

use super::os::{self, AIX, DARWIN, ILLUMOS, IRIX, IRONCLAD, LINUX, SOLARIS, WINDOWS};
use crate::util::{self, ON};

pub(crate) fn uptime(os_name: &str, shorthand: &str) -> String {
    let s = if let Some(sec) = uptime_from_proc() {
        sec
    } else if let Some(sec) = uptime_from_platform() {
        sec
    } else {
        uptime_from_command(os_name)
    };

    let d = s / 86400;
    let h = (s / 3600) % 24;
    let m = (s / 60) % 60;

    let mut parts = Vec::new();
    if d > 0 {
        let mut part = if d == 1 {
            "1 day".to_string()
        } else {
            format!("{d} days")
        };
        if d > 100 {
            part.push_str("(!)");
        }
        parts.push(part);
    }
    if h > 0 {
        if h == 1 {
            parts.push("1 hour".into());
        } else {
            parts.push(format!("{h} hours"));
        }
    }
    if m > 0 {
        if m == 1 {
            parts.push("1 minute".into());
        } else {
            parts.push(format!("{m} minutes"));
        }
    }
    let mut text = if parts.is_empty() {
        format!("{s} seconds")
    } else {
        parts.join(", ")
    };
    match shorthand {
        ON => {
            text = text.replace(" minutes", " mins");
            text = text.replace(" minute", " min");
            text = text.replace(" seconds", " secs");
        }
        "tiny" => {
            text = text
                .replace(" days", "d")
                .replace(" day", "d")
                .replace(" hours", "h")
                .replace(" hour", "h")
                .replace(" minutes", "m")
                .replace(" minute", "m")
                .replace(" seconds", "s")
                .replace(" second", "s")
                .replace(',', "");
        }
        _ => {}
    }
    text.trim().to_string()
}

fn uptime_from_proc() -> Option<i64> {
    let data = std::fs::read_to_string("/proc/uptime").ok()?;
    let field = data.split_whitespace().next()?;
    let val: f64 = field.parse().ok()?;
    Some(val as i64)
}

#[cfg(windows)]
fn uptime_from_platform() -> Option<i64> {
    super::windows::tick_count_seconds()
}

#[cfg(not(windows))]
fn uptime_from_platform() -> Option<i64> {
    None
}

fn uptime_from_command(os_name: &str) -> i64 {
    if os_name == LINUX || os_name == WINDOWS {
        let Ok(out) = util::command_output("uptime", &["-s"]) else {
            return 0;
        };
        let boot = String::from_utf8_lossy(&out);
        let Some(boot) = parse_local_stamp(boot.trim()) else {
            return 0;
        };
        let now = now_unix();
        return now - boot;
    }
    if os_name == DARWIN || os::is_bsd_family(os_name) {
        let Ok(out) = util::command_output("sysctl", &["-n", "kern.boottime"]) else {
            return 0;
        };
        let mut line = String::from_utf8_lossy(&out).trim().to_string();
        if let Some(rest) = line.strip_prefix("{ sec = ") {
            line = rest.to_string();
        }
        let line = line.split(',').next().unwrap_or("");
        let Ok(boot) = line.parse::<i64>() else {
            return 0;
        };
        return now_unix() - boot;
    }
    if os_name == SOLARIS || os_name == ILLUMOS {
        let Ok(out) = util::command_output("kstat", &["-p", "unix:0:system_misc:boot_time"]) else {
            return 0;
        };
        let text = String::from_utf8_lossy(&out);
        let fields: Vec<&str> = text.split_whitespace().collect();
        if fields.len() != 2 {
            return 0;
        }
        let Ok(boot) = fields[1].parse::<i64>() else {
            return 0;
        };
        return now_unix() - boot;
    }
    uptime_from_ps(os_name)
}

fn uptime_from_ps(os_name: &str) -> i64 {
    let out = if os_name == AIX || os_name == IRIX || os_name == IRONCLAD {
        util::command_output("ps", &["-o", "etime=", "-p", "1"])
    } else {
        util::command_output("ps", &["-o", "etime=", "-p", "0"])
    };
    let Ok(out) = out else {
        return 0;
    };
    let mut t = String::from_utf8_lossy(&out).trim().to_string();
    let mut d = 0i64;
    if t.contains('-') {
        let mut parts = t.splitn(2, '-');
        d = parts.next().unwrap_or("0").parse().unwrap_or(0);
        t = parts.next().unwrap_or("").to_string();
    }
    let time_parts: Vec<&str> = t.split(':').collect();
    let (h, m, sec) = match time_parts.len() {
        3 => (
            time_parts[0].parse().unwrap_or(0),
            time_parts[1].parse().unwrap_or(0),
            time_parts[2].parse().unwrap_or(0),
        ),
        2 => (
            0,
            time_parts[0].parse().unwrap_or(0),
            time_parts[1].parse().unwrap_or(0),
        ),
        _ => (0, 0, 0),
    };
    d * 86400 + h * 3600 + m * 60 + sec
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// `time.Parse` without a zone treats the stamp as UTC.
fn parse_local_stamp(s: &str) -> Option<i64> {
    if s.len() < 19 {
        return None;
    }
    let year: i32 = s[0..4].parse().ok()?;
    if s.as_bytes().get(4) != Some(&b'-') || s.as_bytes().get(7) != Some(&b'-') {
        return None;
    }
    let month: u32 = s[5..7].parse().ok()?;
    let day: u32 = s[8..10].parse().ok()?;
    if s.as_bytes().get(10) != Some(&b' ') {
        return None;
    }
    let hour: u32 = s[11..13].parse().ok()?;
    let min: u32 = s[14..16].parse().ok()?;
    let sec: u32 = s[17..19].parse().ok()?;
    if s.as_bytes().get(13) != Some(&b':') || s.as_bytes().get(16) != Some(&b':') {
        return None;
    }
    Some(
        days_from_civil(year, month, day) * 86400
            + hour as i64 * 3600
            + min as i64 * 60
            + sec as i64,
    )
}

fn days_from_civil(mut y: i32, m: u32, d: u32) -> i64 {
    y -= if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era as i64 * 146097 + doe as i64 - 719468
}
