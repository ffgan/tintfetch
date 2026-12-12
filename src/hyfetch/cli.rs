//! Hyfetch flags that sit in front of the neofetch-style parser.

use std::collections::HashMap;
use std::io::{IsTerminal, Write};

use super::color::{self, parse_lightness, parse_mode};
use super::config::Config;
use super::presets::{self, preset_names};
use super::shell::shell_split;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub configure: bool,
    pub config_file: String,
    pub preset: String,
    pub preset_set: bool,
    pub mode: String,
    pub mode_set: bool,
    pub backend: String,
    pub backend_set: bool,
    pub args: Vec<String>,
    pub args_set: bool,
    pub scale: f64,
    pub scale_set: bool,
    pub lightness: f64,
    pub lightness_set: bool,
    pub june: bool,
    pub debug: bool,
    pub distro: String,
    pub distro_set: bool,
    pub ascii_file: String,
    pub ascii_file_set: bool,
    pub print_font_logo: bool,
    pub test_print: bool,
    pub ask_exit: bool,
    pub auto_detect: bool,
    pub auto_detect_set: bool,
    pub random_alignment: bool,
    pub version: bool,
}

impl Options {
    pub fn wants_color(&self) -> bool {
        self.configure
            || self.preset_set
            || self.mode_set
            || self.backend_set
            || self.scale_set
            || self.lightness_set
            || self.distro_set
            || self.ascii_file_set
            || self.random_alignment
            || self.auto_detect_set
            || self.june
    }

    pub fn apply(&self, mut cfg: Config) -> Result<Config, String> {
        if self.preset_set {
            cfg.preset = vec![self.preset.clone()];
        }
        if self.mode_set {
            cfg.mode = self.mode.clone();
        }
        if self.backend_set {
            cfg.backend = self.backend.clone();
        }
        if self.args_set {
            cfg.args = self.args.clone();
        }
        if self.distro_set {
            cfg.distro = self.distro.clone();
        }
        if self.ascii_file_set {
            cfg.custom_ascii_path = self.ascii_file.clone();
        }
        if self.auto_detect_set {
            cfg.auto_detect_light_dark = Some(self.auto_detect);
        }
        if self.random_alignment {
            cfg.color_align.mode = "random".into();
        }
        if self.lightness_set {
            cfg.lightness = Some(self.lightness);
        }
        cfg.normalize()?;
        Ok(cfg)
    }
}

pub const HELP: &str = "
Hyfetch-compatible options:
  -c, --config                  create or edit ~/.config/hyfetch.json
  -C, --config-file FILE        use another hyfetch.json
  -p, --preset PRESET           flag preset, comma-separated list, or #hex colors
  -m, --mode MODE               8bit or rgb
  -b, --backend BACKEND         neofetch (built-in), fastfetch, or macchina
      --args ARGS               extra arguments for the fetch backend
      --c-scale SCALE           multiply OKHSL lightness
      --c-set-l LIGHTNESS       set OKHSL lightness (0-1)
      --june                    play the pride month animation
      --distro, --test-distro   draw a specific distro logo
      --ascii-file FILE         use an ASCII file instead of the distro logo
      --print-font-logo         print the nerd-font logo and exit
      --auto-detect-light-dark  detect a light or dark terminal from COLORFGBG
  -r, --random-alignment        shuffle flag colors onto the logo slots
      --debug                   print the resolved preset on stderr
  -V                            print the version and exit
";

