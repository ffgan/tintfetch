//! Hardware model line.

use super::os::{
    self, AIX, DARWIN, FREEMINT, ILLUMOS, IPHONE, LINUX, MACOS, MAC_OS_X, RAVYNOS, SOLARIS, WINDOWS,
};
use super::runtime;
use super::text::clean_model_name;
use super::windows;
use crate::util;

pub(crate) fn model(os_name: &str, kernel_name: &str, kernel_machine: &str) -> String {
    // The original macOS branch only special-cases 10.4 and 10.5, and the
    // version it compares against is the placeholder left in that probe.
    let osx_version = "xx";
    let mut model = String::new();
    match os_name {
        LINUX => {
            model = runtime::pick_host(&runtime::linux_host_input());
            if model.trim().is_empty() {
                let virt = util::run_command("systemd-detect-virt", &[]);
                if !virt.is_empty() && virt != "none" && virt != "container" {
                    model = virt.to_uppercase();
                }
            }
        }
        MAC_OS_X | MACOS | RAVYNOS | DARWIN => {
            let arch = util::run_command("arch", &[]);
            let mut hackintosh = false;
            if arch != "arm64" {
                let out = util::run_command("kextstat", &[]);
                if out.contains("FakeSMC") || out.contains("VirtualSMC") {
                    hackintosh = true;
                }
            }
            if hackintosh {
                model = format!(
                    "Hackintosh (SMBIOS: {})",
                    util::run_command("sysctl", &["-n", "hw.model"])
                );
            } else if osx_version.starts_with("10.4") || osx_version.starts_with("10.5") {
                let line = util::run_command("system_profiler", &["SPHardwareDataType"]);
                if let Some(rest) = machine_name(&line) {
                    model = format!(
                        "{} ({})",
                        rest.trim(),
                        util::run_command("sysctl", &["-n", "hw.model"])
                    );
                }
            } else {
                model = util::run_command("sysctl", &["-n", "hw.model"]);
            }
        }
        IPHONE => model = runtime::iphone_name(kernel_machine),
        "BSD" | "MINIX" | "FreeBSD" | "OpenBSD" | "NetBSD" | "DragonFly" | "Bitrig" => {
            if kernel_name == "FreeBSD" {
                model = util::run_command("kenv", &["smbios.system.version"]);
            } else {
                model = util::run_command("sysctl", &["-n", "hw.vendor", "hw.product"]);
            }
        }
        WINDOWS => {
            let mut text = windows::read_windows_bios();
            if text.is_empty() {
                text = util::run_command(
                    "reg.exe",
                    &["query", r"HKLM\HARDWARE\DESCRIPTION\System\BIOS"],
                );
            }
            model = windows::windows_hardware_model(&text);
        }
        SOLARIS | ILLUMOS => {
            let raw = util::run_command("prtconf", &["-b"]);
            model = banner_name(&raw).unwrap_or(raw);
            let virt = util::run_command("/usr/bin/uname", &["-V"]);
            if !virt.is_empty() && virt != "non-virtualized" {
                if model.is_empty() {
                    model = util::run_command("uname", &["-i"]);
                }
                model = format!("{model} ({virt})");
            }
        }
        AIX => model = util::run_command("/usr/bin/uname", &["-M"]),
        FREEMINT => {
            model = util::run_command("sysctl", &["-n", "hw.model"]);
            model = model.replace("(_MCH *)", "");
        }
        "Interix" => {
            model = util::run_command(
                "/dev/fs/C/Windows/System32/wbem/WMIC.exe",
                &["computersystem", "get", "manufacturer,model"],
            );
            model = model.replace("Manufacturer", "").replace("Model", "");
        }
        _ => {
            if os::is_bsd_family(os_name) {
                if kernel_name == "FreeBSD" || os_name == "FreeBSD" {
                    model = util::run_command("kenv", &["smbios.system.version"]);
                } else {
                    model = util::run_command("sysctl", &["-n", "hw.vendor", "hw.product"]);
                }
            }
        }
    }
    model = clean_model_name(&model);
    if model.starts_with("Standard PC") {
        model = format!("KVM/QEMU ({model})");
    } else if model.starts_with("OpenBSD") {
        model = format!("vmm ({model})");
    }
    model.trim().to_string()
}

fn machine_name(text: &str) -> Option<String> {
    for line in text.split('\n') {
        let lower = line.to_lowercase();
        if let Some(idx) = lower.find("machine name:") {
            let rest = line[idx + "machine name:".len()..].trim();
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }
    None
}

fn banner_name(text: &str) -> Option<String> {
    for line in text.split('\n') {
        let lower = line.to_lowercase();
        if let Some(idx) = lower.find("banner-name:") {
            let rest = line[idx + "banner-name:".len()..].trim();
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }
    None
}
