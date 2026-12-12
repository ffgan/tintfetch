//! Windows fallbacks. Win32 calls go through `util::win_call`.

use std::collections::{HashMap, HashSet};
use std::thread;

use super::cmd;
use super::format::{self, NetCounter};
use super::parse;
use super::parse_host;
use super::smbios;
use super::state;
use super::tools;
use crate::util::{self, HKCU, HKLM};

fn empty() -> String {
    String::new()
}

fn low32(value: usize) -> usize {
    (value as u32) as usize
}

fn read_u32(buf: &[u8], off: usize) -> u32 {
    if off + 4 > buf.len() {
        return 0;
    }
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn read_u64(buf: &[u8], off: usize) -> u64 {
    if off + 8 > buf.len() {
        return 0;
    }
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap_or([0; 8]))
}

pub(crate) fn board() -> String {
    smbios::parse_smbios_ids(&raw_smbios()).board()
}

pub(crate) fn chassis() -> String {
    smbios::parse_smbios_ids(&raw_smbios()).chassis()
}

fn raw_smbios() -> Vec<u8> {
    const RSMB: usize = 0x5253_4D42;
    let n = low32(unsafe {
        util::win_call("kernel32.dll", "GetSystemFirmwareTable", &[RSMB, 0, 0, 0])
    });
    if n < 8 {
        return Vec::new();
    }
    let mut buf = vec![0u8; n];
    let r = low32(unsafe {
        util::win_call(
            "kernel32.dll",
            "GetSystemFirmwareTable",
            &[RSMB, 0, buf.as_mut_ptr() as usize, buf.len()],
        )
    });
    if r < 8 || r > buf.len() {
        return Vec::new();
    }
    buf.truncate(r);
    buf.split_off(8)
}

fn firmware_var(name: &str) -> Vec<u8> {
    let name = util::utf16z(name);
    let guid = util::utf16z("{8be4df61-93ca-11d2-aa0d-00e098032b8c}");
    let mut buf = vec![0u8; 4096];
    let r = low32(unsafe {
        util::win_call(
            "kernel32.dll",
            "GetFirmwareEnvironmentVariableW",
            &[
                name.as_ptr() as usize,
                guid.as_ptr() as usize,
                buf.as_mut_ptr() as usize,
                buf.len(),
            ],
        )
    });
    if r == 0 || r > buf.len() {
        return Vec::new();
    }
    buf.truncate(r);
    buf
}

pub(crate) fn bootmgr() -> String {
    let current = firmware_var("BootCurrent");
    if current.len() < 2 {
        return String::new();
    }
    let mut wrapped = vec![0, 0, 0, 0];
    wrapped.extend_from_slice(&current);
    let Some(order) = parse::parse_boot_order(&wrapped) else {
        return String::new();
    };
    let mut named = vec![0, 0, 0, 0];
    named.extend(firmware_var(&format!("Boot{order:04X}")));
    let mut name = parse::parse_boot_name(&named);
    if name.is_empty() {
        name = format!("Boot{order:04X}");
    }
    let secure = firmware_var("SecureBoot");
    if !secure.is_empty() && secure[0] == 1 {
        format!("{name} (Secure Boot)")
    } else {
        name
    }
}

pub(crate) fn brightness() -> String {
    let script = "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.CurrentBrightness)%\" }) -join [char]10";
    let text = cmd::run_out(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", script],
    )
    .replace('\0', "");
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let line = line.trim();
        if line.ends_with('%') && line != "%" {
            lines.push(line.to_string());
        }
    }
    format::join_lines(lines)
}

pub(crate) fn camera() -> String {
    format::join_lines(pnp_devices(CLASS_CAMERA, None))
}

pub(crate) fn bluetooth_radio() -> String {
    format::join_lines(pnp_devices(CLASS_BLUETOOTH, None))
}

