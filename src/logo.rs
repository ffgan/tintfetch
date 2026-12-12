//! Distribution ASCII art, palettes, and the neofetch color slots.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use crate::util::{self, AUTO, OFF, ON};

#[path = "logo_data.rs"]
mod logo_data;

use logo_data::{DistroArt, ENTRIES};

const RESET: &str = "\u{1b}[0m";

const FALLBACK: &str = "\
${c1}    .--.
${c1}   |o_o |
${c1}   |:_/ |
${c1}  //   \\ \\
${c1} (|     | )
${c1}/'\\_   _/`\\
${c1}\\___)=(___/
";

struct Appearance {
    c: [String; 6],
    bold: String,
    color_text: String,
    ascii_override: Vec<i32>,
    text_colors: Vec<String>,
    title: String,
    at: String,
    underline: String,
    subtitle: String,
    colon: String,
    info: String,
}

impl Appearance {
    fn new() -> Self {
        Self {
            c: [
                "\u{1b}[31m".into(),
                "\u{1b}[32m".into(),
                "\u{1b}[33m".into(),
                "\u{1b}[34m".into(),
                "\u{1b}[35m".into(),
                "\u{1b}[36m".into(),
            ],
            bold: "\u{1b}[1m".into(),
            color_text: ON.into(),
            ascii_override: Vec::new(),
            text_colors: vec!["distro".into()],
            title: String::new(),
            at: String::new(),
            underline: String::new(),
            subtitle: String::new(),
            colon: String::new(),
            info: String::new(),
        }
    }
}

fn appearance() -> std::sync::MutexGuard<'static, Appearance> {
    static APP: OnceLock<Mutex<Appearance>> = OnceLock::new();
    APP.get_or_init(|| Mutex::new(Appearance::new()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

struct Index {
    exact: HashMap<&'static str, DistroArt>,
    lower: HashMap<String, DistroArt>,
    keys: Vec<&'static str>,
}

fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut exact = HashMap::new();
        for (name, art) in ENTRIES {
            exact.insert(*name, *art);
        }
        let mut keys: Vec<&str> = exact.keys().copied().collect();
        keys.sort_unstable();
        let mut lower = HashMap::new();
        for key in &keys {
            lower.insert(key.to_lowercase(), exact[key]);
        }
        Index { exact, lower, keys }
    })
}

