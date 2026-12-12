//! System information lines ported from the Go `internal/CLI` package.

mod arm;
mod cpu;
mod cpuid;
mod cpuident;
mod disk;
mod distro;
mod extra;
mod kernel;
mod mem;
mod model;
mod os;
mod packages;
mod release;
mod runtime;
mod shell;
mod text;
mod title;
mod uname;
mod uptime;
mod windows;

#[cfg(test)]
mod tests;

pub fn os_name(kernel_name: &str, darwin_name: &str) -> String {
    os::os_name(kernel_name, darwin_name)
}

pub struct Title {
    pub user: String,
    pub hostname: String,
    pub length: usize,
}

pub fn title() -> Option<Title> {
    title::title().map(|t| Title {
        user: t.user,
        hostname: t.hostname,
        length: t.length,
    })
}

pub fn distro(
    os_name: &str,
    os_arch: &str,
    kernel_machine: &str,
    distro_shorthand: &str,
    ascii_distro: &str,
) -> (String, String) {
    distro::distro(
        os_name,
        os_arch,
        kernel_machine,
        distro_shorthand,
        ascii_distro,
    )
}

pub fn model(os_name: &str, kernel_name: &str, kernel_machine: &str) -> String {
    model::model(os_name, kernel_name, kernel_machine)
}

pub fn kernel(
    os_arch: &str,
    distro_shorthand: &str,
    kernel_shorthand: &str,
    ascii_distro: &str,
    os_name: &str,
    kernel_version: &str,
    kernel_name: &str,
    kernel_machine: &str,
) -> String {
    kernel::kernel(kernel::KernelQuery {
        os_arch,
        distro_shorthand,
        kernel_shorthand,
        ascii_distro,
        os_name,
        kernel_version,
        kernel_name,
        kernel_machine,
    })
}

pub fn uname(flags: &str) -> String {
    uname::uname(flags)
}

pub fn uptime(os_name: &str, shorthand: &str) -> String {
    uptime::uptime(os_name, shorthand)
}

pub struct PackageOpts {
    pub managers: String,
    pub separate: bool,
    pub minimal: bool,
}

pub fn packages(os_name: &str, opts: &PackageOpts) -> String {
    packages::packages(
        os_name,
        &packages::PackageOpts {
            managers: &opts.managers,
            separate: opts.separate,
            minimal: opts.minimal,
        },
    )
}

pub fn shell(path_opt: &str, version_opt: &str) -> String {
    shell::shell(path_opt, version_opt)
}

pub fn editor(path_opt: &str, version_opt: &str) -> String {
    shell::editor(path_opt, version_opt)
}

pub fn cpu(
    os_name: &str,
    machine: &str,
    show_cores: &str,
    show_speed: &str,
    show_temp: &str,
    show_brand: &str,
    speed_type: &str,
    speed_short: &str,
    temp_unit: &str,
) -> String {
    cpu::cpu(
        os_name,
        machine,
        show_cores,
        show_speed,
        show_temp,
        show_brand,
        speed_type,
        speed_short,
        temp_unit,
    )
}

pub struct MemOpts {
    pub percent: String,
    pub unit: String,
    pub precision: String,
    pub display: String,
    pub bar_border: String,
    pub bar_length: String,
    pub bar_elapsed: String,
    pub bar_total: String,
}

pub fn memory(os_name: &str, opts: &MemOpts) -> String {
    mem::memory(
        os_name,
        &mem::MemOpts {
            percent: &opts.percent,
            unit: &opts.unit,
            precision: &opts.precision,
            display: &opts.display,
            bar_border: &opts.bar_border,
            bar_length: &opts.bar_length,
            bar_elapsed: &opts.bar_elapsed,
            bar_total: &opts.bar_total,
        },
    )
}

pub fn swap(os_name: &str, show_percent: bool) -> String {
    mem::swap(os_name, show_percent)
}

pub fn tool_version(bins: &[&str], args: &[&str]) -> String {
    extra::tool_version(bins, args)
}

pub fn term(os_name: &str) -> String {
    extra::term(os_name)
}

pub struct DiskOpts {
    pub show: String,
    pub subtitle: String,
    pub percent: String,
    pub display: String,
    pub bar_width: i32,
    pub bar_filled: String,
    pub bar_empty: String,
}

pub fn disk(opts: &DiskOpts) -> String {
    disk::disk(&disk::DiskReport {
        show: &opts.show,
        subtitle: &opts.subtitle,
        percent: &opts.percent,
        display: &opts.display,
        bar_width: opts.bar_width,
        bar_filled: &opts.bar_filled,
        bar_empty: &opts.bar_empty,
    })
}

pub fn users() -> String {
    extra::users()
}

pub fn locale() -> String {
    extra::locale()
}

pub fn color_blocks(width: i32, height: i32, start: i32, end: i32) -> Vec<String> {
    extra::color_blocks(width, height, start, end)
}

pub fn term_size() -> String {
    extra::term_size()
}

/// CPUID hypervisor vendor, or an empty string when the CPU is not a guest.
pub fn hypervisor() -> String {
    cpuid::hypervisor()
}
