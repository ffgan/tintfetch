use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

struct StyleCtx {
    name: &'static str,
    gsettings: &'static str,
    xfconf: &'static str,
    kde: &'static str,
    lxqt: &'static str,
    qt5ct: &'static str,
    fly: &'static str,
}

pub(crate) fn theme() -> String {
    get_style(&StyleCtx {
        name: "gtk-theme-name",
        gsettings: "gtk-theme",
        xfconf: "/Net/ThemeName",
        kde: "widgetStyle",
        lxqt: "style",
        qt5ct: "style=",
        fly: "ColorScheme",
    })
}

pub(crate) fn icons() -> String {
    get_style(&StyleCtx {
        name: "gtk-icon-theme-name",
        gsettings: "icon-theme",
        xfconf: "/Net/IconThemeName",
        kde: "Theme",
        lxqt: "icon_theme",
        qt5ct: "icon_theme",
        fly: "IconTheme",
    })
}

pub(crate) fn font() -> String {
    get_style(&StyleCtx {
        name: "gtk-font-name",
        gsettings: "font-name",
        xfconf: "/Gtk/FontName",
        kde: "font",
        lxqt: "font",
        qt5ct: "general",
        fly: "DefaultFont",
    })
}

pub(crate) fn cursor() -> String {
    get_style(&StyleCtx {
        name: "gtk-cursor-theme-name",
        gsettings: "cursor-theme",
        xfconf: "/Gtk/CursorThemeName",
        kde: "cursorTheme",
        lxqt: "",
        qt5ct: "",
        fly: "",
    })
}

pub(crate) fn wm_theme(wm: &str) -> String {
    #[cfg(windows)]
    {
        let _ = wm;
        return super::windesk::windows_wm_theme();
    }
    #[cfg(not(windows))]
    {
        wm_theme_unix(wm)
    }
}

#[cfg(not(windows))]
fn wm_theme_unix(wm: &str) -> String {
    let low = wm.to_lowercase();
    if low.contains("xfwm") {
        return crate::util::run_command("xfconf-query", &["-c", "xfwm4", "-p", "/general/theme"]);
    }
    if low.contains("mutter") || low.contains("gnome") {
        return super::trim_quotes(&crate::util::run_command(
            "gsettings",
            &["get", "org.gnome.desktop.wm.preferences", "theme"],
        ));
    }
    if low.contains("openbox") {
        return openbox_theme();
    }
    if low.contains("kwin") || low.contains("plasma") {
        return read_kde_theme("theme");
    }
    if crate::util::command_exists("xfconf-query")
        && crate::util::run_command("ps", &["-e", "-o", "comm="]).contains("xfwm4")
    {
        return crate::util::run_command("xfconf-query", &["-c", "xfwm4", "-p", "/general/theme"]);
    }
    String::new()
}

fn openbox_theme() -> String {
    let path = format!("{}/.config/openbox/rc.xml", crate::util::env("HOME"));
    let data = crate::util::read_to_string(&path);
    if data.is_empty() && !crate::util::file_exists(&path) {
        return String::new();
    }
    for line in data.split('\n') {
        let line = line.trim();
        if line.contains("<name>") && line.contains("</name>") {
            let line = line.strip_prefix("<name>").unwrap_or(line);
            let line = line.strip_suffix("</name>").unwrap_or(line);
            return line.trim().to_string();
        }
    }
    String::new()
}

pub(crate) fn term_font(term: &str) -> String {
    let low = term.to_lowercase();
    if low.contains("xfce4-terminal") {
        return ini_value(
            &format!(
                "{}/.config/xfce4/terminal/terminalrc",
                crate::util::env("HOME")
            ),
            "FontName",
        );
    }
    if low.contains("kitty") {
        return kitty_font();
    }
    if low.contains("gnome-terminal") || low.contains("gnome-console") {
        let font = crate::util::run_command(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "monospace-font-name"],
        );
        return super::trim_quotes(&font);
    }
    String::new()
}