pub(crate) fn cpu_cache() -> String {
    let mut size = 0u32;
    unsafe {
        util::win_call(
            "kernel32.dll",
            "GetLogicalProcessorInformation",
            &[0, &mut size as *mut u32 as usize],
        );
    }
    if size == 0 {
        return String::new();
    }
    let mut buf = vec![0u8; size as usize];
    let r = unsafe {
        util::win_call(
            "kernel32.dll",
            "GetLogicalProcessorInformation",
            &[buf.as_mut_ptr() as usize, &mut size as *mut u32 as usize],
        )
    };
    if r == 0 || size as usize > buf.len() {
        return String::new();
    }
    buf.truncate(size as usize);
    let ptr = std::mem::size_of::<usize>();
    let (stride, cache_at) = if ptr == 8 { (32, 16) } else { (24, 8) };
    let mut items = Vec::new();
    let mut off = 0;
    while off + stride <= buf.len() {
        let rel = read_u32(&buf, off + ptr);
        if rel == 2 {
            let base = off + cache_at;
            if base + 12 > buf.len() {
                break;
            }
            let level = buf[base] as i32;
            let size_bytes = read_u32(&buf, base + 4);
            let kind_n = read_u32(&buf, base + 8);
            let kind = match kind_n {
                1 => "I",
                2 => "D",
                3 => "T",
                _ => "U",
            };
            if (1..=4).contains(&level) && size_bytes != 0 {
                items = format::add_cache(items, level, u64::from(size_bytes), kind);
            }
        }
        off += stride;
    }
    format::summarize_cache(items)
}

pub(crate) fn cpu_usage() -> String {
    format::usage_from_samples(|| {
        let (idle, kernel, user) = system_times()?;
        if kernel < idle {
            return None;
        }
        let in_use = user + (kernel - idle);
        Some(parse::CpuSample {
            in_use,
            total: in_use + idle,
        })
    })
}

fn system_times() -> Option<(u64, u64, u64)> {
    let mut idle = 0u64;
    let mut kernel = 0u64;
    let mut user = 0u64;
    let r = unsafe {
        util::win_call(
            "kernel32.dll",
            "GetSystemTimes",
            &[
                &mut idle as *mut u64 as usize,
                &mut kernel as *mut u64 as usize,
                &mut user as *mut u64 as usize,
            ],
        )
    };
    if r == 0 {
        None
    } else {
        Some((idle, kernel, user))
    }
}

pub(crate) fn loadavg() -> String {
    empty()
}

pub(crate) fn dns() -> String {
    let mut list = Vec::new();
    for root in [
        r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces",
        r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces",
    ] {
        let Some(ids) = util::reg_subkeys(HKLM, root) else {
            continue;
        };
        for id in ids {
            let path = format!(r"{root}\{id}");
            let mut raw = util::reg_string(HKLM, &path, "NameServer").unwrap_or_default();
            if raw.trim().is_empty() {
                raw = util::reg_string(HKLM, &path, "DhcpNameServer").unwrap_or_default();
            }
            list.extend(parse_host::parse_dns_list(&raw));
        }
    }
    format::join_lines(list)
}

pub(crate) fn init_system() -> String {
    for proc in query_processes() {
        if proc.ppid != 4 {
            continue;
        }
        let mut name = proc.name;
        if let Some(stripped) = name.strip_suffix(".exe") {
            name = stripped.to_string();
        }
        if let Some(stripped) = name.strip_suffix(".EXE") {
            name = stripped.to_string();
        }
        if !name.is_empty() {
            return name;
        }
    }
    String::new()
}

pub(crate) fn keyboard() -> String {
    format::join_lines(pnp_devices(CLASS_KEYBOARD, None))
}

pub(crate) fn gamepad() -> String {
    format::join_lines(pnp_devices(CLASS_HID, Some(parse_host::looks_like_gamepad)))
}

pub(crate) fn mouse() -> String {
    format::join_lines(pnp_devices(CLASS_MOUSE, None))
}

pub(crate) fn processes() -> String {
    let procs = query_processes();
    if procs.is_empty() {
        return String::new();
    }
    let mut n = 0u64;
    let mut threads = 0u64;
    for proc in procs {
        if proc.ppid == 0 {
            continue;
        }
        n += 1;
        threads += u64::from(proc.threads);
    }
    format::format_processes(n, threads, true)
}

