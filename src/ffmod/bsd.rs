//! FreeBSD, OpenBSD, NetBSD, and DragonFly fallbacks.

use super::cmd;
use super::format;
use super::parse_host;
use super::smbios;
use super::sysfs;
use super::tools;
use super::unix_host;

fn empty() -> String {
    String::new()
}

pub(crate) fn board() -> String {
    if cfg!(target_os = "freebsd") {
        let line = sysfs::join_id(
            &cmd::run_out("kenv", &["smbios.planar.maker"]),
            &cmd::run_out("kenv", &["smbios.planar.product"]),
            &cmd::run_out("kenv", &["smbios.planar.version"]),
        );
        if !line.is_empty() {
            return line;
        }
    }
    if cfg!(target_os = "netbsd") {
        let line = sysfs::join_id(
            &cmd::run_out("sysctl", &["-n", "machdep.dmi.board-vendor"]),
            &cmd::run_out("sysctl", &["-n", "machdep.dmi.board-product"]),
            &cmd::run_out("sysctl", &["-n", "machdep.dmi.board-version"]),
        );
        if !line.is_empty() {
            return line;
        }
    }
    sysfs::join_id(
        &cmd::run_out("sysctl", &["-n", "hw.vendor"]),
        &cmd::run_out("sysctl", &["-n", "hw.product"]),
        &cmd::run_out("sysctl", &["-n", "hw.version"]),
    )
}

pub(crate) fn chassis() -> String {
    let raw = if cfg!(target_os = "freebsd") {
        cmd::run_out("kenv", &["smbios.chassis.type"])
    } else if cfg!(target_os = "netbsd") {
        cmd::run_out("sysctl", &["-n", "machdep.dmi.chassis-type"])
    } else {
        String::new()
    };
    let raw = raw.trim();
    if let Ok(n) = raw.parse::<i32>() {
        smbios::chassis_type(n)
    } else {
        raw.to_string()
    }
}

pub(crate) fn bootmgr() -> String {
    for name in [
        "/boot/efi/EFI/freebsd/loader.efi",
        "/boot/loader",
        "/boot/efi/boot/bootx64.efi",
    ] {
        if crate::util::file_exists(name) {
            return name.to_string();
        }
    }
    String::new()
}

pub(crate) fn brightness() -> String {
    let cur = first_sysctl(&["hw.acpi.video.lcd0.brightness", "hw.acpi.video.brightness"]);
    let full = first_sysctl(&["hw.acpi.video.lcd0.fullpower", "hw.acpi.video.fullpower"]);
    super::parse::brightness_percent(&cur, &full, "lcd0")
}

pub(crate) fn camera() -> String {
    empty()
}
pub(crate) fn bluetooth_radio() -> String {
    empty()
}

pub(crate) fn cpu_cache() -> String {
    let n = first_sysctl(&["hw.ncpu"]).parse::<i32>().unwrap_or(0);
    parse_host::cache_from_sysctl(
        n,
        unix_host::sysctl_uint("hw.l1dcachesize"),
        unix_host::sysctl_uint("hw.l1icachesize"),
        unix_host::sysctl_uint("hw.l2cachesize"),
        unix_host::sysctl_uint("hw.l3cachesize"),
    )
}

pub(crate) fn cpu_usage() -> String {
    format::usage_from_samples(unix_host::read_cp_time)
}

pub(crate) fn loadavg() -> String {
    let Some((a, b, c)) =
        parse_host::parse_brace_loadavg(&cmd::run_out("sysctl", &["-n", "vm.loadavg"]))
    else {
        return String::new();
    };
    super::parse::format_loadavg(a, b, c)
}

pub(crate) fn dns() -> String {
    empty()
}

pub(crate) fn init_system() -> String {
    unix_host::unix_init("init")
}

pub(crate) fn keyboard() -> String {
    empty()
}
pub(crate) fn gamepad() -> String {
    empty()
}
pub(crate) fn mouse() -> String {
    empty()
}

pub(crate) fn processes() -> String {
    unix_host::unix_processes()
}

pub(crate) fn top() -> String {
    unix_host::unix_top()
}

pub(crate) fn sound() -> String {
    for path in ["/dev/sndstat", "/dev/sound"] {
        let Some(data) = crate::util::read_bytes(path) else {
            continue;
        };
        let lines = parse_host::parse_sndstat(&String::from_utf8_lossy(&data));
        if !lines.is_empty() {
            return format::join_lines(lines);
        }
    }
    String::new()
}

pub(crate) fn tpm() -> String {
    empty()
}
pub(crate) fn physical_memory() -> String {
    empty()
}

pub(crate) fn physical_disk() -> String {
    let lines = parse_host::parse_geom_disk(&cmd::run_out("geom", &["disk", "list"]));
    if !lines.is_empty() {
        return format::join_lines(lines);
    }
    let lines = parse_host::parse_camcontrol(&cmd::run_out("camcontrol", &["devlist"]));
    if !lines.is_empty() {
        return format::join_lines(lines);
    }
    let names = cmd::run_out("sysctl", &["-n", "hw.disknames"]);
    let mut lines = Vec::new();
    for part in names.split(',') {
        let name = part.split(':').next().unwrap_or("").trim();
        if !name.is_empty() {
            lines.push(name.to_string());
        }
    }
    format::join_lines(lines)
}

pub(crate) fn disk_io() -> String {
    let mut text = cmd::run_out("iostat", &["-x", "-c", "2", "-w", "1"]);
    if text.trim().is_empty() {
        text = cmd::run_out("iostat", &["-c", "2", "-w", "1"]);
    }
    format::format_disk_rates(&parse_host::parse_iostat(&text))
}

pub(crate) fn net_io() -> String {
    unix_host::unix_net_io()
}

pub(crate) fn monitor() -> String {
    empty()
}

pub(crate) fn wifi() -> String {
    format::join_lines(parse_host::parse_ifconfig_ssid(&cmd::run_out(
        "ifconfig",
        &[],
    )))
}

pub(crate) fn wallpaper() -> String {
    empty()
}

pub(crate) fn login_manager() -> String {
    let mut running = std::collections::HashSet::new();
    for name in unix_host::ps_names() {
        running.insert(name.to_lowercase());
    }
    for name in [
        "sddm", "gdm", "gdm3", "lightdm", "greetd", "lxdm", "slim", "xdm",
    ] {
        if running.contains(name) {
            return name.to_string();
        }
    }
    String::new()
}

pub(crate) fn player() -> String {
    tools::players_from_names(&unix_host::ps_names())
}

pub(crate) fn libc() -> String {
    empty()
}

fn first_sysctl(keys: &[&str]) -> String {
    for key in keys {
        let value = cmd::run_out("sysctl", &["-n", key]);
        if !value.is_empty() {
            return value;
        }
    }
    String::new()
}
