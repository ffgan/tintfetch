//! Text parsers from `internal/modules/parse.go`.

use super::format::first_line;

pub(crate) struct CpuSample {
    pub(crate) in_use: u64,
    pub(crate) total: u64,
}

pub(crate) struct ProcStat {
    pub(crate) pid: i32,
    pub(crate) name: String,
    pub(crate) flags: u64,
    pub(crate) cpu: u64,
    pub(crate) threads: u64,
}

const PF_KTHREAD: u64 = 0x0020_0000;

impl ProcStat {
    pub(crate) fn kernel(&self) -> bool {
        self.flags & PF_KTHREAD != 0
    }
}

pub(crate) struct WirelessLink {
    pub(crate) iface: String,
    pub(crate) quality: String,
}

pub(crate) fn parse_dns(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let mut fields = line.split_whitespace();
        let Some(key) = fields.next() else {
            continue;
        };
        if !key.eq_ignore_ascii_case("nameserver") {
            continue;
        }
        let Some(addr) = fields.next() else {
            continue;
        };
        let addr = addr.split('#').next().unwrap_or("").trim();
        if !addr.is_empty() {
            out.push(addr.to_string());
        }
    }
    out
}

pub(crate) fn parse_loadavg(text: &str) -> Option<(f64, f64, f64)> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    if fields.len() < 3 {
        return None;
    }
    let a = fields[0].parse().ok()?;
    let b = fields[1].parse().ok()?;
    let c = fields[2].parse().ok()?;
    Some((a, b, c))
}

pub(crate) fn format_loadavg(a: f64, b: f64, c: f64) -> String {
    format!("{a:.2}, {b:.2}, {c:.2}")
}

pub(crate) fn parse_cpu_stat(text: &str) -> Option<(CpuSample, Vec<CpuSample>)> {
    let mut agg = CpuSample {
        in_use: 0,
        total: 0,
    };
    let mut cores = Vec::new();
    let mut saw = false;
    for line in text.split('\n') {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 8 || !fields[0].starts_with("cpu") {
            continue;
        }
        let mut nums = [0u64; 7];
        let mut ok = true;
        for (i, field) in fields.iter().skip(1).take(7).enumerate() {
            match field.parse::<u64>() {
                Ok(n) => nums[i] = n,
                Err(_) => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        let in_use = nums[0] + nums[1] + nums[2] + nums[5] + nums[6];
        let sample = CpuSample {
            in_use,
            total: in_use + nums[3] + nums[4],
        };
        if fields[0] == "cpu" {
            agg = sample;
            saw = true;
            continue;
        }
        cores.push(sample);
    }
    if !saw && !cores.is_empty() {
        for core in &cores {
            agg.in_use += core.in_use;
            agg.total += core.total;
        }
        saw = true;
    }
    if !saw {
        return None;
    }
    Some((agg, cores))
}

pub(crate) fn usage_percent(prev: CpuSample, next: CpuSample) -> String {
    if next.total <= prev.total {
        return String::new();
    }
    let used = next.in_use.wrapping_sub(prev.in_use);
    let span = next.total - prev.total;
    let mut pct = used as f64 * 100.0 / span as f64;
    if pct < 0.0 {
        pct = 0.0;
    }
    if pct > 100.0 {
        pct = 100.0;
    }
    format!("{pct:.0}%")
}

pub(crate) fn parse_sound_cards(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let line = line.trim();
        if line.is_empty() || !line.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        let Some((_, after)) = line.split_once(" - ") else {
            continue;
        };
        let name = after.trim();
        if !name.is_empty() {
            out.push(name.to_string());
        }
    }
    out
}

pub(crate) fn parse_wireless(text: &str) -> Vec<WirelessLink> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let line = line.trim();
        if line.is_empty() || line.starts_with("Inter") || line.starts_with("face") {
            continue;
        }
        let Some((iface, rest)) = line.split_once(':') else {
            continue;
        };
        let fields: Vec<&str> = rest.split_whitespace().collect();
        if fields.len() < 2 {
            continue;
        }
        let quality = fields[1].trim_end_matches('.');
        out.push(WirelessLink {
            iface: iface.trim().to_string(),
            quality: quality.to_string(),
        });
    }
    out
}

pub(crate) fn parse_disk_stat(text: &str) -> Option<(u64, u64)> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    if fields.len() < 7 {
        return None;
    }
    let read_sectors: u64 = fields[2].parse().ok()?;
    let write_sectors: u64 = fields[6].parse().ok()?;
    Some((read_sectors * 512, write_sectors * 512))
}

pub(crate) fn parse_keyboards(text: &str) -> Vec<String> {
    parse_input(text, |handlers| has_token(handlers, "kbd"))
}

