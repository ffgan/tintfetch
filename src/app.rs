//! Command line, info rows, and the side-by-side render.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, Write};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::Serialize;

use crate::catalog;
use crate::config::{self, Config};
use crate::desktop;
use crate::ffmod;
use crate::hyfetch::{self, Options};
use crate::layout;
use crate::logo;
use crate::sysinfo::{self, DiskOpts, MemOpts, PackageOpts};
use crate::util::{self, AUTO, OFF, ON};
use crate::VERSION;

struct Hardware {
    kernel_name: String,
    kernel_version: String,
    kernel_machine: String,
    os_name: String,
    distro: String,
    ascii_distro: String,
    plain: bool,
    verbose: bool,
    disabled: HashSet<String>,
    config: Config,
    state: Mutex<State>,
}

struct State {
    values: HashMap<String, String>,
    user: String,
    hostname: String,
    length: usize,
    term: String,
    wm: String,
}

struct InfoEntry {
    label: String,
    key: String,
    value: String,
    blank: bool,
    blocks: bool,
}

pub fn run() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list-presets") {
        for name in hyfetch::preset_names() {
            println!("{name}");
        }
        return;
    }
    for arg in &mut args {
        match arg.as_str() {
            "--plain" => *arg = "--stdout".into(),
            "--no-config" => *arg = "--no_config".into(),
            "--print-config" => *arg = "--print_config".into(),
            _ => {}
        }
    }
    let mut shell_config = false;
    args.retain(|arg| {
        if arg == "--shell-config" {
            shell_config = true;
            false
        } else {
            true
        }
    });

    let (hy_opt, rest) = match hyfetch::split_args(&args) {
        Ok(v) => v,
        Err(err) => die(2, &err),
    };
    if hy_opt.version {
        println!("tintfetch {VERSION}");
        std::process::exit(0);
    }
    let mut args = rest;

    let (uname_s, uname_r, uname_m) = cache_uname();
    let os_name = sysinfo::os_name(&uname_s, "");

    let hy_path = if hy_opt.config_file.is_empty() {
        hyfetch::config_path()
    } else {
        hy_opt.config_file.clone()
    };
    let (mut hy_cfg, hy_exists) = if hy_opt.configure {
        match hyfetch::configure(&hy_path) {
            Ok(cfg) => (cfg, true),
            Err(err) => die(2, &err),
        }
    } else {
        match hyfetch::load(&hy_path) {
            Ok(v) => v,
            Err(err) => die(1, &err),
        }
    };
    hy_cfg = match hy_opt.apply(hy_cfg) {
        Ok(cfg) => cfg,
        Err(err) => die(2, &err),
    };
    let color_on = hy_exists || hy_opt.wants_color();
    if color_on
        && (hy_cfg.backend.is_empty() || hy_cfg.backend == "neofetch")
        && !hy_cfg.args.is_empty()
    {
        args.extend(hy_cfg.args.iter().cloned());
    }

    let (explicit, skip_file) = config_from_args(&args);
    if shell_config && (explicit.is_empty() || skip_file) {
        die(2, "--shell-config requires an explicit --config path");
    }
    let file_path = if !explicit.is_empty() {
        explicit.clone()
    } else if !skip_file {
        find_config()
    } else {
        String::new()
    };

    let mut cfg = if shell_config {
        let mut err_buf = Vec::new();
        match config::load_shell_config(&file_path, &mut err_buf) {
            Ok(cfg) => {
                let _ = io::stderr().write_all(&err_buf);
                cfg
            }
            Err(err) => {
                let _ = io::stderr().write_all(&err_buf);
                die(2, &err);
            }
        }
    } else {
        match config::load_config(&file_path) {
            Ok(cfg) => cfg,
            Err(err) => die(2, &err),
        }
    };

    let FlagOut { disabled, verbose } = match apply_flags(&mut cfg, &args) {
        Ok(v) => v,
        Err(code) => std::process::exit(code),
    };

    let plain = cfg.stdout == ON;
    if color_on && !hy_cfg.distro.is_empty() {
        cfg.ascii_distro = hy_cfg.distro.clone();
    }
    logo::set_appearance(cfg.ascii_bold != OFF, &cfg.ascii_colors, &cfg.colors);
    let (distro, ascii_distro) = sysinfo::distro(
        &os_name,
        &cfg.os_arch,
        &uname_m,
        &cfg.distro_shorthand,
        &cfg.ascii_distro,
    );

    if hy_opt.print_font_logo {
        match hyfetch::font_logo(&distro) {
            Ok(glyph) => {
                println!("{glyph}");
                return;
            }
            Err(err) => die(1, &err),
        }
    }
    if hy_opt.test_print {
        println!("{}", logo::raw_ascii(&ascii_distro, &cfg.image_source));
        return;
    }

    let theme = hyfetch::resolve_theme(&hy_cfg, &hy_opt);
    let now = SystemTime::now();
    if hyfetch::should_pride(&hy_cfg, hy_opt.june, now) {
        let mode = if hy_cfg.mode.is_empty() {
            "8bit"
        } else {
            hy_cfg.mode.as_str()
        };
        hyfetch::pride(mode);
        if !hy_opt.june {
            hyfetch::mark_pride_shown(now);
        }
    }

    let hw = Hardware {
        kernel_name: uname_s,
        kernel_version: uname_r,
        kernel_machine: uname_m,
        os_name,
        distro,
        ascii_distro: ascii_distro.clone(),
        plain,
        verbose,
        disabled,
        config: cfg,
        state: Mutex::new(State {
            values: HashMap::new(),
            user: String::new(),
            hostname: String::new(),
            length: 0,
            term: String::new(),
            wm: String::new(),
        }),
    };

    let art = if color_on && !hw.plain_mode() && !hw.config.image_backend.eq_ignore_ascii_case("off")
    {
        hyfetch_art(&hw, &hy_cfg, &hy_opt, &theme)
    } else if !hw.plain_mode() && !hw.config.image_backend.eq_ignore_ascii_case("off") {
        let lines = logo::image_art(&hw.config.image_source);
        if !lines.is_empty() {
            logo::apply_distro(&hw.ascii_distro);
            lines
        } else {
            logo::print_ascii(&hw.ascii_distro, &hw.config.image_source)
        }
    } else {
        logo::apply_distro(&hw.ascii_distro);
        Vec::new()
    };

    if json_mode() {
        hw.write_json();
        return;
    }
    layout::show(&art, &hw.rows(), hw.gap());
    if hy_opt.ask_exit {
        eprint!("Press enter to exit...");
        let _ = io::stdin().lock().read_until(b'\n', &mut Vec::new());
    }
}

