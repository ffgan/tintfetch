use serde_json::Value;

struct ResolvedFont {
    face: String,
    size: f64,
    has_size: bool,
    face_pri: i32,
    size_pri: i32,
}

impl Default for ResolvedFont {
    fn default() -> Self {
        Self {
            face: String::new(),
            size: 0.0,
            has_size: false,
            face_pri: 0,
            size_pri: 0,
        }
    }
}

pub(crate) fn format_term_font(name: &str, size: &str, unit: &str) -> String {
    let name = name.trim();
    let size = size.trim();
    if name.is_empty() {
        return String::new();
    }
    if size.is_empty() {
        return name.to_string();
    }
    let unit = if unit.is_empty() { "pt" } else { unit };
    format!("{name} ({size}{unit})")
}

fn format_font_size(n: f64) -> String {
    super::display::format_trim_float(n)
}

fn strip_jsonc(s: &str) -> String {
    let s = s.strip_prefix('\u{feff}').unwrap_or(s);
    let bytes = s.as_bytes();
    let mut b = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut in_str = false;
    let mut esc = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            b.push(c);
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            b.push(c);
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < bytes.len() && (bytes[i + 1] == b'/' || bytes[i + 1] == b'*') {
            if bytes[i + 1] == b'/' {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < bytes.len() {
                    b.push(b'\n');
                }
                i += 1;
                continue;
            }
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 1;
            }
            i += 1;
            continue;
        }
        b.push(c);
        i += 1;
    }
    let cleaned = strip_trailing_commas(&b);
    String::from_utf8_lossy(&cleaned).into_owned()
}

fn strip_trailing_commas(bytes: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut in_str = false;
    let mut esc = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            b.push(c);
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            in_str = true;
            b.push(c);
            i += 1;
            continue;
        }
        if c == b',' {
            let mut j = i + 1;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\n' | b'\r' | b'\t') {
                j += 1;
            }
            if j < bytes.len() && (bytes[j] == b'}' || bytes[j] == b']') {
                i += 1;
                continue;
            }
        }
        b.push(c);
        i += 1;
    }
    b
}

fn parse_wt_document(data: &[u8], profile_id: &str) -> (ResolvedFont, bool, bool) {
    let mut font = ResolvedFont::default();
    let Ok(root) = serde_json::from_str::<Value>(&strip_jsonc(&String::from_utf8_lossy(data)))
    else {
        return (font, false, false);
    };
    let Some(profiles) = root.get("profiles").and_then(Value::as_object) else {
        return (font, false, false);
    };
    let mut matched = false;
    if !profile_id.is_empty() {
        if let Some(p) = find_wt_profile(as_profile_list(profiles.get("list")), profile_id, false) {
            apply_profile_font(&p, 4, &mut font);
            matched = true;
        }
    }
    if let Some(defaults) = profiles.get("defaults").and_then(Value::as_object) {
        apply_profile_font(defaults, 3, &mut font);
    }
    (font, matched, true)
}

fn apply_wt_fragment(data: &[u8], profile_id: &str, font: &mut ResolvedFont) {
    let Ok(root) = serde_json::from_str::<Value>(&strip_jsonc(&String::from_utf8_lossy(data)))
    else {
        return;
    };
    let list = fragment_profiles(root.get("profiles"));
    if let Some(p) = find_wt_profile(list.clone(), profile_id, true) {
        apply_profile_font(&p, 2, font);
        return;
    }
    if let Some(p) = find_wt_profile(list, profile_id, false) {
        apply_profile_font(&p, 1, font);
    }
}

fn fragment_profiles(v: Option<&Value>) -> Vec<serde_json::Map<String, Value>> {
    match v {
        Some(Value::Array(items)) => as_profile_list(Some(&Value::Array(items.clone()))),
        Some(Value::Object(map)) => as_profile_list(map.get("list")),
        _ => Vec::new(),
    }
}

fn as_profile_list(v: Option<&Value>) -> Vec<serde_json::Map<String, Value>> {
    let Some(Value::Array(raw)) = v else {
        return Vec::new();
    };
    if raw.is_empty() {
        return Vec::new();
    }
    let mut list = Vec::new();
    for item in raw {
        if let Value::Object(map) = item {
            list.push(map.clone());
        }
    }
    list
}