fn kitty_font() -> String {
    let path = format!("{}/.config/kitty/kitty.conf", crate::util::env("HOME"));
    let data = crate::util::read_to_string(&path);
    if data.is_empty() && !crate::util::file_exists(&path) {
        return String::new();
    }
    let mut family = String::new();
    let mut size = String::new();
    for line in data.split('\n') {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("font_family") {
            family = rest.trim().to_string();
        }
        if let Some(rest) = line.strip_prefix("font_size") {
            size = rest.trim().to_string();
        }
    }
    format!("{family} {size}").trim().to_string()
}

fn ini_value(path: &str, key: &str) -> String {
    let data = crate::util::read_to_string(path);
    if data.is_empty() && !crate::util::file_exists(path) {
        return String::new();
    }
    for line in data.split('\n') {
        let line = line.trim();
        if line.starts_with(key) {
            if let Some((_, val)) = line.split_once('=') {
                return val.trim().to_string();
            }
        }
    }
    String::new()
}

fn get_style(ctx: &StyleCtx) -> String {
    if crate::util::env("DISPLAY").is_empty() || cfg!(windows) {
        return String::new();
    }
    let mut gtk2 = String::new();
    let mut gtk3 = String::new();
    let mut qt = String::new();
    let mut kde = String::new();
    let de = super::de::desktop_environment();
    if de.contains("KDE") || de.contains("Plasma") {
        kde = read_kde_theme(ctx.kde);
    } else if de.contains("Gnome") || de.contains("Unity") || de.contains("Budgie") {
        gtk3 = gsettings("org.gnome.desktop.interface", ctx.gsettings);
        gtk2.clone_from(&gtk3);
    } else if de.contains("Cinnamon") {
        gtk3 = gsettings("org.cinnamon.desktop.interface", ctx.gsettings);
        gtk2.clone_from(&gtk3);
    } else if de.contains("Mate") {
        gtk3 = gsettings("org.mate.interface", ctx.gsettings);
        gtk2.clone_from(&gtk3);
    } else if de.contains("Xfce") {
        gtk2 = read_xfconf(ctx.xfconf);
    } else if de.contains("LXQt") {
        qt = read_lxqt_theme(ctx.lxqt);
    } else if de.contains("Fly") {
        qt = read_fly_theme(ctx.fly);
    }
    if gtk2.is_empty() {
        gtk2 = read_gtk2_theme(ctx.name);
    }
    if gtk3.is_empty() {
        gtk3 = read_gtk3_theme(ctx.name, ctx.gsettings);
    }
    if qt.is_empty() && crate::util::env("QT_QPA_PLATFORMTHEME") == "qt5ct" {
        qt = read_qt5ct_theme(ctx.qt5ct);
    }
    let mut parts = HashMap::new();
    parts.insert("KDE", kde);
    parts.insert("Qt", qt);
    parts.insert("GTK2", gtk2);
    parts.insert("GTK3", gtk3);
    build_theme_string(&parts)
}

fn read_kde_theme(key: &str) -> String {
    let path = format!("{}/.config/kdeglobals", crate::util::env("HOME"));
    if !crate::util::file_exists(&path) {
        return String::new();
    }
    prefix_value(&crate::util::read_to_string(&path), key)
}

fn read_gtk2_theme(name: &str) -> String {
    let home = crate::util::env("HOME");
    let paths = [
        format!("{home}/.gtkrc-2.0"),
        "/etc/gtk-2.0/gtkrc".into(),
        "/usr/share/gtk-2.0/gtkrc".into(),
    ];
    for path in paths {
        if !crate::util::file_exists(&path) {
            continue;
        }
        let data = crate::util::read_to_string(&path);
        for line in data.split('\n') {
            if line.contains(name) {
                if let Some((_, val)) = line.split_once('=') {
                    return val.trim().to_string();
                }
            }
        }
    }
    String::new()
}

