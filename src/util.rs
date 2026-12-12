//! Process, file, and registry helpers shared by every detector.
//!
//! Command probes time out after 8 seconds. A non-zero exit makes
//! [`run_command`] return an empty string, matching the previous runtime.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

pub const ON: &str = "on";
pub const OFF: &str = "off";
pub const AUTO: &str = "auto";

pub const HKCU: usize = 0x8000_0001;
pub const HKLM: usize = 0x8000_0002;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(8);

pub fn unquote(s: &str) -> String {
    s.trim_matches(|c| c == '"' || c == '\'').to_string()
}

pub fn trim(s: &str) -> String {
    s.trim().to_string()
}

pub fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_default()
}

pub fn config_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        let app = env("APPDATA");
        if app.is_empty() {
            None
        } else {
            Some(PathBuf::from(app))
        }
    } else {
        let xdg = env("XDG_CONFIG_HOME");
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg));
        }
        let home = env("HOME");
        if home.is_empty() {
            None
        } else {
            Some(PathBuf::from(home).join(".config"))
        }
    }
}

pub fn file_exists(path: &str) -> bool {
    fs::metadata(path).is_ok()
}

pub fn path_exists(path: &str) -> bool {
    file_exists(path)
}

pub fn read_bytes(path: &str) -> Option<Vec<u8>> {
    fs::read(path).ok()
}

pub fn read_to_string(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

pub fn read_first_line(path: &str) -> String {
    read_to_string(path)
        .split('\n')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn read_file_trim(path: &str) -> String {
    read_to_string(path).trim().to_string()
}

pub fn glob_len(pattern: &str) -> usize {
    glob_paths(pattern).len()
}

pub fn glob_paths(pattern: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    glob_into(Path::new(pattern), &mut out);
    out
}

fn glob_into(pattern: &Path, out: &mut Vec<PathBuf>) {
    let text = pattern.to_string_lossy();
    if !text.contains('*') {
        if pattern.exists() {
            out.push(pattern.to_path_buf());
        }
        return;
    }
    let parts: Vec<&str> = text.split('/').collect();
    let abs = text.starts_with('/');
    walk_glob(
        if abs { Path::new("/") } else { Path::new(".") },
        &parts,
        abs,
        out,
    );
}

fn walk_glob(dir: &Path, parts: &[&str], abs: bool, out: &mut Vec<PathBuf>) {
    if parts.is_empty() {
        return;
    }
    let head = parts[0];
    let rest = &parts[1..];
    if head.is_empty() {
        walk_glob(dir, rest, abs, out);
        return;
    }
    if !head.contains('*') {
        let next = dir.join(head);
        if rest.is_empty() {
            if next.exists() {
                out.push(next);
            }
        } else if next.is_dir() {
            walk_glob(&next, rest, abs, out);
        }
        return;
    }
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for ent in read.flatten() {
        let name = ent.file_name();
        let name = name.to_string_lossy();
        if !glob_match(head, &name) {
            continue;
        }
        let next = ent.path();
        if rest.is_empty() {
            out.push(next);
        } else if next.is_dir() {
            walk_glob(&next, rest, abs, out);
        }
    }
}

fn glob_match(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    if !name.starts_with(parts[0]) {
        return false;
    }
    let mut rest = &name[parts[0].len()..];
    for (i, part) in parts.iter().enumerate().skip(1) {
        if i + 1 == parts.len() {
            return rest.ends_with(part);
        }
        if part.is_empty() {
            continue;
        }
        if let Some(pos) = rest.find(part) {
            rest = &rest[pos + part.len()..];
        } else {
            return false;
        }
    }
    true
}

pub fn parent_pid(pid: i32) -> i32 {
    if let Some(p) = parent_pid_fast(pid) {
        return p;
    }
    let out = command_output("ps", &["-o", "ppid=", "-p", &pid.to_string()]);
    let Ok(out) = out else {
        return 0;
    };
    let s = String::from_utf8_lossy(&out);
    s.trim().parse().unwrap_or(0)
}

pub fn process_name(pid: &str) -> String {
    if let Some(name) = process_name_fast(pid) {
        return name;
    }
    run_command("ps", &["-p", pid, "-o", "comm="])
}

pub fn process_names() -> Option<Vec<String>> {
    process_names_fast()
}

pub fn scan_processes(ps_flags: &[&str], names: &[&str]) -> String {
    if let Some(comms) = process_names_fast() {
        let running: std::collections::HashSet<&str> = comms.iter().map(String::as_str).collect();
        for n in names {
            if running.contains(*n) {
                return (*n).to_string();
            }
            if n.len() > 15 && running.contains(&n[..15]) {
                return (*n).to_string();
            }
        }
        return String::new();
    }
    let mut out = run_command("ps", &["-e", "-o", "comm="]);
    if out.trim().is_empty() && !ps_flags.is_empty() {
        out = run_command("ps", ps_flags);
    }
    let mut found = std::collections::HashSet::new();
    for line in out.split('\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        found.insert(line.to_string());
        if let Some(last) = line.split_whitespace().last() {
            found.insert(last.to_string());
        }
    }
    for n in names {
        if found.contains(*n) {
            return (*n).to_string();
        }
        if n.len() > 15 && found.contains(&n[..15]) {
            return (*n).to_string();
        }
    }
    String::new()
}

pub fn run_first(name: &str, args: &[&str]) -> String {
    run_command(name, args)
}

pub fn run_command(name: &str, args: &[&str]) -> String {
    match command_output(name, args) {
        Ok(out) => String::from_utf8_lossy(&out).trim().to_string(),
        Err(_) => String::new(),
    }
}

pub fn run_command_count(name: &str, args: &[&str]) -> i32 {
    let Ok(out) = command_output(name, args) else {
        return 0;
    };
    let text = String::from_utf8_lossy(&out);
    let lines = text.matches('\n').count();
    if text.ends_with('\n') {
        lines as i32
    } else if text.is_empty() {
        0
    } else {
        lines as i32 + 1
    }
}

pub fn command_exists(cmd: &str) -> bool {
    look_path(cmd).is_some()
}

pub fn look_path(file: &str) -> Option<PathBuf> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<PathBuf>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hit) = guard.get(file) {
        return hit.clone();
    }
    let found = which(file);
    guard.insert(file.to_string(), found.clone());
    found
}