pub(crate) fn top() -> String {
    let first = query_processes();
    if first.is_empty() {
        return String::new();
    }
    let pause = state::usage_pause();
    if pause > std::time::Duration::ZERO {
        thread::sleep(pause);
    }
    let second = query_processes();
    let mut prev = HashMap::new();
    for proc in &first {
        prev.insert(proc.pid, proc.cpu);
    }
    struct Rank {
        name: String,
        delta: i64,
    }
    let mut ranks = Vec::new();
    let use_list = if second.is_empty() { &first } else { &second };
    for proc in use_list {
        if proc.ppid == 0 || proc.name.is_empty() {
            continue;
        }
        let mut delta = proc.cpu;
        if let Some(old) = prev.get(&proc.pid) {
            if proc.cpu >= *old {
                delta = proc.cpu - old;
            }
        }
        let mut name = proc.name.clone();
        if let Some(i) = name.rfind(['/', '\\']) {
            name = name[i + 1..].to_string();
        }
        ranks.push(Rank { name, delta });
    }
    ranks.sort_by(|a, b| b.delta.cmp(&a.delta));
    if ranks.len() > 5 {
        ranks.truncate(5);
    }
    format::join_lines(ranks.into_iter().map(|rank| rank.name))
}

pub(crate) fn sound() -> String {
    const BASE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
    let Some(ids) = util::reg_subkeys(HKLM, BASE) else {
        return String::new();
    };
    let mut lines = Vec::new();
    for id in ids {
        let Some(state) = util::reg_uint(HKLM, &format!(r"{BASE}\{id}"), "DeviceState") else {
            continue;
        };
        if state != 1 {
            continue;
        }
        let props = format!(r"{BASE}\{id}\Properties");
        let mut desc = util::reg_string(HKLM, &props, "{b3f8fa53-0004-438e-9003-51a46e139bfc},6")
            .unwrap_or_default();
        if desc.is_empty() {
            desc = util::reg_string(HKLM, &props, "{a45c254e-df1c-4efd-8020-67d146a850e0},2")
                .unwrap_or_default();
        }
        let desc = parse_host::clean_pnp_desc(&desc);
        if !desc.is_empty() {
            lines.push(desc);
        }
    }
    format::join_lines(lines)
}

pub(crate) fn tpm() -> String {
    let mut info = [0u32; 4];
    let r = unsafe {
        util::win_call(
            "tbs.dll",
            "Tbsi_GetDeviceInfo",
            &[std::mem::size_of_val(&info), info.as_mut_ptr() as usize],
        )
    };
    if low32(r) != 0 {
        return String::new();
    }
    let version = match info[1] {
        1 => "1.2",
        2 => "2.0",
        _ => return String::new(),
    };
    let kind = match info[2] {
        1 => "MMIO",
        2 => "TrustZone",
        3 => "HW",
        4 => "emulator",
        5 => "SPB",
        _ => "",
    };
    if kind.is_empty() {
        format!("TPM {version}")
    } else {
        format!("TPM {version} ({kind})")
    }
}

pub(crate) fn physical_memory() -> String {
    format::join_lines(smbios::parse_memory_devices(&raw_smbios()))
}

pub(crate) fn physical_disk() -> String {
    let mut disks = query_disks(false);
    if disks.is_empty() {
        disks = cim_disks();
    }
    let mut lines = Vec::new();
    for disk in disks {
        if disk.size == 0 {
            lines.push(disk.name);
            continue;
        }
        lines.push(format!(
            "{} ({})",
            disk.name,
            format::format_bytes(disk.size)
        ));
    }
    format::join_lines(lines)
}

pub(crate) fn disk_io() -> String {
    let first = query_disks(true);
    let got_io = first.iter().any(|disk| disk.have_io);
    if !got_io {
        return cim_disk_io();
    }
    let span = state::io_sample();
    let mut second = HashMap::new();
    if span > std::time::Duration::ZERO {
        thread::sleep(span);
        for disk in query_disks(true) {
            second.insert(disk.name.clone(), disk);
        }
    }
    let seconds = format::seconds(span);
    let mut lines = Vec::new();
    for disk in first {
        let (read, write) = if span > std::time::Duration::ZERO {
            let Some(nxt) = second.get(&disk.name) else {
                continue;
            };
            let read = if nxt.read >= disk.read {
                nxt.read - disk.read
            } else {
                0
            };
            let write = if nxt.write >= disk.write {
                nxt.write - disk.write
            } else {
                0
            };
            (read, write)
        } else {
            (disk.read, disk.write)
        };
        lines.push(format::format_disk_rate(&disk.name, read, write, seconds));
    }
    format::join_lines(lines)
}

