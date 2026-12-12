fn main() {
    // Match other Unix tools: a closed pipe ends the process instead of panicking.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    tintfetch::app::run();
}
