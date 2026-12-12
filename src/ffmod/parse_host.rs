//! Host-command parsers from `internal/modules/parse_host.go`.

#![allow(dead_code)]

use std::collections::HashMap;

use super::format::{self, DiskRate, NetCounter};
use super::parse::parse_loadavg;

pub(crate) fn parse_dns_list(text: &str) -> Vec<String> {
    let text = text.replace([',', ';'], " ");
    let mut out = Vec::new();
    for mut field in text.split_whitespace() {
        field = field.trim_matches(|c| c == '[' || c == ']');
        if let Some(i) = field.find('%') {
            field = &field[..i];
        }
        if field.is_empty() || field.eq_ignore_ascii_case("none") {
            continue;
        }
        out.push(field.to_string());
    }
    out
}

pub(crate) fn parse_brace_loadavg(text: &str) -> Option<(f64, f64, f64)> {
    let text = text.trim().trim_matches(|c| c == '{' || c == '}');
    parse_loadavg(text)
}

pub(crate) fn parse_cp_time(text: &str) -> Option<super::parse::CpuSample> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    if fields.len() < 5 {
        return None;
    }
    let mut n = [0u64; 5];
    for i in 0..5 {
        n[i] = fields[i].parse().ok()?;
    }
    let in_use = n[0] + n[1] + n[2] + n[3];
    Some(super::parse::CpuSample {
        in_use,
        total: in_use + n[4],
    })
}

pub(crate) fn parse_netstat_ib(text: &str) -> Vec<NetCounter> {
    let mut ibytes = None;
    let mut obytes = None;
    let mut seen = HashMap::<String, bool>::new();
    let mut out = Vec::new();
    for line in text.split('\n') {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.is_empty() {
            continue;
        }
        if ibytes.is_none() {
            for (i, field) in fields.iter().enumerate() {
                match field.to_lowercase().as_str() {
                    "ibytes" => ibytes = Some(i),
                    "obytes" => obytes = Some(i),
                    _ => {}
                }
            }
            continue;
        }
        let (Some(ibytes), Some(obytes)) = (ibytes, obytes) else {
            continue;
        };
        if ibytes >= fields.len() || obytes >= fields.len() {
            continue;
        }
        let name = fields[0];
        if name == "lo" || name == "lo0" || seen.contains_key(name) {
            continue;
        }
        let Ok(rx) = fields[ibytes].parse::<u64>() else {
            continue;
        };
        let Ok(tx) = fields[obytes].parse::<u64>() else {
            continue;
        };
        seen.insert(name.to_string(), true);
        out.push(NetCounter {
            name: name.to_string(),
            rx,
            tx,
        });
    }
    out
}

pub(crate) fn parse_iostat(text: &str) -> Vec<DiskRate> {
    let rates = parse_iostat_columns(text);
    if !rates.is_empty() {
        rates
    } else {
        parse_iostat_darwin(text)
    }
}

fn parse_iostat_columns(text: &str) -> Vec<DiskRate> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut kr = -1i32;
    let mut kw = -1i32;
    let mut header = -1i32;
    for (i, line) in lines.iter().enumerate() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let mut r = -1i32;
        let mut w = -1i32;
        for (n, field) in fields.iter().enumerate() {
            match field.to_lowercase().as_str() {
                "kr/s" | "kb/s" | "kbs" => {
                    if r < 0 {
                        r = n as i32;
                    } else if w < 0 {
                        w = n as i32;
                    }
                }
                "kw/s" => w = n as i32,
                _ => {}
            }
        }
        if r >= 0 && w >= 0 {
            kr = r;
            kw = w;
            header = i as i32;
        }
    }
    if header < 0 {
        return Vec::new();
    }
    let hfields: Vec<&str> = lines[header as usize].split_whitespace().collect();
    if !hfields.is_empty() && !hfields[0].eq_ignore_ascii_case("device") {
        kr += 1;
        kw += 1;
    }
    let mut out = Vec::new();
    for line in lines.iter().skip(header as usize + 1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.is_empty() {
            if !out.is_empty() {
                break;
            }
            continue;
        }
        if fields[0].parse::<f64>().is_ok() {
            continue;
        }
        if kr < 0 || kw < 0 || kr as usize >= fields.len() || kw as usize >= fields.len() {
            continue;
        }
        let Ok(read_kb) = fields[kr as usize].parse::<f64>() else {
            continue;
        };
        let Ok(write_kb) = fields[kw as usize].parse::<f64>() else {
            continue;
        };
        out.push(DiskRate {
            name: fields[0].to_string(),
            read: read_kb * 1024.0,
            write: write_kb * 1024.0,
            combined: false,
        });
    }
    out
}