struct WinDisk {
    name: String,
    size: u64,
    read: u64,
    write: u64,
    have_io: bool,
}

fn query_disks(counters: bool) -> Vec<WinDisk> {
    let mut out = Vec::new();
    for i in 0..32 {
        let wide = util::utf16z(&format!(r"\\.\PhysicalDrive{i}"));
        let handle = unsafe {
            util::win_call(
                "kernel32.dll",
                "CreateFileW",
                &[wide.as_ptr() as usize, 0x80, 3, 0, 3, 0, 0],
            )
        };
        if handle == 0 || handle == usize::MAX {
            if i == 0 {
                continue;
            }
            break;
        }
        let mut disk = WinDisk {
            name: format!("PhysicalDrive{i}"),
            size: 0,
            read: 0,
            write: 0,
            have_io: false,
        };
        let mut geom = vec![0u8; 256];
        let mut got = 0u32;
        let r = unsafe {
            util::win_call(
                "kernel32.dll",
                "DeviceIoControl",
                &[
                    handle,
                    0x700A0,
                    0,
                    0,
                    geom.as_mut_ptr() as usize,
                    geom.len(),
                    &mut got as *mut u32 as usize,
                    0,
                ],
            )
        };
        if r != 0 && got >= 32 {
            disk.size = read_u64(&geom, 24);
        }
        let mut desc = vec![0u8; 1024];
        let query = vec![0u8; 12];
        let r = unsafe {
            util::win_call(
                "kernel32.dll",
                "DeviceIoControl",
                &[
                    handle,
                    0x2D1400,
                    query.as_ptr() as usize,
                    query.len(),
                    desc.as_mut_ptr() as usize,
                    desc.len(),
                    &mut got as *mut u32 as usize,
                    0,
                ],
            )
        };
        if r != 0 && got >= 32 && got as usize <= desc.len() {
            if let Some(name) = storage_name(&desc[..got as usize]) {
                if !name.is_empty() {
                    disk.name = name;
                }
            }
        }
        if counters {
            let mut perf = vec![0u8; 88];
            let r = unsafe {
                util::win_call(
                    "kernel32.dll",
                    "DeviceIoControl",
                    &[
                        handle,
                        0x70020,
                        0,
                        0,
                        perf.as_mut_ptr() as usize,
                        perf.len(),
                        &mut got as *mut u32 as usize,
                        0,
                    ],
                )
            };
            if r != 0 && got >= 16 {
                disk.read = read_u64(&perf, 0);
                disk.write = read_u64(&perf, 8);
                disk.have_io = true;
            }
        }
        unsafe {
            util::win_call("kernel32.dll", "CloseHandle", &[handle]);
        }
        out.push(disk);
    }
    out
}

fn storage_name(desc: &[u8]) -> Option<String> {
    if desc.len() < 20 {
        return None;
    }
    let vendor_at = read_u32(desc, 12) as usize;
    let product_at = read_u32(desc, 16) as usize;
    let vendor = c_string(desc, vendor_at);
    let product = c_string(desc, product_at);
    Some(format!("{vendor} {product}").trim().to_string())
}

fn c_string(buf: &[u8], off: usize) -> String {
    if off == 0 || off >= buf.len() {
        return String::new();
    }
    let end = buf[off..]
        .iter()
        .position(|b| *b == 0)
        .map(|i| off + i)
        .unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[off..end]).trim().to_string()
}