pub(crate) fn parse_gamepads(text: &str) -> Vec<String> {
    parse_input(text, |handlers| {
        handlers.split_whitespace().any(|tok| {
            tok.starts_with("js")
                && tok.len() > 2
                && tok.as_bytes().get(2).is_some_and(|b| b.is_ascii_digit())
        })
    })
}

fn parse_input(text: &str, want: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut name = String::new();
    let mut handlers = String::new();
    let mut skip = false;
    let flush =
        |name: &mut String, handlers: &mut String, skip: &mut bool, out: &mut Vec<String>| {
            if !*skip && !name.is_empty() && !handlers.is_empty() && want(handlers) {
                out.push(std::mem::take(name));
            } else {
                name.clear();
            }
            handlers.clear();
            *skip = false;
        };
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush(&mut name, &mut handlers, &mut skip, &mut out);
            continue;
        }
        if let Some(rest) = line.strip_prefix("N: Name=") {
            name = rest.trim_matches('"').to_string();
        } else if let Some(rest) = line.strip_prefix("H: Handlers=") {
            handlers = rest.to_string();
        } else if let Some(rest) = line.strip_prefix("B: EV=") {
            let val = u64::from_str_radix(rest.trim(), 16).unwrap_or(0);
            if u64::from_str_radix(rest.trim(), 16).is_err() || val & (1 << 20) == 0 {
                skip = true;
            }
        } else if let Some(rest) = line.strip_prefix("B: KEY=") {
            let bits = rest.trim();
            let last = bits.rsplit(' ').next().unwrap_or(bits);
            match u64::from_str_radix(last, 16) {
                Ok(val) if val & (1 << 30) != 0 => {}
                _ => skip = true,
            }
        }
    }
    flush(&mut name, &mut handlers, &mut skip, &mut out);
    out
}

fn has_token(list: &str, token: &str) -> bool {
    list.split_whitespace().any(|tok| tok == token)
}

pub(crate) fn parse_proc_stat(text: &str) -> Option<ProcStat> {
    let text = text.trim();
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    if close < open + 1 || close + 2 >= text.len() {
        return None;
    }
    let pid: i32 = text[..open].trim().parse().ok()?;
    let rest: Vec<&str> = text[close + 2..].split_whitespace().collect();
    if rest.len() < 18 {
        return None;
    }
    let flags = rest[6].parse().ok()?;
    let utime: u64 = rest[11].parse().ok()?;
    let stime: u64 = rest[12].parse().ok()?;
    let threads = rest[17].parse().ok()?;
    Some(ProcStat {
        pid,
        name: text[open + 1..close].to_string(),
        flags,
        cpu: utime + stime,
        threads,
    })
}

pub(crate) fn parse_edid(data: &[u8]) -> (String, i32, i32) {
    if data.len() < 128 || data[0] != 0x00 || data[1] != 0xFF {
        return (String::new(), 0, 0);
    }
    let width_mm = data[21] as i32 * 10;
    let height_mm = data[22] as i32 * 10;
    let mut name = String::new();
    for off in [54, 72, 90, 108] {
        if off + 18 > data.len() {
            break;
        }
        if data[off] != 0 || data[off + 1] != 0 || data[off + 3] != 0xFC {
            continue;
        }
        let raw = String::from_utf8_lossy(&data[off + 5..off + 18]);
        let raw = raw.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0'));
        if !raw.is_empty() {
            name = raw.to_string();
            break;
        }
    }
    (name, width_mm, height_mm)
}

pub(crate) fn parse_boot_order(data: &[u8]) -> Option<u16> {
    if data.len() < 6 {
        return None;
    }
    Some(u16::from_le_bytes([data[4], data[5]]))
}

pub(crate) fn parse_boot_name(data: &[u8]) -> String {
    if data.len() < 12 || data.len() < 4 + 8 {
        return String::new();
    }
    let body = &data[4..];
    if body.len() < 8 {
        return String::new();
    }
    let mut desc = &body[6..];
    let mut chars = Vec::new();
    while desc.len() >= 2 {
        let u = u16::from_le_bytes([desc[0], desc[1]]);
        desc = &desc[2..];
        if u == 0 {
            break;
        }
        chars.push(u);
    }
    chars
        .into_iter()
        .map(|c| char::from_u32(c as u32).unwrap_or('\u{FFFD}'))
        .collect()
}

pub(crate) fn parse_secure_boot(data: &[u8]) -> Option<bool> {
    if data.len() < 5 {
        return None;
    }
    Some(data[4] == 1)
}

pub(crate) fn color_fg_bg(value: &str) -> String {
    let Some((fg, bg)) = value.split_once(';') else {
        return String::new();
    };
    let Ok(fg_n) = fg.trim().parse::<i32>() else {
        return String::new();
    };
    let Ok(bg_n) = bg.trim().parse::<i32>() else {
        return String::new();
    };
    format!("fg {} / bg {}", ansi_color(fg_n), ansi_color(bg_n))
}

