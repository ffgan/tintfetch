use std::collections::HashMap;

pub(crate) fn format_windows_wm_theme(
    theme_path: &str,
    color: u32,
    has_color: bool,
    color_is_bgr: bool,
    system: u32,
    apps: u32,
    has_mode: bool,
) -> String {
    let mut b = String::new();
    let base = theme_file_base(theme_path);
    if !base.is_empty() {
        b.push_str(&base);
    }
    if has_color {
        if !b.is_empty() {
            b.push_str(" - ");
        }
        let mut rgb = color & 0xFF_FFFF;
        if color_is_bgr {
            rgb = ((color & 0xFF) << 16) | (color & 0xFF00) | ((color >> 16) & 0xFF);
        }
        if let Some(name) = accent_name(rgb) {
            b.push_str(name);
        } else {
            b.push_str(&format!("#{rgb:06X}"));
        }
    }
    if has_mode {
        let paren = !b.is_empty();
        if paren {
            b.push_str(" (");
        }
        let light = |v: u32| if v != 0 { "Light" } else { "Dark" };
        b.push_str("System: ");
        b.push_str(light(system));
        b.push_str(", Apps: ");
        b.push_str(light(apps));
        if paren {
            b.push(')');
        }
    }
    b
}

fn theme_file_base(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut path = path.rsplit('/').next().unwrap_or(&path).to_string();
    if let Some(i) = path.rfind('.') {
        if i > 0 {
            path.truncate(i);
        }
    }
    let path = path.trim().to_string();
    if path.is_empty() {
        return String::new();
    }
    let mut chars = path.chars();
    match chars.next() {
        Some(r) if r == char::REPLACEMENT_CHARACTER => path,
        Some(r) => {
            let mut out = r.to_uppercase().collect::<String>();
            out.push_str(chars.as_str());
            out
        }
        None => path,
    }
}

fn accent_name(rgb: u32) -> Option<&'static str> {
    Some(match rgb {
        0x696cc3 => "Yellow gold",
        0xff8c00 => "Gold",
        0xf7630c => "Orange bright",
        0xca5010 => "Orange dark",
        0xda3b01 => "Rust",
        0xef6950 => "Pale rust",
        0xd13438 => "Brick red",
        0xff4343 => "Mod red",
        0xe74856 => "Pale red",
        0xe81123 => "Red",
        0xea005e => "Rose bright",
        0xc30052 => "Rose",
        0xe3008c => "Plum light",
        0xbf0077 => "Plum",
        0xc239b3 => "Orchid light",
        0x9a0089 => "Orchid",
        0x0078d4 => "Blue",
        0x0063b1 => "Navy blue",
        0x8d8bd7 => "Purple shadow",
        0x6b69d6 => "Purple shadow dark",
        0x8764b8 => "Iris pastel",
        0x744da9 => "Iris Spring",
        0xb146c2 => "Violet red light",
        0x881798 => "Violet red",
        0x0099bc => "Cool blue bright",
        0x2d7d9a => "Cool blue",
        0x00b7c3 => "Seafoam",
        0x038387 => "Seafoam teal",
        0x00b294 => "Mint light",
        0x018574 => "Mint dark",
        0x00cc6a => "Turf green",
        0x10893e => "Sport green",
        0x7a7574 => "Gray",
        0x5d5a58 => "Gray brown",
        0x68768a => "Steel blue",
        0x515c6b => "Metal blue",
        0x567c73 => "Pale moss",
        0x486860 => "Moss",
        0x498205 => "Meadow green",
        0x107c10 => "Green",
        0x767676 => "Overcast",
        0x4c4a48 => "Storm",
        0x69797e => "Blue gray",
        0x4a5459 => "Gray dark",
        0x647c64 => "Liddy green",
        0x4c574e => "Sage",
        0x807143 => "Camouflage desert",
        0x766c59 => "Camouflage",
        0x000000 => "Black",
        0xFFFFFF => "White",
        _ => return None,
    })
}

pub(crate) fn desktop_icons(key_exists: bool, vals: &HashMap<String, u32>) -> String {
    if !key_exists {
        return "Recycle Bin".into();
    }
    let get = |id: &str, def: u32| -> u32 {
        for (k, v) in vals {
            if k.eq_ignore_ascii_case(id) {
                return *v;
            }
        }
        def
    };
    let this_pc = get("{20D04FE0-3AEA-1069-A2D8-08002B30309D}", 1);
    let users = get("{59031a47-3f72-44a7-89c5-5595fe6b30ee}", 1);
    let network = get("{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", 1);
    let recycle = get("{645FF040-5081-101B-9F08-00AA002F954E}", 0);
    let panel = get("{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", 1);
    if this_pc != 0 && users != 0 && network != 0 && recycle != 0 && panel != 0 {
        return String::new();
    }
    let mut parts = Vec::new();
    if this_pc == 0 {
        parts.push("This PC");
    }
    if users == 0 {
        parts.push("User's Files");
    }
    if network == 0 {
        parts.push("Remote Network");
    }
    if recycle == 0 {
        parts.push("Recycle Bin");
    }
    if panel == 0 {
        parts.push("Control Panel");
    }
    parts.join(", ")
}

