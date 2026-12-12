//! Host fallbacks. Linux sysfs already covers these modules, so the
//! fallbacks are empty there. Windows, macOS, and BSD fill them in.

macro_rules! hosts {
    ($($name:ident),* $(,)?) => {$(
        #[cfg(target_os = "windows")]
        pub(crate) fn $name() -> String { super::windows::$name() }

        #[cfg(any(
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly",
        ))]
        pub(crate) fn $name() -> String { super::bsd::$name() }

        #[cfg(target_os = "macos")]
        pub(crate) fn $name() -> String { super::darwin::$name() }

        #[cfg(not(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly",
        )))]
        pub(crate) fn $name() -> String { String::new() }
    )*};
}

hosts!(
    board,
    chassis,
    bootmgr,
    brightness,
    camera,
    bluetooth_radio,
    cpu_cache,
    cpu_usage,
    loadavg,
    dns,
    init_system,
    keyboard,
    gamepad,
    mouse,
    processes,
    top,
    sound,
    tpm,
    physical_memory,
    physical_disk,
    disk_io,
    net_io,
    monitor,
    wifi,
    wallpaper,
    login_manager,
    player,
    libc,
);