fn ansi_color(n: i32) -> String {
    const COLORS: [&str; 16] = [
        "#000000", "#cd0000", "#00cd00", "#cdcd00", "#0000ee", "#cd00cd", "#00cdcd", "#e5e5e5",
        "#7f7f7f", "#ff0000", "#00ff00", "#ffff00", "#5c5cff", "#ff00ff", "#00ffff", "#ffffff",
    ];
    if n < 0 || n as usize >= COLORS.len() {
        return n.to_string();
    }
    COLORS[n as usize].to_string()
}

pub(crate) fn clean_uri(value: &str) -> String {
    let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
    let value = value.strip_prefix("file://").unwrap_or(value);
    value.trim().to_string()
}

pub(crate) fn parse_dmidecode_memory(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut size = String::new();
    let mut kind = String::new();
    let mut speed = String::new();
    let mut vendor = String::new();
    let mut locator = String::new();
    let flush = |size: &mut String,
                 kind: &mut String,
                 speed: &mut String,
                 vendor: &mut String,
                 locator: &mut String,
                 out: &mut Vec<String>| {
        if size.is_empty()
            || size.eq_ignore_ascii_case("no module installed")
            || size.eq_ignore_ascii_case("not installed")
        {
            size.clear();
            kind.clear();
            speed.clear();
            vendor.clear();
            locator.clear();
            return;
        }
        let mut parts = vec![size.clone()];
        let mut mem = kind.trim().to_string();
        if !speed.is_empty() && !speed.eq_ignore_ascii_case("unknown") {
            if mem.is_empty() {
                mem = speed.trim().to_string();
            } else {
                mem = format!("{mem} {}", speed.trim());
            }
        }
        if !mem.is_empty() {
            parts.push(mem);
        }
        if !locator.is_empty() {
            parts.push(locator.clone());
        }
        if !vendor.is_empty() && !vendor.eq_ignore_ascii_case("unknown") {
            parts.push(format!("({vendor})"));
        }
        out.push(parts.join(" "));
        size.clear();
        kind.clear();
        speed.clear();
        vendor.clear();
        locator.clear();
    };
    for line in text.split('\n') {
        let trim = line.trim();
        if trim.is_empty() || trim.starts_with("Handle ") {
            flush(
                &mut size,
                &mut kind,
                &mut speed,
                &mut vendor,
                &mut locator,
                &mut out,
            );
            continue;
        }
        let Some((key, val)) = trim.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "Size" => size = val.to_string(),
            "Type" => kind = val.to_string(),
            "Speed" => {
                if speed.is_empty() {
                    speed = val.to_string();
                }
            }
            "Configured Memory Speed" => speed = val.to_string(),
            "Manufacturer" => vendor = val.to_string(),
            "Locator" => locator = val.to_string(),
            _ => {}
        }
    }
    flush(
        &mut size,
        &mut kind,
        &mut speed,
        &mut vendor,
        &mut locator,
        &mut out,
    );
    out
}

pub(crate) fn systemd_version(text: &str) -> String {
    let line = first_line(text);
    let Some(rest) = line.strip_prefix("systemd ") else {
        return String::new();
    };
    rest.split(' ').next().unwrap_or("").to_string()
}

pub(crate) fn parse_libc(getconf: &str, ldd: &str) -> String {
    let getconf = first_line(getconf);
    if getconf.to_lowercase().starts_with("glibc") {
        return getconf;
    }
    let line = first_line(ldd);
    if line.is_empty() {
        return getconf;
    }
    if line.to_lowercase().contains("musl") {
        return "musl".to_string();
    }
    if let Some(i) = line.rfind(' ') {
        let tail = line[i + 1..].trim();
        let dotted = tail.trim_matches('.');
        if dotted.parse::<i32>().is_ok() || tail.contains('.') {
            let lower = line.to_lowercase();
            if lower.contains("glibc") || lower.contains("gnu") {
                return format!("glibc {tail}");
            }
        }
    }
    line
}

pub(crate) fn brightness_percent(current: &str, max: &str, name: &str) -> String {
    let Ok(cur) = current.trim().parse::<f64>() else {
        return String::new();
    };
    let Ok(total) = max.trim().parse::<f64>() else {
        return String::new();
    };
    if total <= 0.0 {
        return String::new();
    }
    let mut pct = cur * 100.0 / total;
    if pct < 0.0 {
        pct = 0.0;
    }
    if pct > 100.0 {
        pct = 100.0;
    }
    if name.is_empty() {
        format!("{pct:.0}%")
    } else {
        format!("{pct:.0}% [{name}]")
    }
}
