//! CPU line.

use super::cpuident::{apply_family_code, generic_cpu_name, identify_cpu};
use super::os::{self, DARWIN, ILLUMOS, LINUX, SOLARIS, WINDOWS};
use super::windows;
use crate::util::{self, OFF, ON};

pub(crate) struct CpuInfo {
    pub name: String,
    pub cores: i32,
    pub speed: i32,
    pub temperature: f64,
    pub os: String,
    pub counts_in_name: bool,
    pub core_label: String,
}

pub(crate) struct CpuConfig<'a> {
    pub show_cores: bool,
    pub show_speed: bool,
    pub show_temp: bool,
    pub show_brand: bool,
    pub core_type: &'a str,
    pub speed_type: &'a str,
    pub speed_short: bool,
    pub temp_unit: &'a str,
}

pub(crate) fn cpu(
    os_name: &str,
    _machine: &str,
    show_cores: &str,
    show_speed: &str,
    show_temp: &str,
    show_brand: &str,
    speed_type: &str,
    speed_short: &str,
    temp_unit: &str,
) -> String {
    let (show_cores, core_type) = match show_cores {
        "physical" => (true, "physical"),
        OFF => (false, "logical"),
        _ => (true, "logical"),
    };
    let show_speed = show_speed == ON;
    let (show_temp, mut unit) = match show_temp {
        ON | "C" => (true, "C"),
        "F" => (true, "F"),
        _ => (false, "C"),
    };
    if temp_unit == "F" {
        unit = "F";
    }
    let mut speed_type = speed_type;
    if speed_type.is_empty() {
        speed_type = "bios_limit";
    }
    let config = CpuConfig {
        show_cores,
        show_speed,
        show_temp,
        show_brand: show_brand == ON,
        core_type,
        speed_type,
        speed_short: speed_short == ON,
        temp_unit: unit,
    };
    let Some(info) = cpu_info(os_name, &config) else {
        return String::new();
    };
    if info.name.is_empty() {
        return String::new();
    }
    format_cpu_info(&info, &config)
}

fn cpu_info(os_name: &str, config: &CpuConfig<'_>) -> Option<CpuInfo> {
    let mut info = CpuInfo {
        name: String::new(),
        cores: 0,
        speed: 0,
        temperature: 0.0,
        os: os_name.to_string(),
        counts_in_name: false,
        core_label: String::new(),
    };
    let filled = if os_name == LINUX {
        cpu_linux(&mut info, config).is_ok()
    } else if os_name == WINDOWS {
        cpu_windows(&mut info).is_ok()
    } else if os_name == DARWIN {
        cpu_darwin(&mut info, config).is_ok()
    } else if matches!(
        os_name,
        "FreeBSD" | "OpenBSD" | "NetBSD" | "DragonFly" | "BSD" | "Bitrig"
    ) || os::is_bsd_family(os_name)
    {
        cpu_bsd(&mut info).is_ok()
    } else if os_name == SOLARIS || os_name == ILLUMOS {
        cpu_solaris(&mut info, config).is_ok()
    } else if util::file_exists("/proc/cpuinfo") {
        cpu_linux(&mut info, config).is_ok()
    } else {
        false
    };
    if filled {
        Some(info)
    } else {
        None
    }
}

