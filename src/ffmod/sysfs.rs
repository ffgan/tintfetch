//! Linux sysfs and proc detectors. Other systems fall through to `platform`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::thread;

use super::cmd;
use super::format::{self, CacheCount};
use super::parse;
use super::platform;
use super::smbios;
use super::state;

pub(crate) fn join_id(a: &str, b: &str, c: &str) -> String {
    let mut parts = Vec::new();
    for p in [a, b, c] {
        let p = clean_dmi(p);
        if p.is_empty()
            || p.eq_ignore_ascii_case("none")
            || p.eq_ignore_ascii_case("to be filled by o.e.m.")
        {
            continue;
        }
        parts.push(p);
    }
    parts.join(" ")
}

fn clean_dmi(value: &str) -> String {
    value.trim_matches('\0').trim().to_string()
}

fn first_non_empty(values: &[&str]) -> String {
    for value in values {
        let value = clean_dmi(value);
        if !value.is_empty() {
            return value;
        }
    }
    String::new()
}

fn finish(value: String, fallback: fn() -> String) -> String {
    if !value.is_empty() {
        value
    } else {
        fallback()
    }
}

fn read_text(path: &Path) -> String {
    crate::util::read_to_string(&state::path_text(path))
}

fn read_trim(elems: &[&str]) -> String {
    read_text(&state::sys_path(elems)).trim().to_string()
}

fn read_bin(elems: &[&str]) -> Vec<u8> {
    crate::util::read_bytes(&state::path_text(&state::sys_path(elems))).unwrap_or_default()
}

fn read_dir_sorted(path: &Path) -> Option<Vec<fs::DirEntry>> {
    let mut ents: Vec<_> = fs::read_dir(path).ok()?.flatten().collect();
    ents.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    Some(ents)
}

fn dir_exists(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_dir())
        .unwrap_or(false)
}

fn is_dir(entry: &fs::DirEntry) -> bool {
    entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
}

fn entry_name(entry: &fs::DirEntry) -> String {
    entry.file_name().to_string_lossy().into_owned()
}

pub(crate) fn board() -> String {
    let dmi_name = read_trim(&["sys", "devices", "virtual", "dmi", "id", "board_name"]);
    let class_name = read_trim(&["sys", "class", "dmi", "id", "board_name"]);
    let model = read_trim(&["sys", "firmware", "devicetree", "base", "model"]);
    let name = first_non_empty(&[&dmi_name, &class_name, &model]);
    let dmi_vendor = read_trim(&["sys", "devices", "virtual", "dmi", "id", "board_vendor"]);
    let class_vendor = read_trim(&["sys", "class", "dmi", "id", "board_vendor"]);
    let vendor = first_non_empty(&[&dmi_vendor, &class_vendor]);
    let dmi_version = read_trim(&["sys", "devices", "virtual", "dmi", "id", "board_version"]);
    let class_version = read_trim(&["sys", "class", "dmi", "id", "board_version"]);
    let version = first_non_empty(&[&dmi_version, &class_version]);
    finish(join_id(&vendor, &name, &version), platform::board)
}

pub(crate) fn chassis() -> String {
    let dmi_raw = read_trim(&["sys", "devices", "virtual", "dmi", "id", "chassis_type"]);
    let class_raw = read_trim(&["sys", "class", "dmi", "id", "chassis_type"]);
    let raw = first_non_empty(&[&dmi_raw, &class_raw]);
    let named = raw
        .trim()
        .parse::<i32>()
        .ok()
        .map(smbios::chassis_type)
        .unwrap_or_default();
    let kind = if named.is_empty() {
        clean_dmi(&raw)
    } else {
        named
    };
    let dmi_vendor = read_trim(&["sys", "devices", "virtual", "dmi", "id", "chassis_vendor"]);
    let class_vendor = read_trim(&["sys", "class", "dmi", "id", "chassis_vendor"]);
    let vendor = first_non_empty(&[&dmi_vendor, &class_vendor]);
    finish(join_id(&kind, &vendor, ""), platform::chassis)
}

