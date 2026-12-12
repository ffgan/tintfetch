//! Users, locale, tool versions, terminal name, color blocks, and size.

use std::sync::OnceLock;

use super::os::LINUX;
use super::text::find_tool_version;
use crate::util;

pub(crate) fn users() -> String {
    let names = platform_users();
    if !names.is_empty() {
        return names.join(", ");
    }
    let out = util::run_command("who", &[]);
    if out.is_empty() {
        return String::new();
    }
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    for line in out.split('\n') {
        let mut fields = line.split_whitespace();
        let Some(name) = fields.next() else {
            continue;
        };
        if seen.insert(name.to_string()) {
            names.push(name.to_string());
        }
    }
    names.join(", ")
}

#[cfg(windows)]
fn platform_users() -> Vec<String> {
    let mut name = util::env("USERNAME");
    if name.is_empty() {
        name = util::env("USER");
    }
    if let Some(i) = name.rfind('\\') {
        name = name[i + 1..].to_string();
    }
    let name = name.trim().to_string();
    if name.is_empty() {
        Vec::new()
    } else {
        vec![name]
    }
}

#[cfg(not(windows))]
fn platform_users() -> Vec<String> {
    Vec::new()
}

pub(crate) fn locale() -> String {
    for key in ["LC_ALL", "LANG", "LC_MESSAGES"] {
        let v = util::env(key);
        let v = v.trim();
        if !v.is_empty() {
            return v.to_string();
        }
    }
    for path in ["/etc/locale.conf", "/etc/default/locale"] {
        let data = std::fs::read_to_string(path).unwrap_or_default();
        if data.is_empty() {
            continue;
        }
        for line in data.split('\n') {
            let line = line.trim();
            if let Some(rest) = line
                .strip_prefix("LANG=")
                .or_else(|| line.strip_prefix("LC_ALL="))
            {
                return rest
                    .trim()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .to_string();
            }
        }
    }
    String::new()
}

pub(crate) fn tool_version(bins: &[&str], args: &[&str]) -> String {
    let args: Vec<&str> = if args.is_empty() {
        vec!["--version"]
    } else {
        args.to_vec()
    };
    for bin in bins {
        if !util::command_exists(bin) {
            continue;
        }
        let out = util::exec_output(bin, &args);
        let mut line = "";
        for candidate in out.split('\n') {
            let candidate = candidate.trim();
            if !candidate.is_empty() {
                line = candidate;
                break;
            }
        }
        if line.is_empty() {
            continue;
        }
        let m = find_tool_version(line);
        if !m.is_empty() {
            return m.trim_start_matches('v').to_string();
        }
        return line.to_string();
    }
    String::new()
}

pub(crate) fn term(os_name: &str) -> String {
    static TERM: OnceLock<String> = OnceLock::new();
    // The first caller wins, matching the Go sync.Once cache.
    TERM.get_or_init(|| detect_term(os_name)).clone()
}

fn detect_term(os_name: &str) -> String {
    let term_program = util::env("TERM_PROGRAM");
    let term_env = util::env("TERM");
    let mut term = match term_program.as_str() {
        "iTerm.app" => "iTerm2".to_string(),
        "Terminal.app" | "Apple_Terminal" => "Apple Terminal".to_string(),
        "Hyper" => "HyperTerm".to_string(),
        _ => {
            if term_program.is_empty() {
                String::new()
            } else {
                term_program
                    .strip_suffix(".app")
                    .unwrap_or(&term_program)
                    .to_string()
            }
        }
    };
    if term_env == "tw52" || term_env == "tw100" {
        term = "TosWin2".into();
    }
    if !util::env("SSH_CONNECTION").is_empty() {
        term = util::env("SSH_TTY");
    }
    if !util::env("WT_SESSION").is_empty() {
        term = "Windows Terminal".into();
    }
    if term.is_empty() {
        let mut parent = parent_pid();
        while parent > 1 {
            let name = process_base(parent, os_name);
            if name.contains("gnome-terminal") {
                term = "gnome-terminal".into();
            } else if name == "kgx" {
                term = "gnome-console".into();
            } else if name == "urxvtd" || name == "urxvt" {
                term = "urxvt".into();
            } else if name.contains("nvim") {
                term = "Neovim Terminal".into();
            } else if name.contains("NeoVimServer") {
                term = "VimR Terminal".into();
            } else if known_terminal(&name) {
                term = name.clone();
            }
            let next = util::parent_pid(parent);
            if !term.is_empty() || next == parent || next <= 1 || is_stop_parent(&name) {
                break;
            }
            parent = next;
            if name.is_empty() || is_shell(&name) || is_ignored_parent(&name) {
                continue;
            }
        }
    }
    if term.is_empty() && !term_env.is_empty() && term_env != "dumb" && term_env != "linux" {
        term = term_env;
    }
    if util::env("FIG_TERM") == "1" {
        term.push_str(" + Fig");
    }
    let termux = util::env("TERMUX_VERSION");
    if !termux.is_empty() && (term.is_empty() || term == "com.termux") {
        term = format!("Termux {termux}");
    }
    term
}

#[cfg(unix)]
fn parent_pid() -> i32 {
    unsafe { libc::getppid() }
}

