//! Memory and swap lines.

use super::os::{self, DARWIN, ILLUMOS, LINUX, NETBSD, OPENBSD, SOLARIS, WINDOWS};
use crate::util::{self, ON};

pub(crate) struct MemOpts<'a> {
    pub percent: &'a str,
    pub unit: &'a str,
    pub precision: &'a str,
    pub display: &'a str,
    pub bar_border: &'a str,
    pub bar_length: &'a str,
    pub bar_elapsed: &'a str,
    pub bar_total: &'a str,
}

pub(crate) fn memory(os_name: &str, opts: &MemOpts<'_>) -> String {
    let Ok(precision) = opts.precision.parse::<i32>() else {
        println!("failed to parse MemPrecision, invalid syntax");
        return String::new();
    };
    let Ok(bar_length) = opts.bar_length.parse::<i32>() else {
        println!("failed to parse MemPrecision, invalid syntax");
        return String::new();
    };
    let show_percent = opts.percent == ON;
    // PrintMem always draws brackets and does not consult this flag.
    let _ = opts.bar_border;
    let config = MemConfig {
        unit: opts.unit,
        precision,
        show_percent,
        display_mode: opts.display,
        bar_width: bar_length,
        bar_filled: opts.bar_total,
        bar_empty: opts.bar_elapsed,
    };
    let Some((used, total)) = get_memory(os_name) else {
        return String::new();
    };
    let percent = if config.show_percent && total > 0 {
        (used * 100 / total) as i32
    } else {
        0
    };
    format_memory(used, total, percent, &config)
}

struct MemConfig<'a> {
    unit: &'a str,
    precision: i32,
    show_percent: bool,
    display_mode: &'a str,
    bar_width: i32,
    bar_filled: &'a str,
    bar_empty: &'a str,
}

fn get_memory(os_name: &str) -> Option<(i64, i64)> {
    if os_name == LINUX {
        return get_memory_linux().ok();
    }
    if os_name == DARWIN {
        return get_memory_darwin().ok();
    }
    if matches!(
        os_name,
        "FreeBSD" | "OpenBSD" | "NetBSD" | "DragonFly" | "BSD" | "Bitrig"
    ) || os::is_bsd_family(os_name)
    {
        return get_memory_bsd(os_name).ok();
    }
    if os_name == SOLARIS || os_name == ILLUMOS {
        return get_memory_solaris().ok();
    }
    if os_name == WINDOWS {
        return get_memory_windows().ok();
    }
    if std::fs::metadata("/proc/meminfo").is_ok() {
        return get_memory_linux().ok();
    }
    None
}

fn get_memory_linux() -> Result<(i64, i64), ()> {
    let text = std::fs::read_to_string("/proc/meminfo").map_err(|_| ())?;
    let mut mem_total = 0i64;
    let mut mem_free = 0i64;
    let mut buffers = 0i64;
    let mut cached = 0i64;
    let mut s_reclaimable = 0i64;
    let mut shmem = 0i64;
    let mut mem_avail = 0i64;
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(key) = fields.next() else {
            continue;
        };
        let Some(value) = fields.next() else {
            continue;
        };
        let key = key.trim_end_matches(':');
        let value: i64 = value.parse().unwrap_or(0);
        match key {
            "MemTotal" => mem_total = value,
            "MemFree" => mem_free = value,
            "Buffers" => buffers = value,
            "Cached" => cached = value,
            "SReclaimable" => s_reclaimable = value,
            "Shmem" => shmem = value,
            "MemAvailable" => mem_avail = value,
            _ => {}
        }
    }
    let used = if mem_avail > 0 {
        mem_total - mem_avail
    } else {
        mem_total + shmem - mem_free - buffers - cached - s_reclaimable
    };
    Ok((used, mem_total))
}