const ID_ALIASES: &[(&str, &str)] = &[
    ("ubuntu", "Ubuntu"),
    ("debian", "Debian"),
    ("arch", "Arch"),
    ("archlinux", "Arch"),
    ("linuxmint", "Linux Mint"),
    ("mint", "Linux Mint"),
    ("fedora", "Fedora"),
    ("pop", "Pop!_OS"),
    ("popos", "Pop!_OS"),
    ("opensuse-tumbleweed", "openSUSE Tumbleweed"),
    ("opensuse-leap", "openSUSE Leap"),
    ("opensuse", "openSUSE"),
    ("almalinux", "AlmaLinux"),
    ("rocky", "Rocky"),
    ("rhel", "RHEL"),
    ("centos", "CentOS"),
    ("kali", "Kali"),
    ("elementary", "Elementary"),
    ("zorin", "Zorin"),
    ("manjaro", "Manjaro"),
    ("endeavouros", "EndeavourOS"),
    ("garuda", "Garuda"),
    ("nixos", "NixOS"),
    ("gentoo", "Gentoo"),
    ("alpine", "Alpine"),
    ("raspbian", "Raspbian"),
    ("linux", "Linux"),
    ("macos", "Darwin"),
    ("darwin", "Darwin"),
    ("cachyos", "CachyOS"),
    ("nobara", "Nobara"),
    ("void", "Void"),
    ("artix", "Artix"),
    ("arcolinux", "ArcoLinux"),
    ("mx", "MX"),
    ("parrot", "Parrot"),
    ("deepin", "Deepin"),
    ("kde neon", "KDE"),
    ("neon", "KDE"),
    ("uos", "Uos"),
    ("uniontech", "Uos"),
    ("kylin", "Ubuntu Kylin"),
    ("openkylin", "openKylin"),
    ("openeuler", "openEuler"),
    ("euleros", "openEuler"),
    ("hyperos", "Android"),
    ("anolis", "CentOS"),
    ("opencloudos", "CentOS"),
    ("loongnix", "Debian"),
    ("openwrt", "Wrt"),
    ("raspios", "Raspbian"),
    ("raspberrypi", "Raspbian"),
    ("raspberry pi os", "Raspbian"),
    ("amzn", "Amazon"),
    ("amazonlinux", "Amazon"),
    ("ol", "Oracle"),
    ("oraclelinux", "Oracle"),
    ("ubuntu-mate", "Ubuntu MATE"),
    ("ubuntumate", "Ubuntu MATE"),
    ("ubuntu-budgie", "Ubuntu Budgie"),
    ("ubuntu-studio", "Ubuntu Studio"),
    ("ubuntu-cinnamon", "Ubuntu Cinnamon"),
    ("ubuntu-kylin", "Ubuntu Kylin"),
    ("ubuntu-touch", "Ubuntu Touch"),
    ("ubuntu-sway", "Ubuntu Sway"),
    ("linuxlite", "Linux Lite"),
    ("linux-lite", "Linux Lite"),
    ("fedora-silverblue", "Fedora Silverblue"),
    ("fedora-kinoite", "Fedora Kinoite"),
    ("fedora-sericea", "Fedora Sericea"),
    ("fedora-coreos", "Fedora CoreOS"),
    ("clear-linux-os", "Clear Linux OS"),
    ("cbl-mariner", "CBL-Mariner"),
    ("mariner", "CBL-Mariner"),
    ("opensuse-slowroll", "openSUSE Tumbleweed-Slowroll"),
    ("sles", "SUSE"),
    ("sled", "SUSE"),
    ("aosc", "AOSC OS"),
    ("archlabs", "ARCHlabs"),
    ("crystal-linux", "Crystal Linux"),
    ("rebornos", "Reborn OS"),
    ("ultramarine", "Ultramarine Linux"),
    ("sourcemage", "Source Mage"),
    ("rhinolinux", "Rhino Linux"),
    ("vanillaos", "Vanilla"),
    ("parrotos", "Parrot"),
    ("sailfishos", "Sailfish"),
    ("chromeos", "Chrom"),
    ("pmos", "PostMarketOS"),
    ("mx-linux", "MX"),
    ("midnightbsd", "FreeBSD"),
    ("astra", "Astra Linux"),
    ("miraclelinux", "MIRACLE LINUX"),
    ("calculate", "Calculate"),
    ("lfs", "LinuxFromScratch"),
    ("instantos", "instantOS"),
    ("archlinuxarm", "Arch"),
    ("archarm", "Arch"),
    ("alarm", "Arch"),
    ("manjaro-arm", "Manjaro"),
    ("sles_sap", "SUSE"),
    ("opensuse-microos", "openSUSE"),
    ("guixsystem", "Guix"),
    ("azurelinux", "CBL-Mariner"),
    ("immortalwrt", "Wrt"),
    ("librewrt", "Wrt"),
    ("pidora", "Fedora"),
    ("ghostbsd", "GhostBSD"),
    ("hardenedbsd", "HardenedBSD"),
    ("nomadbsd", "NomadBSD"),
    ("opnsense", "OPNsense"),
    ("omnios", "OmniOS"),
    ("openindiana", "OpenIndiana"),
    ("smartos", "SmartOS"),
    ("harmonyos", "HarmonyOS"),
    ("openharmony", "HarmonyOS"),
    ("fiwix", "Fiwix"),
    ("fiwixos", "Fiwix"),
    ("qnx", "QNX"),
    ("blackberry", "Blackberry 10"),
    ("tuxedo", "Tuxedo"),
    ("tuxedos", "Tuxedo"),
    ("opensolaris", "OpenSolaris"),
    ("midos", "MidOS"),
    ("zirconium", "Zirconium"),
    ("nixowos", "NixOwOS"),
    ("keenetic", "Keenetic"),
    ("vylen", "Vylen"),
    ("imaginary", "Imaginary"),
    ("armada", "Armada"),
    ("codex", "Codex"),
    ("gloire", "Gloire"),
    ("pfsense", "FreeBSD"),
    ("dragonflybsd", "DragonFly"),
    ("mandrake", "Mandriva"),
    ("ios", "iOS"),
    ("iphone", "iOS"),
    ("chromiumos", "Chrom"),
    ("alterlinux", "Alter"),
    ("serenelinux", "Serene"),
    ("windows11", "Windows 11"),
    ("windows10", "Windows 10"),
    ("windows8", "Windows 8"),
    ("windows7", "Windows"),
    ("windows95", "Windows95"),
];