fn json_mode() -> bool {
    JSON_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

fn set_json_mode(on: bool) {
    JSON_MODE.store(on, std::sync::atomic::Ordering::Relaxed);
}

static JSON_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn hyfetch_art(hw: &Hardware, cfg: &hyfetch::Config, opt: &Options, theme: &str) -> Vec<String> {
    let source = if cfg.custom_ascii_path.is_empty() {
        hw.config.image_source.as_str()
    } else {
        cfg.custom_ascii_path.as_str()
    };
    let raw = logo::raw_ascii(&hw.ascii_distro, source);
    match hyfetch::paint(&raw, cfg, opt, theme) {
        Ok(painted) => {
            if opt.debug {
                eprintln!(
                    "tintfetch: preset {}, mode {}, align {}, colors {}",
                    painted.name, painted.mode, painted.align, painted.color_count
                );
            }
            let art = painted.lines.join("\n");
            match cfg.backend.as_str() {
                "fastfetch" => {
                    if let Err(err) = hyfetch::run_fastfetch(&art, &cfg.args) {
                        eprintln!("tintfetch: {err}");
                    } else {
                        std::process::exit(0);
                    }
                }
                "macchina" => {
                    if let Err(err) = hyfetch::run_macchina(&art, &cfg.args) {
                        eprintln!("tintfetch: {err}");
                    } else {
                        std::process::exit(0);
                    }
                }
                _ => {}
            }
            painted.lines
        }
        Err(err) => {
            eprintln!("tintfetch: {err}");
            logo::print_ascii(&hw.ascii_distro, &hw.config.image_source)
        }
    }
}

fn die(code: i32, err: &str) -> ! {
    eprintln!("tintfetch: {err}");
    std::process::exit(code);
}

fn cache_uname() -> (String, String, String) {
    let mut parts: Vec<String> = sysinfo::uname("-srm")
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    while parts.len() < 3 {
        parts.push(String::new());
    }
    (parts[0].clone(), parts[1].clone(), parts[2].clone())
}

fn find_config() -> String {
    let mut candidates = Vec::new();
    if let Some(dir) = util::config_dir() {
        candidates.push(dir.join("tintfetch").join("config.conf"));
    }
    let home = util::env("HOME");
    if !home.is_empty() {
        candidates.push(
            std::path::PathBuf::from(&home)
                .join(".config")
                .join("tintfetch")
                .join("config.conf"),
        );
        candidates.push(
            std::path::PathBuf::from(&home)
                .join(".config")
                .join("neofetch")
                .join("config.conf"),
        );
    }
    candidates.push("/etc/tintfetch/config.conf".into());
    candidates.push("/etc/neofetch/config.conf".into());
    candidates.push("/etc/neofetch/default.conf".into());
    for path in candidates {
        if path.is_file() {
            return path.to_string_lossy().into_owned();
        }
    }
    String::new()
}

fn config_from_args(args: &[String]) -> (String, bool) {
    let mut path = String::new();
    let mut skip = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--no_config" | "--noconfig" => skip = true,
            "--config" if i + 1 < args.len() => {
                i += 1;
                path = args[i].clone();
            }
            other if other.starts_with("--config=") => {
                path = other.trim_start_matches("--config=").to_string();
            }
            _ => {}
        }
        i += 1;
    }
    (path, skip)
}