fn read_gtk3_theme(name: &str, key: &str) -> String {
    let conf = if !crate::util::env("XDG_CONFIG_HOME").is_empty() {
        format!(
            "{}/gtk-3.0/settings.ini",
            crate::util::env("XDG_CONFIG_HOME")
        )
    } else {
        format!("{}/.config/gtk-3.0/settings.ini", crate::util::env("HOME"))
    };
    if crate::util::file_exists(&conf) {
        let data = crate::util::read_to_string(&conf);
        for line in data.split('\n') {
            if line.starts_with(name) {
                if let Some((_, val)) = line.split_once('=') {
                    return val.trim().to_string();
                }
            }
        }
    }
    gsettings("org.gnome.desktop.interface", key)
}

fn read_lxqt_theme(key: &str) -> String {
    let path = format!("{}/.config/lxqt/lxqt.conf", crate::util::env("HOME"));
    if !crate::util::file_exists(&path) {
        return String::new();
    }
    prefix_value(&crate::util::read_to_string(&path), key)
}

fn read_fly_theme(key: &str) -> String {
    let path = format!("{}/.fly/paletterc", crate::util::env("HOME"));
    if !crate::util::file_exists(&path) {
        return String::new();
    }
    let value = prefix_value(&crate::util::read_to_string(&path), key);
    if value.is_empty() {
        return String::new();
    }
    path_base(&value)
}

fn read_qt5ct_theme(key: &str) -> String {
    let conf = format!("{}/.config/qt5ct/qt5ct.conf", crate::util::env("HOME"));
    if !crate::util::file_exists(&conf) {
        return String::new();
    }
    prefix_value(&crate::util::read_to_string(&conf), key)
}

fn prefix_value(data: &str, key: &str) -> String {
    for line in data.split('\n') {
        if line.starts_with(key) {
            if let Some((_, val)) = line.split_once('=') {
                return val.trim().to_string();
            }
        }
    }
    String::new()
}

fn path_base(p: &str) -> String {
    if p.is_empty() {
        return ".".into();
    }
    let trimmed = p.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return "/".into();
    }
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .to_string()
}

fn gsettings(schema: &str, key: &str) -> String {
    static OK: OnceLock<bool> = OnceLock::new();
    static CACHE: LazyLock<Mutex<HashMap<String, String>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    let ok = *OK.get_or_init(|| crate::util::command_exists("gsettings"));
    if !ok {
        return String::new();
    }
    let cache_key = format!("{schema}\0{key}");
    if let Ok(guard) = CACHE.lock() {
        if let Some(hit) = guard.get(&cache_key) {
            return hit.clone();
        }
    }
    let out = super::trim_quotes(&crate::util::run_command(
        "gsettings",
        &["get", schema, key],
    ));
    if let Ok(mut guard) = CACHE.lock() {
        guard.insert(cache_key, out.clone());
    }
    out
}

struct XfProp {
    name: String,
    value: String,
    props: Vec<XfProp>,
}

fn load_xsettings() -> Option<&'static Vec<XfProp>> {
    static CACHE: OnceLock<Option<Vec<XfProp>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let base = {
                let xdg = crate::util::env("XDG_CONFIG_HOME");
                if !xdg.is_empty() {
                    xdg
                } else {
                    format!("{}/.config", crate::util::env("HOME"))
                }
            };
            let path = format!("{base}/xfce4/xfconf/xfce-perchannel-xml/xsettings.xml");
            let data = crate::util::read_to_string(&path);
            if data.is_empty() {
                return None;
            }
            Some(parse_properties(&data))
        })
        .as_ref()
}

fn read_xfconf(prop: &str) -> String {
    if let Some(props) = load_xsettings() {
        let trimmed = prop.trim_matches('/');
        let parts: Vec<&str> = if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed.split('/').collect()
        };
        if let Some(value) = lookup_xf(props, &parts) {
            if !value.is_empty() {
                return value.to_string();
            }
        }
    }
    if prop.is_empty() {
        return String::new();
    }
    crate::util::run_command("xfconf-query", &["-c", "xsettings", "-p", prop])
}