fn cim_disks() -> Vec<WinDisk> {
    let script =
        "Get-CimInstance Win32_DiskDrive | ForEach-Object { '{0}|{1}' -f $_.Model, $_.Size }";
    let text = cmd::run_out(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", script],
    )
    .replace('\0', "");
    let mut out = Vec::new();
    for line in text.split('\n') {
        let Some((name, size_text)) = line.trim().split_once('|') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        out.push(WinDisk {
            name: name.to_string(),
            size: scan_u64(size_text),
            read: 0,
            write: 0,
            have_io: false,
        });
    }
    out
}

fn cim_disk_io() -> String {
    let script = "Get-CimInstance Win32_PerfFormattedData_PerfDisk_PhysicalDisk | ForEach-Object { '{0}|{1}|{2}' -f $_.Name, $_.DiskReadBytesPersec, $_.DiskWriteBytesPersec }";
    let text = cmd::run_out(
        "powershell",
        &["-NoProfile", "-NonInteractive", "-Command", script],
    )
    .replace('\0', "");
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let parts: Vec<&str> = line.trim().split('|').collect();
        if parts.len() != 3 || parts[0].contains("_Total") {
            continue;
        }
        lines.push(format::format_disk_rate(
            parts[0].trim(),
            scan_u64(parts[1]),
            scan_u64(parts[2]),
            1.0,
        ));
    }
    format::join_lines(lines)
}

fn scan_u64(text: &str) -> u64 {
    let text = text.trim();
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    text[..end].parse().unwrap_or(0)
}

pub(crate) fn net_io() -> String {
    let first = read_if_table();
    if first.is_empty() {
        return String::new();
    }
    let span = state::io_sample();
    let second = if span > std::time::Duration::ZERO {
        thread::sleep(span);
        read_if_table()
    } else {
        first.clone()
    };
    format::format_counter_rates(&first, &second, format::seconds(span))
}

fn read_if_table() -> Vec<NetCounter> {
    let mut size = 0u32;
    unsafe {
        util::win_call(
            "iphlpapi.dll",
            "GetIfTable",
            &[0, &mut size as *mut u32 as usize, 1],
        );
    }
    if size < 4 {
        return Vec::new();
    }
    let mut buf = vec![0u8; size as usize + 64];
    let r = unsafe {
        util::win_call(
            "iphlpapi.dll",
            "GetIfTable",
            &[buf.as_mut_ptr() as usize, &mut size as *mut u32 as usize, 1],
        )
    };
    if low32(r) != 0 || size < 4 || size as usize > buf.len() {
        return Vec::new();
    }
    buf.truncate(size as usize);
    let count = read_u32(&buf, 0) as usize;
    const STRIDE: usize = 860;
    let mut out = Vec::new();
    for i in 0..count {
        let off = 4 + i * STRIDE;
        if off + STRIDE > buf.len() {
            break;
        }
        let kind = read_u32(&buf, off + 516);
        let oper = read_u32(&buf, off + 544);
        if kind == 24 || (oper != 4 && oper != 5) {
            continue;
        }
        let mut descr_len = read_u32(&buf, off + 600) as usize;
        if descr_len > 256 {
            descr_len = 256;
        }
        let descr = &buf[off + 604..off + 604 + descr_len];
        let mut name = String::from_utf8_lossy(descr)
            .trim_end_matches(['\0', ' '])
            .to_string();
        if name.is_empty() {
            let mut words = [0u16; 256];
            for (n, chunk) in buf[off..off + 512].chunks(2).enumerate() {
                if chunk.len() < 2 || n >= words.len() {
                    break;
                }
                words[n] = u16::from_le_bytes([chunk[0], chunk[1]]);
            }
            let end = words.iter().position(|c| *c == 0).unwrap_or(words.len());
            name = String::from_utf16_lossy(&words[..end]);
        }
        if name.is_empty() || name.eq_ignore_ascii_case("loopback") {
            continue;
        }
        out.push(NetCounter {
            name,
            rx: u64::from(read_u32(&buf, off + 552)),
            tx: u64::from(read_u32(&buf, off + 576)),
        });
    }
    out
}

pub(crate) fn monitor() -> String {
    windows_monitors()
}

pub(crate) fn wifi() -> String {
    let lines = wifi_wlan();
    if !lines.is_empty() {
        return lines;
    }
    format::join_lines(parse_host::parse_netsh_wifi(&cmd::run_out(
        "netsh",
        &["wlan", "show", "interfaces"],
    )))
}