#[cfg(windows)]
fn parent_pid() -> i32 {
    let mut info = [0u8; 64];
    let current = unsafe { util::win_call("kernel32.dll", "GetCurrentProcess", &[]) };
    let status = unsafe {
        util::win_call(
            "ntdll.dll",
            "NtQueryInformationProcess",
            &[current, 0, info.as_mut_ptr() as usize, 48, 0],
        )
    };
    if status != 0 {
        return 0;
    }
    let ppid = u64::from_le_bytes(info[32..40].try_into().unwrap());
    ppid as i32
}

#[cfg(not(any(unix, windows)))]
fn parent_pid() -> i32 {
    0
}

fn process_base(pid: i32, os_name: &str) -> String {
    let mut name = util::process_name(&pid.to_string());
    if os_name == LINUX {
        if let Ok(real) = std::fs::read_link(format!("/proc/{pid}/exe")) {
            if let Some(base) = real.file_name().and_then(|s| s.to_str()) {
                if !base.is_empty() && base != "." {
                    name = base.to_string();
                }
            }
        }
    }
    name = super::text::base_name(&name).to_string();
    if name.starts_with('.') && name.ends_with("-wrapped") {
        name = name.strip_prefix('.').unwrap_or(&name).to_string();
        name = name.strip_suffix("-wrapped").unwrap_or(&name).to_string();
    }
    name
}

fn is_shell(name: &str) -> bool {
    matches!(
        name,
        "sh" | "bash"
            | "zsh"
            | "fish"
            | "dash"
            | "ash"
            | "ksh"
            | "mksh"
            | "tcsh"
            | "nu"
            | "elvish"
            | "xonsh"
            | "oil"
            | "osh"
            | "yash"
            | "pwsh"
            | "csh"
    )
}

fn is_stop_parent(name: &str) -> bool {
    name == "tmux" || name.contains("sshd")
}

fn is_ignored_parent(name: &str) -> bool {
    matches!(
        name,
        "sudo"
            | "su"
            | "doas"
            | "login"
            | "init"
            | "systemd"
            | "node"
            | "python"
            | "python3"
            | "go"
            | "ruby"
            | "perl"
            | "java"
    ) || name.contains("systemd")
        || name.contains("containerd")
}

fn known_terminal(name: &str) -> bool {
    const KNOWN: &[&str] = &[
        "xfce4-terminal",
        "konsole",
        "xterm",
        "alacritty",
        "kitty",
        "wezterm",
        "tilix",
        "terminator",
        "terminology",
        "st",
        "foot",
        "ghostty",
        "contour",
        "hyper",
        "tabby",
        "warp",
        "code",
        "cursor",
        "mate-terminal",
        "lxterminal",
        "qterminal",
        "yakuake",
        "termite",
        "sakura",
        "tilda",
        "guake",
        "ptyxis",
        "rio",
        "blackbox-terminal",
        "gnome-terminal",
        "gnome-console",
        "urxvt",
        "rxvt",
        "cool-retro-term",
        "x-terminal-emul",
    ];
    KNOWN.contains(&name)
}

pub(crate) fn color_blocks(
    mut width: i32,
    mut height: i32,
    mut start: i32,
    mut end: i32,
) -> Vec<String> {
    if width <= 0 {
        width = 3;
    }
    if height <= 0 {
        height = 1;
    }
    if end < start {
        start = 0;
        end = 15;
    }
    let block = " ".repeat(width as usize);
    let mut low = String::new();
    let mut high = String::new();
    for i in start..=end {
        if (0..=7).contains(&i) {
            low.push_str(&format!("\u{1b}[3{i};4{i}m{block}"));
        } else if i >= 0 {
            high.push_str(&format!("\u{1b}[38;5;{i};48;5;{i}m{block}"));
        }
    }
    if !low.is_empty() {
        low.push_str("\u{1b}[0m");
    }
    if !high.is_empty() {
        high.push_str("\u{1b}[0m");
    }
    let mut rows = Vec::new();
    for _ in 0..height {
        if !low.is_empty() {
            rows.push(low.clone());
        }
    }
    for _ in 0..height {
        if !high.is_empty() {
            rows.push(high.clone());
        }
    }
    rows
}

pub(crate) fn term_size() -> String {
    term_size_impl()
}

#[cfg(target_os = "linux")]
fn term_size_impl() -> String {
    use std::os::fd::AsRawFd;
    if let Some((cols, rows)) = ioctl_size(std::io::stdout().as_raw_fd()) {
        return format!("{cols}x{rows}");
    }
    if let Some((cols, rows)) = ioctl_size(std::io::stderr().as_raw_fd()) {
        return format!("{cols}x{rows}");
    }
    if let Ok(tty) = std::fs::File::open("/dev/tty") {
        if let Some((cols, rows)) = ioctl_size(tty.as_raw_fd()) {
            return format!("{cols}x{rows}");
        }
    }
    String::new()
}

#[cfg(target_os = "linux")]
fn ioctl_size(fd: i32) -> Option<(i32, i32)> {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) };
    if rc != 0 || ws.ws_col == 0 || ws.ws_row == 0 {
        return None;
    }
    Some((ws.ws_col as i32, ws.ws_row as i32))
}

#[cfg(not(target_os = "linux"))]
fn term_size_impl() -> String {
    String::new()
}