fn parse_iostat_darwin(text: &str) -> Vec<DiskRate> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut header = -1i32;
    for (i, line) in lines.iter().enumerate() {
        let fields: Vec<String> = line.split_whitespace().map(|s| s.to_lowercase()).collect();
        if fields.len() >= 3 && fields[0] == "kb/t" && fields[fields.len() - 1] == "mb/s" {
            header = i as i32;
        }
    }
    if header < 1 {
        return Vec::new();
    }
    let names: Vec<&str> = lines[header as usize - 1].split_whitespace().collect();
    if names.is_empty() {
        return Vec::new();
    }
    let mut last: Option<Vec<String>> = None;
    for line in lines.iter().skip(header as usize + 1) {
        let fields: Vec<String> = line.split_whitespace().map(|s| s.to_string()).collect();
        if fields.is_empty() {
            if last.is_some() {
                break;
            }
            continue;
        }
        if fields[0].parse::<f64>().is_err() {
            break;
        }
        last = Some(fields);
    }
    let Some(last) = last else {
        return Vec::new();
    };
    if last.len() < names.len() * 3 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let Ok(mb) = last[i * 3 + 2].parse::<f64>() else {
            continue;
        };
        out.push(DiskRate {
            name: (*name).to_string(),
            read: mb * 1024.0 * 1024.0,
            write: 0.0,
            combined: true,
        });
    }
    out
}

pub(crate) fn parse_diskutil(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for chunk in text.split("**********") {
        let mut whole = false;
        let mut virtual_disk = false;
        let mut name = String::new();
        let mut size = 0u64;
        for line in chunk.split('\n') {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            match key {
                "Whole" => whole = value.eq_ignore_ascii_case("yes"),
                "Virtual" => virtual_disk = value.eq_ignore_ascii_case("yes"),
                "Device / Media Name" => name = value.to_string(),
                "Disk Size" => {
                    if let Some(n) = bytes_in_parens(value) {
                        size = n;
                    }
                }
                _ => {}
            }
        }
        if !whole || virtual_disk || name.is_empty() {
            continue;
        }
        if size == 0 {
            out.push(name);
            continue;
        }
        out.push(format!("{name} ({})", format::format_bytes(size)));
    }
    out
}

fn bytes_in_parens(value: &str) -> Option<u64> {
    let open = value.rfind('(')?;
    let close = value.rfind("Bytes")?;
    if close < open {
        return None;
    }
    let digits = value[open + 1..close].trim().replace(',', "");
    let token = digits.split_whitespace().next()?;
    token.parse().ok()
}

pub(crate) fn parse_geom_disk(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut name = String::new();
    let mut descr = String::new();
    let mut size = 0u64;
    let flush = |name: &mut String, descr: &mut String, size: &mut u64, out: &mut Vec<String>| {
        if name.is_empty() && descr.is_empty() {
            return;
        }
        let mut title = descr.trim().to_string();
        if title.is_empty() {
            title = name.clone();
        } else if !name.is_empty() {
            title = format!("{title} {name}");
        }
        if *size > 0 {
            title = format!("{title} ({})", format::format_bytes(*size));
        }
        if !title.is_empty() {
            out.push(title);
        }
        name.clear();
        descr.clear();
        *size = 0;
    };
    for line in text.split('\n') {
        let trim = line.trim();
        if let Some(rest) = trim.strip_prefix("Geom name:") {
            flush(&mut name, &mut descr, &mut size, &mut out);
            name = rest.trim().to_string();
            continue;
        }
        if let Some(rest) = trim.strip_prefix("Mediasize:") {
            if let Some(token) = rest.split_whitespace().next() {
                if let Ok(n) = token.parse::<u64>() {
                    size = n;
                }
            }
            continue;
        }
        if let Some(rest) = trim.strip_prefix("descr:") {
            descr = rest.trim().to_string();
        }
    }
    flush(&mut name, &mut descr, &mut size, &mut out);
    out
}

