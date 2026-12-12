//! macOS fallbacks.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::cmd;
use super::format;
use super::parse_host;
use super::sysfs;
use super::tools;
use super::unix_host;

fn empty() -> String {
    String::new()
}

static PROFILER: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static IOREG: OnceLock<String> = OnceLock::new();

fn profiler(data_type: &str) -> String {
    let mut guard = PROFILER.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    if let Some(hit) = cache.get(data_type) {
        return hit.clone();
    }
    let text = cmd::run_out("system_profiler", &[data_type]);
    cache.insert(data_type.to_string(), text.clone());
    text
}

pub(crate) fn board() -> String {
    let (mut vendor, mut model, board) = parse_host::parse_ioreg_platform(&cmd::run_out(
        "ioreg",
        &["-rd1", "-c", "IOPlatformExpertDevice"],
    ));
    if model.is_empty() {
        model = cmd::run_out("sysctl", &["-n", "hw.model"]);
    }
    if vendor.is_empty() && !model.is_empty() {
        vendor = "Apple".to_string();
    }
    sysfs::join_id(&vendor, &model, &board)
}

pub(crate) fn chassis() -> String {
    let (_, mut model, _) = parse_host::parse_ioreg_platform(&cmd::run_out(
        "ioreg",
        &["-rd1", "-c", "IOPlatformExpertDevice"],
    ));
    if model.is_empty() {
        model = cmd::run_out("sysctl", &["-n", "hw.model"]);
    }
    parse_host::apple_chassis(&model)
}

pub(crate) fn bootmgr() -> String {
    if cfg!(target_arch = "aarch64") || cmd::run_out("sysctl", &["-n", "hw.optional.arm64"]) == "1"
    {
        "iBoot".to_string()
    } else {
        "Apple EFI".to_string()
    }
}

pub(crate) fn brightness() -> String {
    empty()
}

pub(crate) fn camera() -> String {
    format::join_lines(parse_host::format_camera_profile(&profiler(
        "SPCameraDataType",
    )))
}

pub(crate) fn bluetooth_radio() -> String {
    parse_host::format_bluetooth_profile(&profiler("SPBluetoothDataType"))
}

pub(crate) fn cpu_cache() -> String {
    let mut n = cmd::run_out("sysctl", &["-n", "hw.physicalcpu"])
        .parse::<i32>()
        .unwrap_or(0);
    if n == 0 {
        n = cmd::run_out("sysctl", &["-n", "hw.ncpu"])
            .parse()
            .unwrap_or(0);
    }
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
    unix_host::unix_init("launchd")
}

pub(crate) fn keyboard() -> String {
    format::join_lines(filter_names(&darwin_usb(), &["keyboard"]))
}

pub(crate) fn gamepad() -> String {
    let mut out = Vec::new();
    for name in darwin_usb() {
        if parse_host::looks_like_gamepad(&name) {
            out.push(name);
        }
    }
    format::join_lines(out)
}

pub(crate) fn mouse() -> String {
    let mut names = filter_names(&darwin_usb(), &["mouse", "trackpad"]);
    if ioreg_contains("Apple Internal Keyboard / Trackpad")
        || ioreg_contains("AppleMultitouchDevice")
    {
        names.insert(0, "Apple Trackpad".to_string());
    }
    format::join_lines(names)
}

pub(crate) fn processes() -> String {
    unix_host::unix_processes()
}

pub(crate) fn top() -> String {
    unix_host::unix_top()
}

pub(crate) fn sound() -> String {
    format::join_lines(parse_host::format_audio_profile(&profiler(
        "SPAudioDataType",
    )))
}

pub(crate) fn tpm() -> String {
    if profiler("SPiBridgeDataType").contains("T2") {
        "Apple T2".to_string()
    } else {
        String::new()
    }
}

pub(crate) fn physical_memory() -> String {
    let lines = parse_host::format_memory_profile(&profiler("SPMemoryDataType"));
    if !lines.is_empty() {
        return format::join_lines(lines);
    }
    let n = unix_host::sysctl_uint("hw.memsize");
    if n == 0 {
        return String::new();
    }
    if cfg!(target_arch = "aarch64") {
        format!("Unified {}", format::format_bytes(n))
    } else {
        format::format_bytes(n)
    }
}

pub(crate) fn physical_disk() -> String {
    format::join_lines(parse_host::parse_diskutil(&cmd::run_out(
        "diskutil",
        &["info", "-all"],
    )))
}

pub(crate) fn disk_io() -> String {
    format::format_disk_rates(&parse_host::parse_iostat(&cmd::run_out(
        "iostat",
        &["-d", "-c", "2", "-w", "1"],
    )))
}

pub(crate) fn net_io() -> String {
    unix_host::unix_net_io()
}

pub(crate) fn monitor() -> String {
    format::join_lines(parse_host::format_display_profile(&profiler(
        "SPDisplaysDataType",
    )))
}

pub(crate) fn wifi() -> String {
    let mut device = "en0".to_string();
    let text = cmd::run_out("networksetup", &["-listallhardwareports"]);
    let lines: Vec<&str> = text.split('\n').collect();
    for (i, line) in lines.iter().enumerate() {
        if line.contains("Wi-Fi") && i + 1 < lines.len() {
            if let Some(dev) = lines[i + 1].trim().strip_prefix("Device:") {
                let name = dev.trim();
                if !name.is_empty() {
                    device = name.to_string();
                }
            }
        }
    }
    let ssid = parse_host::parse_airport_ssid(&cmd::run_out(
        "networksetup",
        &["-getairportnetwork", &device],
    ));
    if !ssid.is_empty() {
        format!("{ssid} ({device})")
    } else {
        String::new()
    }
}

pub(crate) fn wallpaper() -> String {
    let path = cmd::run_out(
        "osascript",
        &[
            "-e",
            "tell application \"System Events\" to get picture of current desktop",
        ],
    );
    if path.contains('/') {
        path
    } else {
        String::new()
    }
}

pub(crate) fn login_manager() -> String {
    "loginwindow".to_string()
}

pub(crate) fn player() -> String {
    tools::players_from_names(&unix_host::ps_names())
}

pub(crate) fn libc() -> String {
    if crate::util::file_exists("/usr/lib/libSystem.B.dylib") {
        "libSystem".to_string()
    } else {
        String::new()
    }
}

fn darwin_usb() -> Vec<String> {
    let mut names = parse_host::usb_product_names(&profiler("SPUSBDataType"));
    if ioreg_contains("Apple Internal Keyboard / Trackpad") || ioreg_contains("AppleHIDKeyboard") {
        names.insert(0, "Apple Internal Keyboard".to_string());
    }
    names
}

fn filter_names(names: &[String], words: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for name in names {
        let lower = name.to_lowercase();
        if words.iter().any(|word| lower.contains(word)) {
            out.push(name.clone());
        }
    }
    out
}

fn ioreg_contains(name: &str) -> bool {
    let text = IOREG.get_or_init(|| cmd::run_out("ioreg", &["-r", "-c", "IOHIDDevice"]));
    text.contains(name)
}
