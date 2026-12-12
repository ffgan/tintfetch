//! Combined command output, matching Go's `runCombined`.
//!
//! A non-zero exit still returns the trimmed text when the process wrote
//! something. `crate::util::exec_output` drops that buffer, which would hide
//! `ldd --version`, `glxinfo`, and `vainfo`.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(8);

pub(crate) fn run_out(name: &str, args: &[&str]) -> String {
    crate::util::run_command(name, args)
}

pub(crate) fn run_combined(name: &str, args: &[&str]) -> String {
    let mut command = Command::new(name);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(_) => return String::new(),
    };
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let out_thread = thread::spawn(move || read_pipe(&mut stdout));
    let err_thread = thread::spawn(move || read_pipe(&mut stderr));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed() > COMMAND_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(_) => break None,
        }
    };
    let mut buf = out_thread.join().unwrap_or_default();
    buf.extend(err_thread.join().unwrap_or_default());
    let failed = match status {
        Some(status) => !status.success(),
        None => true,
    };
    if failed && buf.is_empty() {
        return String::new();
    }
    String::from_utf8_lossy(&buf).trim().to_string()
}

fn read_pipe(pipe: &mut Option<impl Read>) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(pipe) = pipe.as_mut() {
        let _ = pipe.read_to_end(&mut buf);
    }
    buf
}