fn get_memory_darwin() -> Result<(i64, i64), ()> {
    let page_size = sysctl_i64("hw.pagesize")?;
    let mut mem_total = sysctl_i64("hw.memsize")?;
    mem_total /= 1024;
    let pageable = sysctl_i64("vm.page_pageable_internal_count")?;
    let purgeable = sysctl_i64("vm.page_purgeable_count")?;
    let output = util::command_output("vm_stat", &[]).map_err(|_| ())?;
    let output = String::from_utf8_lossy(&output);
    let mut wired = 0i64;
    let mut compressed = 0i64;
    for line in output.split('\n') {
        if line.contains("wired") {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 4 {
                wired = fields[3].trim_end_matches('.').parse().unwrap_or(0);
            }
        }
        if line.contains("occupied") {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() >= 5 {
                compressed = fields[4].trim_end_matches('.').parse().unwrap_or(0);
            }
        }
    }
    let pages_app = pageable - purgeable;
    let mem_used = (pages_app + wired + compressed) * page_size / 1024;
    Ok((mem_used, mem_total))
}

fn get_memory_bsd(os_name: &str) -> Result<(i64, i64), ()> {
    let mut mem_total = if os_name == NETBSD {
        sysctl_i64("hw.physmem64")?
    } else {
        sysctl_i64("hw.physmem")?
    };
    mem_total /= 1024;
    if os_name == OPENBSD {
        let mem_free = get_vmstat_value(3);
        return Ok((mem_free * 1024, mem_total));
    }
    let mem_free = if os_name == NETBSD {
        get_vmstat_value(5)
    } else {
        let page_size = sysctl_i64("hw.pagesize")?;
        let inactive = sysctl_i64("vm.stats.vm.v_inactive_count").unwrap_or(0);
        let unused = sysctl_i64("vm.stats.vm.v_free_count").unwrap_or(0);
        let cache = sysctl_i64("vm.stats.vm.v_cache_count").unwrap_or(0);
        (inactive + unused + cache) * page_size / 1024
    };
    Ok((mem_total - mem_free, mem_total))
}

fn get_memory_solaris() -> Result<(i64, i64), ()> {
    let page_size = get_page_size()?;
    let pages_total = last_i64(&util::run_command(
        "kstat",
        &["-p", "unix:0:system_pages:pagestotal"],
    ));
    let pages_free = last_i64(&util::run_command(
        "kstat",
        &["-p", "unix:0:system_pages:pagesfree"],
    ));
    let mem_total = pages_total * page_size / 1024;
    let mem_free = pages_free * page_size / 1024;
    Ok((mem_total - mem_free, mem_total))
}

fn sysctl_i64(name: &str) -> Result<i64, ()> {
    let out = util::run_command("sysctl", &["-n", name]);
    out.trim().parse().map_err(|_| ())
}

fn get_page_size() -> Result<i64, ()> {
    let out = util::run_command("pagesize", &[]);
    out.trim().parse().map_err(|_| ())
}

fn get_vmstat_value(column: usize) -> i64 {
    let out = util::run_command("vmstat", &[]);
    let lines: Vec<&str> = out.split('\n').collect();
    if lines.len() < 3 {
        return 0;
    }
    let fields: Vec<&str> = lines[lines.len() - 2].split_whitespace().collect();
    if fields.len() > column {
        fields[column].parse().unwrap_or(0)
    } else {
        0
    }
}

fn last_i64(s: &str) -> i64 {
    s.split_whitespace()
        .last()
        .and_then(|f| f.parse().ok())
        .unwrap_or(0)
}

#[cfg(windows)]
fn get_memory_windows() -> Result<(i64, i64), ()> {
    let (total, avail, _, _, _, _) = super::windows::memory_status().ok_or(())?;
    if total == 0 {
        return Err(());
    }
    let used = ((total - avail) / 1024) as i64;
    let total = (total / 1024) as i64;
    Ok((used, total))
}

#[cfg(not(windows))]
fn get_memory_windows() -> Result<(i64, i64), ()> {
    Err(())
}

pub(crate) fn swap(os_name: &str, show_percent: bool) -> String {
    let pair = if os_name == LINUX {
        get_swap_linux().ok()
    } else if os_name == WINDOWS {
        get_swap_windows().ok()
    } else {
        None
    };
    let Some((used, total)) = pair else {
        return String::new();
    };
    if total <= 0 {
        return String::new();
    }
    format_flexible_pair(used, total, show_percent)
}