struct FlagOut {
    disabled: HashSet<String>,
    verbose: bool,
}

fn apply_flags(config: &mut Config, args: &[String]) -> Result<FlagOut, i32> {
    let (rest, disabled) = extract_disable(args);
    let mut verbose = false;
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        if arg == "--" {
            break;
        }
        if arg == "-h" || arg == "--help" || arg == "-help" {
            print_help();
            return Err(0);
        }
        let (name, inline) = split_flag(arg);
        let Some(name) = name else {
            i += 1;
            continue;
        };
        if is_bool(&name) {
            let on = match inline.as_deref() {
                Some("false") | Some("0") => false,
                Some(_) => true,
                None => true,
            };
            match name.as_str() {
                "stdout" => {
                    if on {
                        config.stdout = ON.into();
                    }
                }
                "no_config" => {}
                "v" | "vv" => verbose = on,
                "print_config" => {
                    if on {
                        config::write_default(io::stdout());
                        return Err(0);
                    }
                }
                "version" => {
                    if on {
                        println!("tintfetch {VERSION}");
                        return Err(0);
                    }
                }
                "json" => set_json_mode(on),
                "list_modules" => {
                    if on {
                        for name in catalog::names() {
                            println!("{name}");
                        }
                        return Err(0);
                    }
                }
                _ => {}
            }
            i += 1;
            continue;
        }
        let value = if let Some(v) = inline {
            v
        } else {
            i += 1;
            if i >= rest.len() {
                eprintln!("tintfetch: flag --{name} needs a value");
                return Err(2);
            }
            rest[i].clone()
        };
        if name == "structure" || name == "s" {
            match catalog::structure(&value) {
                Ok(lines) => config.info_list = lines,
                Err(err) => {
                    eprintln!("tintfetch: {err}");
                    return Err(2);
                }
            }
        } else if name == "config" {
            // already consumed while locating the file
        } else if let Some(tag) = flag_tag(&name) {
            if let Some(slot) = config.field_mut(tag) {
                *slot = value;
            }
        } else {
            eprintln!("tintfetch: unknown flag --{name}");
            return Err(2);
        }
        i += 1;
    }
    Ok(FlagOut { disabled, verbose })
}

fn split_flag(arg: &str) -> (Option<String>, Option<String>) {
    let body = if let Some(rest) = arg.strip_prefix("--") {
        rest
    } else if let Some(rest) = arg.strip_prefix('-') {
        if rest.is_empty() {
            return (None, None);
        }
        rest
    } else {
        return (None, None);
    };
    if let Some((name, value)) = body.split_once('=') {
        (Some(name.to_string()), Some(value.to_string()))
    } else {
        (Some(body.to_string()), None)
    }
}

