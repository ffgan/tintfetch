//! Windows registry text and the Win32 calls that feed it.

use std::sync::OnceLock;

use crate::util;
#[cfg(windows)]
use crate::util::{HKCU, HKLM};

pub(crate) fn reg_value(out: &str, name: &str) -> String {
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

pub(crate) fn reg_number(s: &str) -> String {
    let s = s.trim();
    if s.len() > 2 && s[..2].eq_ignore_ascii_case("0x") {
        if let Ok(n) = u64::from_str_radix(&s[2..], 16) {
            return n.to_string();
        }
    }
    s.to_string()
}

pub(crate) fn count_reg_subkeys(out: &str) -> i32 {
    let mut n = 0;
    let mut seen = std::collections::HashSet::new();
    let mut parent = String::new();
    for line in out.split('\n') {
        let line = line.trim();
        if !line.starts_with("HKEY_") {
            continue;
        }
        if parent.is_empty() {
            parent = line.to_string();
            continue;
        }
        if line == parent || seen.contains(line) {
            continue;
        }
        seen.insert(line.to_string());
        n += 1;
    }
    n
}

pub(crate) fn build_at_least(build: &str, min: i32) -> bool {
    let mut n = 0i32;
    let mut seen = false;
    for r in build.trim().chars() {
        if !r.is_ascii_digit() {
            break;
        }
        seen = true;
        n = n.saturating_mul(10).saturating_add((r as u8 - b'0') as i32);
    }
    seen && n >= min
}

pub(crate) fn windows_product(product: &str, build: &str) -> String {
    let mut product = product.trim().to_string();
    if let Some(rest) = product.strip_prefix("Microsoft ") {
        product = rest.to_string();
    }
    if product.contains("Windows 10") && build_at_least(build, 22000) {
        product = product.replacen("Windows 10", "Windows 11", 1);
    }
    product.trim().to_string()
}

pub(crate) fn windows_art(product: &str) -> String {
    let low = product.to_lowercase();
    if low.contains("windows 11") || low == "windows11" {
        "Windows 11".into()
    } else if low.contains("windows 10")
        || low.contains("windows 8")
        || low == "windows10"
        || low == "windows8"
    {
        "Windows 10".into()
    } else if low.contains("windows 95") || low.contains("windows95") || low.contains("win95") {
        "Windows95".into()
    } else {
        "Windows".into()
    }
}

pub(crate) fn windows_release_code(text: &str) -> String {
    super::text::first_non_empty(&[
        &reg_value(text, "DisplayVersion"),
        &reg_value(text, "CSDVersion"),
        &reg_value(text, "ReleaseId"),
    ])
}

pub(crate) fn windows_distro_name(text: &str, branded: &str) -> String {
    let build = reg_value(text, "CurrentBuildNumber");
    let mut product = branded.trim().to_string();
    if product.is_empty() {
        product = reg_value(text, "ProductName");
    }
    product = windows_product(&product, &build);
    let code = windows_release_code(text);
    if !code.is_empty() && !product.contains(&code) {
        product.push_str(" (");
        product.push_str(&code);
        product.push(')');
    }
    product.trim().to_string()
}

pub(crate) fn windows_kernel_version(text: &str) -> String {
    let build = reg_value(text, "CurrentBuildNumber");
    if build.is_empty() {
        return String::new();
    }
    let mut major = reg_number(&reg_value(text, "CurrentMajorVersionNumber"));
    let mut minor = reg_number(&reg_value(text, "CurrentMinorVersionNumber"));
    if major.is_empty() || minor.is_empty() {
        let current = reg_value(text, "CurrentVersion");
        let parts: Vec<&str> = current.split('.').collect();
        if major.is_empty() && !parts.is_empty() {
            major = parts[0].to_string();
        }
        if minor.is_empty() && parts.len() > 1 {
            minor = parts[1].to_string();
        }
    }
    if major.is_empty() {
        major = "10".into();
    }
    if minor.is_empty() {
        minor = "0".into();
    }
    let mut ver = format!("{major}.{minor}.{build}");
    let ubr = reg_number(&reg_value(text, "UBR"));
    if !ubr.is_empty() {
        ver.push('.');
        ver.push_str(&ubr);
    }
    ver
}

pub(crate) fn windows_hardware_model(text: &str) -> String {
    let vendor = reg_value(text, "SystemManufacturer");
    let vendor = vendor.trim();
    let product = reg_value(text, "SystemProductName");
    let product = product.trim();
    if !vendor.is_empty() && !product.is_empty() {
        format!("{vendor} {product}")
    } else if !product.is_empty() {
        product.to_string()
    } else {
        vendor.to_string()
    }
}

pub(crate) fn windows_current_version() -> String {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let text = read_windows_current_version();
            if !text.trim().is_empty() {
                text
            } else {
                util::run_command(
                    "reg.exe",
                    &[
                        "query",
                        r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                    ],
                )
            }
        })
        .clone()
}

