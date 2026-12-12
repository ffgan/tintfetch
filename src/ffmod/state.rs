//! sysfs root and the short sample gaps the Go package uses.
//!
//! `sys_root` is "/" on a real machine. Parser tests point it at a fixture.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

static SYS_ROOT: Mutex<String> = Mutex::new(String::new());
static IO_SAMPLE_MS: Mutex<u64> = Mutex::new(250);
static USAGE_PAUSE_MS: Mutex<u64> = Mutex::new(100);

fn guard<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn sys_root() -> String {
    let g = guard(&SYS_ROOT);
    if g.is_empty() {
        "/".to_string()
    } else {
        g.clone()
    }
}

pub(crate) fn set_sys_root(path: &str) {
    *guard(&SYS_ROOT) = path.to_string();
}

pub(crate) fn io_sample() -> Duration {
    Duration::from_millis(*guard(&IO_SAMPLE_MS))
}

pub(crate) fn io_sample_ms() -> u64 {
    *guard(&IO_SAMPLE_MS)
}

pub(crate) fn set_io_sample_ms(ms: u64) {
    *guard(&IO_SAMPLE_MS) = ms;
}

pub(crate) fn usage_pause() -> Duration {
    Duration::from_millis(*guard(&USAGE_PAUSE_MS))
}

pub(crate) fn sys_path(elems: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(sys_root());
    for elem in elems {
        path.push(elem);
    }
    path
}

pub(crate) fn path_text(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}