pub(crate) fn bootmgr() -> String {
    let Some(order) = parse::parse_boot_order(&read_bin(&[
        "sys",
        "firmware",
        "efi",
        "efivars",
        "BootCurrent-8be4df61-93ca-11d2-aa0d-00e098032b8c",
    ])) else {
        return platform::bootmgr();
    };
    let mut name = parse::parse_boot_name(&read_bin(&[
        "sys",
        "firmware",
        "efi",
        "efivars",
        &format!("Boot{order:04X}-8be4df61-93ca-11d2-aa0d-00e098032b8c"),
    ]));
    if name.is_empty() {
        name = format!("Boot{order:04X}");
    }
    if parse::parse_secure_boot(&read_bin(&[
        "sys",
        "firmware",
        "efi",
        "efivars",
        "SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c",
    ])) == Some(true)
    {
        return format!("{name} (Secure Boot)");
    }
    name
}

pub(crate) fn brightness() -> String {
    let dir = state::sys_path(&["sys", "class", "backlight"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return platform::brightness();
    };
    let mut lines = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        let cur = read_trim(&["sys", "class", "backlight", &name, "brightness"]);
        let max = read_trim(&["sys", "class", "backlight", &name, "max_brightness"]);
        let line = parse::brightness_percent(&cur, &max, &name);
        if !line.is_empty() {
            lines.push(line);
        }
    }
    finish(format::join_lines(lines), platform::brightness)
}

pub(crate) fn btrfs() -> String {
    let dir = state::sys_path(&["sys", "fs", "btrfs"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return String::new();
    };
    let mut lines = Vec::new();
    for entry in entries {
        if !is_dir(&entry) {
            continue;
        }
        let name = entry_name(&entry);
        let label = read_trim(&["sys", "fs", "btrfs", &name, "label"]);
        let devs = dir_names(&state::sys_path(&["sys", "fs", "btrfs", &name, "devices"]));
        let mut title = if label.is_empty() {
            name.clone()
        } else {
            format!("{label} ({name})")
        };
        if !devs.is_empty() {
            title = format!("{title} on {}", devs.join(", "));
        }
        lines.push(title);
    }
    format::join_lines(lines)
}

fn dir_names(path: &Path) -> Vec<String> {
    let Some(entries) = read_dir_sorted(path) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        if name != "." && name != ".." {
            names.push(name);
        }
    }
    names
}