pub(crate) fn parse_camcontrol(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let Some(start) = line.find('<') else {
            continue;
        };
        let Some(end) = line.find('>') else {
            continue;
        };
        if end <= start + 1 {
            continue;
        }
        let name = line[start + 1..end].trim();
        if !name.is_empty() {
            out.push(name.to_string());
        }
    }
    out
}

pub(crate) fn parse_sndstat(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let Some(open) = line.find('<') else {
            continue;
        };
        let Some(close) = line.find('>') else {
            continue;
        };
        if close <= open + 1 {
            continue;
        }
        let mut name = line[open + 1..close].trim().to_string();
        if name.is_empty() {
            continue;
        }
        if line.to_lowercase().contains("default") {
            name.push_str(" (default)");
        }
        out.push(name);
    }
    out
}

pub(crate) fn parse_ifconfig_ssid(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut iface = String::new();
    for line in text.split('\n') {
        if !line.is_empty() && !first_byte_is_space(line) {
            let name = line.split(':').next().unwrap_or("");
            iface = name.trim().to_string();
            continue;
        }
        let trim = line.trim();
        for key in ["ssid ", "nwid "] {
            if !trim.to_lowercase().starts_with(key) {
                continue;
            }
            let ssid = trim[key.len()..].trim().trim_matches('"');
            if ssid.is_empty() || ssid.eq_ignore_ascii_case("none") {
                continue;
            }
            if !iface.is_empty() {
                out.push(format!("{ssid} ({iface})"));
            } else {
                out.push(ssid.to_string());
            }
        }
    }
    out
}

fn first_byte_is_space(line: &str) -> bool {
    match line.as_bytes().first() {
        Some(&b) => char::from_u32(u32::from(b)).is_some_and(|c| c.is_whitespace()),
        None => false,
    }
}

pub(crate) fn parse_netsh_wifi(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut ssid = String::new();
    let mut signal = String::new();
    let mut state = String::new();
    let flush =
        |ssid: &mut String, signal: &mut String, state: &mut String, out: &mut Vec<String>| {
            if !state.eq_ignore_ascii_case("connected") || ssid.is_empty() {
                ssid.clear();
                signal.clear();
                state.clear();
                return;
            }
            let mut line = ssid.clone();
            if !signal.is_empty() {
                line = format!("{line} ({signal})");
            }
            out.push(line);
            ssid.clear();
            signal.clear();
            state.clear();
        };
    for line in text.split('\n') {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        match key.to_lowercase().as_str() {
            "name" => flush(&mut ssid, &mut signal, &mut state, &mut out),
            "state" => state = value.to_string(),
            "ssid" if ssid.is_empty() && !key.eq_ignore_ascii_case("bssid") => {
                ssid = value.to_string();
            }
            "signal" => signal = value.to_string(),
            _ => {}
        }
    }
    flush(&mut ssid, &mut signal, &mut state, &mut out);
    out
}

pub(crate) fn parse_ps_top(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 || fields[0].parse::<f64>().is_err() {
            continue;
        }
        let name = fields[1..].join(" ");
        match name.to_lowercase().as_str() {
            "kernel_task" | "idle" | "kernel" | "system" => continue,
            _ => {}
        }
        out.push(name);
        if out.len() == 5 {
            break;
        }
    }
    out
}

pub(crate) fn parse_ps_count(text: &str) -> (u64, u64, bool) {
    let mut n = 0u64;
    let mut threads = 0u64;
    let mut have_threads = true;
    let mut saw = false;
    for line in text.split('\n') {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.is_empty() {
            continue;
        }
        saw = true;
        n += 1;
        if fields.len() == 1 {
            have_threads = false;
            continue;
        }
        match fields[fields.len() - 1].parse::<u64>() {
            Ok(v) => threads += v,
            Err(_) => have_threads = false,
        }
    }
    if !saw {
        return (0, 0, false);
    }
    (n, threads, have_threads)
}