fn is_bool(name: &str) -> bool {
    matches!(
        name,
        "stdout" | "no_config" | "v" | "vv" | "print_config" | "version" | "json" | "list_modules"
    )
}

fn flag_tag(name: &str) -> Option<&'static str> {
    Some(match name {
        "title_fqdn" => "title_fqdn",
        "package_managers" => "package_managers",
        "package_separate" => "package_separate",
        "package_minimal" => "package_minimal",
        "os_arch" => "os_arch",
        "cpu_cores" => "cpu_cores",
        "cpu_speed" => "cpu_speed",
        "speed_type" => "speed_type",
        "speed_shorthand" => "speed_shorthand",
        "distro_shorthand" => "distro_shorthand",
        "kernel_shorthand" => "kernel_shorthand",
        "uptime_shorthand" => "uptime_shorthand",
        "cpu_brand" => "cpu_brand",
        "gpu_brand" => "gpu_brand",
        "gpu_type" => "gpu_type",
        "refresh_rate" => "refresh_rate",
        "de_version" => "de_version",
        "gtk_shorthand" => "gtk_shorthand",
        "gtk2" => "gtk2",
        "gtk3" => "gtk3",
        "qt" => "qt",
        "shell_path" => "shell_path",
        "shell_version" => "shell_version",
        "editor_path" => "editor_path",
        "editor_version" => "editor_version",
        "ip_host" => "public_ip_host",
        "ip_timeout" => "public_ip_timeout",
        "ip_interface" => "local_ip_interface",
        "song_format" => "song_format",
        "song_shorthand" => "song_shorthand",
        "music_player" => "music_player",
        "memory_percent" => "memory_percent",
        "memory_unit" => "memory_unit",
        "memory_precision" => "memory_precision",
        "cpu_temp" => "cpu_temp",
        "disk_subtitle" => "disk_subtitle",
        "disk_percent" => "disk_percent",
        "disk_show" => "disk_show",
        "underline" => "underline_enabled",
        "underline_char" => "underline_char",
        "bold" => "bold",
        "separator" => "separator",
        "color_blocks" => "color_blocks",
        "block_range" => "block_range",
        "block_width" => "block_width",
        "block_height" => "block_height",
        "col_offset" => "col_offset",
        "bar_border" => "bar_border",
        "bar_length" => "bar_length",
        "memory_display" => "memory_display",
        "battery_display" => "battery_display",
        "disk_display" => "disk_display",
        "backend" => "image_backend",
        "source" => "image_source",
        "loop" => "image_loop",
        "image_size" | "size" => "image_size",
        "catimg_size" => "catimg_size",
        "crop_mode" => "crop_mode",
        "crop_offset" => "crop_offset",
        "xoffset" => "xoffset",
        "yoffset" => "yoffset",
        "bg_color" => "background_color",
        "gap" => "gap",
        "ascii_distro" | "logo" => "ascii_distro",
        "ascii_colors" => "ascii_colors",
        "ascii_bold" => "ascii_bold",
        "colors" => "colors",
        "custom" => "custom",
        "command" => "command",
        "weather_location" => "weather_location",
        "weather_format" => "weather_format",
        "separator_string" => "separator_string",
        _ => return None,
    })
}

fn extract_disable(args: &[String]) -> (Vec<String>, HashSet<String>) {
    let mut rest = Vec::new();
    let mut disabled = HashSet::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--disable" || arg == "--off" {
            while i + 1 < args.len() && !args[i + 1].starts_with('-') {
                i += 1;
                add_disabled(&mut disabled, &args[i]);
            }
        } else if let Some(value) = arg.strip_prefix("--disable=").or_else(|| arg.strip_prefix("--off="))
        {
            add_disabled(&mut disabled, value);
        } else {
            rest.push(arg.clone());
        }
        i += 1;
    }
    (rest, disabled)
}

fn add_disabled(dst: &mut HashSet<String>, value: &str) {
    for part in value.split(|c: char| c == ',' || c == ' ') {
        let part = part.trim().to_lowercase();
        if !part.is_empty() {
            dst.insert(part);
        }
    }
}

