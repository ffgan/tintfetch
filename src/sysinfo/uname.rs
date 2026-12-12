//! uname answers, from the syscall when the kernel exposes it.

#[cfg(target_os = "linux")]
use std::sync::OnceLock;

use crate::util::command_output;

pub(crate) fn uname(flags: &str) -> String {
    if let Some(s) = uname_fast(flags) {
        return s;
    }
    match command_output("uname", &[flags]) {
        Ok(out) => String::from_utf8_lossy(&out).trim().to_string(),
        Err(err) => {
            if cfg!(windows) {
                return String::new();
            }
            eprintln!("Failed to run uname {flags}: {err}");
            std::process::exit(1);
        }
    }
}

#[cfg(any(windows, test))]
pub(crate) fn uname_machine(goarch: &str) -> String {
    match goarch {
        "amd64" | "x86_64" => "x86_64".into(),
        "386" | "x86" => "i686".into(),
        "arm64" | "aarch64" => "aarch64".into(),
        "arm" => "armv7l".into(),
        other => other.to_string(),
    }
}

#[cfg(target_os = "linux")]
fn uname_fast(command: &str) -> Option<String> {
    let u = load_uts()?;
    Some(match command {
        "-s" => u.sysname.clone(),
        "-r" => u.release.clone(),
        "-m" => u.machine.clone(),
        "-n" => u.nodename.clone(),
        "-v" => u.version.clone(),
        "-srm" => format!("{} {} {}", u.sysname, u.release, u.machine),
        "-o" => {
            if u.sysname == "Linux" {
                "GNU/Linux".into()
            } else {
                return None;
            }
        }
        _ => return None,
    })
}

#[cfg(all(not(target_os = "linux"), not(windows)))]
fn uname_fast(_command: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn uname_fast(command: &str) -> Option<String> {
    Some(match command {
        "-s" | "-o" => "Windows_NT".into(),
        "-r" | "-v" => {
            let mut ver =
                super::windows::windows_kernel_version(&super::windows::windows_current_version());
            if ver.is_empty() {
                ver = "0".into();
            }
            ver
        }
        "-m" | "-p" => uname_machine(std::env::consts::ARCH),
        "-n" => super::title::system_hostname().unwrap_or_else(|| "localhost".into()),
        "-srm" => {
            let sys = uname_fast("-s").unwrap_or_default();
            let rel = uname_fast("-r").unwrap_or_default();
            let mach = uname_fast("-m").unwrap_or_default();
            format!("{sys} {rel} {mach}")
        }
        _ => return None,
    })
}

#[cfg(target_os = "linux")]
struct Uts {
    sysname: String,
    nodename: String,
    release: String,
    version: String,
    machine: String,
}

#[cfg(target_os = "linux")]
fn load_uts() -> Option<&'static Uts> {
    static CACHE: OnceLock<Option<Uts>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut buf = unsafe { std::mem::zeroed::<libc::utsname>() };
            let rc = unsafe { libc::uname(&mut buf) };
            if rc != 0 {
                return None;
            }
            Some(Uts {
                sysname: c_field(&buf.sysname),
                nodename: c_field(&buf.nodename),
                release: c_field(&buf.release),
                version: c_field(&buf.version),
                machine: c_field(&buf.machine),
            })
        })
        .as_ref()
}

#[cfg(target_os = "linux")]
fn c_field(field: &[libc::c_char]) -> String {
    let mut bytes = Vec::with_capacity(field.len());
    for &c in field {
        if c == 0 {
            break;
        }
        bytes.push(c as u8);
    }
    latin1(&bytes)
}

/// Each C byte becomes a Latin-1 scalar, so a value such as 0xE9 stays U+00E9
/// instead of being replaced. Go's utsname strings are raw bytes.
#[cfg(any(test, target_os = "linux"))]
fn latin1(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

/// Both element widths show up in Go's `syscall.Utsname` depending on arch.
#[cfg(test)]
pub(crate) fn uts_string_i8(a: &[i8; 65]) -> String {
    let mut b = Vec::new();
    for &c in a {
        if c == 0 {
            break;
        }
        b.push(c as u8);
    }
    latin1(&b)
}

#[cfg(test)]
pub(crate) fn uts_string_u8(a: &[u8; 65]) -> String {
    let mut b = Vec::new();
    for &c in a {
        if c == 0 {
            break;
        }
        b.push(c);
    }
    latin1(&b)
}