pub(crate) fn read_windows_bios() -> String {
    read_windows_bios_impl()
}

pub(crate) fn windows_long_name() -> String {
    windows_long_name_impl()
}

pub(crate) fn windows_core_label() -> String {
    windows_core_label_impl()
}

#[cfg(any(windows, test))]
pub(crate) fn core_label_from_buffer(buf: &[u8]) -> String {
    let mask_size = std::mem::size_of::<usize>();
    let stride = if mask_size == 4 { 12 } else { 16 };
    let mut counts: std::collections::HashMap<u8, i32> = std::collections::HashMap::new();
    let mut off = 0;
    while off + 32 <= buf.len() {
        let rel = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
        let size = u32::from_le_bytes(buf[off + 4..off + 8].try_into().unwrap()) as usize;
        if size < 32 || off + size > buf.len() {
            break;
        }
        if rel == 0 {
            let class = buf[off + 9];
            let groups = u16::from_le_bytes(buf[off + 30..off + 32].try_into().unwrap()) as usize;
            let mut n = 0i32;
            for g in 0..groups {
                let start = off + 32 + g * stride;
                if start + mask_size > off + size || start + mask_size > buf.len() {
                    break;
                }
                let mask = if mask_size == 8 {
                    u64::from_le_bytes(buf[start..start + 8].try_into().unwrap())
                } else {
                    u32::from_le_bytes(buf[start..start + 4].try_into().unwrap()) as u64
                };
                n += mask.count_ones() as i32;
            }
            if n > 0 {
                *counts.entry(class).or_insert(0) += n;
            }
        }
        off += size;
    }
    if counts.len() < 2 {
        return String::new();
    }
    let mut classes: Vec<u8> = counts.keys().copied().collect();
    classes.sort_by(|a, b| b.cmp(a));
    classes
        .into_iter()
        .map(|class| counts[&class].to_string())
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(windows)]
fn hive_name(root: usize) -> &'static str {
    if root == HKCU {
        "CURRENT_USER"
    } else {
        "LOCAL_MACHINE"
    }
}

#[cfg(windows)]
fn reg_text(root: usize, path: &str, strings: &[&str], dwords: &[&str]) -> String {
    let mut b = format!("HKEY_{}\\{path}\n", hive_name(root));
    let mut wrote = false;
    for name in strings {
        if let Some(v) = util::reg_string(root, path, name) {
            b.push_str(&format!("    {name}    REG_SZ    {v}\n"));
            wrote = true;
        }
    }
    for name in dwords {
        if let Some(v) = util::reg_uint(root, path, name) {
            b.push_str(&format!("    {name}    REG_DWORD    0x{v:x}\n"));
            wrote = true;
        }
    }
    if wrote {
        b
    } else {
        String::new()
    }
}

#[cfg(not(windows))]
fn read_windows_current_version() -> String {
    String::new()
}

#[cfg(not(windows))]
fn read_windows_bios_impl() -> String {
    String::new()
}

#[cfg(not(windows))]
fn windows_long_name_impl() -> String {
    String::new()
}

#[cfg(not(windows))]
fn windows_core_label_impl() -> String {
    String::new()
}

#[cfg(windows)]
fn read_windows_current_version() -> String {
    reg_text(
        HKLM,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        &[
            "ProductName",
            "DisplayVersion",
            "CSDVersion",
            "ReleaseId",
            "CurrentBuildNumber",
            "CurrentVersion",
        ],
        &[
            "CurrentMajorVersionNumber",
            "CurrentMinorVersionNumber",
            "UBR",
        ],
    )
}

#[cfg(windows)]
fn read_windows_bios_impl() -> String {
    reg_text(
        HKLM,
        r"HARDWARE\DESCRIPTION\System\BIOS",
        &["SystemManufacturer", "SystemProductName"],
        &[],
    )
}