fn print_help() {
    println!(
        "\
tintfetch {VERSION}
Show system information beside an ASCII logo, in the spirit of neofetch.

Usage:
  tintfetch [options]

Options:
      --stdout                 Plain text, without a logo or colors
      --config FILE            Config file to load
      --no_config              Ignore config files
      --logo NAME              Alias of --ascii_distro
      --structure LIST         Modules to show, separated by colons, or all
  -s LIST                      Alias of --structure
      --disable LIST           Hide info lines
      --json                   Print the configured info lines as JSON
      --list_modules           Print every module name and exit
      --print_config           Print a config file and exit
      --version                Print the version and exit
  -v                           Print a note when a value cannot be detected
{help}",
        help = hyfetch::HELP
    );
}

impl Hardware {
    fn plain_mode(&self) -> bool {
        self.plain || self.config.stdout == ON
    }

    fn gap(&self) -> i32 {
        self.config.gap.trim().parse().unwrap_or(3).max(0)
    }

    fn rows(&self) -> Vec<String> {
        let mut rows = Vec::new();
        for entry in self.entries() {
            if entry.blank {
                rows.push(String::new());
            } else if entry.blocks {
                for block in entry.value.split('\n') {
                    if !block.is_empty() {
                        rows.push(block.to_string());
                    }
                }
            } else if entry.label.is_empty() {
                rows.push(entry.value);
            } else {
                for part in entry.value.split('\n') {
                    let part = part.trim();
                    if part.is_empty() {
                        continue;
                    }
                    rows.push(self.format_pair(&entry.label, part));
                }
            }
        }
        rows
    }

    fn entries(&self) -> Vec<InfoEntry> {
        self.prefetch();
        let mut out = Vec::new();
        for line in &self.config.info_list {
            if self.skipped(line) {
                continue;
            }
            if let Some((label, text)) = prin_line(line) {
                out.push(InfoEntry {
                    label,
                    key: String::new(),
                    value: text,
                    blank: false,
                    blocks: false,
                });
                continue;
            }
            let (label, key) = split_info(line);
            let key = catalog::canonical(&key);
            if key.is_empty() || key == "line_break" || key == "blank" {
                out.push(InfoEntry {
                    label: String::new(),
                    key,
                    value: String::new(),
                    blank: true,
                    blocks: false,
                });
                continue;
            }
            if key == "cols" {
                let value = self.recall("cols");
                out.push(InfoEntry {
                    label: String::new(),
                    key,
                    value,
                    blank: false,
                    blocks: true,
                });
                continue;
            }
            let value = self.field(&key).trim().to_string();
            if value.is_empty() {
                if self.verbose {
                    eprintln!("tintfetch: couldn't detect {key}");
                }
                continue;
            }
            out.push(InfoEntry {
                label,
                key,
                value,
                blank: false,
                blocks: false,
            });
        }
        out
    }

    fn skipped(&self, line: &[String]) -> bool {
        if self.disabled.is_empty() {
            return false;
        }
        for part in line {
            if self.disabled.contains(&part.to_lowercase()) {
                return true;
            }
        }
        let (_, key) = split_info(line);
        let key = catalog::canonical(&key);
        self.disabled.contains(&key.to_lowercase()) || self.disabled.contains(&key)
    }

    fn prefetch(&self) {
        let mut seen = HashSet::new();
        let mut first = Vec::new();
        let mut second = Vec::new();
        for line in &self.config.info_list {
            if self.skipped(line) {
                continue;
            }
            if prin_line(line).is_some() {
                continue;
            }
            let (_, key) = split_info(line);
            let key = catalog::canonical(&key);
            if key.is_empty() || key == "line_break" || key == "blank" || key == "distro" || !seen.insert(key.clone())
            {
                continue;
            }
            match key.as_str() {
                "wm_theme" | "term_font" | "underline" | "separator" => second.push(key),
                _ => first.push(key),
            }
        }
        let run = |keys: &[String]| {
            std::thread::scope(|scope| {
                for key in keys {
                    scope.spawn(|| self.invoke(key));
                }
            });
        };
        run(&first);
        run(&second);
    }

