//! Kernel line.

use super::os::{HAIKU, INTERIX, SOLARIS, WINDOWS};
use super::uname::uname;
use crate::util::{OFF, ON};

pub(crate) struct KernelQuery<'a> {
    pub os_arch: &'a str,
    pub distro_shorthand: &'a str,
    pub kernel_shorthand: &'a str,
    pub ascii_distro: &'a str,
    pub os_name: &'a str,
    pub kernel_version: &'a str,
    pub kernel_name: &'a str,
    pub kernel_machine: &'a str,
}

pub(crate) fn kernel(q: KernelQuery<'_>) -> String {
    if q.os_name.contains("AIX") || q.os_name.contains("IRIX") {
        return String::new();
    }
    match q.os_name {
        HAIKU => return uname("-v"),
        WINDOWS => {
            let ver =
                super::windows::windows_kernel_version(&super::windows::windows_current_version());
            if ver.is_empty() || q.kernel_shorthand == "tiny" {
                return ver;
            }
            return format!("WIN32_NT {ver}");
        }
        SOLARIS => {
            let ver = uname("-v");
            if solaris_11_early(&ver) {
                return String::new();
            }
            return ver;
        }
        INTERIX => {
            return format!("{} {} {}", q.kernel_version, q.kernel_machine, uname("-v"));
        }
        _ => {}
    }
    let mut kernel = match q.kernel_shorthand {
        ON => q.kernel_version.to_string(),
        OFF => format!("{} {}", q.kernel_name, q.kernel_version),
        _ => String::new(),
    };
    if q.os_name.contains("BSD") || q.os_name.contains("MINIX") {
        let (distro, _) = super::distro::distro(
            q.os_name,
            q.os_arch,
            q.kernel_machine,
            q.distro_shorthand,
            q.ascii_distro,
        );
        if distro.contains(q.kernel_name) {
            kernel = if q.distro_shorthand == ON || q.distro_shorthand == "tiny" {
                q.kernel_version.to_string()
            } else {
                String::new()
            };
        }
    }
    kernel
}

fn solaris_11_early(ver: &str) -> bool {
    let b = ver.as_bytes();
    if b.len() != 4 || &b[..3] != b"11." {
        return false;
    }
    matches!(b[3], b'0' | b'1' | b'2' | b'3')
}
