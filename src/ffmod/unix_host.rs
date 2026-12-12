//! Shared BSD and macOS command probes.

use std::thread;

use super::cmd;
use super::format;
use super::parse_host;
use super::state;

pub(crate) fn sysctl_uint(key: &str) -> u64 {
    cmd::run_out("sysctl", &["-n", key]).parse().unwrap_or(0)
}

pub(crate) fn read_cp_time() -> Option<super::parse::CpuSample> {
    parse_host::parse_cp_time(&cmd::run_out("sysctl", &["-n", "kern.cp_time"]))
}

pub(crate) fn unix_init(fallback: &str) -> String {
    let mut name = cmd::run_out("ps", &["-p", "1", "-o", "comm="]);
    if name.is_empty() {
        return fallback.to_string();
    }
    if let Some(i) = name.rfind(['/', '\\']) {
        name = name[i + 1..].to_string();
    }
    name
}

pub(crate) fn ps_names() -> Vec<String> {
    cmd::run_out("ps", &["-axc", "-o", "comm="])
        .split_whitespace()
        .map(|s| s.to_string())
        .collect()
}

pub(crate) fn unix_processes() -> String {
    let text = cmd::run_out("ps", &["-ax", "-o", "comm=,nlwp="]);
    let (mut n, mut threads, mut have) = parse_host::parse_ps_count(&text);
    if n == 0 {
        let text = cmd::run_out("ps", &["-axc", "-o", "comm="]);
        (n, threads, have) = parse_host::parse_ps_count(&text);
    }
    format::format_processes(n, threads, have)
}

pub(crate) fn unix_top() -> String {
    format::join_lines(parse_host::parse_ps_top(&cmd::run_out(
        "ps",
        &["-axrc", "-o", "%cpu=,comm="],
    )))
}

pub(crate) fn unix_net_io() -> String {
    let read = || parse_host::parse_netstat_ib(&cmd::run_out("netstat", &["-ib"]));
    let first = read();
    if first.is_empty() {
        return String::new();
    }
    let span = state::io_sample();
    let second = if span > std::time::Duration::ZERO {
        thread::sleep(span);
        read()
    } else {
        first.clone()
    };
    format::format_counter_rates(&first, &second, format::seconds(span))
}