pub fn set_appearance(bold: bool, ascii_colors: &str, text_colors: &str) {
    let mut app = appearance();
    app.bold = if bold {
        "\u{1b}[1m".into()
    } else {
        String::new()
    };
    app.ascii_override = parse_color_ints(ascii_colors);
    let text_colors = text_colors.trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace());
    if text_colors.is_empty() || text_colors.eq_ignore_ascii_case("distro") {
        app.text_colors = vec!["distro".into()];
        return;
    }
    let cleaned = text_colors.replace([',', '(', ')'], " ");
    app.text_colors = cleaned.split_whitespace().map(|s| s.to_string()).collect();
}

pub fn apply_distro(name: &str) {
    let art = resolve(name);
    let mut app = appearance();
    apply_palette(&mut app, art);
}

pub fn resolve(name: &str) -> DistroArt {
    let name = name.trim();
    let mut art = lookup(name).unwrap_or_else(|| {
        lookup("Linux").unwrap_or(DistroArt {
            file_name: "Linux",
            colors: &[8, 3],
            raw_colors: &[],
        })
    });
    if art.file_name == "Astra" {
        if name.to_uppercase().contains("ALCE") {
            art.colors = &[160, 231];
        } else {
            art.colors = &[32, 231];
        }
    }
    art
}

fn lookup(name: &str) -> Option<DistroArt> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let idx = index();
    if let Some(art) = idx.exact.get(name) {
        return Some(*art);
    }
    if let Some(art) = idx.lower.get(&name.to_lowercase()) {
        return Some(*art);
    }
    if let Some(alias) = alias_of(name) {
        if let Some(art) = lookup(alias) {
            return Some(art);
        }
    }
    if let Some((prefix, art)) = longest_prefix(name) {
        if valid_prefix(name, prefix) {
            return Some(art);
        }
    }
    let fields: Vec<&str> = name.split_whitespace().collect();
    for n in (1..=fields.len()).rev() {
        let cand = fields[..n].join(" ");
        if let Some(art) = idx.lower.get(&cand.to_lowercase()) {
            return Some(*art);
        }
        if let Some(alias) = alias_of(&cand) {
            if let Some(art) = idx.lower.get(&alias.to_lowercase()) {
                return Some(*art);
            }
        }
    }
    if let Some(first) = fields.first() {
        if let Some(alias) = alias_of(first) {
            if let Some(art) = idx.lower.get(&alias.to_lowercase()) {
                return Some(*art);
            }
        }
    }
    if let Some(key) = legacy_logo_key(name) {
        if let Some(art) = lookup(key) {
            return Some(art);
        }
    }
    None
}

fn alias_of(name: &str) -> Option<&'static str> {
    let low = name.to_lowercase();
    ID_ALIASES.iter().find(|(k, _)| *k == low).map(|(_, v)| *v)
}

fn longest_prefix(name: &str) -> Option<(&'static str, DistroArt)> {
    let idx = index();
    let mut best = "";
    for candidate in &idx.keys {
        if name.starts_with(candidate) && candidate.len() > best.len() {
            best = candidate;
        }
    }
    idx.exact.get(best).map(|art| (best, *art))
}

fn legacy_logo_key(name: &str) -> Option<&'static str> {
    let low = name.to_lowercase();
    if low.contains("wii-linux-ngx") || low.contains("whiite-linux") || low.contains("gc-linux") {
        Some("whiite-linux")
    } else if low.contains("[windows 11]") || low.contains("on windows 11") {
        Some("Windows 11")
    } else if low.contains("[windows 10]") || low.contains("on windows 10") {
        Some("Windows 10")
    } else {
        None
    }
}

fn valid_prefix(name: &str, prefix: &str) -> bool {
    if prefix.chars().count() < 3 || prefix.len() > name.len() {
        return false;
    }
    if name.len() == prefix.len() {
        return true;
    }
    matches!(
        name.as_bytes()[prefix.len()],
        b' ' | b'-' | b'_' | b'/' | b'(' | b'.'
    )
}