pub(crate) fn format_windows_cursor(theme: &str, size: u32, has_size: bool) -> String {
    let theme = theme.trim();
    if theme.is_empty() {
        return String::new();
    }
    if has_size && size > 0 {
        format!("{theme} ({size}px)")
    } else {
        theme.to_string()
    }
}

pub(crate) fn parse_log_font(b: &[u8]) -> Option<(String, i32)> {
    if b.len() < 32 {
        return None;
    }
    let height = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let pt = if height < 0 { -height } else { 0 };
    let mut chars = Vec::new();
    let mut i = 28;
    while i + 1 < b.len() && chars.len() < 32 {
        let c = u16::from_le_bytes([b[i], b[i + 1]]);
        if c == 0 {
            break;
        }
        chars.push(c);
        i += 2;
    }
    let name = String::from_utf16_lossy(&chars).trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some((name, pt))
    }
}

pub(crate) fn log_font_label(b: &[u8]) -> String {
    let Some((name, pt)) = parse_log_font(b) else {
        return String::new();
    };
    if pt > 0 {
        format!("{name} ({pt}pt)")
    } else {
        name
    }
}

pub(crate) fn format_windows_fonts(fonts: &[String; 4]) -> String {
    const TYPES: [&str; 4] = ["Caption", "Menu", "Message", "Status"];
    let mut b = String::new();
    for i in 0..4 {
        if fonts[i].is_empty() {
            continue;
        }
        if b.is_empty() || fonts[i] != fonts[i - 1] {
            if !b.is_empty() {
                b.push_str("], ");
            }
            b.push_str(&fonts[i]);
            b.push_str(" [");
            b.push_str(TYPES[i]);
        } else {
            b.push_str(" / ");
            b.push_str(TYPES[i]);
        }
    }
    if b.is_empty() {
        return String::new();
    }
    b.push(']');
    b
}

#[cfg(windows)]
pub(crate) fn windows_theme() -> String {
    windows_desktop()
}

#[cfg(windows)]
fn windows_desktop() -> String {
    let build = current_build_number();
    if build.is_empty() || build_at_least(&build, 10240) {
        "Fluent".into()
    } else if build_at_least(&build, 9200) {
        "Metro".into()
    } else {
        "Aero".into()
    }
}

#[cfg(windows)]
fn current_build_number() -> String {
    const PATH: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    if let Some(text) = registry_current_version() {
        let build = reg_value_line(&text, "CurrentBuildNumber");
        if !text.trim().is_empty() {
            return build;
        }
    }
    let text = crate::util::run_command(
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        ],
    );
    reg_value_line(&text, "CurrentBuildNumber")
}

#[cfg(windows)]
fn registry_current_version() -> Option<String> {
    const PATH: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let strings = [
        "ProductName",
        "DisplayVersion",
        "CSDVersion",
        "ReleaseId",
        "CurrentBuildNumber",
        "CurrentVersion",
    ];
    let dwords = [
        "CurrentMajorVersionNumber",
        "CurrentMinorVersionNumber",
        "UBR",
    ];
    let mut b = format!("HKEY_LOCAL_MACHINE\\{PATH}\n");
    let mut wrote = false;
    for name in strings {
        if let Some(v) = crate::util::reg_string(crate::util::HKLM, PATH, name) {
            b.push_str(&format!("    {name}    REG_SZ    {v}\n"));
            wrote = true;
        }
    }
    for name in dwords {
        if let Some(v) = crate::util::reg_uint(crate::util::HKLM, PATH, name) {
            b.push_str(&format!("    {name}    REG_DWORD    0x{v:x}\n"));
            wrote = true;
        }
    }
    if wrote {
        Some(b)
    } else {
        None
    }
}

#[cfg(windows)]
fn reg_value_line(out: &str, name: &str) -> String {
    for line in out.split('\n') {
        if !line.contains(name) || !line.contains("REG_") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        for (i, field) in fields.iter().enumerate() {
            if field.starts_with("REG_") && i + 1 < fields.len() {
                return fields[i + 1..].join(" ");
            }
        }
    }
    String::new()
}

#[cfg(windows)]
fn build_at_least(build: &str, min: i32) -> bool {
    let mut n = 0i32;
    let mut seen = false;
    for c in build.trim().chars() {
        if !c.is_ascii_digit() {
            break;
        }
        seen = true;
        n = n
            .saturating_mul(10)
            .saturating_add((c as i32) - ('0' as i32));
    }
    seen && n >= min
}