fn which(file: &str) -> Option<PathBuf> {
    if file.contains('/') || file.contains('\\') {
        return Path::new(file).is_file().then(|| PathBuf::from(file));
    }
    let path = env("PATH");
    let exts: Vec<String> = if cfg!(windows) {
        env("PATHEXT")
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };
    for dir in path.split(if cfg!(windows) { ';' } else { ':' }) {
        if dir.is_empty() {
            continue;
        }
        let candidate = Path::new(dir).join(file);
        if candidate.is_file() {
            return Some(candidate);
        }
        for ext in &exts {
            let with = Path::new(dir).join(format!("{file}{ext}"));
            if with.is_file() {
                return Some(with);
            }
        }
    }
    None
}

pub fn command_output(name: &str, args: &[&str]) -> Result<Vec<u8>, std::io::Error> {
    run_captured(name, args, false)
}

pub fn command_combined(name: &str, args: &[&str]) -> Result<Vec<u8>, std::io::Error> {
    run_captured(name, args, true)
}

pub fn exec_output(name: &str, args: &[&str]) -> String {
    command_combined(name, args)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

pub fn pkg_count(cmd: &[&str]) -> i32 {
    if cmd.is_empty() {
        return 0;
    }
    let Ok(out) = command_output(cmd[0], &cmd[1..]) else {
        return 0;
    };
    out.iter().filter(|b| **b == b'\n').count() as i32
}

fn run_captured(name: &str, args: &[&str], combined: bool) -> Result<Vec<u8>, std::io::Error> {
    let mut command = Command::new(name);
    command.args(args).stdin(Stdio::null());
    if combined {
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        command.stdout(Stdio::piped()).stderr(Stdio::null());
    }
    let mut child = command.spawn()?;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(out) = stdout.as_mut() {
            let _ = out.read_to_end(&mut buf);
        }
        if let Some(err) = stderr.as_mut() {
            let _ = err.read_to_end(&mut buf);
        }
        buf
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > COMMAND_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "command timed out",
            ));
        }
        thread::sleep(Duration::from_millis(15));
    };
    let buf = reader.join().unwrap_or_default();
    if status.success() {
        Ok(buf)
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "command failed",
        ))
    }
}