fn find_wt_profile(
    list: Vec<serde_json::Map<String, Value>>,
    id: &str,
    updates: bool,
) -> Option<serde_json::Map<String, Value>> {
    let key = if updates { "updates" } else { "guid" };
    for profile in list {
        if let Some(Value::String(s)) = profile.get(key) {
            if !s.is_empty() && same_profile_id(s, id) {
                return Some(profile);
            }
        }
    }
    None
}

fn same_profile_id(a: &str, b: &str) -> bool {
    fn trim_id(s: &str) -> String {
        s.trim_matches(|c| c == '{' || c == '}' || c == ' ' || c == '\t')
            .to_string()
    }
    trim_id(a).eq_ignore_ascii_case(&trim_id(b))
}

fn apply_profile_font(profile: &serde_json::Map<String, Value>, pri: i32, font: &mut ResolvedFont) {
    if let Some(Value::Object(obj)) = profile.get("font") {
        if let Some(Value::String(face)) = obj.get("face") {
            consider_font(font, face, 0.0, false, pri);
        }
        if let Some(n) = obj.get("size").and_then(json_float) {
            consider_font(font, "", n, true, pri);
        }
    }
    if let Some(Value::String(face)) = profile.get("fontFace") {
        consider_font(font, face, 0.0, false, pri);
    }
    if let Some(n) = profile.get("fontSize").and_then(json_float) {
        consider_font(font, "", n, true, pri);
    }
}

fn consider_font(font: &mut ResolvedFont, face: &str, size: f64, has_size: bool, pri: i32) {
    let face = face.trim();
    if !face.is_empty() && pri > font.face_pri {
        font.face = face.to_string();
        font.face_pri = pri;
    }
    if has_size && pri > font.size_pri {
        font.size = size;
        font.has_size = true;
        font.size_pri = pri;
    }
}