fn lookup_xf<'a>(props: &'a [XfProp], path: &[&str]) -> Option<&'a str> {
    if path.is_empty() {
        return None;
    }
    for prop in props {
        if prop.name != path[0] {
            continue;
        }
        if path.len() == 1 {
            return Some(prop.value.as_str());
        }
        return lookup_xf(&prop.props, &path[1..]);
    }
    None
}

fn parse_properties(xml: &str) -> Vec<XfProp> {
    let mut props = Vec::new();
    let mut i = 0;
    parse_level(xml, &mut i, &mut props);
    props
}

fn parse_level(xml: &str, i: &mut usize, props: &mut Vec<XfProp>) {
    let bytes = xml.as_bytes();
    while *i < bytes.len() {
        while *i < bytes.len() && bytes[*i] != b'<' {
            *i += 1;
        }
        if *i >= bytes.len() {
            break;
        }
        if xml[*i..].starts_with("</") {
            return;
        }
        if xml[*i..].starts_with("<!--") {
            if let Some(end) = xml[*i..].find("-->") {
                *i += end + 3;
            } else {
                *i = bytes.len();
            }
            continue;
        }
        if xml[*i..].starts_with("<?") {
            if let Some(end) = xml[*i..].find("?>") {
                *i += end + 2;
            } else {
                *i = bytes.len();
            }
            continue;
        }
        let Some((name, attrs, self_close, next)) = parse_open_tag(xml, *i) else {
            *i += 1;
            continue;
        };
        *i = next;
        if name == "property" {
            let mut prop = XfProp {
                name: attr(&attrs, "name"),
                value: attr(&attrs, "value"),
                props: Vec::new(),
            };
            if !self_close {
                parse_level(xml, i, &mut prop.props);
                skip_close(xml, i);
            }
            props.push(prop);
        } else if !self_close {
            let mut discard = Vec::new();
            parse_level(xml, i, &mut discard);
            skip_close(xml, i);
        }
    }
}

fn skip_close(xml: &str, i: &mut usize) {
    let bytes = xml.as_bytes();
    if xml[*i..].starts_with("</") {
        if let Some(end) = xml[*i..].find('>') {
            *i += end + 1;
        } else {
            *i = bytes.len();
        }
    }
}

fn parse_open_tag(xml: &str, start: usize) -> Option<(String, Vec<(String, String)>, bool, usize)> {
    if !xml[start..].starts_with('<') {
        return None;
    }
    let bytes = xml.as_bytes();
    let mut i = start + 1;
    let name_start = i;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric()
            || bytes[i] == b':'
            || bytes[i] == b'_'
            || bytes[i] == b'-')
    {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let name = xml[name_start..i].to_string();
    let mut attrs = Vec::new();
    let mut self_close = false;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'>' {
            i += 1;
            break;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'>' {
            self_close = true;
            i += 2;
            break;
        }
        let key_start = i;
        while i < bytes.len()
            && bytes[i] != b'='
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = xml[key_start..i].to_string();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote == b'"' || quote == b'\'' {
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            attrs.push((key, xml[val_start..i].to_string()));
            if i < bytes.len() {
                i += 1;
            }
        }
    }
    Some((name, attrs, self_close, i))
}

fn attr(attrs: &[(String, String)], name: &str) -> String {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn build_theme_string(parts: &HashMap<&str, String>) -> String {
    const ORDER: &[&str] = &["GTK2", "GTK3", "Qt", "KDE"];
    let mut seen = HashMap::new();
    let mut chunks = Vec::new();
    for key in ORDER {
        let value = parts.get(*key).map(|s| s.as_str()).unwrap_or("");
        let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
        if value.is_empty() || seen.contains_key(value) {
            continue;
        }
        seen.insert(value.to_string(), true);
        chunks.push(format!("{value} [{key}]"));
    }
    chunks.join(", ")
}