fn get_swap_linux() -> Result<(i64, i64), ()> {
    let text = std::fs::read_to_string("/proc/meminfo").map_err(|_| ())?;
    let mut total = 0i64;
    let mut free = 0i64;
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(key) = fields.next() else {
            continue;
        };
        let Some(value) = fields.next() else {
            continue;
        };
        let value: i64 = value.parse().unwrap_or(0);
        match key.trim_end_matches(':') {
            "SwapTotal" => total = value,
            "SwapFree" => free = value,
            _ => {}
        }
    }
    if total <= 0 {
        return Err(());
    }
    Ok(((total - free) * 1024, total * 1024))
}

#[cfg(windows)]
fn get_swap_windows() -> Result<(i64, i64), ()> {
    if let Some((used, total)) = super::windows::pagefile_bytes() {
        if total > 0 {
            return Ok((used, total));
        }
    }
    let (total_phys, avail_phys, total_page, avail_page, _, _) =
        super::windows::memory_status().ok_or(())?;
    if total_page < total_phys {
        return Err(());
    }
    let total = (total_page - total_phys) as i64;
    let mut used = ((total_page - avail_page) as i64) - ((total_phys - avail_phys) as i64);
    if used < 0 {
        used = 0;
    }
    Ok((used, total))
}

#[cfg(not(windows))]
fn get_swap_windows() -> Result<(i64, i64), ()> {
    Err(())
}

fn format_flexible_pair(used: i64, total: i64, show_percent: bool) -> String {
    let mut text = format!("{} / {}", flexible_bytes(used), flexible_bytes(total));
    if show_percent && total > 0 {
        text.push_str(&format!(" ({}%)", used * 100 / total));
    }
    text
}

pub(crate) fn flexible_bytes(mut n: i64) -> String {
    if n < 0 {
        n = 0;
    }
    const GIB: i64 = 1024 * 1024 * 1024;
    const MIB: i64 = 1024 * 1024;
    if n >= GIB {
        format!("{:.2} GiB", n as f64 / GIB as f64)
    } else {
        format!("{:.2} MiB", n as f64 / MIB as f64)
    }
}

fn format_memory(used_kib: i64, total_kib: i64, percent: i32, config: &MemConfig<'_>) -> String {
    let (label, divider): (&str, i64) = match config.unit {
        "tib" => ("TiB", 1024 * 1024 * 1024),
        "gib" => ("GiB", 1024 * 1024),
        "kib" => ("KiB", 1),
        _ => ("MiB", 1024),
    };
    let (used_str, total_str) = if config.precision == 0 {
        (
            format!("{}", used_kib / divider),
            format!("{}", total_kib / divider),
        )
    } else {
        let precision = config.precision.max(0) as u32;
        let multiplier = 10i64.pow(precision);
        let used_int = used_kib / divider;
        let used_dec = (used_kib % divider) * multiplier / divider;
        let total_int = total_kib / divider;
        let total_dec = (total_kib % divider) * multiplier / divider;
        (
            format!("{used_int}.{used_dec:0width$}", width = precision as usize),
            format!(
                "{total_int}.{total_dec:0width$}",
                width = precision as usize
            ),
        )
    };
    let mut info = format!("{used_str} {label} / {total_str} {label}");
    if config.show_percent {
        info.push_str(&format!(" ({percent}%)"));
    }
    match config.display_mode {
        "bar" => generate_bar(used_kib, total_kib, config),
        "infobar" => format!("{info} {}", generate_bar(used_kib, total_kib, config)),
        "barinfo" => format!("{} {info}", generate_bar(used_kib, total_kib, config)),
        _ => info,
    }
}

fn generate_bar(used: i64, total: i64, config: &MemConfig<'_>) -> String {
    if total == 0 {
        return String::new();
    }
    let width = config.bar_width.max(0);
    let mut filled = ((used as f64) / (total as f64) * (width as f64)) as i32;
    if filled > width {
        filled = width;
    }
    if filled < 0 {
        filled = 0;
    }
    let bar = format!(
        "{}{}",
        config.bar_filled.repeat(filled as usize),
        config.bar_empty.repeat((width - filled) as usize)
    );
    format!("[{bar}]")
}