#[cfg(windows)]
fn utf16_buf_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(windows)]
fn windows_long_name_impl() -> String {
    let format = util::utf16z("%WINDOWS_LONG%");
    let ret = unsafe {
        util::win_call(
            "winbrand.dll",
            "BrandingFormatString",
            &[format.as_ptr() as usize],
        )
    };
    if ret == 0 {
        return String::new();
    }
    let mut dst = vec![0u16; 512];
    let r = unsafe {
        util::win_call(
            "kernel32.dll",
            "lstrcpynW",
            &[dst.as_mut_ptr() as usize, ret, dst.len()],
        )
    };
    unsafe {
        util::win_call("kernel32.dll", "GlobalFree", &[ret]);
    }
    if r == 0 {
        String::new()
    } else {
        utf16_buf_to_string(&dst)
    }
}

#[cfg(windows)]
fn windows_core_label_impl() -> String {
    let mut n: u32 = 0;
    unsafe {
        util::win_call(
            "kernel32.dll",
            "GetLogicalProcessorInformationEx",
            &[0, 0, &mut n as *mut u32 as usize],
        );
    }
    if n == 0 || n > (1 << 20) {
        return String::new();
    }
    let mut buf = vec![0u8; n as usize];
    let r = unsafe {
        util::win_call(
            "kernel32.dll",
            "GetLogicalProcessorInformationEx",
            &[0, buf.as_mut_ptr() as usize, &mut n as *mut u32 as usize],
        )
    };
    if r == 0 || n as usize > buf.len() {
        return String::new();
    }
    core_label_from_buffer(&buf[..n as usize])
}

#[cfg(windows)]
pub(crate) fn memory_status() -> Option<(u64, u64, u64, u64, u64, u64)> {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    let r = unsafe {
        util::win_call(
            "kernel32.dll",
            "GlobalMemoryStatusEx",
            [&mut status as *mut MemoryStatusEx as usize].as_slice(),
        )
    };
    if r == 0 {
        return None;
    }
    Some((
        status.total_phys,
        status.avail_phys,
        status.total_page_file,
        status.avail_page_file,
        status.total_virtual,
        status.avail_virtual,
    ))
}

#[cfg(windows)]
pub(crate) fn tick_count_seconds() -> Option<i64> {
    let ms = unsafe { util::win_call("kernel32.dll", "GetTickCount64", &[]) };
    if ms == 0 {
        None
    } else {
        Some((ms as i64) / 1000)
    }
}

#[cfg(windows)]
pub(crate) fn pagefile_bytes() -> Option<(i64, i64)> {
    let mut buf = vec![0u8; 8192];
    let mut need: u32 = 0;
    let status = unsafe {
        util::win_call(
            "ntdll.dll",
            "NtQuerySystemInformation",
            &[
                18,
                buf.as_mut_ptr() as usize,
                buf.len(),
                &mut need as *mut u32 as usize,
            ],
        )
    };
    if status != 0 {
        return None;
    }
    let page = system_page_size() as u64;
    let mut used = 0u64;
    let mut total = 0u64;
    let mut off = 0;
    while off + 16 <= buf.len() {
        let next = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap()) as usize;
        let pages_used = u32::from_le_bytes(buf[off + 4..off + 8].try_into().unwrap());
        let pages_total = u32::from_le_bytes(buf[off + 12..off + 16].try_into().unwrap());
        used += u64::from(pages_used) * page;
        total += u64::from(pages_total) * page;
        if next < 16 || off + next > buf.len() {
            break;
        }
        off += next;
    }
    if total == 0 {
        None
    } else {
        Some((used as i64, total as i64))
    }
}

#[cfg(windows)]
fn system_page_size() -> u32 {
    let mut info = [0u8; 64];
    unsafe {
        util::win_call(
            "kernel32.dll",
            "GetSystemInfo",
            &[info.as_mut_ptr() as usize],
        );
    }
    let n = u32::from_le_bytes(info[4..8].try_into().unwrap());
    if n == 0 {
        4096
    } else {
        n
    }
}

#[cfg(windows)]
pub(crate) fn utf16_z_call_string(buf: &[u16]) -> String {
    utf16_buf_to_string(buf)
}