/// Run a command with the caller's stdin/stdout/stderr and no timeout.
pub fn run_inherit(name: &str, args: &[&str]) -> Result<(), String> {
    match Command::new(name).args(args).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{name} exited with {status}")),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            Err(format!("{name} was not found"))
        }
        Err(err) => Err(err.to_string()),
    }
}

pub fn write_temp(pattern_prefix: &str, body: &str) -> Result<PathBuf, String> {
    let dir = env("TMPDIR");
    let dir = if dir.is_empty() {
        std::env::temp_dir()
    } else {
        PathBuf::from(dir)
    };
    let path = dir.join(format!(
        "{pattern_prefix}{}-{}.txt",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let mut file = fs::File::create(&path).map_err(|e| e.to_string())?;
    file.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn reg_string(root: usize, path: &str, name: &str) -> Option<String> {
    let (kind, data) = reg_query(root, path, name)?;
    if kind != 1 || data.len() < 2 {
        return None;
    }
    let mut units = Vec::new();
    let mut i = 0;
    while i + 1 < data.len() {
        let c = u16::from_le_bytes([data[i], data[i + 1]]);
        if c == 0 {
            break;
        }
        units.push(c);
        i += 2;
    }
    Some(String::from_utf16_lossy(&units))
}

pub fn reg_bytes(root: usize, path: &str, name: &str) -> Option<Vec<u8>> {
    reg_query(root, path, name).map(|(_, data)| data)
}

pub fn reg_key_exists(root: usize, path: &str) -> bool {
    reg_key_exists_impl(root, path)
}

pub fn reg_uint(root: usize, path: &str, name: &str) -> Option<u32> {
    let (kind, data) = reg_query(root, path, name)?;
    if (kind != 4 && kind != 11) || data.len() < 4 {
        return None;
    }
    Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
}

pub fn reg_uint64(root: usize, path: &str, name: &str) -> Option<u64> {
    let (kind, data) = reg_query(root, path, name)?;
    match kind {
        11 if data.len() >= 8 => Some(u64::from_le_bytes(data[..8].try_into().ok()?)),
        4 if data.len() >= 4 => Some(u32::from_le_bytes(data[..4].try_into().ok()?) as u64),
        _ => None,
    }
}

pub fn reg_subkeys(root: usize, path: &str) -> Option<Vec<String>> {
    reg_subkeys_impl(root, path)
}

#[cfg(not(windows))]
fn reg_query(_root: usize, _path: &str, _name: &str) -> Option<(u32, Vec<u8>)> {
    None
}

#[cfg(not(windows))]
fn reg_key_exists_impl(_root: usize, _path: &str) -> bool {
    false
}

#[cfg(not(windows))]
fn reg_subkeys_impl(_root: usize, _path: &str) -> Option<Vec<String>> {
    None
}

#[cfg(not(target_os = "linux"))]
fn parent_pid_fast(_pid: i32) -> Option<i32> {
    None
}

#[cfg(not(target_os = "linux"))]
fn process_name_fast(_pid: &str) -> Option<String> {
    if fs::metadata("/proc").is_err() {
        return None;
    }
    None
}

#[cfg(target_os = "linux")]
fn parent_pid_fast(pid: i32) -> Option<i32> {
    let path = format!("/proc/{pid}/stat");
    let Ok(text) = fs::read_to_string(&path) else {
        if fs::metadata("/proc").is_err() {
            return None;
        }
        return Some(0);
    };
    let i = text.rfind(')')?;
    if i + 2 >= text.len() {
        return Some(0);
    }
    let fields: Vec<&str> = text[i + 2..].split_whitespace().collect();
    if fields.len() < 2 {
        return Some(0);
    }
    Some(fields[1].parse().unwrap_or(0))
}

#[cfg(target_os = "linux")]
fn process_name_fast(pid: &str) -> Option<String> {
    match fs::read_to_string(format!("/proc/{pid}/comm")) {
        Ok(text) => Some(text.trim().to_string()),
        Err(_) => {
            if fs::metadata("/proc").is_err() {
                None
            } else {
                Some(String::new())
            }
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn process_names_fast() -> Option<Vec<String>> {
    None
}

#[cfg(windows)]
fn process_names_fast() -> Option<Vec<String>> {
    None
}

#[cfg(target_os = "linux")]
fn process_names_fast() -> Option<Vec<String>> {
    static CACHE: OnceLock<Option<Vec<String>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let entries = fs::read_dir("/proc").ok()?;
            let mut names = Vec::new();
            for ent in entries.flatten() {
                let name = ent.file_name();
                let name = name.to_string_lossy();
                if name.is_empty() || !name.as_bytes()[0].is_ascii_digit() {
                    continue;
                }
                if let Ok(text) = fs::read_to_string(format!("/proc/{name}/comm")) {
                    let comm = text.trim();
                    if !comm.is_empty() {
                        names.push(comm.to_string());
                    }
                }
            }
            Some(names)
        })
        .clone()
}

/// NUL-terminated UTF-16, for Win32 string arguments.
pub fn utf16z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn win_last_error() -> u32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLastError() -> u32;
    }
    unsafe { GetLastError() }
}

/// Call a Win32 procedure by name. `args` are raw `usize` slots (pointers cast
/// to `usize`). Supports 0 through 12 arguments. Windows x64 and stdcall.
#[cfg(windows)]
pub unsafe fn win_call(dll: &str, proc_name: &str, args: &[usize]) -> usize {
    let Some(ptr) = load_proc(dll, proc_name) else {
        return 0;
    };
    unsafe {
        match args {
            [] => transmute_call0(ptr),
            [a] => transmute_call1(ptr, *a),
            [a, b] => transmute_call2(ptr, *a, *b),
            [a, b, c] => transmute_call3(ptr, *a, *b, *c),
            [a, b, c, d] => transmute_call4(ptr, *a, *b, *c, *d),
            [a, b, c, d, e] => transmute_call5(ptr, *a, *b, *c, *d, *e),
            [a, b, c, d, e, f] => transmute_call6(ptr, *a, *b, *c, *d, *e, *f),
            [a, b, c, d, e, f, g] => transmute_call7(ptr, *a, *b, *c, *d, *e, *f, *g),
            [a, b, c, d, e, f, g, h] => transmute_call8(ptr, *a, *b, *c, *d, *e, *f, *g, *h),
            [a, b, c, d, e, f, g, h, i] => transmute_call9(ptr, *a, *b, *c, *d, *e, *f, *g, *h, *i),
            [a, b, c, d, e, f, g, h, i, j] => {
                transmute_call10(ptr, *a, *b, *c, *d, *e, *f, *g, *h, *i, *j)
            }
            [a, b, c, d, e, f, g, h, i, j, k] => {
                transmute_call11(ptr, *a, *b, *c, *d, *e, *f, *g, *h, *i, *j, *k)
            }
            [a, b, c, d, e, f, g, h, i, j, k, l] => {
                transmute_call12(ptr, *a, *b, *c, *d, *e, *f, *g, *h, *i, *j, *k, *l)
            }
            _ => 0,
        }
    }
}

#[cfg(windows)]
fn load_proc(dll: &str, proc_name: &str) -> Option<*mut core::ffi::c_void> {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut core::ffi::c_void;
        fn GetProcAddress(
            module: *mut core::ffi::c_void,
            name: *const i8,
        ) -> *mut core::ffi::c_void;
    }
    let wide = utf16z(dll);
    let module = unsafe { LoadLibraryW(wide.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let mut cname = Vec::with_capacity(proc_name.len() + 1);
    cname.extend(proc_name.bytes());
    cname.push(0);
    let proc = unsafe { GetProcAddress(module, cname.as_ptr() as *const i8) };
    if proc.is_null() {
        None
    } else {
        Some(proc)
    }
}

#[cfg(windows)]
unsafe fn transmute_call0(p: *mut core::ffi::c_void) -> usize {
    let f: unsafe extern "system" fn() -> usize = unsafe { std::mem::transmute(p) };
    unsafe { f() }
}
#[cfg(windows)]
unsafe fn transmute_call1(p: *mut core::ffi::c_void, a: usize) -> usize {
    let f: unsafe extern "system" fn(usize) -> usize = unsafe { std::mem::transmute(p) };
    unsafe { f(a) }
}
#[cfg(windows)]
unsafe fn transmute_call2(p: *mut core::ffi::c_void, a: usize, b: usize) -> usize {
    let f: unsafe extern "system" fn(usize, usize) -> usize = unsafe { std::mem::transmute(p) };
    unsafe { f(a, b) }
}
#[cfg(windows)]
unsafe fn transmute_call3(p: *mut core::ffi::c_void, a: usize, b: usize, c: usize) -> usize {
    let f: unsafe extern "system" fn(usize, usize, usize) -> usize =
        unsafe { std::mem::transmute(p) };
    unsafe { f(a, b, c) }
}
#[cfg(windows)]
unsafe fn transmute_call4(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) -> usize {
    let f: unsafe extern "system" fn(usize, usize, usize, usize) -> usize =
        unsafe { std::mem::transmute(p) };
    unsafe { f(a, b, c, d) }
}
#[cfg(windows)]
unsafe fn transmute_call5(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
) -> usize {
    let f: unsafe extern "system" fn(usize, usize, usize, usize, usize) -> usize =
        unsafe { std::mem::transmute(p) };
    unsafe { f(a, b, c, d, e) }
}
#[cfg(windows)]
unsafe fn transmute_call6(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    let fptr: unsafe extern "system" fn(usize, usize, usize, usize, usize, usize) -> usize =
        unsafe { std::mem::transmute(p) };
    unsafe { fptr(a, b, c, d, e, f) }
}
#[cfg(windows)]
unsafe fn transmute_call7(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
) -> usize {
    let fptr: unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize) -> usize =
        unsafe { std::mem::transmute(p) };
    unsafe { fptr(a, b, c, d, e, f, g) }
}
#[cfg(windows)]
unsafe fn transmute_call8(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
) -> usize {
    let fptr: unsafe extern "system" fn(
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
    ) -> usize = unsafe { std::mem::transmute(p) };
    unsafe { fptr(a, b, c, d, e, f, g, h) }
}
#[cfg(windows)]
unsafe fn transmute_call9(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
) -> usize {
    let fptr: unsafe extern "system" fn(
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
    ) -> usize = unsafe { std::mem::transmute(p) };
    unsafe { fptr(a, b, c, d, e, f, g, h, i) }
}
#[cfg(windows)]
unsafe fn transmute_call10(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
) -> usize {
    let fptr: unsafe extern "system" fn(
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
    ) -> usize = unsafe { std::mem::transmute(p) };
    unsafe { fptr(a, b, c, d, e, f, g, h, i, j) }
}
#[cfg(windows)]
unsafe fn transmute_call11(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
) -> usize {
    let fptr: unsafe extern "system" fn(
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
    ) -> usize = unsafe { std::mem::transmute(p) };
    unsafe { fptr(a, b, c, d, e, f, g, h, i, j, k) }
}
#[cfg(windows)]
unsafe fn transmute_call12(
    p: *mut core::ffi::c_void,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
    l: usize,
) -> usize {
    let fptr: unsafe extern "system" fn(
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
    ) -> usize = unsafe { std::mem::transmute(p) };
    unsafe { fptr(a, b, c, d, e, f, g, h, i, j, k, l) }
}

#[cfg(windows)]
fn reg_open(root: usize, path: &str) -> Option<usize> {
    let sub = utf16z(path);
    let mut handle: usize = 0;
    let rc = unsafe {
        win_call(
            "advapi32.dll",
            "RegOpenKeyExW",
            &[
                root,
                sub.as_ptr() as usize,
                0,
                0x20019,
                &mut handle as *mut usize as usize,
            ],
        )
    };
    if rc != 0 {
        None
    } else {
        Some(handle)
    }
}

#[cfg(windows)]
fn reg_close(handle: usize) {
    unsafe {
        win_call("advapi32.dll", "RegCloseKey", &[handle]);
    }
}

#[cfg(windows)]
fn reg_query(root: usize, path: &str, name: &str) -> Option<(u32, Vec<u8>)> {
    let handle = reg_open(root, path)?;
    let name_wide = utf16z(name);
    let name_ptr = if name.is_empty() {
        0
    } else {
        name_wide.as_ptr() as usize
    };
    let mut kind: u32 = 0;
    let mut n: u32 = 0;
    let rc = unsafe {
        win_call(
            "advapi32.dll",
            "RegQueryValueExW",
            &[
                handle,
                name_ptr,
                0,
                &mut kind as *mut u32 as usize,
                0,
                &mut n as *mut u32 as usize,
            ],
        )
    };
    if rc != 0 && rc != 234 {
        reg_close(handle);
        return None;
    }
    if n == 0 {
        reg_close(handle);
        return Some((kind, Vec::new()));
    }
    let mut buf = vec![0u8; n as usize];
    let rc = unsafe {
        win_call(
            "advapi32.dll",
            "RegQueryValueExW",
            &[
                handle,
                name_ptr,
                0,
                &mut kind as *mut u32 as usize,
                buf.as_mut_ptr() as usize,
                &mut n as *mut u32 as usize,
            ],
        )
    };
    reg_close(handle);
    if rc != 0 || n as usize > buf.len() {
        return None;
    }
    buf.truncate(n as usize);
    Some((kind, buf))
}

#[cfg(windows)]
fn reg_key_exists_impl(root: usize, path: &str) -> bool {
    if let Some(handle) = reg_open(root, path) {
        reg_close(handle);
        true
    } else {
        false
    }
}

#[cfg(windows)]
fn reg_subkeys_impl(root: usize, path: &str) -> Option<Vec<String>> {
    let handle = reg_open(root, path)?;
    let mut names = Vec::new();
    let mut index = 0usize;
    loop {
        let mut name = [0u16; 256];
        let mut n = name.len() as u32;
        let rc = unsafe {
            win_call(
                "advapi32.dll",
                "RegEnumKeyExW",
                &[
                    handle,
                    index,
                    name.as_mut_ptr() as usize,
                    &mut n as *mut u32 as usize,
                    0,
                    0,
                    0,
                    0,
                ],
            )
        };
        if rc != 0 {
            break;
        }
        let take = (n as usize).min(name.len());
        names.push(String::from_utf16_lossy(&name[..take]));
        index += 1;
    }
    reg_close(handle);
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_star_matches_one_segment() {
        assert!(glob_match("a*c", "abc"));
        assert!(glob_match("a*c", "abbc"));
        assert!(!glob_match("a*c", "ab"));
    }
}
