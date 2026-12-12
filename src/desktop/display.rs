pub(crate) fn resolution(os_name: &str, machine: &str, refresh: bool) -> String {
    let resolution = match os_name {
        super::MACOS | super::MACOSX | super::DARWIN => resolution_mac(),
        super::IPHONE => resolution_ios(machine),
        super::WINDOWS => resolution_windows(refresh),
        super::HAIKU => resolution_haiku(),
        _ => resolution_x11(refresh),
    };
    let resolution = resolution.trim_end_matches(',').trim().to_string();
    if !resolution.contains('x') {
        String::new()
    } else {
        resolution
    }
}

fn resolution_mac() -> String {
    let Ok(out) = crate::util::command_output("system_profiler", &["SPDisplaysDataType", "-xml"])
    else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&out);
    let Ok(tmp) = crate::util::write_temp("tintfetch-displays-", &text) else {
        return String::new();
    };
    let path = tmp.to_string_lossy().to_string();
    let mut res_list = Vec::new();
    for gpu in 0..999 {
        let key = format!("0:_items:{gpu}");
        if !plist_buddy_exists(&path, &key) {
            break;
        }
        for display in 0..999 {
            let base = format!("{key}:spdisplays_ndrvs:{display}");
            let mut r_out = run_plist_buddy(&path, &format!("{base}:_spdisplays_resolution"));
            if r_out.is_empty() {
                break;
            }
            r_out = strip_decimal(&r_out);
            let p_out = run_plist_buddy(&path, &format!("{base}:_spdisplays_pixels"));
            if !p_out.is_empty() {
                let scale = calc_scale(&r_out, &p_out);
                if scale > 1 {
                    r_out.push_str(&format!(" @ {scale}x"));
                }
            }
            r_out = r_out.replace(" x ", "x");
            res_list.push(r_out);
        }
    }
    let _ = std::fs::remove_file(&tmp);
    res_list.join(", ")
}

fn plist_buddy_exists(plist: &str, key: &str) -> bool {
    crate::util::command_output("PlistBuddy", &["-c", &format!("print {key}"), plist]).is_ok()
}

fn run_plist_buddy(plist: &str, key: &str) -> String {
    crate::util::command_output("PlistBuddy", &["-c", &format!("print {key}"), plist])
        .map(|b| String::from_utf8_lossy(&b).trim().to_string())
        .unwrap_or_default()
}

fn strip_decimal(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            continue;
        }
        let ch = s[i..].chars().next().unwrap_or('\0');
        if ch == '\0' {
            break;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn calc_scale(res: &str, px: &str) -> i32 {
    let r_parts: Vec<&str> = res.split_whitespace().collect();
    let p_parts: Vec<&str> = px.split_whitespace().collect();
    if r_parts.is_empty() || p_parts.is_empty() {
        return 1;
    }
    let sx: i32 = r_parts[0].parse().unwrap_or(0);
    let pxv: i32 = p_parts[0].parse().unwrap_or(0);
    if sx == 0 {
        1
    } else {
        pxv / sx
    }
}

fn resolution_ios(machine: &str) -> String {
    match machine {
        "iPhone14,7" => "1170x2532".into(),
        "iPhone15,3" => "1290x2796".into(),
        _ => String::new(),
    }
}

fn resolution_haiku() -> String {
    let Ok(out) = crate::util::command_output("screenmode", &[]) else {
        return String::new();
    };
    haiku_size(&String::from_utf8_lossy(&out))
}

fn haiku_size(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let wstart = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'x' {
                let wend = i;
                i += 1;
                let hstart = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > hstart {
                    if let Some(rel) = text[i..].find("@ ") {
                        let after = &text[i + rel + 2..];
                        let b = after.as_bytes();
                        if !b.is_empty() && (b[0].is_ascii_digit() || b[0] == b'.') {
                            return format!("{}x{}", &text[wstart..wend], &text[hstart..i]);
                        }
                    }
                }
                continue;
            }
        } else {
            i += 1;
        }
    }
    String::new()
}