fn parse_color_ints(spec: &str) -> Vec<i32> {
    let spec = spec.trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace());
    if spec.is_empty() || spec.eq_ignore_ascii_case("distro") {
        return Vec::new();
    }
    spec.replace([',', '(', ')'], " ")
        .split_whitespace()
        .filter_map(|f| f.parse().ok())
        .collect()
}

pub fn raw_ascii(distro: &str, image_source: &str) -> String {
    load_ascii(distro, image_source)
}

pub fn print_ascii(distro: &str, image_source: &str) -> Vec<String> {
    let raw = load_ascii(distro, image_source);
    let lines = colorize(&raw);
    if lines.len() <= 1 {
        let data = load_distro_ascii("Linux");
        return colorize(&data);
    }
    lines
}

fn load_ascii(distro: &str, image_source: &str) -> String {
    let mut raw = String::new();
    let mut distro = distro.to_string();
    if !image_source.is_empty() && image_source != "ascii" && image_source != AUTO {
        let meta = fs::metadata(image_source);
        if meta.as_ref().is_ok_and(|m| m.is_file()) {
            let ext = Path::new(image_source)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            match ext.as_str() {
                "png" | "jpg" | "jpeg" | "jpe" | "svg" | "gif" | "webp" => {}
                _ => {
                    if let Ok(data) = fs::read_to_string(image_source) {
                        raw = data;
                    }
                }
            }
        } else if !image_source.contains('\n')
            && image_source.len() < 64
            && !image_source.contains('/')
        {
            distro = image_source.to_string();
        } else {
            raw = image_source.to_string();
        }
    }
    let mut data = load_distro_ascii(&distro);
    if !raw.trim().is_empty() {
        data = raw;
    }
    data
}

fn load_distro_ascii(name: &str) -> String {
    let art = resolve(name);
    {
        let mut app = appearance();
        apply_palette(&mut app, art);
    }
    asset(art.file_name).unwrap_or(FALLBACK).to_string()
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

fn colorize(data: &str) -> Vec<String> {
    let app = appearance();
    let mut data = data.to_string();
    for (i, slot) in app.c.iter().enumerate() {
        data = data.replace(&format!("${{c{}}}", i + 1), slot);
    }
    drop(app);
    data = data.replace("\\033", "\u{1b}");
    let data = data.trim_end_matches('\n');
    if strip_sgr(data).trim().is_empty() {
        return Vec::new();
    }
    propagate_color(data.split('\n').map(|s| s.to_string()).collect())
}

fn strip_sgr(s: &str) -> String {
    let mut out = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            let start = i;
            i += 2;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b';') {
                i += 1;
            }
            if i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                i += 1;
                continue;
            }
            i = start;
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn propagate_color(mut lines: Vec<String>) -> Vec<String> {
    let mut active = String::new();
    for line in &mut lines {
        if !active.is_empty() && !line.starts_with('\u{1b}') {
            *line = format!("{active}{line}");
        }
        active = open_color(line);
    }
    lines
}

fn open_color(line: &str) -> String {
    let mut active = String::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            let start = i;
            i += 2;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b';') {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'm' {
                i += 1;
                let code = &line[start..i];
                if code == "\u{1b}[0m" {
                    active.clear();
                } else {
                    active.push_str(code);
                }
                continue;
            }
        }
        if let Some(ch) = line[i..].chars().next() {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    active
}

pub fn color_code(input: &str) -> String {
    if input.is_empty() {
        return RESET.into();
    }
    if input.len() == 1 {
        let b = input.as_bytes()[0];
        if (b'0'..=b'7').contains(&b) {
            return format!("{RESET}\u{1b}[3{input}m");
        }
    }
    if input == "fg" {
        return RESET.into();
    }
    if let Some(hex) = input.strip_prefix('#') {
        if let Ok(rgb) = i64::from_str_radix(hex, 16) {
            let r = (rgb >> 16) & 0xff;
            let g = (rgb >> 8) & 0xff;
            let b = rgb & 0xff;
            return format!("\u{1b}[38;2;{r};{g};{b}m");
        }
        return RESET.into();
    }
    format!("\u{1b}[38;5;{input}m")
}