fn cpu_linux(info: &mut CpuInfo, config: &CpuConfig<'_>) -> Result<(), ()> {
    let data = std::fs::read_to_string("/proc/cpuinfo").map_err(|_| ())?;
    let dt = std::fs::read_to_string("/sys/firmware/devicetree/base/model").unwrap_or_default();
    let (name, counts) = identify_cpu(&data, &dt);
    info.name = name;
    info.counts_in_name = counts;
    if config.core_type == "logical" {
        info.cores = data
            .lines()
            .filter(|line| line.starts_with("processor"))
            .count() as i32;
    } else {
        let mut ids = std::collections::HashSet::new();
        for line in data.lines() {
            if let Some(rest) = line.strip_prefix("core id") {
                if let Some((_, id)) = rest.split_once(':') {
                    ids.insert(id.trim().to_string());
                }
            }
        }
        info.cores = ids.len() as i32;
        if info.cores == 0 {
            info.cores = data
                .lines()
                .filter(|line| line.starts_with("processor"))
                .count() as i32;
        }
    }
    let speed_name = if config.speed_type.is_empty() {
        "bios_limit"
    } else {
        config.speed_type
    };
    let candidates = [
        format!("/sys/devices/system/cpu/cpu0/cpufreq/{speed_name}"),
        "/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq".into(),
        "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq".into(),
    ];
    let speed_file = candidates.iter().find(|p| util::file_exists(p));
    if let Some(path) = speed_file {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(speed) = text.trim().parse::<i32>() {
                info.speed = speed / 1000;
            }
        }
    } else {
        for line in data.lines() {
            if line.contains("cpu MHz") {
                if let Some((_, rest)) = line.split_once(':') {
                    if let Ok(speed) = rest.trim().parse::<f64>() {
                        info.speed = speed as i32;
                        break;
                    }
                }
            }
        }
    }
    for temp_file in [
        "/sys/class/hwmon/hwmon0/temp1_input",
        "/sys/class/hwmon/hwmon1/temp1_input",
        "/sys/class/thermal/thermal_zone0/temp",
    ] {
        if let Ok(text) = std::fs::read_to_string(temp_file) {
            if let Ok(temp) = text.trim().parse::<i32>() {
                info.temperature = temp as f64 / 1000.0;
                break;
            }
        }
    }
    Ok(())
}

fn cpu_darwin(info: &mut CpuInfo, config: &CpuConfig<'_>) -> Result<(), ()> {
    info.name = apply_family_code(&util::run_command(
        "sysctl",
        &["-n", "machdep.cpu.brand_string"],
    ));
    if info.name.is_empty() || generic_cpu_name(&info.name) {
        let family = util::run_command("sysctl", &["-n", "hw.cpufamily"]);
        let family = family.trim();
        let named = apply_family_code(family);
        if !named.is_empty() && named != family {
            info.name = named;
        } else {
            info.name.clear();
        }
    }
    if info.name.is_empty() {
        if let Ok(out) = util::command_output("system_profiler", &["SPHardwareDataType"]) {
            for line in String::from_utf8_lossy(&out).split('\n') {
                if line.contains("Processor Name") {
                    if let Some((_, rest)) = line.split_once(':') {
                        info.name = rest.trim().to_string();
                        break;
                    }
                }
            }
        }
    }
    let key = if config.core_type == "logical" {
        "hw.logicalcpu_max"
    } else {
        "hw.physicalcpu_max"
    };
    if let Ok(out) = util::command_output("sysctl", &["-n", key]) {
        if let Ok(cores) = String::from_utf8_lossy(&out).trim().parse::<i32>() {
            info.cores = cores;
        }
    }
    Ok(())
}

fn cpu_bsd(info: &mut CpuInfo) -> Result<(), ()> {
    info.name = util::run_command("sysctl", &["-n", "hw.model"]);
    if let Ok(out) = util::command_output("sysctl", &["-n", "hw.cpuspeed"]) {
        if let Ok(speed) = String::from_utf8_lossy(&out).trim().parse::<i32>() {
            info.speed = speed;
        }
    }
    if let Ok(out) = util::command_output("sysctl", &["-n", "hw.ncpu"]) {
        if let Ok(cores) = String::from_utf8_lossy(&out).trim().parse::<i32>() {
            info.cores = cores;
        }
    }
    if let Ok(out) = util::command_output("sysctl", &["-n", "dev.cpu.0.temperature"]) {
        let mut temp = String::from_utf8_lossy(&out).trim().to_string();
        if !temp.is_empty() {
            if let Some(stripped) = temp.strip_suffix('C') {
                temp = stripped.to_string();
            }
            if let Ok(value) = temp.parse::<f64>() {
                info.temperature = value;
            }
        }
    }
    Ok(())
}

fn cpu_solaris(info: &mut CpuInfo, config: &CpuConfig<'_>) -> Result<(), ()> {
    if let Ok(out) = util::command_output("psrinfo", &["-pv"]) {
        let text = String::from_utf8_lossy(&out);
        let lines: Vec<&str> = text.split('\n').collect();
        if lines.len() > 1 {
            info.name = lines[1].trim().to_string();
        }
    }
    if let Ok(out) = util::command_output(
        "sh",
        &["-c", "psrinfo -v | awk '/operates at/ {print $6; exit}'"],
    ) {
        if let Ok(speed) = String::from_utf8_lossy(&out).trim().parse::<i32>() {
            info.speed = speed;
        }
    }
    let cmd = if config.core_type == "logical" {
        "kstat -m cpu_info | grep -c chip_id"
    } else {
        "psrinfo -p"
    };
    if let Ok(out) = util::command_output("sh", &["-c", cmd]) {
        if let Ok(cores) = String::from_utf8_lossy(&out).trim().parse::<i32>() {
            info.cores = cores;
        }
    }
    Ok(())
}