pub(crate) fn camera() -> String {
    let dir = state::sys_path(&["sys", "class", "video4linux"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return platform::camera();
    };
    let mut lines = Vec::new();
    for entry in entries {
        let dev = entry_name(&entry);
        let name = read_trim(&["sys", "class", "video4linux", &dev, "name"]);
        if name.is_empty() || name.to_lowercase().contains("metadata") {
            continue;
        }
        lines.push(name);
    }
    finish(format::join_lines(lines), platform::camera)
}

pub(crate) fn bluetooth_radio() -> String {
    let dir = state::sys_path(&["sys", "class", "bluetooth"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return platform::bluetooth_radio();
    };
    let mut lines = Vec::new();
    for entry in entries {
        let dev = entry_name(&entry);
        if !dev.starts_with("hci") {
            continue;
        }
        let addr = read_trim(&["sys", "class", "bluetooth", &dev, "address"]);
        let name = read_trim(&["sys", "class", "bluetooth", &dev, "name"]);
        if !name.is_empty() && !addr.is_empty() {
            lines.push(format!("{name} ({addr})"));
        } else if !name.is_empty() {
            lines.push(name);
        } else if !addr.is_empty() {
            lines.push(format!("{dev} ({addr})"));
        } else {
            lines.push(dev);
        }
    }
    finish(format::join_lines(lines), platform::bluetooth_radio)
}

pub(crate) fn cpu_cache() -> String {
    let cpu_dir = state::sys_path(&["sys", "devices", "system", "cpu"]);
    let Some(entries) = read_dir_sorted(&cpu_dir) else {
        return platform::cpu_cache();
    };
    let mut seen = HashSet::new();
    let mut items: Vec<CacheCount> = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        let bytes = name.as_bytes();
        if !name.starts_with("cpu") || bytes.len() < 4 || !bytes[3].is_ascii_digit() {
            continue;
        }
        let cache_dir = cpu_dir.join(&name).join("cache");
        let Some(indexes) = read_dir_sorted(&cache_dir) else {
            continue;
        };
        for index in indexes {
            let index_name = entry_name(&index);
            if !index_name.starts_with("index") {
                continue;
            }
            let base = cache_dir.join(&index_name);
            let level_text = read_text(&base.join("level")).trim().to_string();
            let size_text = read_text(&base.join("size")).trim().to_string();
            let kind = read_text(&base.join("type")).trim().to_string();
            let shared = read_text(&base.join("shared_cpu_list")).trim().to_string();
            let level = level_text.parse::<i32>().unwrap_or(0);
            let size = parse_cache_size(&size_text);
            if !(1..=4).contains(&level) || size == 0 || kind.is_empty() {
                continue;
            }
            let key = format!("{shared}|{level}|{size}|{kind}");
            if !seen.insert(key) {
                continue;
            }
            items = format::add_cache(items, level, size, &cache_kind(&kind));
        }
    }
    finish(format::summarize_cache(items), platform::cpu_cache)
}

fn cache_kind(raw: &str) -> String {
    match raw.to_lowercase().as_str() {
        "instruction" => "I".to_string(),
        "data" => "D".to_string(),
        "unified" => "U".to_string(),
        "trace" => "T".to_string(),
        _ => raw.to_string(),
    }
}

fn parse_cache_size(text: &str) -> u64 {
    let mut text = text.trim().to_uppercase();
    let mult = if let Some(rest) = text.strip_suffix('K') {
        text = rest.trim().to_string();
        1024
    } else if let Some(rest) = text.strip_suffix('M') {
        text = rest.trim().to_string();
        1024 * 1024
    } else if let Some(rest) = text.strip_suffix('G') {
        text = rest.trim().to_string();
        1024 * 1024 * 1024
    } else {
        1
    };
    text.trim().parse::<u64>().unwrap_or(0) * mult
}

pub(crate) fn cpu_usage() -> String {
    let Some((first, _)) = parse::parse_cpu_stat(&read_text(&state::sys_path(&["proc", "stat"])))
    else {
        return platform::cpu_usage();
    };
    let pause = state::usage_pause();
    if pause > std::time::Duration::ZERO {
        thread::sleep(pause);
    }
    let Some((second, _)) = parse::parse_cpu_stat(&read_text(&state::sys_path(&["proc", "stat"])))
    else {
        return String::new();
    };
    parse::usage_percent(first, second)
}

pub(crate) fn loadavg() -> String {
    let Some((a, b, c)) = parse::parse_loadavg(&read_trim(&["proc", "loadavg"])) else {
        return platform::loadavg();
    };
    parse::format_loadavg(a, b, c)
}

pub(crate) fn dns() -> String {
    let primary = state::sys_path(&["etc", "resolv.conf"]);
    let mut list = parse::parse_dns(&read_text(&primary));
    if list.len() == 1 && (list[0] == "127.0.0.53" || list[0] == "127.0.0.1") {
        let alts = [
            state::sys_path(&["run", "systemd", "resolve", "resolv.conf"]),
            state::sys_path(&["var", "run", "NetworkManager", "resolv.conf"]),
            state::sys_path(&["run", "resolvconf", "resolv.conf"]),
            state::sys_path(&["var", "run", "dnsmasq", "resolv.conf"]),
        ];
        for alt in &alts {
            let next = parse::parse_dns(&read_text(alt));
            if !next.is_empty() {
                list = next;
                break;
            }
        }
    }
    if list.is_empty() {
        for alt in [
            state::sys_path(&["run", "resolvconf", "resolv.conf"]),
            state::sys_path(&["etc", "resolv.conf.openresolv"]),
        ] {
            let next = parse::parse_dns(&read_text(&alt));
            if !next.is_empty() {
                list = next;
                break;
            }
        }
    }
    finish(format::join_lines(list), platform::dns)
}

pub(crate) fn init_system() -> String {
    let name = read_trim(&["proc", "1", "comm"]);
    if name.is_empty() {
        return platform::init_system();
    }
    if name == "systemd" {
        let ver = parse::systemd_version(&cmd::run_combined("systemctl", &["--version"]));
        if !ver.is_empty() {
            return format!("systemd {ver}");
        }
    }
    name
}

pub(crate) fn keyboard() -> String {
    let text = read_text(&state::sys_path(&["proc", "bus", "input", "devices"]));
    finish(
        format::join_lines(parse::parse_keyboards(&text)),
        platform::keyboard,
    )
}

pub(crate) fn gamepad() -> String {
    let text = read_text(&state::sys_path(&["proc", "bus", "input", "devices"]));
    let from_proc = parse::parse_gamepads(&text);
    if !from_proc.is_empty() {
        return format::join_lines(from_proc);
    }
    let dir = state::sys_path(&["sys", "class", "input"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return platform::gamepad();
    };
    let mut lines = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        if !name.starts_with("js") {
            continue;
        }
        let dev = read_trim(&["sys", "class", "input", &name, "device", "name"]);
        if !dev.is_empty() {
            lines.push(dev);
        }
    }
    finish(format::join_lines(lines), platform::gamepad)
}

pub(crate) fn mouse() -> String {
    let dir = state::sys_path(&["sys", "class", "input"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return platform::mouse();
    };
    let mut lines = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        if !name.starts_with("mouse") {
            continue;
        }
        let dev = read_trim(&["sys", "class", "input", &name, "device", "name"]);
        if !dev.is_empty() {
            lines.push(dev);
        }
    }
    finish(format::join_lines(lines), platform::mouse)
}

pub(crate) fn processes() -> String {
    let procs = read_procs();
    if procs.is_empty() && !dir_exists(&state::sys_path(&["proc"])) {
        return platform::processes();
    }
    let mut n = 0u64;
    let mut threads = 0u64;
    for proc in &procs {
        if proc.kernel() {
            continue;
        }
        n += 1;
        threads += proc.threads;
    }
    format::format_processes(n, threads, true)
}

pub(crate) fn top() -> String {
    let first = read_procs();
    if first.is_empty() {
        return platform::top();
    }
    let pause = state::usage_pause();
    if pause > std::time::Duration::ZERO {
        thread::sleep(pause);
    }
    let second = read_procs();
    let mut by_pid = HashMap::new();
    for proc in &first {
        by_pid.insert(proc.pid, proc.cpu);
    }
    struct Rank {
        name: String,
        delta: u64,
        cpu: u64,
    }
    let mut ranks = Vec::new();
    let use_list = if second.is_empty() { &first } else { &second };
    for proc in use_list {
        if proc.kernel() || proc.name.is_empty() {
            continue;
        }
        let mut delta = proc.cpu;
        if let Some(prev) = by_pid.get(&proc.pid) {
            if proc.cpu >= *prev {
                delta = proc.cpu - prev;
            }
        }
        ranks.push(Rank {
            name: proc.name.clone(),
            delta,
            cpu: proc.cpu,
        });
    }
    ranks.sort_by(|a, b| b.delta.cmp(&a.delta).then_with(|| b.cpu.cmp(&a.cpu)));
    if ranks.len() > 5 {
        ranks.truncate(5);
    }
    format::join_lines(ranks.into_iter().map(|rank| rank.name))
}

pub(crate) fn read_procs() -> Vec<parse::ProcStat> {
    let dir = state::sys_path(&["proc"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        if name.is_empty() || !name.as_bytes()[0].is_ascii_digit() {
            continue;
        }
        let text = read_text(&dir.join(&name).join("stat"));
        if let Some(stat) = parse::parse_proc_stat(&text) {
            out.push(stat);
        }
    }
    out
}

pub(crate) fn sound() -> String {
    let cards =
        parse::parse_sound_cards(&read_text(&state::sys_path(&["proc", "asound", "cards"])));
    let codecs = codec_names();
    if codecs.is_empty() {
        return finish(format::join_lines(cards), platform::sound);
    }
    if cards.is_empty() {
        return finish(format::join_lines(codecs), platform::sound);
    }
    let mut lines = cards;
    lines.extend(codecs);
    format::join_lines(lines)
}

fn codec_names() -> Vec<String> {
    let dir = state::sys_path(&["proc", "asound"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        if !name.starts_with("card") {
            continue;
        }
        let Some(codecs) = read_dir_sorted(&dir.join(&name)) else {
            continue;
        };
        for codec in codecs {
            let codec_name = entry_name(&codec);
            if !codec_name.starts_with("codec") {
                continue;
            }
            let text = read_text(&dir.join(&name).join(&codec_name));
            for line in text.split('\n') {
                if let Some(rest) = line.trim().strip_prefix("Codec:") {
                    let rest = rest.trim();
                    if !rest.is_empty() {
                        out.push(rest.to_string());
                    }
                    break;
                }
            }
        }
    }
    out
}

pub(crate) fn tpm() -> String {
    let mut version = read_trim(&["sys", "class", "tpm", "tpm0", "tpm_version_major"]);
    if version == "2" {
        version = "2.0".to_string();
    }
    let desc = read_trim(&["sys", "class", "tpm", "tpm0", "device", "description"]);
    if !version.is_empty() && !desc.is_empty() {
        format!("TPM {version} ({desc})")
    } else if !version.is_empty() {
        format!("TPM {version}")
    } else if !desc.is_empty() {
        desc
    } else {
        platform::tpm()
    }
}

pub(crate) fn physical_memory() -> String {
    let lines =
        smbios::parse_memory_devices(&read_bin(&["sys", "firmware", "dmi", "tables", "DMI"]));
    if !lines.is_empty() {
        return format::join_lines(lines);
    }
    if crate::util::command_exists("dmidecode") {
        let lines =
            parse::parse_dmidecode_memory(&cmd::run_combined("dmidecode", &["-t", "memory"]));
        if !lines.is_empty() {
            return format::join_lines(lines);
        }
    }
    platform::physical_memory()
}

struct BlockDev {
    name: String,
    model: String,
    size: u64,
    read: u64,
    write: u64,
}

fn block_devices() -> Vec<BlockDev> {
    let dir = state::sys_path(&["sys", "block"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        if skip_block(&name) {
            continue;
        }
        let base = dir.join(&name);
        if fs::metadata(base.join("device")).is_err() {
            continue;
        }
        let mut dev = BlockDev {
            model: block_model(&base, &name),
            name: name.clone(),
            size: 0,
            read: 0,
            write: 0,
        };
        if let Ok(n) = read_text(&base.join("size")).trim().parse::<u64>() {
            dev.size = n * 512;
        }
        if let Some((read, write)) = parse::parse_disk_stat(&read_text(&base.join("stat"))) {
            dev.read = read;
            dev.write = write;
        }
        out.push(dev);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn skip_block(name: &str) -> bool {
    name.starts_with("loop")
        || name.starts_with("ram")
        || name.starts_with("fd")
        || name.starts_with("dm-")
        || name.starts_with("md")
        || name.starts_with("zram")
        || name.starts_with("sr")
        || name.starts_with("nbd")
}

fn block_model(base: &Path, name: &str) -> String {
    let vendor = read_text(&base.join("device").join("vendor"))
        .trim()
        .to_string();
    let model = read_text(&base.join("device").join("model"))
        .trim()
        .to_string();
    let vendor = if is_pci_id(&vendor) {
        String::new()
    } else {
        vendor
    };
    let text = format!("{vendor} {model}").trim().to_string();
    if text.is_empty() {
        if let Ok(link) = fs::read_link(base.join("device").join("driver")) {
            if let Some(driver) = link.file_name().and_then(|s| s.to_str()) {
                if !driver.is_empty() && driver != "." {
                    return format!("{driver} {name}");
                }
            }
        }
        return name.to_string();
    }
    format!("{text} {name}")
}

fn is_pci_id(value: &str) -> bool {
    let value = value.trim().to_lowercase();
    let Some(rest) = value.strip_prefix("0x") else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn physical_disk() -> String {
    let devs = block_devices();
    if devs.is_empty() {
        return platform::physical_disk();
    }
    let mut lines = Vec::new();
    for dev in devs {
        if dev.size == 0 {
            lines.push(dev.model);
            continue;
        }
        lines.push(format!(
            "{} ({})",
            dev.model,
            format::format_bytes(dev.size)
        ));
    }
    format::join_lines(lines)
}

pub(crate) fn disk_io() -> String {
    let first = block_devices();
    if first.is_empty() {
        return platform::disk_io();
    }
    let span = state::io_sample();
    let mut second = HashMap::new();
    if span > std::time::Duration::ZERO {
        thread::sleep(span);
        for dev in block_devices() {
            second.insert(dev.name.clone(), dev);
        }
    }
    let seconds = format::seconds(span);
    let mut lines = Vec::new();
    for dev in first {
        let (read, write) = if span > std::time::Duration::ZERO {
            let Some(nxt) = second.get(&dev.name) else {
                continue;
            };
            let read = if nxt.read >= dev.read {
                nxt.read - dev.read
            } else {
                0
            };
            let write = if nxt.write >= dev.write {
                nxt.write - dev.write
            } else {
                0
            };
            (read, write)
        } else {
            (dev.read, dev.write)
        };
        lines.push(format::format_disk_rate(&dev.model, read, write, seconds));
    }
    format::join_lines(lines)
}

pub(crate) fn net_io() -> String {
    let dir = state::sys_path(&["sys", "class", "net"]);
    if !dir_exists(&dir) {
        return platform::net_io();
    }
    #[derive(Clone, Copy)]
    struct Link {
        rx: u64,
        tx: u64,
    }
    let read = || -> HashMap<String, Link> {
        let mut out = HashMap::new();
        let Some(entries) = read_dir_sorted(&dir) else {
            return out;
        };
        for entry in entries {
            let name = entry_name(&entry);
            if name == "lo" {
                continue;
            }
            let state = read_trim(&["sys", "class", "net", &name, "operstate"]);
            if !state.is_empty() && state != "up" && state != "unknown" {
                continue;
            }
            let Ok(rx) =
                read_trim(&["sys", "class", "net", &name, "statistics", "rx_bytes"]).parse::<u64>()
            else {
                continue;
            };
            let Ok(tx) =
                read_trim(&["sys", "class", "net", &name, "statistics", "tx_bytes"]).parse::<u64>()
            else {
                continue;
            };
            out.insert(name, Link { rx, tx });
        }
        out
    };
    let first = read();
    let span = state::io_sample();
    let second = if span > std::time::Duration::ZERO {
        thread::sleep(span);
        read()
    } else {
        first.clone()
    };
    let seconds = format::seconds(span);
    let mut names: Vec<_> = second.keys().cloned().collect();
    names.sort();
    let mut lines = Vec::new();
    for name in names {
        let cur = second[&name];
        let (rx, tx) = if span > std::time::Duration::ZERO {
            let Some(prev) = first.get(&name) else {
                continue;
            };
            let rx = if cur.rx >= prev.rx {
                cur.rx - prev.rx
            } else {
                0
            };
            let tx = if cur.tx >= prev.tx {
                cur.tx - prev.tx
            } else {
                0
            };
            (rx, tx)
        } else {
            (cur.rx, cur.tx)
        };
        lines.push(format::format_net_rate(&name, rx, tx, seconds));
    }
    format::join_lines(lines)
}

pub(crate) fn monitor() -> String {
    let dir = state::sys_path(&["sys", "class", "drm"]);
    let Some(entries) = read_dir_sorted(&dir) else {
        return platform::monitor();
    };
    let mut lines = Vec::new();
    for entry in entries {
        let name = entry_name(&entry);
        if !name.contains('-') {
            continue;
        }
        let status = read_trim(&["sys", "class", "drm", &name, "status"]);
        if status != "connected" {
            continue;
        }
        let mode = format::first_line(&read_trim(&["sys", "class", "drm", &name, "modes"]));
        let (edid_name, w, h) =
            parse::parse_edid(&read_bin(&["sys", "class", "drm", &name, "edid"]));
        let conn = name.split_once('-').map(|(_, rest)| rest).unwrap_or(&name);
        let mut parts = Vec::new();
        if !edid_name.is_empty() {
            parts.push(edid_name);
        }
        parts.push(conn.to_string());
        if !mode.is_empty() {
            parts.push(mode);
        }
        if w > 0 && h > 0 {
            let inch = sqrt_newton(w as f64 * w as f64 + h as f64 * h as f64) / 25.4;
            if inch >= 1.0 {
                parts.push(format!("{inch:.0} inch"));
            }
        }
        lines.push(parts.join(" "));
    }
    finish(format::join_lines(lines), platform::monitor)
}

fn sqrt_newton(v: f64) -> f64 {
    if v <= 0.0 {
        return 0.0;
    }
    let mut g = v;
    for _ in 0..20 {
        g = (g + v / g) / 2.0;
    }
    g
}

pub(crate) fn wifi() -> String {
    let links = parse::parse_wireless(&read_text(&state::sys_path(&["proc", "net", "wireless"])));
    if links.is_empty() {
        return platform::wifi();
    }
    let mut lines = Vec::new();
    for link in links {
        let ssid = wifi_ssid(&link.iface);
        if !ssid.is_empty() && !link.quality.is_empty() {
            lines.push(format!("{ssid} ({}, quality {})", link.iface, link.quality));
        } else if !ssid.is_empty() {
            lines.push(format!("{ssid} ({})", link.iface));
        } else {
            lines.push(format!("{} (quality {})", link.iface, link.quality));
        }
    }
    format::join_lines(lines)
}

fn wifi_ssid(iface: &str) -> String {
    if crate::util::command_exists("iwgetid") {
        let ssid = cmd::run_out("iwgetid", &[iface, "-r"]);
        if !ssid.is_empty() {
            return ssid;
        }
    }
    if crate::util::command_exists("iw") {
        let text = cmd::run_combined("iw", &["dev", iface, "link"]);
        for line in text.split('\n') {
            if let Some(name) = line.trim().strip_prefix("SSID:") {
                return name.trim().to_string();
            }
        }
    }
    String::new()
}

pub(crate) fn wallpaper() -> String {
    if crate::util::command_exists("gsettings") {
        for key in ["picture-uri-dark", "picture-uri"] {
            let path = parse::clean_uri(&cmd::run_out(
                "gsettings",
                &["get", "org.gnome.desktop.background", key],
            ));
            if !path.is_empty() && path != "none" {
                return path;
            }
        }
    }
    let home = user_home();
    if home.is_empty() {
        return String::new();
    }
    let home = Path::new(&home);
    let candidates = [
        home.join(".config")
            .join("plasma-org.kde.plasma.desktop-appletsrc"),
        home.join(".config").join("hypr").join("hyprpaper.conf"),
        home.join(".fehbg"),
        home.join(".config")
            .join("xfce4")
            .join("xfconf")
            .join("xfce-perchannel-xml")
            .join("xfce4-desktop.xml"),
    ];
    for path in candidates {
        let found = wallpaper_file(&path);
        if !found.is_empty() {
            return found;
        }
    }
    platform::wallpaper()
}

fn user_home() -> String {
    if cfg!(target_os = "windows") {
        let home = crate::util::env("USERPROFILE");
        if !home.is_empty() {
            return home;
        }
        let drive = crate::util::env("HOMEDRIVE");
        let path = crate::util::env("HOMEPATH");
        if !drive.is_empty() && !path.is_empty() {
            return format!("{drive}{path}");
        }
        String::new()
    } else {
        crate::util::env("HOME")
    }
}

fn wallpaper_file(path: &Path) -> String {
    let data = read_text(path);
    if data.is_empty() && !path.exists() {
        return String::new();
    }
    for line in data.split('\n') {
        let trim = line.trim();
        for prefix in ["Image=", "wallpaper =", "wallpaper=", "last-image"] {
            if trim.starts_with(prefix) || trim.contains(prefix) {
                let Some((_, val)) = trim.split_once('=') else {
                    continue;
                };
                let val = val.trim().trim_matches(|c| c == '"' || c == '\'');
                if val.contains("last-image") {
                    continue;
                }
                if !val.is_empty() && val != "None" && (val.contains('/') || val.contains('.')) {
                    return parse::clean_uri(val);
                }
            }
        }
        if trim.contains("feh") && trim.contains("--bg") {
            let fields: Vec<&str> = trim.split_whitespace().collect();
            for field in fields.iter().rev() {
                if field.contains('/') {
                    return field.trim_matches(|c| c == '"' || c == '\'').to_string();
                }
            }
        }
    }
    String::new()
}
