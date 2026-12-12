//! fastfetch-style hardware and session modules.
//!
//! Empty means the value was not detected. Linux reads sysfs and proc
//! directly. Windows, macOS, and BSD supply the same modules through
//! their own host interfaces when those files are absent.

mod cmd;
mod format;
mod parse;
mod parse_host;
mod platform;
mod smbios;
mod state;
mod sysfs;
mod tools;

#[cfg(any(
    target_os = "macos",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly",
))]
mod unix_host;

#[cfg(any(
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly",
))]
mod bsd;

#[cfg(target_os = "macos")]
mod darwin;

#[cfg(target_os = "windows")]
mod windows;

pub fn board() -> String {
    sysfs::board()
}
pub fn chassis() -> String {
    sysfs::chassis()
}
pub fn bootmgr() -> String {
    sysfs::bootmgr()
}
pub fn brightness() -> String {
    sysfs::brightness()
}
pub fn btrfs() -> String {
    sysfs::btrfs()
}
pub fn camera() -> String {
    sysfs::camera()
}
pub fn bluetooth_radio() -> String {
    sysfs::bluetooth_radio()
}
pub fn codec() -> String {
    tools::codec()
}
pub fn cpu_cache() -> String {
    sysfs::cpu_cache()
}
pub fn cpu_usage() -> String {
    sysfs::cpu_usage()
}
pub fn date_time() -> String {
    tools::date_time()
}
pub fn disk_io() -> String {
    sysfs::disk_io()
}
pub fn dns() -> String {
    sysfs::dns()
}
pub fn gamepad() -> String {
    sysfs::gamepad()
}
pub fn init_system() -> String {
    sysfs::init_system()
}
pub fn keyboard() -> String {
    sysfs::keyboard()
}
pub fn libc() -> String {
    tools::libc()
}
pub fn login_manager() -> String {
    tools::login_manager()
}
pub fn loadavg() -> String {
    sysfs::loadavg()
}
pub fn monitor() -> String {
    sysfs::monitor()
}
pub fn mouse() -> String {
    sysfs::mouse()
}
pub fn net_io() -> String {
    sysfs::net_io()
}
pub fn opencl() -> String {
    tools::opencl()
}
pub fn opengl() -> String {
    tools::opengl()
}
pub fn vulkan() -> String {
    tools::vulkan()
}
pub fn physical_disk() -> String {
    sysfs::physical_disk()
}
pub fn physical_memory() -> String {
    sysfs::physical_memory()
}
pub fn player() -> String {
    tools::player()
}
pub fn processes() -> String {
    sysfs::processes()
}
pub fn sound() -> String {
    sysfs::sound()
}
pub fn terminal_theme() -> String {
    tools::terminal_theme()
}
pub fn top() -> String {
    sysfs::top()
}
pub fn tpm() -> String {
    sysfs::tpm()
}
pub fn wallpaper() -> String {
    sysfs::wallpaper()
}
pub fn weather(location: &str, format: &str) -> String {
    tools::weather(location, format)
}
pub fn wifi() -> String {
    sysfs::wifi()
}
pub fn zpool() -> String {
    tools::zpool()
}
pub fn run_user_command(text: &str) -> String {
    tools::run_user_command(text)
}

#[cfg(test)]
mod tests;