fn cpu_windows(info: &mut CpuInfo) -> Result<(), ()> {
    const CPU0: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    const CPUS: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor";
    let name = util::reg_string(util::HKLM, CPU0, "ProcessorNameString");
    if name.as_deref().unwrap_or("").is_empty() {
        let proc = util::run_command("reg.exe", &["query", &format!(r"HKLM\{CPU0}")]);
        let name = windows::reg_value(&proc, "ProcessorNameString");
        if let Ok(mhz) = windows::reg_number(&windows::reg_value(&proc, "~MHz")).parse::<i32>() {
            info.speed = mhz;
        }
        let list = util::run_command("reg.exe", &["query", &format!(r"HKLM\{CPUS}")]);
        info.cores = windows::count_reg_subkeys(&list);
        info.name = name;
    } else {
        info.name = name.unwrap_or_default();
        if let Some(mhz) = util::reg_uint(util::HKLM, CPU0, "~MHz") {
            info.speed = mhz as i32;
        }
        if let Some(subs) = util::reg_subkeys(util::HKLM, CPUS) {
            info.cores = subs.len() as i32;
        }
    }
    if info.name.is_empty() {
        return Err(());
    }
    info.core_label = windows::windows_core_label();
    Ok(())
}

pub(crate) fn format_cpu_info(info: &CpuInfo, config: &CpuConfig<'_>) -> String {
    let mut cpu = info.name.clone();
    if info.os != WINDOWS {
        cpu = clean_cpu_name(&cpu);
    } else {
        cpu = cpu.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    if !config.show_brand {
        for prefix in ["AMD ", "Intel ", "Qualcomm "] {
            if let Some(rest) = cpu.strip_prefix(prefix) {
                cpu = rest.to_string();
            }
        }
    }
    if config.show_cores && !info.counts_in_name {
        if !info.core_label.is_empty() {
            cpu = format!("{cpu} ({})", info.core_label);
        } else if info.cores > 0 {
            cpu = format!("{cpu} ({})", info.cores);
        }
    }
    if config.show_speed && info.speed > 0 {
        cpu = format!("{cpu} @ {}", format_cpu_speed(info, config.speed_short));
    }
    if config.show_temp && info.temperature > 0.0 {
        let mut temp = info.temperature;
        if config.temp_unit == "F" {
            temp = temp * 9.0 / 5.0 + 32.0;
        }
        cpu = format!("{cpu} [{temp:.1}°{}]", config.temp_unit);
    }
    cpu
}

fn clean_cpu_name(cpu: &str) -> String {
    let replacements = [
        ("(TM)", ""),
        ("(tm)", ""),
        ("(R)", ""),
        ("(r)", ""),
        ("CPU", ""),
        ("Processor", ""),
        ("Dual-Core", ""),
        ("Quad-Core", ""),
        ("Six-Core", ""),
        ("Eight-Core", ""),
        ("with Radeon", ""),
        ("Graphics", ""),
        ("Technologies, Inc", ""),
        ("Core2", "Core 2"),
    ];
    let mut cpu = cpu.to_string();
    for (old, new) in replacements {
        cpu = cpu.replace(old, new);
    }
    cpu.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn format_cpu_speed(info: &CpuInfo, shorthand: bool) -> String {
    if info.os == WINDOWS && info.speed >= 1000 {
        return format!("{:.2} GHz", info.speed as f64 / 1000.0);
    }
    format_speed(info.speed, shorthand)
}

pub(crate) fn format_speed(mhz: i32, shorthand: bool) -> String {
    if mhz < 1000 {
        return format!("{mhz}MHz");
    }
    let ghz = mhz as f64 / 1000.0;
    if shorthand {
        format!("{ghz:.1}GHz")
    } else {
        format!("{ghz:.3}GHz")
    }
}