pub fn split_args(args: &[String]) -> Result<(Options, Vec<String>), String> {
    let mut opt = Options::default();
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "-c" {
            opt.configure = true;
        } else if a == "--config" {
            if i + 1 >= args.len() || args[i + 1].starts_with('-') {
                opt.configure = true;
            } else {
                rest.push(a.to_string());
                rest.push(args[i + 1].clone());
                i += 1;
            }
        } else if a == "-C" || a == "--config-file" {
            opt.config_file = take(args, &mut i, a)?;
        } else if let Some(value) = a.strip_prefix("--config-file=") {
            opt.config_file = value.to_string();
        } else if a == "-p" || a == "--preset" {
            opt.preset = take(args, &mut i, a)?;
            opt.preset_set = true;
        } else if let Some(value) = a.strip_prefix("--preset=") {
            opt.preset = value.to_string();
            opt.preset_set = true;
        } else if a == "-m" || a == "--mode" {
            let value = take(args, &mut i, a)?;
            opt.mode = parse_mode(&value)?;
            opt.mode_set = true;
        } else if let Some(value) = a.strip_prefix("--mode=") {
            opt.mode = parse_mode(value)?;
            opt.mode_set = true;
        } else if a == "-b" || a == "--backend" {
            if i + 1 < args.len() && is_fetch_backend(&args[i + 1]) {
                i += 1;
                opt.backend = args[i].to_lowercase();
                opt.backend_set = true;
            } else {
                rest.push(a.to_string());
            }
        } else if let Some(value) = a.strip_prefix("--backend=") {
            if is_fetch_backend(value) {
                opt.backend = value.to_lowercase();
                opt.backend_set = true;
            } else {
                rest.push(a.to_string());
            }
        } else if a == "--args" {
            let value = take(args, &mut i, a)?;
            opt.args = shell_split(&value)
                .map_err(|err| format!("ARGS should be valid command-line arguments: {err}"))?;
            opt.args_set = true;
        } else if let Some(value) = a.strip_prefix("--args=") {
            opt.args = shell_split(value)
                .map_err(|err| format!("ARGS should be valid command-line arguments: {err}"))?;
            opt.args_set = true;
        } else if a == "--c-scale" {
            let value = take(args, &mut i, a)?;
            opt.scale = value
                .parse()
                .map_err(|_| "SCALE should be a number".to_string())?;
            opt.scale_set = true;
        } else if let Some(value) = a.strip_prefix("--c-scale=") {
            opt.scale = value
                .parse()
                .map_err(|_| "SCALE should be a number".to_string())?;
            opt.scale_set = true;
        } else if a == "--c-set-l" {
            let value = take(args, &mut i, a)?;
            opt.lightness = parse_lightness(&value)?;
            opt.lightness_set = true;
        } else if let Some(value) = a.strip_prefix("--c-set-l=") {
            opt.lightness = parse_lightness(value)?;
            opt.lightness_set = true;
        } else if a == "--june" {
            opt.june = true;
        } else if a == "--debug" {
            opt.debug = true;
        } else if a == "--distro" || a == "--test-distro" {
            opt.distro = take(args, &mut i, a)?;
            opt.distro_set = true;
        } else if let Some(value) = a.strip_prefix("--distro=") {
            opt.distro = value.to_string();
            opt.distro_set = true;
        } else if let Some(value) = a.strip_prefix("--test-distro=") {
            opt.distro = value.to_string();
            opt.distro_set = true;
        } else if a == "--ascii-file" {
            opt.ascii_file = take(args, &mut i, a)?;
            opt.ascii_file_set = true;
        } else if let Some(value) = a.strip_prefix("--ascii-file=") {
            opt.ascii_file = value.to_string();
            opt.ascii_file_set = true;
        } else if a == "--print-font-logo" {
            opt.print_font_logo = true;
        } else if a == "--test-print" {
            opt.test_print = true;
        } else if a == "--ask-exit" {
            opt.ask_exit = true;
        } else if a == "--auto-detect-light-dark" {
            let value = take(args, &mut i, a)?;
            opt.auto_detect = parse_bool(&value)?;
            opt.auto_detect_set = true;
        } else if let Some(value) = a.strip_prefix("--auto-detect-light-dark=") {
            opt.auto_detect = parse_bool(value)?;
            opt.auto_detect_set = true;
        } else if a == "-r" || a == "--random-alignment" {
            opt.random_alignment = true;
        } else if a == "-V" {
            opt.version = true;
        } else {
            rest.push(a.to_string());
        }
        i += 1;
    }
    Ok((opt, rest))
}

fn take(args: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    if *i + 1 >= args.len() {
        return Err(format!("flag {flag} needs a value"));
    }
    *i += 1;
    Ok(args[*i].clone())
}

fn is_fetch_backend(s: &str) -> bool {
    matches!(
        s.to_lowercase().as_str(),
        "neofetch" | "fastfetch" | "macchina"
    )
}

fn parse_bool(s: &str) -> Result<bool, String> {
    match s.trim().to_lowercase().as_str() {
        "1" | "t" | "true" | "on" | "yes" => Ok(true),
        "0" | "f" | "false" | "off" | "no" => Ok(false),
        _ => Err("BOOL should be true or false".into()),
    }
}

pub fn configure(path: &str) -> Result<Config, String> {
    let mut cfg = Config::default();
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        cfg.save(path)?;
        eprintln!("Wrote {path}");
        return Ok(cfg);
    }
    let names = preset_names();
    println!(
        "{}",
        color::color("&l&bhyfetch&~&L - neofetch with flags <3", "8bit")
    );
    println!();
    println!("Presets: {}", names.join(", "));
    let preset = literal_input("Which flag preset?", "rainbow");
    presets::resolve_preset(&preset, &HashMap::new())?;
    cfg.preset = vec![preset];
    let mode = literal_input("Color mode? (8bit/rgb)", "8bit");
    cfg.mode = parse_mode(&mode)?;
    let align = literal_input(
        "Color alignment? (horizontal/vertical/random)",
        "horizontal",
    );
    match align.to_lowercase().as_str() {
        "horizontal" | "vertical" | "random" | "custom" => {
            cfg.color_align.mode = align.to_lowercase();
        }
        _ => {
            return Err("color alignment should be horizontal, vertical, or random".into());
        }
    }
    cfg.save(path)?;
    eprintln!("Saved {path}");
    Ok(cfg)
}

fn literal_input(prompt: &str, default: &str) -> String {
    print!("{prompt} (default: {default})\n> ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) => default.to_string(),
        Ok(_) => {
            let line = line.trim();
            if line.is_empty() {
                default.to_string()
            } else {
                line.to_string()
            }
        }
        Err(_) if line.is_empty() => default.to_string(),
        Err(_) => {
            let line = line.trim();
            if line.is_empty() {
                default.to_string()
            } else {
                line.to_string()
            }
        }
    }
}

pub fn resolve_theme(cfg: &Config, opt: &Options) -> String {
    let mut auto = cfg.auto_detect_light_dark.unwrap_or(false);
    if opt.auto_detect_set {
        auto = opt.auto_detect;
    }
    if auto {
        if let Some(theme) = theme_from_env() {
            return theme;
        }
    }
    if cfg.light_dark == "light" {
        "light".into()
    } else {
        "dark".into()
    }
}

fn theme_from_env() -> Option<String> {
    let raw = std::env::var("COLORFGBG").ok()?;
    if raw.is_empty() {
        return None;
    }
    let parts: Vec<&str> = raw
        .split(|c| c == ';' || c == ':')
        .filter(|part| !part.is_empty())
        .collect();
    let last = parts.last()?;
    let n: i32 = last.parse().ok()?;
    if n == 7 || n == 15 {
        Some("light".into())
    } else {
        Some("dark".into())
    }
}