fn wifi_wlan() -> String {
    let mut negotiated = 0u32;
    let mut client = 0usize;
    let rc = unsafe {
        util::win_call(
            "wlanapi.dll",
            "WlanOpenHandle",
            &[
                2,
                0,
                &mut negotiated as *mut u32 as usize,
                &mut client as *mut usize as usize,
            ],
        )
    };
    if low32(rc) != 0 || client == 0 {
        return String::new();
    }
    let lines = wifi_enum(client);
    unsafe {
        util::win_call("wlanapi.dll", "WlanCloseHandle", &[client, 0]);
    }
    lines
}

fn wifi_enum(client: usize) -> String {
    let mut list = 0usize;
    let rc = unsafe {
        util::win_call(
            "wlanapi.dll",
            "WlanEnumInterfaces",
            &[client, 0, &mut list as *mut usize as usize],
        )
    };
    if low32(rc) != 0 || list == 0 {
        return String::new();
    }
    let count = unsafe { *(list as *const u32) };
    const INFO_SIZE: usize = 532;
    let mut lines = Vec::new();
    for i in 0..count.min(16) {
        let info = list + 8 + i as usize * INFO_SIZE;
        let state = unsafe { *((info + 16 + 512) as *const u32) };
        if state != 1 {
            continue;
        }
        let mut data_size = 0u32;
        let mut data = 0usize;
        let rc = unsafe {
            util::win_call(
                "wlanapi.dll",
                "WlanQueryInterface",
                &[
                    client,
                    info,
                    7,
                    0,
                    &mut data_size as *mut u32 as usize,
                    &mut data as *mut usize as usize,
                    0,
                ],
            )
        };
        if low32(rc) != 0 || data == 0 {
            continue;
        }
        let (ssid, quality) = read_wlan(data, data_size);
        unsafe {
            util::win_call("wlanapi.dll", "WlanFreeMemory", &[data]);
        }
        if ssid.is_empty() {
            continue;
        }
        if quality > 0 {
            lines.push(format!("{ssid} ({quality}%)"));
        } else {
            lines.push(ssid);
        }
    }
    unsafe {
        util::win_call("wlanapi.dll", "WlanFreeMemory", &[list]);
    }
    format::join_lines(lines)
}

fn read_wlan(data: usize, size: u32) -> (String, u32) {
    if size < 580 {
        return (String::new(), 0);
    }
    let raw = unsafe { std::slice::from_raw_parts(data as *const u8, size as usize) };
    let ssid_len = read_u32(raw, 520) as usize;
    if ssid_len == 0 || ssid_len > 32 || 524 + ssid_len > raw.len() {
        return (String::new(), 0);
    }
    let quality = read_u32(raw, 576);
    let ssid = String::from_utf8_lossy(&raw[524..524 + ssid_len])
        .trim()
        .to_string();
    (ssid, quality)
}