pub(crate) fn clean_pnp_desc(value: &str) -> String {
    let mut value = value.trim();
    if let Some(i) = value.rfind(';') {
        value = value[i + 1..].trim();
    }
    let value = value.trim();
    if value.is_empty() || value.starts_with('@') || value.contains('\\') {
        String::new()
    } else {
        value.to_string()
    }
}

pub(crate) fn looks_like_gamepad(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "gamepad",
        "controller",
        "joystick",
        "xbox",
        "dualshock",
        "dualsense",
    ]
    .iter()
    .any(|word| n.contains(word))
}

pub(crate) fn apple_chassis(model: &str) -> String {
    let m = model.to_lowercase().replace(' ', "");
    if m.contains("macbook") {
        "Laptop".to_string()
    } else if m.contains("macmini") {
        "Mini PC".to_string()
    } else if m.contains("imac") {
        "All in One".to_string()
    } else if m.contains("macpro") {
        "Tower".to_string()
    } else if m.contains("macstudio") {
        "Desktop".to_string()
    } else {
        String::new()
    }
}

pub(crate) fn parse_ioreg_platform(text: &str) -> (String, String, String) {
    let mut vendor = String::new();
    let mut model = String::new();
    let mut board = String::new();
    for line in text.split('\n') {
        let trim = line.trim();
        let Some((key, value)) = trim.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"');
        let value = decode_ioreg(value);
        match key {
            "manufacturer" => vendor = value,
            "model" if model.is_empty() => model = value,
            "board-id" => board = value,
            _ => {}
        }
    }
    (vendor, model, board)
}

fn decode_ioreg(value: &str) -> String {
    let value = value.trim().trim_matches(|c| c == '<' || c == '>');
    let value = value.trim_matches('"').trim();
    if value.is_empty() || value.contains([' ', '\t']) {
        return value.to_string();
    }
    if value.len() % 2 != 0 || value.len() < 4 {
        return value.to_string();
    }
    if !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return value.to_string();
    }
    let mut decoded = Vec::new();
    let bytes = value.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hex = &value[i..i + 2];
        let Ok(n) = u8::from_str_radix(hex, 16) else {
            break;
        };
        if n == 0 {
            break;
        }
        if !(32..=126).contains(&n) {
            return value.trim().trim_matches('"').to_string();
        }
        decoded.push(n);
        i += 2;
    }
    if decoded.is_empty() {
        value.to_string()
    } else {
        String::from_utf8_lossy(&decoded).into_owned()
    }
}

pub(crate) struct ProfileDevice {
    pub(crate) name: String,
    pub(crate) props: HashMap<String, String>,
}

pub(crate) fn parse_profile_devices(text: &str) -> Vec<ProfileDevice> {
    let mut out = Vec::new();
    let mut cur: Option<usize> = None;
    for line in text.split('\n') {
        let trim = line.trim();
        if trim.is_empty() {
            continue;
        }
        let Some((key, value)) = trim.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if value.is_empty() {
            out.push(ProfileDevice {
                name: key.to_string(),
                props: HashMap::new(),
            });
            cur = Some(out.len() - 1);
            continue;
        }
        if let Some(idx) = cur {
            out[idx].props.insert(key.to_string(), value.to_string());
        }
    }
    out
}

pub(crate) fn format_memory_profile(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for dev in parse_profile_devices(text) {
        let Some(size) = dev.props.get("Size") else {
            continue;
        };
        if size.is_empty() || size.eq_ignore_ascii_case("empty") {
            continue;
        }
        let mut kind = dev.props.get("Type").cloned().unwrap_or_default();
        if let Some(speed) = dev.props.get("Speed") {
            let speed = speed.trim().trim_end_matches("MHz");
            let speed = speed.trim().trim_end_matches("MT/s");
            let speed = speed.trim();
            if let Some(token) = speed.split_whitespace().next() {
                if let Ok(digits) = token.parse::<i32>() {
                    if !kind.is_empty() {
                        kind = format!("{kind}-{digits}");
                    } else {
                        kind = format!("{digits} MT/s");
                    }
                }
            }
        }
        let mut line = size.clone();
        if !kind.is_empty() {
            line = format!("{line} {kind}");
        }
        if let Some(vendor) = dev.props.get("Manufacturer") {
            if !vendor.is_empty() && !vendor.eq_ignore_ascii_case("unknown") {
                line = format!("{line} ({vendor})");
            }
        }
        out.push(line);
    }
    out
}