fn apply_palette(app: &mut Appearance, art: DistroArt) {
    if !art.raw_colors.is_empty() && app.ascii_override.is_empty() {
        set_color_slots(app, art.raw_colors);
        return;
    }
    let owned: Vec<String> = art.colors.iter().map(|n| n.to_string()).collect();
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    set_colors(app, &refs);
}

fn set_colors(app: &mut Appearance, nums: &[&str]) {
    if app.ascii_override.is_empty() {
        set_color_slots(app, nums);
        return;
    }
    let owned: Vec<String> = app.ascii_override.iter().map(|n| n.to_string()).collect();
    let args: Vec<&str> = owned.iter().map(String::as_str).collect();
    set_color_slots(app, &args);
}

fn set_color_slots(app: &mut Appearance, args: &[&str]) {
    for i in 0..6 {
        if i < args.len() {
            let mut slot = color_code(args[i]);
            if !app.bold.is_empty() {
                slot.push_str(&app.bold);
            }
            app.c[i] = slot;
        } else {
            app.c[i].clear();
        }
    }
    if app.color_text != OFF {
        set_text_colors(app, args);
    }
}

fn set_text_colors(app: &mut Appearance, args: &[&str]) {
    if app.text_colors.is_empty() || app.text_colors[0] == "distro" {
        app.title = color_code(first_color(args, 0, "7"));
        if args.len() > 1 && !args[1].is_empty() {
            app.subtitle = color_code(args[1]);
        } else {
            app.subtitle = app.title.clone();
        }
        app.at = RESET.into();
        app.underline = app.title.clone();
        app.colon = RESET.into();
        app.info = RESET.into();
        if arg_int(args, 0, 1) == 8 {
            app.title = RESET.into();
        }
        if arg_int(args, 1, 7) == 8 {
            app.subtitle = RESET.into();
        }
        if args.len() > 1 && arg_int(args, 1, 7) == 7 {
            app.subtitle = color_code(arg(args, 0));
        }
        if arg_int(args, 0, 1) == 7 {
            app.title = RESET.into();
        }
    } else {
        app.title = color_code(get_color(app, 0));
        app.at = color_code(get_color(app, 1));
        app.underline = color_code(get_color(app, 2));
        app.subtitle = color_code(get_color(app, 3));
        app.colon = color_code(get_color(app, 4));
        app.info = color_code(get_color(app, 5));
    }
}

fn first_color<'a>(args: &[&'a str], index: usize, default: &'a str) -> &'a str {
    let v = arg(args, index);
    if v.is_empty() {
        default
    } else {
        v
    }
}

fn arg<'a>(args: &[&'a str], index: usize) -> &'a str {
    args.get(index).copied().unwrap_or("")
}

fn arg_int(args: &[&str], index: usize, default: i32) -> i32 {
    args.get(index)
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

fn get_color(app: &Appearance, i: usize) -> &str {
    app.text_colors.get(i).map(String::as_str).unwrap_or("7")
}

pub fn title_color() -> String {
    let app = appearance();
    if app.title.is_empty() {
        "\u{1b}[1m".into()
    } else {
        app.title.clone()
    }
}

pub fn subtitle_color() -> String {
    let app = appearance();
    if app.subtitle.is_empty() {
        if app.title.is_empty() {
            "\u{1b}[1m".into()
        } else {
            app.title.clone()
        }
    } else {
        app.subtitle.clone()
    }
}

pub fn underline_color() -> String {
    let app = appearance();
    if app.underline.is_empty() {
        if app.title.is_empty() {
            "\u{1b}[1m".into()
        } else {
            app.title.clone()
        }
    } else {
        app.underline.clone()
    }
}

pub fn at_color() -> String {
    let app = appearance();
    if app.at.is_empty() {
        RESET.into()
    } else {
        app.at.clone()
    }
}

pub fn reset_code() -> &'static str {
    RESET
}