pub(crate) fn wallpaper() -> String {
    util::reg_string(HKCU, r"Control Panel\Desktop", "WallPaper")
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub(crate) fn login_manager() -> String {
    "LogonUI".to_string()
}

pub(crate) fn player() -> String {
    let names = query_processes()
        .into_iter()
        .map(|proc| proc.name)
        .collect::<Vec<_>>();
    tools::players_from_names(&names)
}

pub(crate) fn libc() -> String {
    let mut root = util::env("SystemRoot");
    if root.is_empty() {
        root = r"C:\Windows".to_string();
    }
    let path = format!(r"{root}\System32\ucrtbase.dll");
    if !util::file_exists(&path) {
        return String::new();
    }
    let ver = file_version(&path);
    if ver.is_empty() {
        "UCRT".to_string()
    } else {
        format!("UCRT {ver}")
    }
}

const CLASS_KEYBOARD: &str = "{4d36e96b-e325-11ce-bfc1-08002be10318}";
const CLASS_MOUSE: &str = "{4d36e96f-e325-11ce-bfc1-08002be10318}";
const CLASS_MONITOR: &str = "{4d36e96e-e325-11ce-bfc1-08002be10318}";
const CLASS_HID: &str = "{745a17a0-74d3-11d0-b6fe-00a0c90f57da}";
const CLASS_BLUETOOTH: &str = "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}";
const CLASS_CAMERA: &str = "{ca3e7ab9-b4c3-4ae6-8251-579ef933890f}";
const CLASS_IMAGE: &str = "{6bdd1fc6-810f-11d0-bec7-08002be2092f}";

fn pnp_devices(class_guid: &str, accept: Option<fn(&str) -> bool>) -> Vec<String> {
    let mut classes = vec![class_guid.to_string()];
    if class_guid.eq_ignore_ascii_case(CLASS_CAMERA) {
        classes.push(CLASS_IMAGE.to_string());
    }
    const BASE: &str = r"SYSTEM\CurrentControlSet\Enum\";
    let roots = [
        "HID", "USB", "ACPI", "PCI", "DISPLAY", "BTHENUM", "BTH", "SWD", "ROOT", "USBVIDEO",
    ];
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for root in roots {
        let Some(devs) = util::reg_subkeys(HKLM, &format!("{BASE}{root}")) else {
            continue;
        };
        for dev in devs {
            let Some(insts) = util::reg_subkeys(HKLM, &format!(r"{BASE}{root}\{dev}")) else {
                continue;
            };
            for inst in insts {
                let path = format!(r"{BASE}{root}\{dev}\{inst}");
                let Some(class) = util::reg_string(HKLM, &path, "ClassGUID") else {
                    continue;
                };
                if !classes.iter().any(|item| item.eq_ignore_ascii_case(&class)) {
                    continue;
                }
                let mut desc = util::reg_string(HKLM, &path, "FriendlyName").unwrap_or_default();
                if desc.is_empty() {
                    desc = util::reg_string(HKLM, &path, "DeviceDesc").unwrap_or_default();
                }
                let desc = parse_host::clean_pnp_desc(&desc);
                let key = desc.to_lowercase();
                if desc.is_empty() || seen.contains(&key) {
                    continue;
                }
                if accept.is_some_and(|accept| !accept(&desc)) {
                    continue;
                }
                seen.insert(key);
                out.push(desc);
            }
        }
    }
    out.sort();
    out
}

fn windows_monitors() -> String {
    const BASE: &str = r"SYSTEM\CurrentControlSet\Enum\";
    let mut lines = Vec::new();
    let mut seen = HashSet::new();
    for root in ["DISPLAY", "MONITOR"] {
        let Some(devs) = util::reg_subkeys(HKLM, &format!("{BASE}{root}")) else {
            continue;
        };
        for dev in devs {
            let Some(insts) = util::reg_subkeys(HKLM, &format!(r"{BASE}{root}\{dev}")) else {
                continue;
            };
            for inst in insts {
                let path = format!(r"{BASE}{root}\{dev}\{inst}");
                let class = util::reg_string(HKLM, &path, "ClassGUID").unwrap_or_default();
                if !class.is_empty()
                    && !class.eq_ignore_ascii_case(CLASS_MONITOR)
                    && root != "DISPLAY"
                {
                    continue;
                }
                let mut name = String::new();
                if let Some(edid) =
                    util::reg_bytes(HKLM, &format!(r"{path}\Device Parameters"), "EDID")
                {
                    name = parse::parse_edid(&edid).0;
                }
                if name.is_empty() {
                    let mut desc =
                        util::reg_string(HKLM, &path, "FriendlyName").unwrap_or_default();
                    if desc.is_empty() {
                        desc = util::reg_string(HKLM, &path, "DeviceDesc").unwrap_or_default();
                    }
                    name = parse_host::clean_pnp_desc(&desc);
                }
                if name.is_empty() || !seen.insert(name.to_lowercase()) {
                    continue;
                }
                lines.push(name);
            }
        }
    }
    lines.sort();
    format::join_lines(lines)
}

fn file_version(path: &str) -> String {
    let name = util::utf16z(path);
    let size = low32(unsafe {
        util::win_call(
            "version.dll",
            "GetFileVersionInfoSizeW",
            &[name.as_ptr() as usize, 0],
        )
    });
    if size == 0 {
        return String::new();
    }
    let mut buf = vec![0u8; size];
    let r = unsafe {
        util::win_call(
            "version.dll",
            "GetFileVersionInfoW",
            &[
                name.as_ptr() as usize,
                0,
                buf.len(),
                buf.as_mut_ptr() as usize,
            ],
        )
    };
    if r == 0 {
        return String::new();
    }
    let sub = util::utf16z("\\");
    let mut block = 0usize;
    let mut block_len = 0u32;
    let r = unsafe {
        util::win_call(
            "version.dll",
            "VerQueryValueW",
            &[
                buf.as_ptr() as usize,
                sub.as_ptr() as usize,
                &mut block as *mut usize as usize,
                &mut block_len as *mut u32 as usize,
            ],
        )
    };
    if r == 0 || block == 0 || block_len < 16 {
        return String::new();
    }
    let data = unsafe { std::slice::from_raw_parts(block as *const u8, 16) };
    let ms = read_u32(data, 8);
    let ls = read_u32(data, 12);
    format!("{}.{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16, ls & 0xffff)
}

struct WinProc {
    pid: u32,
    ppid: u32,
    threads: u32,
    cpu: i64,
    name: String,
}

fn query_processes() -> Vec<WinProc> {
    let mut size = 1u32 << 20;
    let mut buf = Vec::new();
    for _ in 0..6 {
        buf = vec![0u8; size as usize];
        let mut need = 0u32;
        let status = low32(unsafe {
            util::win_call(
                "ntdll.dll",
                "NtQuerySystemInformation",
                &[
                    5,
                    buf.as_mut_ptr() as usize,
                    buf.len(),
                    &mut need as *mut u32 as usize,
                ],
            )
        }) as u32;
        if status == 0 {
            if need > 0 && need as usize <= buf.len() {
                buf.truncate(need as usize);
            }
            break;
        }
        if status != 0xC000_0004 {
            return Vec::new();
        }
        if need > size {
            size = need + 65536;
        } else {
            size = size.saturating_mul(2);
        }
        buf.clear();
    }
    if buf.len() < 8 {
        return Vec::new();
    }
    walk_processes(&buf)
}

fn walk_processes(buf: &[u8]) -> Vec<WinProc> {
    let ptr = std::mem::size_of::<usize>();
    let mut out = Vec::new();
    let mut off = 0;
    while off + 8 <= buf.len() {
        let next = read_u32(buf, off) as usize;
        let threads = read_u32(buf, off + 4);
        let (user_off, kernel_off, name_off, pid_off, ppid_off) = if ptr == 8 {
            (40, 48, 56, 80, 88)
        } else {
            (40, 48, 56, 68, 72)
        };
        if off + ppid_off + ptr > buf.len() {
            break;
        }
        let user = read_u64(buf, off + user_off) as i64;
        let kernel = read_u64(buf, off + kernel_off) as i64;
        let name_len = u16::from_le_bytes([buf[off + name_off], buf[off + name_off + 1]]);
        let name_ptr = if ptr == 8 {
            read_u64(buf, off + name_off + 8) as usize
        } else {
            read_u32(buf, off + name_off + 4) as usize
        };
        let pid = read_ptr_id(buf, off + pid_off, ptr);
        let ppid = read_ptr_id(buf, off + ppid_off, ptr);
        out.push(WinProc {
            pid,
            ppid,
            threads,
            cpu: user + kernel,
            name: utf16_at(name_ptr, name_len),
        });
        if next == 0 {
            break;
        }
        off += next;
    }
    out
}

fn read_ptr_id(buf: &[u8], off: usize, ptr: usize) -> u32 {
    if ptr == 8 {
        read_u64(buf, off) as u32
    } else {
        read_u32(buf, off)
    }
}

fn utf16_at(ptr: usize, nbytes: u16) -> String {
    if ptr == 0 || nbytes < 2 {
        return String::new();
    }
    let n = nbytes as usize / 2;
    let raw = unsafe { std::slice::from_raw_parts(ptr as *const u16, n) };
    String::from_utf16_lossy(raw)
        .trim_end_matches('\0')
        .to_string()
}