fn json_float(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn parse_mintty_config(text: &str) -> (String, String) {
    let mut font = String::new();
    let mut size = String::new();
    for line in text.split('\n') {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        match key.trim().to_lowercase().as_str() {
            "font" if font.is_empty() => font = val.trim().to_string(),
            "fontheight" if size.is_empty() => size = val.trim().to_string(),
            _ => {}
        }
    }
    (font, size)
}

fn parse_conemu_font(text: &str) -> (String, String) {
    (
        xml_data_attr(text, "FontName"),
        xml_data_attr(text, "FontSize"),
    )
}

fn xml_data_attr(text: &str, key: &str) -> String {
    let needle = format!("name=\"{key}\"");
    let Some(i) = text.find(&needle) else {
        return String::new();
    };
    let rest = &text[i..];
    let Some(j) = rest.find("data=\"") else {
        return String::new();
    };
    if j > 240 {
        return String::new();
    }
    let rest = &rest[j + "data=\"".len()..];
    let Some(k) = rest.find('"') else {
        return String::new();
    };
    rest[..k].to_string()
}

fn finish_term_font(font: &ResolvedFont) -> String {
    let face = if font.face.is_empty() {
        "Cascadia Mono"
    } else {
        font.face.as_str()
    };
    let size = if font.has_size { font.size } else { 12.0 };
    format_term_font(face, &format_font_size(size), "pt")
}

#[cfg(windows)]
pub(crate) fn windows_term_font(term: &str) -> String {
    let low = term.to_lowercase();
    if low.contains("windows terminal") || low.contains("windowsterminal") {
        windows_terminal_font()
    } else if low.contains("mintty") {
        mintty_font()
    } else if low.contains("conhost") || low == "cmd" {
        conhost_font()
    } else if low.contains("conemu") {
        conemu_font()
    } else if low.contains("warp") {
        warp_font()
    } else {
        String::new()
    }
}

#[cfg(windows)]
fn windows_terminal_font() -> String {
    let id = crate::util::env("WT_PROFILE_ID");
    let id = id.trim_matches(|c| c == '\'' || c == '"' || c == ' ');
    let mut chosen = ResolvedFont::default();
    let mut have = false;
    for path in wt_settings_paths() {
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        let (font, matched, ok) = parse_wt_document(&data, id);
        if !ok {
            continue;
        }
        if matched || !have {
            chosen = font;
            have = true;
        }
        if matched {
            break;
        }
    }
    if !have {
        return String::new();
    }
    if !id.is_empty() && (chosen.face.is_empty() || !chosen.has_size) {
        merge_wt_fragments(id, &mut chosen);
    }
    finish_term_font(&chosen)
}

#[cfg(windows)]
fn wt_settings_paths() -> Vec<std::path::PathBuf> {
    let local = crate::util::env("LOCALAPPDATA");
    if local.is_empty() {
        return Vec::new();
    }
    vec![
        std::path::PathBuf::from(&local)
            .join(r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json"),
        std::path::PathBuf::from(&local).join(
            r"Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json",
        ),
        std::path::PathBuf::from(&local).join(r"Microsoft\Windows Terminal\settings.json"),
    ]
}

#[cfg(windows)]
fn merge_wt_fragments(id: &str, font: &mut ResolvedFont) {
    let mut dirs = Vec::new();
    let local = crate::util::env("LOCALAPPDATA");
    if !local.is_empty() {
        dirs.push(std::path::PathBuf::from(local).join(r"Microsoft\Windows Terminal\Fragments"));
    }
    let pdata = crate::util::env("ProgramData");
    if !pdata.is_empty() {
        dirs.push(std::path::PathBuf::from(pdata).join(r"Microsoft\Windows Terminal\Fragments"));
    }
    for dir in dirs {
        let Ok(apps) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut apps: Vec<_> = apps.flatten().collect();
        apps.sort_by_key(|e| e.file_name());
        for app in apps {
            if !app.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = app.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') {
                continue;
            }
            let Ok(files) = std::fs::read_dir(app.path()) else {
                continue;
            };
            let mut files: Vec<_> = files.flatten().collect();
            files.sort_by_key(|e| e.file_name());
            for file in files {
                if file.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let fname = file.file_name();
                let fname = fname.to_string_lossy();
                if !fname.to_lowercase().ends_with(".json") {
                    continue;
                }
                let Ok(data) = std::fs::read(file.path()) else {
                    continue;
                };
                apply_wt_fragment(&data, id, font);
            }
        }
    }
}

#[cfg(windows)]
fn mintty_font() -> String {
    let mut name = String::new();
    let mut size = String::new();
    for path in mintty_config_paths() {
        let Ok(data) = std::fs::read_to_string(&path) else {
            continue;
        };
        let (n, s) = parse_mintty_config(&data);
        if name.is_empty() {
            name = n;
        }
        if size.is_empty() {
            size = s;
        }
    }
    if name.is_empty() {
        name = "Lucida Console".into();
    }
    if size.is_empty() {
        size = "9".into();
    }
    format_term_font(&name, &size, "pt")
}

#[cfg(windows)]
fn mintty_config_paths() -> Vec<std::path::PathBuf> {
    let mut homes = Vec::new();
    let home = crate::util::env("HOME");
    if !home.is_empty() {
        homes.push(home.clone());
    }
    let profile = crate::util::env("USERPROFILE");
    if !profile.is_empty() && !profile.eq_ignore_ascii_case(&home) {
        homes.push(profile);
    }
    let mut paths = Vec::new();
    for home in homes {
        paths.push(std::path::PathBuf::from(&home).join(".config/mintty/config"));
        paths.push(std::path::PathBuf::from(&home).join(".minttyrc"));
    }
    paths
}

#[cfg(windows)]
fn conemu_font() -> String {
    let mut name = String::new();
    let mut size = String::new();
    for env in ["ConEmuDir", "ConEmuBaseDir", "APPDATA"] {
        let dir = crate::util::env(env);
        if dir.is_empty() {
            continue;
        }
        let Ok(data) = std::fs::read_to_string(std::path::PathBuf::from(dir).join("ConEmu.xml"))
        else {
            continue;
        };
        (name, size) = parse_conemu_font(&data);
        break;
    }
    if name.is_empty() {
        name = "Consolas".into();
    }
    if size.is_empty() {
        size = "14".into();
    }
    format_term_font(&name, &size, "pt")
}

#[cfg(windows)]
fn conhost_font() -> String {
    let mut buf = vec![0u8; 84];
    buf[0..4].copy_from_slice(&84u32.to_le_bytes());
    let handle = unsafe { crate::util::win_call("kernel32.dll", "GetStdHandle", &[!10usize]) };
    let r = unsafe {
        crate::util::win_call(
            "kernel32.dll",
            "GetCurrentConsoleFontEx",
            &[handle, 0, buf.as_mut_ptr() as usize],
        )
    };
    if r == 0 {
        return String::new();
    }
    let height = u16::from_le_bytes([buf[10], buf[11]]);
    let mut chars = Vec::new();
    let mut i = 20;
    while i + 1 < buf.len() && chars.len() < 32 {
        let c = u16::from_le_bytes([buf[i], buf[i + 1]]);
        if c == 0 {
            break;
        }
        chars.push(c);
        i += 2;
    }
    let name = String::from_utf16_lossy(&chars).trim().to_string();
    if name.is_empty() || height == 0 {
        return String::new();
    }
    format_term_font(&name, &height.to_string(), "pt")
}

#[cfg(windows)]
fn warp_font() -> String {
    let name_ok = crate::util::reg_string(crate::util::HKCU, r"Software\Warp.dev\Warp", "FontName");
    let size_ok = crate::util::reg_string(crate::util::HKCU, r"Software\Warp.dev\Warp", "FontSize");
    let mut name = name_ok.clone().unwrap_or_default();
    let mut size = size_ok.clone().unwrap_or_default();
    name = name.trim_matches('"').to_string();
    size = size.trim_matches('"').to_string();
    if name_ok.is_none() || name.is_empty() {
        name = "Hack".into();
    }
    if size_ok.is_none() || size.is_empty() {
        size = "13.0".into();
    }
    let size = size.to_lowercase();
    let size = size.strip_suffix("px").unwrap_or(&size);
    format_term_font(&name, size, "px")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_terminal_font_inheritance() {
        let raw = br#"{
		// user comment
		"profiles": {
			"defaults": {
				"font": { "face": "Cascadia Mono", "size": 12, }
			},
			"list": [
				{
					"guid": "{61c54bbd-c2c6-5271-96e7-009a87ff44bf}",
					"font": { "face": "JetBrains Mono" }
				}
			]
		}
	}"#;
        let (font, matched, ok) = parse_wt_document(raw, "{61C54BBD-C2C6-5271-96E7-009A87FF44BF}");
        assert!(ok && matched);
        assert_eq!(finish_term_font(&font), "JetBrains Mono (12pt)");

        let (font, matched, ok) = parse_wt_document(raw, "{missing}");
        assert!(ok && !matched);
        assert_eq!(finish_term_font(&font), "Cascadia Mono (12pt)");

        let mut empty = ResolvedFont::default();
        apply_wt_fragment(
            br#"{"profiles":[{"updates":"{abc}","font":{"face":"Iosevka","size":11}}]}"#,
            "{abc}",
            &mut empty,
        );
        assert_eq!(finish_term_font(&empty), "Iosevka (11pt)");
        let mut font = font;
        apply_wt_fragment(
            br#"{"profiles":[{"guid":"{abc}","font":{"face":"Consolas"}}]}"#,
            "{abc}",
            &mut font,
        );
        assert_eq!(font.face, "Cascadia Mono");
    }

    #[test]
    fn legacy_wt_font_and_mintty() {
        let raw = br#"{"profiles":{"list":[{"guid":"{abc}","fontFace":"Sarasa Gothic SC","fontSize":14}]}}"#;
        let (font, matched, ok) = parse_wt_document(raw, "abc");
        assert!(ok && matched);
        assert_eq!(finish_term_font(&font), "Sarasa Gothic SC (14pt)");
        let (name, size) = parse_mintty_config("# comment\nFont=DejaVu Sans Mono\nFontHeight=10\n");
        assert_eq!(name, "DejaVu Sans Mono");
        assert_eq!(size, "10");
        let (n, s) = parse_conemu_font(
            r#"<value name="FontName" type="string" data="Consolas"/><value name="FontSize" type="ulong" data="16"/>"#,
        );
        assert_eq!(n, "Consolas");
        assert_eq!(s, "16");
    }
}
