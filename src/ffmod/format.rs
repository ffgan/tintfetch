//! Fetch-line formatting shared by the sysfs and host detectors.

use std::collections::HashSet;
use std::thread;
use std::time::Duration;

use super::parse::CpuSample;
use super::state;

#[derive(Clone)]
pub(crate) struct NetCounter {
    pub(crate) name: String,
    pub(crate) rx: u64,
    pub(crate) tx: u64,
}

pub(crate) struct DiskRate {
    pub(crate) name: String,
    pub(crate) read: f64,
    pub(crate) write: f64,
    pub(crate) combined: bool,
}

pub(crate) struct CacheCount {
    pub(crate) level: i32,
    pub(crate) size: u64,
    pub(crate) kind: String,
    pub(crate) num: i32,
}

pub(crate) fn format_bytes(n: u64) -> String {
    let units = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < units.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 || v == v.trunc() {
        format!("{v:.0} {}", units[i])
    } else {
        format!("{v:.2} {}", units[i])
    }
}

pub(crate) fn join_lines<I, S>(lines: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in lines {
        let line = line.as_ref().trim();
        if line.is_empty() || !seen.insert(line.to_string()) {
            continue;
        }
        out.push(line.to_string());
    }
    out.join("\n")
}

pub(crate) fn first_line(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    text.split('\n').next().unwrap_or("").trim().to_string()
}

pub(crate) fn per_second(n: u64, seconds: f64) -> String {
    if seconds <= 0.0 {
        return format_bytes(n);
    }
    let rate = (n as f64 / seconds) as u64;
    format!("{}/s", format_bytes(rate))
}

pub(crate) fn format_disk_rate(name: &str, read: u64, write: u64, seconds: f64) -> String {
    format!(
        "{name}: {} (R) - {} (W)",
        per_second(read, seconds),
        per_second(write, seconds)
    )
}

pub(crate) fn format_net_rate(name: &str, rx: u64, tx: u64, seconds: f64) -> String {
    format!(
        "{name}: {} (rx) - {} (tx)",
        per_second(rx, seconds),
        per_second(tx, seconds)
    )
}

pub(crate) fn format_processes(n: u64, threads: u64, have_threads: bool) -> String {
    if n == 0 {
        return String::new();
    }
    if !have_threads {
        return n.to_string();
    }
    format!("{n} ({threads} threads)")
}

pub(crate) fn add_cache(
    mut items: Vec<CacheCount>,
    level: i32,
    size: u64,
    kind: &str,
) -> Vec<CacheCount> {
    for item in &mut items {
        if item.level == level && item.size == size && item.kind == kind {
            item.num += 1;
            return items;
        }
    }
    items.push(CacheCount {
        level,
        size,
        kind: kind.to_string(),
        num: 1,
    });
    items
}

pub(crate) fn summarize_cache(mut items: Vec<CacheCount>) -> String {
    if items.is_empty() {
        return String::new();
    }
    items.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.kind.cmp(&b.kind)));
    let mut lines = Vec::new();
    for level in 1..=4 {
        let mut parts = Vec::new();
        for it in &items {
            if it.level != level {
                continue;
            }
            let mut size = format_bytes(it.size);
            if it.num > 1 {
                size = format!("{}x {size}", it.num);
            }
            parts.push(format!("{size} ({})", it.kind));
        }
        if !parts.is_empty() {
            lines.push(format!("L{level}: {}", parts.join(", ")));
        }
    }
    lines.join("\n")
}

#[allow(dead_code)]
pub(crate) fn format_counter_rates(
    first: &[NetCounter],
    second: &[NetCounter],
    seconds: f64,
) -> String {
    let mut lines = Vec::new();
    for item in second {
        let old = first.iter().find(|prev| prev.name == item.name);
        let (rx, tx) = if seconds > 0.0 {
            let Some(old) = old else {
                continue;
            };
            let rx = if item.rx >= old.rx {
                item.rx - old.rx
            } else {
                0
            };
            let tx = if item.tx >= old.tx {
                item.tx - old.tx
            } else {
                0
            };
            (rx, tx)
        } else {
            (item.rx, item.tx)
        };
        lines.push(format_net_rate(&item.name, rx, tx, seconds));
    }
    join_lines(lines)
}

#[allow(dead_code)]
pub(crate) fn format_disk_rates(rates: &[DiskRate]) -> String {
    let mut lines = Vec::new();
    for rate in rates {
        if rate.combined {
            lines.push(format!(
                "{}: {}",
                rate.name,
                per_second(rate.read as u64, 1.0)
            ));
            continue;
        }
        lines.push(format_disk_rate(
            &rate.name,
            rate.read as u64,
            rate.write as u64,
            1.0,
        ));
    }
    join_lines(lines)
}

#[allow(dead_code)]
pub(crate) fn usage_from_samples(read: impl Fn() -> Option<CpuSample>) -> String {
    let Some(first) = read() else {
        return String::new();
    };
    let pause = state::usage_pause();
    if pause <= Duration::ZERO {
        return String::new();
    }
    thread::sleep(pause);
    let Some(second) = read() else {
        return String::new();
    };
    super::parse::usage_percent(first, second)
}

pub(crate) fn seconds(span: Duration) -> f64 {
    span.as_secs_f64()
}