pub(crate) fn format_display_profile(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for dev in parse_profile_devices(text) {
        let Some(res) = dev.props.get("Resolution") else {
            continue;
        };
        if res.is_empty() {
            continue;
        }
        let res = res.trim().trim_end_matches("Retina").trim();
        out.push(format!("{} {res}", dev.name).trim().to_string());
    }
    out
}

pub(crate) fn format_audio_profile(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut defaults = Vec::new();
    for dev in parse_profile_devices(text) {
        if dev.name == "Audio" || dev.name == "Devices" {
            continue;
        }
        if !dev.props.contains_key("Manufacturer") && dev.props.is_empty() {
            continue;
        }
        if dev
            .props
            .get("Default Output Device")
            .is_some_and(|v| v.eq_ignore_ascii_case("yes"))
        {
            defaults.push(dev.name);
            continue;
        }
        if !dev.props.is_empty() {
            all.push(dev.name);
        }
    }
    if !defaults.is_empty() {
        defaults
    } else {
        all
    }
}

pub(crate) fn format_bluetooth_profile(text: &str) -> String {
    let mut chip = String::new();
    let mut addr = String::new();
    for dev in parse_profile_devices(text) {
        if let Some(value) = dev.props.get("Chipset") {
            if !value.is_empty() {
                chip = value.clone();
            }
        }
        if addr.is_empty() {
            if let Some(value) = dev.props.get("Address") {
                if !value.is_empty() {
                    addr = value.clone();
                }
            }
        }
    }
    if !chip.is_empty() && !addr.is_empty() {
        format!("{chip} ({addr})")
    } else if !chip.is_empty() {
        chip
    } else {
        addr
    }
}

pub(crate) fn format_camera_profile(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for dev in parse_profile_devices(text) {
        if dev.name == "Camera" || dev.name == "Cameras" || dev.props.is_empty() {
            continue;
        }
        out.push(dev.name);
    }
    out
}

pub(crate) fn usb_product_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for dev in parse_profile_devices(text) {
        if matches!(
            dev.name.as_str(),
            "USB" | "USB 3.1 Bus" | "USB 3.0 Bus" | "USB 2.0 Bus"
        ) || dev.name.contains("Bus")
            || dev.name.contains("Hub")
            || dev.props.is_empty()
        {
            continue;
        }
        out.push(dev.name);
    }
    out
}

pub(crate) fn parse_airport_ssid(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() || text.to_lowercase().contains("not associated") {
        return String::new();
    }
    if let Some((_, value)) = text.split_once(':') {
        value.trim().to_string()
    } else {
        text.to_string()
    }
}

pub(crate) fn cache_from_sysctl(mut ncpu: i32, l1d: u64, l1i: u64, l2: u64, l3: u64) -> String {
    if ncpu < 1 {
        ncpu = 1;
    }
    let mut items = Vec::new();
    if l1d > 0 {
        items = format::add_cache(items, 1, l1d, "D");
        if let Some(last) = items.last_mut() {
            last.num = ncpu;
        }
    }
    if l1i > 0 {
        items = format::add_cache(items, 1, l1i, "I");
        if let Some(last) = items.last_mut() {
            last.num = ncpu;
        }
    }
    let add_level = |items: &mut Vec<format::CacheCount>, level: i32, size: u64| {
        if size == 0 {
            return;
        }
        *items = format::add_cache(std::mem::take(items), level, size, "U");
        if size < 1024 * 1024 {
            if let Some(last) = items.last_mut() {
                last.num = ncpu;
            }
        }
    };
    add_level(&mut items, 2, l2);
    add_level(&mut items, 3, l3);
    format::summarize_cache(items)
}
