pub(crate) fn battery() -> String {
    #[cfg(windows)]
    {
        return battery_windows();
    }
    #[cfg(not(windows))]
    {
        battery_sysfs()
    }
}

#[cfg(not(windows))]
fn battery_sysfs() -> String {
    let mut parts = Vec::new();
    for dir in super::sorted_glob("/sys/class/power_supply/BAT*") {
        let capacity = read_trim(&dir.join("capacity"));
        if capacity.is_empty() {
            continue;
        }
        let status = read_trim(&dir.join("status"));
        if status.is_empty() {
            parts.push(format!("{capacity}%"));
        } else {
            parts.push(format!("{capacity}% [{status}]"));
        }
    }
    parts.join(", ")
}

pub(crate) fn power_adapter() -> String {
    let mut parts = Vec::new();
    for path in super::sorted_glob("/sys/class/power_supply/*/online") {
        let state = read_trim(&path);
        let name = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        match state.as_str() {
            "1" => parts.push(format!("{name} (online)")),
            "0" => parts.push(format!("{name} (offline)")),
            _ => {}
        }
    }
    parts.join(", ")
}

fn read_trim(path: &std::path::Path) -> String {
    crate::util::read_file_trim(&path.to_string_lossy())
}

const BATTERY_FLAG_CRITICAL: u8 = 4;
const BATTERY_FLAG_CHARGING: u8 = 8;
const BATTERY_FLAG_NO_BATTERY: u8 = 128;
const BATTERY_FLAG_UNKNOWN: u8 = 255;

pub(crate) fn battery_from_status(ac: u8, flag: u8, percent: u8, life_seconds: u32) -> String {
    if flag & BATTERY_FLAG_NO_BATTERY != 0 {
        return String::new();
    }
    if percent == BATTERY_FLAG_UNKNOWN && (flag == BATTERY_FLAG_UNKNOWN || flag == 0) {
        return String::new();
    }
    let capacity = if percent <= 100 { percent as i32 } else { -1 };
    let mut status = Vec::new();
    if ac == 1 {
        status.push("AC Connected");
    }
    if flag & BATTERY_FLAG_CHARGING != 0 {
        status.push("Charging");
    }
    if ac == 0 && flag & BATTERY_FLAG_CHARGING == 0 && capacity >= 0 {
        status.push("Discharging");
    }
    if flag & BATTERY_FLAG_CRITICAL != 0 {
        status.push("Critical");
    }
    let seconds = if life_seconds != 0xFFFF_FFFF && life_seconds > 0 {
        life_seconds as i64
    } else {
        -1
    };
    format_battery(capacity, seconds, &status)
}

fn format_battery(percent: i32, seconds: i64, status: &[&str]) -> String {
    let mut b = String::new();
    if percent >= 0 {
        b.push_str(&percent.to_string());
        b.push('%');
    }
    if seconds > 0 {
        if !b.is_empty() {
            b.push(' ');
        }
        b.push('(');
        b.push_str(&format_duration(seconds as u64));
        b.push_str(" remaining)");
    }
    if status.is_empty() {
        return b;
    }
    if b.is_empty() {
        return status.join(", ");
    }
    b.push_str(" [");
    b.push_str(&status.join(", "));
    b.push(']');
    b
}

pub(crate) fn format_duration(mut total_seconds: u64) -> String {
    if total_seconds < 60 {
        if total_seconds == 1 {
            return "1 second".into();
        }
        return format!("{total_seconds} seconds");
    }
    let seconds = total_seconds % 60;
    total_seconds /= 60;
    if seconds >= 30 {
        total_seconds += 1;
    }
    let minutes = total_seconds % 60;
    total_seconds /= 60;
    let hours = total_seconds % 24;
    let days = total_seconds / 24;

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(unit_word(days, "day"));
    }
    if hours > 0 {
        parts.push(unit_word(hours, "hour"));
    }
    if minutes > 0 {
        let word = if minutes > 1 { "mins" } else { "min" };
        parts.push(format!("{minutes} {word}"));
    }
    if parts.is_empty() {
        return "0 seconds".into();
    }
    parts.join(", ")
}

fn unit_word(n: u64, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

#[cfg(windows)]
fn battery_windows() -> String {
    let mut raw = [0u8; 12];
    let r = unsafe {
        crate::util::win_call(
            "kernel32.dll",
            "GetSystemPowerStatus",
            &[raw.as_mut_ptr() as usize],
        )
    };
    if r == 0 {
        return String::new();
    }
    let life = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    battery_from_status(raw[0], raw[1], raw[2], life)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_from_status_cases() {
        assert_eq!(battery_from_status(1, 128, 255, 0xFFFF_FFFF), "");
        assert_eq!(battery_from_status(255, 255, 255, 0xFFFF_FFFF), "");
        assert_eq!(
            battery_from_status(0, 2, 45, 3720),
            "45% (1 hour, 2 mins remaining) [Discharging]"
        );
        assert_eq!(
            battery_from_status(1, 8 | 4, 12, 0xFFFF_FFFF),
            "12% [AC Connected, Charging, Critical]"
        );
        assert_eq!(battery_from_status(1, 1, 100, 0), "100% [AC Connected]");
    }

    #[test]
    fn format_duration_cases() {
        let cases = [
            (1, "1 second"),
            (42, "42 seconds"),
            (59, "59 seconds"),
            (60, "1 min"),
            (89, "1 min"),
            (90, "2 mins"),
            (3600, "1 hour"),
            (3630, "1 hour, 1 min"),
            (3660, "1 hour, 1 min"),
            (3720, "1 hour, 2 mins"),
            (90061, "1 day, 1 hour, 1 min"),
        ];
        for (seconds, want) in cases {
            assert_eq!(format_duration(seconds), want, "{seconds} seconds");
        }
    }
}
