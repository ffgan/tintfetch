//! Desktop, display, and peripheral detectors.
//!
//! Public functions match the Go `Get*` helpers in `internal/devices` and
//! `internal/GUI`. An empty string means the probe found nothing.

mod accel;
mod battery;
mod bios;
mod bluetooth;
mod de;
mod display;
mod gpu;
mod ip;
mod network;
mod song;
mod style;
mod termfont;
mod windesk;
mod wm;

pub(crate) const LINUX: &str = "Linux";
pub(crate) const MACOSX: &str = "Mac OS X";
pub(crate) const MACOS: &str = "macOS";
pub(crate) const IPHONE: &str = "iPhone OS";
pub(crate) const WINDOWS: &str = "Windows";
pub(crate) const HAIKU: &str = "Haiku";
pub(crate) const FREEBSD: &str = "FreeBSD";
pub(crate) const DRAGONFLY: &str = "DragonFly";
pub(crate) const DARWIN: &str = "Darwin";
pub(crate) const FREEMINT: &str = "FreeMiNT";
pub(crate) const RAVYNOS: &str = "ravynOS";

pub fn bios(os_name: &str) -> String {
    bios::bios(os_name)
}

pub fn de(os_name: &str, distro: &str, kernel_name: &str, show_version: &str) -> String {
    de::get_de(os_name, distro, kernel_name, show_version)
}

pub fn wm(os_name: &str, kernel_name: &str) -> String {
    wm::get_wm(os_name, kernel_name)
}

pub fn wm_theme(wm_name: &str) -> String {
    style::wm_theme(wm_name)
}

pub fn gpu(os_name: &str, show_brand: &str, gpu_type: &str) -> String {
    gpu::gpu(os_name, show_brand, gpu_type)
}

pub fn npu() -> String {
    accel::npu()
}

pub fn network(os_name: &str) -> String {
    network::network(os_name)
}

pub fn bluetooth() -> String {
    bluetooth::bluetooth()
}

pub fn song(format: &str, player: &str) -> String {
    song::song(format, player)
}

pub fn resolution(os_name: &str, machine: &str, refresh: bool) -> String {
    display::resolution(os_name, machine, refresh)
}

pub fn theme() -> String {
    #[cfg(windows)]
    {
        return windesk::windows_theme();
    }
    #[cfg(not(windows))]
    {
        style::theme()
    }
}

pub fn icons() -> String {
    #[cfg(windows)]
    {
        return windesk::windows_icons();
    }
    #[cfg(not(windows))]
    {
        style::icons()
    }
}

pub fn font() -> String {
    #[cfg(windows)]
    {
        return windesk::windows_ui_font();
    }
    #[cfg(not(windows))]
    {
        style::font()
    }
}

pub fn cursor() -> String {
    #[cfg(windows)]
    {
        return windesk::windows_cursor();
    }
    #[cfg(not(windows))]
    {
        style::cursor()
    }
}

pub fn term_font(term: &str) -> String {
    #[cfg(windows)]
    {
        let font = termfont::windows_term_font(term);
        if !font.is_empty() {
            return font;
        }
    }
    style::term_font(term)
}

pub fn power_adapter() -> String {
    battery::power_adapter()
}

pub fn battery() -> String {
    battery::battery()
}

pub fn local_ip(iface: &str) -> String {
    ip::local_ip(iface)
}

pub fn public_ip(host: &str, timeout_sec: &str) -> String {
    ip::public_ip(host, timeout_sec)
}

pub fn gpu_driver() -> String {
    gpu::gpu_driver()
}

pub(crate) fn bsd_family(os_name: &str) -> bool {
    let low = os_name.to_lowercase();
    matches!(
        low.as_str(),
        "freebsd"
            | "openbsd"
            | "netbsd"
            | "dragonfly"
            | "bitrig"
            | "bsd"
            | "midnightbsd"
            | "hardenedbsd"
            | "ghostbsd"
            | "nomadbsd"
    ) || low.ends_with("bsd")
}

pub(crate) fn sorted_names(path: &str) -> Option<Vec<String>> {
    let rd = std::fs::read_dir(path).ok()?;
    let mut names = Vec::new();
    for ent in rd.flatten() {
        names.push(ent.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Some(names)
}

pub(crate) fn sorted_glob(pattern: &str) -> Vec<std::path::PathBuf> {
    let mut paths = crate::util::glob_paths(pattern);
    paths.sort();
    paths
}

pub(crate) fn link_base(path: &str) -> Option<String> {
    let target = std::fs::read_link(path).ok()?;
    target
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
}

pub(crate) fn trim_quotes(s: &str) -> String {
    s.trim().trim_matches(|c| c == '\'' || c == '"').to_string()
}

pub(crate) fn command_text(name: &str, args: &[&str]) -> Option<String> {
    crate::util::command_output(name, args)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}