pub fn image_art(source: &str) -> Vec<String> {
    let Ok(meta) = fs::metadata(source) else {
        return Vec::new();
    };
    if !meta.is_file() {
        return Vec::new();
    }
    let ext = Path::new(source)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "jpe" | "gif" | "webp"
    ) {
        return Vec::new();
    }
    let tools: &[(&str, &[&str])] = &[
        ("chafa", &["--symbols", "block", "--size", "40x40"]),
        ("catimg", &["-w", "40"]),
        ("viu", &["-w", "40"]),
    ];
    for (bin, args) in tools {
        if !util::command_exists(bin) {
            continue;
        }
        let mut full = args.to_vec();
        full.push(source);
        let out = util::run_command(bin, &full);
        if out.trim().is_empty() {
            continue;
        }
        return out
            .trim_end_matches('\n')
            .split('\n')
            .map(|s| s.to_string())
            .collect();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_ubuntu() {
        assert_eq!(resolve("Ubuntu 24.04.5 LTS x86_64").file_name, "Ubuntu");
        assert_eq!(resolve("ubuntu").file_name, "Ubuntu");
    }

    #[test]
    fn resolve_more() {
        let cases = [
            ("OpenWrt", "Wrt"),
            ("uos", "Uos"),
            ("Kylin", "Ubuntu-Kylin"),
            ("openKylin", "openKylin"),
            ("HarmonyOS", "HarmonyOS"),
            ("OpenHarmony", "HarmonyOS"),
            ("HyperOS", "Android"),
            ("Raspberry Pi OS", "Raspbian"),
            ("Loongnix", "Debian"),
            ("Anolis OS", "CentOS"),
            ("Rocky Linux", "rocky"),
            ("archlinux", "Arch"),
            ("opensuse-leap", "openSUSE_Leap"),
            ("ghostbsd", "GhostBSD"),
            ("omnios", "OmniOS"),
            ("azurelinux", "CBL-Mariner"),
        ];
        for (name, file) in cases {
            assert_eq!(resolve(name).file_name, file, "{name}");
        }
    }

    #[test]
    fn resolve_historical() {
        let cases = [
            ("Windows 11 Pro", "windows11"),
            ("windows11", "windows11"),
            ("Windows 10 Home", "windows10"),
            ("Windows 8.1 Pro", "windows10"),
            ("Windows7", "Windows"),
            ("Windows 95", "Windows95"),
            ("Windows XP", "Windows"),
            ("mac_small", "mac_small"),
            ("Mac OS X Tiger", "mac"),
            ("AOSC OS/Retro", "AOSC_Retro"),
            ("AlterLinux", "Alter"),
            ("MX_Linux", "MX"),
            ("iOS 17.4", "mac"),
            ("Chrome OS", "Chrom"),
            ("TUXEDO OS", "Tuxedo"),
            ("OpenSolaris", "OpenSolaris"),
            ("FiwixOS", "Fiwix"),
            ("Blackberry 10", "QNX"),
            ("whiite-linux", "whiite-linux"),
            ("wii-linux-ngx", "whiite-linux"),
            ("NixOwOS", "NixOwOS"),
            ("Gloire", "Gloire"),
            ("void_old", "void_old"),
            ("Ubuntu on Windows 11", "Ubuntu"),
            ("SomeOS on Windows 10", "windows10"),
        ];
        for (name, file) in cases {
            assert_eq!(resolve(name).file_name, file, "{name}");
        }
        let alce = resolve("Astra Linux 2.12.0 ALCE");
        assert_eq!(alce.colors, &[160, 231]);
        let alse = resolve("Astra Linux 1.7 ALSE");
        assert_eq!(alse.colors, &[32, 231]);
        assert_eq!(resolve("NixOwOS").raw_colors[0], "#5277c3");
    }

    #[test]
    fn fallback_linux() {
        assert_eq!(resolve("not-a-real-distro").file_name, "Linux");
    }

    #[test]
    fn color_basic() {
        assert_eq!(color_code("1"), "\u{1b}[0m\u{1b}[31m");
        assert_eq!(color_code(""), RESET);
    }

    #[test]
    fn propagate() {
        let lines = propagate_color(vec!["\u{1b}[31m\u{1b}[1mfirst".into(), "second".into()]);
        assert_eq!(lines[1], "\u{1b}[31m\u{1b}[1msecond");
    }

    #[test]
    fn set_colors_decimal() {
        let mut app = Appearance::new();
        app.ascii_override.clear();
        app.bold.clear();
        set_colors(&mut app, &["4"]);
        assert_eq!(app.c[0], "\u{1b}[0m\u{1b}[34m");
    }

    #[test]
    fn fedora_art_loads() {
        let raw = raw_ascii("Fedora", "auto");
        assert!(raw.contains("${c1}") || raw.contains('\u{1b}'));
    }
}