#[cfg(windows)]
pub(crate) fn windows_icons() -> String {
    const KEY: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
    let ids = [
        "{20D04FE0-3AEA-1069-A2D8-08002B30309D}",
        "{59031a47-3f72-44a7-89c5-5595fe6b30ee}",
        "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}",
        "{645FF040-5081-101B-9F08-00AA002F954E}",
        "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}",
    ];
    let mut vals = HashMap::new();
    for id in ids {
        if let Some(v) = crate::util::reg_uint(crate::util::HKCU, KEY, id) {
            vals.insert(id.to_string(), v);
        }
    }
    let exists = crate::util::reg_key_exists(crate::util::HKCU, KEY)
        || crate::util::reg_key_exists(
            crate::util::HKCU,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\ClassicStartMenu",
        );
    desktop_icons(exists, &vals)
}

#[cfg(windows)]
pub(crate) fn windows_cursor() -> String {
    let Some(theme) = crate::util::reg_string(crate::util::HKCU, r"Control Panel\Cursors", "")
    else {
        return String::new();
    };
    if theme.is_empty() {
        return String::new();
    }
    match crate::util::reg_uint(
        crate::util::HKCU,
        r"Control Panel\Cursors",
        "CursorBaseSize",
    ) {
        Some(size) => format_windows_cursor(&theme, size, true),
        None => format_windows_cursor(&theme, 0, false),
    }
}

#[cfg(windows)]
pub(crate) fn windows_ui_font() -> String {
    const KEY: &str = r"Control Panel\Desktop\WindowMetrics";
    let names = ["CaptionFont", "MenuFont", "MessageFont", "StatusFont"];
    let mut fonts = [String::new(), String::new(), String::new(), String::new()];
    for (i, name) in names.iter().enumerate() {
        if let Some(b) = crate::util::reg_bytes(crate::util::HKCU, KEY, name) {
            fonts[i] = log_font_label(&b);
        }
    }
    format_windows_fonts(&fonts)
}

#[cfg(windows)]
pub(crate) fn windows_wm_theme() -> String {
    let theme = crate::util::reg_string(
        crate::util::HKCU,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes",
        "CurrentTheme",
    )
    .unwrap_or_default();
    let (color, has_color, bgr) = if let Some(color) = crate::util::reg_uint(
        crate::util::HKCU,
        r"Software\Microsoft\Windows\DWM",
        "AccentColor",
    ) {
        (color, true, true)
    } else if let Some(color) = crate::util::reg_uint(
        crate::util::HKCU,
        r"Software\Microsoft\Windows\DWM",
        "ColorizationColor",
    ) {
        (color, true, false)
    } else {
        (0, false, true)
    };
    const PERSONALIZE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let (system, sys_ok) =
        match crate::util::reg_uint(crate::util::HKCU, PERSONALIZE, "SystemUsesLightTheme") {
            Some(v) => (v, true),
            None => (1, false),
        };
    let (apps, apps_ok) =
        match crate::util::reg_uint(crate::util::HKCU, PERSONALIZE, "AppsUseLightTheme") {
            Some(v) => (v, true),
            None => (1, false),
        };
    format_windows_wm_theme(
        &theme,
        color,
        has_color,
        bgr,
        system,
        apps,
        sys_ok || apps_ok,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_wm_theme_case() {
        let got = format_windows_wm_theme(
            r"C:\Windows\resources\Themes\custom.theme",
            0x00D4_7800,
            true,
            true,
            1,
            1,
            true,
        );
        assert_eq!(got, "Custom - Blue (System: Light, Apps: Light)");
    }

    #[test]
    fn desktop_icons_case() {
        assert_eq!(desktop_icons(false, &HashMap::new()), "Recycle Bin");
        let mut vals = HashMap::new();
        vals.insert("{20D04FE0-3AEA-1069-A2D8-08002B30309D}".into(), 0);
        vals.insert("{645FF040-5081-101B-9F08-00AA002F954E}".into(), 0);
        vals.insert("{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}".into(), 0);
        assert_eq!(
            desktop_icons(true, &vals),
            "This PC, Recycle Bin, Control Panel"
        );
    }

    #[test]
    fn windows_cursor_case() {
        assert_eq!(
            format_windows_cursor("Windows Aero", 32, true),
            "Windows Aero (32px)"
        );
    }

    #[test]
    fn windows_font_case() {
        let mut raw = vec![0u8; 92];
        let height: i32 = -15;
        raw[..4].copy_from_slice(&height.to_le_bytes());
        let name: Vec<u16> = "Microsoft YaHei UI".encode_utf16().collect();
        for (i, c) in name.iter().enumerate() {
            raw[28 + i * 2..30 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        let label = log_font_label(&raw);
        let fonts = [label.clone(), label.clone(), label.clone(), label];
        assert_eq!(
            format_windows_fonts(&fonts),
            "Microsoft YaHei UI (15pt) [Caption / Menu / Message / Status]"
        );
    }
}