    fn invoke(&self, key: &str) {
        let key = catalog::canonical(key);
        let value = self.detect(&key);
        self.remember(&key, value);
    }

    fn remember(&self, key: &str, value: String) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.values.insert(key.to_string(), value);
    }

    fn recall(&self, key: &str) -> String {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    fn field(&self, name: &str) -> String {
        let name = catalog::canonical(name);
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(value) = state.values.get(&name) {
            return value.clone();
        }
        match name.as_str() {
            "distro" => self.distro.clone(),
            _ => String::new(),
        }
    }

    fn detect(&self, key: &str) -> String {
        let c = &self.config;
        match key {
            "title" => self.detect_title(),
            "underline" => self.detect_underline(),
            "separator" => self.detect_separator(),
            "model" => sysinfo::model(&self.os_name, &self.kernel_name, &self.kernel_machine),
            "kernel" => sysinfo::kernel(
                &c.os_arch,
                &c.distro_shorthand,
                &c.kernel_shorthand,
                &self.ascii_distro,
                &self.os_name,
                &self.kernel_version,
                &self.kernel_name,
                &self.kernel_machine,
            ),
            "uptime" => sysinfo::uptime(&self.os_name, &c.uptime_shorthand),
            "packages" => sysinfo::packages(
                &self.os_name,
                &PackageOpts {
                    managers: c.package_managers.clone(),
                    separate: c.package_separate != OFF,
                    minimal: c.package_minimal == ON,
                },
            ),
            "shell" => sysinfo::shell(&c.shell_path, &c.shell_version),
            "editor" => sysinfo::editor(&c.editor_path, &c.editor_version),
            "de" => desktop::de(&self.os_name, &self.distro, &self.kernel_name, &c.de_version),
            "wm" => {
                let wm = desktop::wm(&self.os_name, &self.kernel_name);
                self.state.lock().unwrap_or_else(|e| e.into_inner()).wm = wm.clone();
                wm
            }
            "wm_theme" => {
                let mut wm = self.state.lock().unwrap_or_else(|e| e.into_inner()).wm.clone();
                if wm.is_empty() {
                    wm = self.detect("wm");
                }
                desktop::wm_theme(&wm)
            }
            "cpu" => {
                let temp = if c.cpu_temp == ON {
                    "C".into()
                } else {
                    c.cpu_temp.clone()
                };
                sysinfo::cpu(
                    &self.os_name,
                    &self.kernel_machine,
                    &c.cpu_cores,
                    &c.cpu_speed,
                    &temp,
                    &c.cpu_brand,
                    &c.speed_type,
                    &c.speed_shorthand,
                    &temp,
                )
            }
            "gpu" => desktop::gpu(&self.os_name, &c.gpu_brand, &c.gpu_type),
            "npu" => desktop::npu(),
            "memory" => sysinfo::memory(
                &self.os_name,
                &MemOpts {
                    percent: c.memory_percent.clone(),
                    unit: c.memory_unit.clone(),
                    precision: c.memory_precision.clone(),
                    display: c.memory_display.clone(),
                    bar_border: c.bar_border.clone(),
                    bar_length: c.bar_length.clone(),
                    bar_elapsed: c.bar_char_elapsed.clone(),
                    bar_total: c.bar_char_total.clone(),
                },
            ),
            "swap" => sysinfo::swap(&self.os_name, c.memory_percent == ON),
            "network" => desktop::network(&self.os_name),
            "bluetooth" => desktop::bluetooth(),
            "resolution" => {
                desktop::resolution(&self.os_name, &self.kernel_machine, c.refresh_rate == ON)
            }
            "theme" => desktop::theme(),
            "icons" => desktop::icons(),
            "font" => desktop::font(),
            "cursor" => desktop::cursor(),
            "java_ver" => sysinfo::tool_version(&["java"], &["-version"]),
            "python_ver" => sysinfo::tool_version(&["python3", "python"], &["--version"]),
            "node_ver" => sysinfo::tool_version(&["node"], &["--version"]),
            "term" => {
                let term = sysinfo::term(&self.os_name);
                self.state.lock().unwrap_or_else(|e| e.into_inner()).term = term.clone();
                term
            }
            "term_font" => {
                let mut term = self.state.lock().unwrap_or_else(|e| e.into_inner()).term.clone();
                if term.is_empty() {
                    term = self.detect("term");
                }
                desktop::term_font(&term)
            }
            "disk" => {
                let width = c.bar_length.trim().parse().unwrap_or(0);
                sysinfo::disk(&DiskOpts {
                    show: c.disk_show.clone(),
                    subtitle: c.disk_subtitle.clone(),
                    percent: c.disk_percent.clone(),
                    display: c.disk_display.clone(),
                    bar_width: width,
                    bar_filled: c.bar_char_total.clone(),
                    bar_empty: c.bar_char_elapsed.clone(),
                })
            }
            "power_adapter" => desktop::power_adapter(),
            "battery" => desktop::battery(),
            "local_ip" => desktop::local_ip(&c.local_ip_interface),
            "public_ip" => desktop::public_ip(&c.public_ip_host, &c.public_ip_timeout),
            "users" => sysinfo::users(),
            "locale" => sysinfo::locale(),
            "gpu_driver" => desktop::gpu_driver(),
            "bios" => desktop::bios(&self.os_name),
            "cols" => self.detect_cols(),
            "window_size" => window_size(),
            "term_size" => sysinfo::term_size(),
            "board" => ffmod::board(),
            "chassis" => ffmod::chassis(),
            "bootmgr" => ffmod::bootmgr(),
            "brightness" => ffmod::brightness(),
            "btrfs" => ffmod::btrfs(),
            "camera" => ffmod::camera(),
            "bluetoothradio" => ffmod::bluetooth_radio(),
            "codec" => ffmod::codec(),
            "cpucache" => ffmod::cpu_cache(),
            "cpuusage" => ffmod::cpu_usage(),
            "datetime" => ffmod::date_time(),
            "diskio" => ffmod::disk_io(),
            "dns" => ffmod::dns(),
            "gamepad" => ffmod::gamepad(),
            "initsystem" => ffmod::init_system(),
            "keyboard" => ffmod::keyboard(),
            "libc" => ffmod::libc(),
            "lm" => ffmod::login_manager(),
            "loadavg" => ffmod::loadavg(),
            "monitor" => ffmod::monitor(),
            "mouse" => ffmod::mouse(),
            "netio" => ffmod::net_io(),
            "opencl" => ffmod::opencl(),
            "opengl" => ffmod::opengl(),
            "vulkan" => ffmod::vulkan(),
            "physicaldisk" => ffmod::physical_disk(),
            "physicalmemory" => ffmod::physical_memory(),
            "player" => ffmod::player(),
            "processes" => ffmod::processes(),
            "sound" => ffmod::sound(),
            "terminaltheme" => ffmod::terminal_theme(),
            "top" => ffmod::top(),
            "tpm" => ffmod::tpm(),
            "wallpaper" => ffmod::wallpaper(),
            "weather" => ffmod::weather(&c.weather_location, &c.weather_format),
            "wifi" => ffmod::wifi(),
            "zpool" => ffmod::zpool(),
            "version" => format!("tintfetch {VERSION}"),
            "custom" => c.custom.trim().to_string(),
            "command" => ffmod::run_user_command(&c.command),
            "logo" => self.ascii_distro.clone(),
            "song" => desktop::song(&c.song_format, &c.music_player),
            _ => {
                if self.verbose {
                    eprintln!("tintfetch: no info function {key:?}");
                }
                String::new()
            }
        }
    }

    fn detect_title(&self) -> String {
        let Some(title) = sysinfo::title() else {
            return String::new();
        };
        {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.user = title.user.clone();
            state.hostname = title.hostname.clone();
            state.length = title.length;
        }
        if self.plain_mode() {
            return format!("{}@{}", title.user, title.hostname);
        }
        let bold = if self.config.bold != OFF {
            "\u{1b}[1m"
        } else {
            ""
        };
        format!(
            "{}{bold}{}{}@{}{bold}{}{}",
            logo::title_color(),
            title.user,
            logo::at_color(),
            logo::title_color(),
            title.hostname,
            logo::reset_code()
        )
    }

    fn detect_underline(&self) -> String {
        if self.config.underline_enabled == OFF {
            return String::new();
        }
        let length = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.length
        };
        if length == 0 {
            let _ = self.detect_title();
        }
        let length = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.length
        };
        let n = if length == 0 { 8 } else { length };
        let ch = if self.config.underline_char.is_empty() {
            "-"
        } else {
            self.config.underline_char.as_str()
        };
        let line = ch.repeat(n);
        if self.plain_mode() {
            line
        } else {
            format!("{}{line}{}", logo::underline_color(), logo::reset_code())
        }
    }

    fn detect_separator(&self) -> String {
        let length = self.state.lock().unwrap_or_else(|e| e.into_inner()).length;
        if length == 0 {
            let _ = self.detect_title();
        }
        let length = self.state.lock().unwrap_or_else(|e| e.into_inner()).length;
        let n = if length == 0 { 16 } else { length };
        let ch = if !self.config.separator_string.is_empty() {
            self.config.separator_string.as_str()
        } else if !self.config.underline_char.is_empty() {
            self.config.underline_char.as_str()
        } else {
            "-"
        };
        let line = ch.repeat(n);
        if self.plain_mode() {
            line
        } else {
            format!("{}{line}{}", logo::underline_color(), logo::reset_code())
        }
    }

    fn detect_cols(&self) -> String {
        if self.plain_mode() || self.config.color_blocks == OFF {
            return String::new();
        }
        let cleaned = self
            .config
            .block_range
            .replace(['(', ')', ','], " ");
        let nums: Vec<i32> = cleaned.split_whitespace().filter_map(|s| s.parse().ok()).collect();
        let start = nums.first().copied().unwrap_or(0);
        let end = nums.get(1).copied().unwrap_or(15);
        let width = self.config.block_width.trim().parse().unwrap_or(0);
        let height = self.config.block_height.trim().parse().unwrap_or(0);
        sysinfo::color_blocks(width, height, start, end).join("\n")
    }

    fn format_pair(&self, label: &str, value: &str) -> String {
        let sep = if self.config.separator.is_empty() {
            ":"
        } else {
            self.config.separator.as_str()
        };
        if self.plain_mode() {
            return format!("{label}{sep} {value}");
        }
        let bold = if self.config.bold != OFF {
            "\u{1b}[1m"
        } else {
            ""
        };
        format!(
            "{}{bold}{}{}{sep} {value}",
            logo::subtitle_color(),
            label,
            logo::reset_code()
        )
    }

    fn write_json(&self) {
        #[derive(Serialize)]
        struct Row {
            key: String,
            #[serde(skip_serializing_if = "String::is_empty")]
            label: String,
            value: String,
        }
        let rows: Vec<Row> = self
            .entries()
            .into_iter()
            .filter(|e| !e.blank)
            .map(|e| Row {
                key: e.key,
                label: e.label,
                value: layout::strip_ansi(&e.value),
            })
            .collect();
        #[derive(Serialize)]
        struct Doc<'a> {
            version: &'a str,
            result: Vec<Row>,
        }
        let doc = Doc {
            version: VERSION,
            result: rows,
        };
        if let Ok(text) = serde_json::to_string_pretty(&doc) {
            println!("{text}");
        }
    }
}

fn prin_line(line: &[String]) -> Option<(String, String)> {
    let n = line.len();
    if n >= 2 && line[n - 2] == "prin" {
        if n >= 3 {
            return Some((line[0].clone(), line[n - 1].clone()));
        }
        return Some((String::new(), line[n - 1].clone()));
    }
    None
}

fn split_info(line: &[String]) -> (String, String) {
    match line.len() {
        0 => (String::new(), String::new()),
        1 => (String::new(), line[0].clone()),
        _ => (line[0].clone(), line[line.len() - 1].clone()),
    }
}

fn window_size() -> String {
    if util::env("DISPLAY").is_empty() || !util::command_exists("xdotool") {
        return String::new();
    }
    let out = util::run_command("xdotool", &["getactivewindow", "getwindowgeometry"]);
    for line in out.split('\n') {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Geometry:") {
            return rest.trim().to_string();
        }
    }
    String::new()
}

#[allow(dead_code)]
fn _keep_auto(v: &str) -> bool {
    v == AUTO
}