fn resolution_x11(refresh: bool) -> String {
    let display = crate::util::env("DISPLAY");
    let wayland = crate::util::env("WAYLAND_DISPLAY");
    if crate::util::command_exists("xrandr") && !display.is_empty() && wayland.is_empty() {
        let Ok(out) = crate::util::command_output("xrandr", &["--nograb", "--current"]) else {
            return String::new();
        };
        let text = String::from_utf8_lossy(&out);
        if refresh {
            let list = xrandr_refresh(&text);
            if !list.is_empty() {
                return list.join(", ");
            }
        }
        return xrandr_positions(&text).join(", ");
    }
    if crate::util::command_exists("xdpyinfo") && !display.is_empty() {
        if let Ok(out) = crate::util::command_output("xdpyinfo", &[]) {
            let text = String::from_utf8_lossy(&out);
            if let Some(dim) = xdpy_dimensions(&text) {
                return dim;
            }
        }
    }
    if let Some(files) = super::sorted_names("/sys/class/drm") {
        let mut list = Vec::new();
        for name in files {
            let mode = crate::util::read_to_string(&format!("/sys/class/drm/{name}/modes"));
            if mode.is_empty() && !crate::util::file_exists(&format!("/sys/class/drm/{name}/modes"))
            {
                continue;
            }
            let line = mode.split('\n').next().unwrap_or("").trim();
            if !line.is_empty() {
                list.push(line.to_string());
            }
        }
        let joined = list.join(", ");
        if !joined.is_empty() {
            return joined;
        }
    }
    resolution_from_fb()
}

fn xrandr_refresh(text: &str) -> Vec<String> {
    let mut list = Vec::new();
    for line in text.split('\n') {
        if let Some((w, h, hz)) = parse_mode_star(line.trim_start()) {
            let hz = hz.strip_suffix(".00").unwrap_or(&hz);
            list.push(format!("{w}x{h} @ {hz}Hz"));
        }
    }
    list
}

fn parse_mode_star(line: &str) -> Option<(String, String, String)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= bytes.len() || bytes[i] != b'x' {
        return None;
    }
    let w = line[..i].to_string();
    i += 1;
    let hstart = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == hstart {
        return None;
    }
    let h = line[hstart..i].to_string();
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let rstart = i;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        i += 1;
    }
    if i == rstart || i >= bytes.len() || bytes[i] != b'*' {
        return None;
    }
    Some((w, h, line[rstart..i].to_string()))
}

fn xrandr_positions(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut list = Vec::new();
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'x' {
                let wend = i;
                i += 1;
                let hstart = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i > hstart && i < bytes.len() && bytes[i] == b'+' {
                    list.push(format!("{}x{}", &text[start..wend], &text[hstart..i]));
                    i += 1;
                    continue;
                }
                continue;
            }
        }
        i += 1;
    }
    list
}

fn xdpy_dimensions(text: &str) -> Option<String> {
    let idx = text.find("dimensions:")?;
    let rest = &text[idx + "dimensions:".len()..];
    if rest
        .chars()
        .next()
        .map(|c| !c.is_whitespace())
        .unwrap_or(true)
    {
        return None;
    }
    let rest = rest.trim_start();
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || i >= bytes.len() || bytes[i] != b'x' {
        return None;
    }
    let wend = i;
    i += 1;
    let hstart = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == hstart {
        return None;
    }
    Some(format!("{}x{}", &rest[..wend], &rest[hstart..i]))
}

fn resolution_from_fb() -> String {
    let data = crate::util::read_to_string("/sys/class/graphics/fb0/virtual_size");
    if data.is_empty() && !crate::util::file_exists("/sys/class/graphics/fb0/virtual_size") {
        return String::new();
    }
    let s = data.trim().replace(',', "x");
    if !s.contains('x') || s == "0x0" {
        String::new()
    } else {
        s
    }
}

#[cfg(not(windows))]
fn resolution_windows(_refresh: bool) -> String {
    String::new()
}

#[cfg(windows)]
fn resolution_windows(refresh: bool) -> String {
    let lines = query_displays(refresh);
    if !lines.is_empty() {
        return lines;
    }
    let cx = unsafe { crate::util::win_call("user32.dll", "GetSystemMetrics", &[0]) };
    let cy = unsafe { crate::util::win_call("user32.dll", "GetSystemMetrics", &[1]) };
    if cx == 0 || cy == 0 {
        return String::new();
    }
    format_win_display(&WinDisplay {
        name: String::new(),
        w: cx as i32,
        h: cy as i32,
        hz: 0.0,
        dpi: 0,
        wmm: 0,
        hmm: 0,
        kind: String::new(),
        primary: false,
        show_hz: refresh,
    })
}

#[cfg(windows)]
fn query_displays(refresh: bool) -> String {
    let mut path_count: u32 = 0;
    let mut mode_count: u32 = 0;
    let r = unsafe {
        crate::util::win_call(
            "user32.dll",
            "GetDisplayConfigBufferSizes",
            &[
                2,
                &mut path_count as *mut u32 as usize,
                &mut mode_count as *mut u32 as usize,
            ],
        )
    };
    if r != 0 || path_count == 0 || mode_count == 0 || path_count > 128 || mode_count > 256 {
        return String::new();
    }
    let mut paths = vec![0u8; path_count as usize * 72];
    let mut modes = vec![0u8; mode_count as usize * 64];
    let r = unsafe {
        crate::util::win_call(
            "user32.dll",
            "QueryDisplayConfig",
            &[
                2,
                &mut path_count as *mut u32 as usize,
                paths.as_mut_ptr() as usize,
                &mut mode_count as *mut u32 as usize,
                modes.as_mut_ptr() as usize,
                0,
            ],
        )
    };
    if r != 0 {
        return String::new();
    }
    let sys_dpi = system_dpi();
    let mut lines = Vec::new();
    let path_count = path_count as usize;
    let mode_count = mode_count as usize;
    if path_count * 72 > paths.len() || mode_count * 64 > modes.len() {
        return String::new();
    }
    for i in 0..path_count {
        let path = &paths[i * 72..(i + 1) * 72];
        let mut idx = read_u32(path, 12);
        if idx == 0xFFFF_FFFF || idx as usize >= mode_count {
            idx &= 0xFFFF;
        }
        if idx as usize >= mode_count {
            continue;
        }
        let mode = &modes[idx as usize * 64..idx as usize * 64 + 64];
        if read_u32(mode, 0) != 1 {
            continue;
        }
        let mut w = read_u32(mode, 16) as i32;
        let mut h = read_u32(mode, 20) as i32;
        let x = read_u32(mode, 28) as i32;
        let y = read_u32(mode, 32) as i32;
        let rot = read_u32(path, 40);
        if rot == 2 || rot == 4 {
            std::mem::swap(&mut w, &mut h);
        }
        let den = read_u32(path, 52);
        let hz = if den != 0 {
            read_u32(path, 48) as f64 / den as f64
        } else {
            0.0
        };
        let tech = read_u32(path, 36);
        let (name, wmm, hmm) = target_display(path);
        let mut dpi = monitor_dpi(x, y);
        if dpi == 0 {
            dpi = sys_dpi;
        }
        let line = format_win_display(&WinDisplay {
            name,
            w,
            h,
            hz,
            dpi,
            wmm,
            hmm,
            kind: display_kind(tech),
            primary: x == 0 && y == 0,
            show_hz: refresh,
        });
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines.join("\n")
}

#[cfg(windows)]
fn display_kind(tech: u32) -> String {
    match tech {
        0xFFFF_FFFF => String::new(),
        0x8000_0000 | 11 | 13 => "Built-in".into(),
        _ => "External".into(),
    }
}

#[cfg(windows)]
fn target_display(path: &[u8]) -> (String, i32, i32) {
    let mut buf = vec![0u8; 420];
    buf[0..4].copy_from_slice(&2u32.to_le_bytes());
    buf[4..8].copy_from_slice(&420u32.to_le_bytes());
    buf[8..16].copy_from_slice(&path[20..28]);
    buf[16..20].copy_from_slice(&path[28..32]);
    let r = unsafe {
        crate::util::win_call(
            "user32.dll",
            "DisplayConfigGetDeviceInfo",
            &[buf.as_mut_ptr() as usize],
        )
    };
    if r != 0 {
        return (String::new(), 0, 0);
    }
    let friendly = utf16_bytes_to_string(&buf[36..164]);
    let device_path = utf16_bytes_to_string(&buf[164..420]);
    let mut name = String::new();
    let mut wmm = 0;
    let mut hmm = 0;
    if let Some(key) = edid_key_nonempty(&device_path) {
        if let Some(edid) = crate::util::reg_bytes(crate::util::HKLM, &key, "EDID") {
            let (n, w, h) = edid_name_size(&edid);
            name = n;
            wmm = w;
            hmm = h;
        }
    }
    if name.is_empty() && !friendly.contains('\\') && !friendly.contains('#') {
        name = friendly;
    }
    (name, wmm, hmm)
}

#[cfg(windows)]
fn edid_key_nonempty(path: &str) -> Option<String> {
    let key = edid_key_from_device_path(path);
    if key.is_empty() {
        None
    } else {
        Some(key)
    }
}

#[cfg(windows)]
fn monitor_dpi(x: i32, y: i32) -> i32 {
    if std::mem::size_of::<usize>() != 8 {
        return 0;
    }
    let point = u64::from(x as u32) | (u64::from(y as u32) << 32);
    let h =
        unsafe { crate::util::win_call("user32.dll", "MonitorFromPoint", &[point as usize, 0]) };
    if h == 0 {
        return 0;
    }
    let mut dx: u32 = 0;
    let mut dy: u32 = 0;
    let r = unsafe {
        crate::util::win_call(
            "shcore.dll",
            "GetDpiForMonitor",
            &[
                h,
                0,
                &mut dx as *mut u32 as usize,
                &mut dy as *mut u32 as usize,
            ],
        )
    };
    if r != 0 {
        0
    } else {
        dx as i32
    }
}

#[cfg(windows)]
fn system_dpi() -> i32 {
    let dc = unsafe { crate::util::win_call("user32.dll", "GetDC", &[0]) };
    if dc == 0 {
        return 96;
    }
    let dpi = unsafe { crate::util::win_call("gdi32.dll", "GetDeviceCaps", &[dc, 88]) };
    unsafe {
        crate::util::win_call("user32.dll", "ReleaseDC", &[0, dc]);
    }
    if dpi == 0 {
        96
    } else {
        dpi as i32
    }
}

#[cfg(windows)]
fn utf16_bytes_to_string(b: &[u8]) -> String {
    if b.len() < 2 {
        return String::new();
    }
    let mut units = Vec::new();
    let mut i = 0;
    while i + 1 < b.len() {
        let c = u16::from_le_bytes([b[i], b[i + 1]]);
        if c == 0 {
            break;
        }
        units.push(c);
        i += 2;
    }
    String::from_utf16_lossy(&units).trim().to_string()
}

#[cfg(windows)]
fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

struct WinDisplay {
    name: String,
    w: i32,
    h: i32,
    hz: f64,
    dpi: i32,
    wmm: i32,
    hmm: i32,
    kind: String,
    primary: bool,
    show_hz: bool,
}

fn format_win_display(d: &WinDisplay) -> String {
    if d.w <= 0 || d.h <= 0 {
        return String::new();
    }
    let mut text = format!("{}x{}", d.w, d.h);
    let scale = display_scale(d.dpi);
    if !scale.is_empty() {
        text.push_str(" @ ");
        text.push_str(&scale);
        text.push('x');
    }
    let inches = diagonal_inches(d.wmm, d.hmm);
    if inches > 0 {
        text.push_str(&format!(" in {inches}\""));
    }
    if d.show_hz && d.hz > 0.0 {
        if (d.hz - d.hz.round()).abs() < 0.05 {
            text.push_str(&format!(", {:.0} Hz", d.hz));
        } else {
            text.push_str(&format!(", {:.2} Hz", d.hz));
        }
    }
    if !d.kind.is_empty() {
        text.push_str(" [");
        text.push_str(&d.kind);
        text.push(']');
    }
    if d.primary {
        text.push_str(" *");
    }
    let name = d.name.trim();
    if !name.is_empty() {
        text = format!("{name}: {text}");
    }
    text
}

fn display_scale(dpi: i32) -> String {
    if dpi <= 0 || dpi == 96 {
        return String::new();
    }
    let v = ((dpi as f64) / 96.0 * 100.0).round() / 100.0;
    format_trim_float(v)
}

fn diagonal_inches(wmm: i32, hmm: i32) -> i32 {
    if wmm <= 0 || hmm <= 0 {
        return 0;
    }
    (f64::hypot(wmm as f64, hmm as f64) / 25.4).round() as i32
}

pub(crate) fn format_trim_float(n: f64) -> String {
    if n.is_finite() && (n - n.round()).abs() < 1e-9 && n.abs() < 1e15 {
        return format!("{}", n.round() as i64);
    }
    let mut s = format!("{n:.10}");
    if let Some(dot) = s.find('.') {
        while s.len() > dot + 1 && s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    s
}

pub(crate) fn edid_name_size(edid: &[u8]) -> (String, i32, i32) {
    if edid.len() < 128 || edid[0] != 0x00 || edid[1] != 0xFF {
        return (String::new(), 0, 0);
    }
    let wmm = edid[21] as i32 * 10;
    let hmm = edid[22] as i32 * 10;
    let mut name = String::new();
    for i in 0..4 {
        let off = 54 + i * 18;
        if off + 18 > edid.len() {
            break;
        }
        if edid[off] == 0 && edid[off + 1] == 0 && edid[off + 2] == 0 && edid[off + 3] == 0xFC {
            let raw = String::from_utf8_lossy(&edid[off + 5..off + 18]);
            let raw = raw.trim_matches(|c| c == ' ' || c == '\0' || c == '\n');
            if !raw.is_empty() {
                name = raw.to_string();
            }
            break;
        }
    }
    (name, wmm, hmm)
}

pub(crate) fn edid_key_from_device_path(path: &str) -> String {
    let mut path = path.to_string();
    if let Some(rest) = path.strip_prefix(r"\\?\") {
        path = rest.to_string();
    }
    if let Some(rest) = path.strip_prefix("//?/") {
        path = rest.to_string();
    }
    if let Some(i) = path.find('{') {
        path.truncate(i);
    }
    path = path.trim_end_matches(['#', '\\']).replace('#', r"\");
    path = path.trim_matches('\\').to_string();
    if path.is_empty() {
        return String::new();
    }
    format!("SYSTEM\\CurrentControlSet\\Enum\\{path}\\Device Parameters")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_win_display_case() {
        let got = format_win_display(&WinDisplay {
            name: "DELL P2425D".into(),
            w: 2560,
            h: 1440,
            hz: 60.0,
            dpi: 120,
            wmm: 531,
            hmm: 299,
            kind: "External".into(),
            primary: false,
            show_hz: true,
        });
        let want = "DELL P2425D: 2560x1440 @ 1.25x in 24\", 60 Hz [External]";
        assert_eq!(got, want);
        let primary = format_win_display(&WinDisplay {
            name: "DELL P2425D".into(),
            w: 2560,
            h: 1440,
            hz: 60.0,
            dpi: 120,
            wmm: 531,
            hmm: 299,
            kind: "External".into(),
            primary: true,
            show_hz: true,
        });
        assert_eq!(primary, format!("{want} *"));
    }

    #[test]
    fn edid_key_case() {
        let got = edid_key_from_device_path(
            r"\\?\DISPLAY#DELA0B8#5&1&0&UID256#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}",
        );
        let want = r"SYSTEM\CurrentControlSet\Enum\DISPLAY\DELA0B8\5&1&0&UID256\Device Parameters";
        assert_eq!(got, want);
    }

    #[test]
    fn edid_name_case() {
        let mut edid = vec![0u8; 128];
        edid[0] = 0x00;
        edid[1] = 0xFF;
        edid[21] = 53;
        edid[22] = 30;
        edid[54] = 0;
        edid[55] = 0;
        edid[56] = 0;
        edid[57] = 0xFC;
        let name_bytes = b"DELL P2425D\n ";
        edid[59..59 + name_bytes.len()].copy_from_slice(name_bytes);
        let (name, wmm, hmm) = edid_name_size(&edid);
        assert_eq!(name, "DELL P2425D");
        assert_eq!(wmm, 530);
        assert_eq!(hmm, 300);
    }
}
