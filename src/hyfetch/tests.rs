use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::ascii::recolor;
use super::cli::split_args;
use super::color::{ColorProfile, Rgb, ASSIGN_CLAMP_MIN};
use super::config::{load, ColorAlign, Config};
use super::font::font_logo;
use super::presets::{presets, resolve_preset};
use super::pride::should_pride;

#[test]
fn presets_load_rainbow() {
    let loaded = presets();
    assert!(loaded.len() >= 100, "presets = {}", loaded.len());
    let rainbow = &loaded["rainbow"];
    assert_eq!(rainbow.colors.len(), 6);
    assert_eq!(rainbow.colors[0].r, 0xE5);
    assert_eq!(rainbow.colors[0].g, 0);
    assert!(loaded.contains_key("transgender"));
    assert!(loaded.contains_key("demisexual"));
}

#[test]
fn with_length_centers_odd_extra() {
    let profile = ColorProfile {
        colors: vec![
            Rgb { r: 1, g: 0, b: 0 },
            Rgb { r: 2, g: 0, b: 0 },
            Rgb { r: 3, g: 0, b: 0 },
        ],
    };
    let spread = profile.with_length(5).unwrap();
    assert_eq!(spread.colors.len(), 5);
    let got: Vec<u8> = spread.colors.iter().map(|c| c.r).collect();
    assert_eq!(got, vec![1, 1, 2, 3, 3]);
}

#[test]
fn recolor_horizontal_uses_flag() {
    let raw = "${c1}####\n####\n####\n";
    let profile = presets()["transgender"].clone();
    let out = recolor(
        raw,
        &ColorAlign {
            mode: "horizontal".into(),
            ..ColorAlign::default()
        },
        &profile,
        "rgb",
        "dark",
    )
    .unwrap();
    assert!(!out.contains("${c"), "placeholder left behind: {out:?}");
    assert!(out.contains("\u{1b}[38;2;"), "missing truecolor: {out:?}");
    let lines: Vec<&str> = out.trim_end_matches('\n').split('\n').collect();
    assert_eq!(lines.len(), 3);
}

#[test]
fn resolve_hex_preset() {
    let (profile, _) = resolve_preset("#ff0000,#00ff00,#0000ff", &Default::default()).unwrap();
    assert_eq!(profile.colors.len(), 3);
    assert_eq!(profile.colors[1].g, 255);
    assert!(resolve_preset("not-a-flag", &Default::default()).is_err());
}

#[test]
fn config_round_trip() {
    let dir = temp_dir("round");
    let path = dir.join("hyfetch.json");
    let path_str = path.to_string_lossy().into_owned();
    let mut cfg = Config::default();
    cfg.preset = vec!["bisexual".into()];
    cfg.mode = "rgb".into();
    cfg.color_align.mode = "vertical".into();
    cfg.args = vec!["--logo".into(), "Arch".into()];
    cfg.pride_month_disable = true;
    cfg.save(&path_str).unwrap();
    let (loaded, ok) = load(&path_str).unwrap();
    assert!(ok);
    assert_eq!(loaded.pick_preset(), "bisexual");
    assert_eq!(loaded.mode, "rgb");
    assert_eq!(loaded.color_align.mode, "vertical");
    assert_eq!(loaded.args.len(), 2);
    assert_eq!(loaded.args[0], "--logo");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn python_style_args_string() {
    let dir = temp_dir("pyargs");
    let path = dir.join("hyfetch.json");
    let body = r#"{
  "preset": "rainbow",
  "mode": "8bit",
  "color_align": {"mode": "horizontal", "custom_colors": {}, "fore_back": []},
  "backend": "neofetch",
  "args": "--color_blocks off",
  "pride_month_disable": false
}"#;
    std::fs::write(&path, body).unwrap();
    let (loaded, ok) = load(&path.to_string_lossy()).unwrap();
    assert!(ok);
    assert_eq!(loaded.args.join(" "), "--color_blocks off");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn split_args_leaves_neofetch_flags() {
    let args = [
        "-p",
        "lesbian",
        "--logo",
        "Arch",
        "--backend",
        "ascii",
        "-b",
        "fastfetch",
        "--args",
        "--cpu_speed off",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<Vec<_>>();
    let (opt, rest) = split_args(&args).unwrap();
    assert_eq!(opt.preset, "lesbian");
    assert_eq!(opt.backend, "fastfetch");
    assert_eq!(rest.join(" "), "--logo Arch --backend ascii");
    assert_eq!(opt.args.join(" "), "--cpu_speed off");
}

#[test]
fn lightness_moves_red() {
    let input = Rgb { r: 255, g: 0, b: 0 };
    let out = input.assign_lightness(ASSIGN_CLAMP_MIN, 0.65);
    assert!(out.r > out.g && out.r > out.b, "not reddish: {out:?}");
    assert_ne!(out, input, "lightness did not change {out:?}");
}

#[test]
fn should_pride_respects_month() {
    let cfg = Config::default();
    assert!(!should_pride(&cfg, false, utc(2026, 10, 21)));
    let mut cfg = cfg;
    cfg.pride_month_disable = true;
    assert!(!should_pride(&cfg, true, utc(2026, 6, 1)));
}

#[test]
fn font_logo_ubuntu() {
    let dir = temp_dir("font");
    let _restore = EnvRestore::set("XDG_CACHE_HOME", &dir);
    let glyph = font_logo("Ubuntu 24.04.5 LTS x86_64").unwrap();
    assert!(!glyph.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

struct EnvRestore {
    key: &'static str,
    prev: Option<String>,
}

impl EnvRestore {
    fn set(key: &'static str, value: &std::path::Path) -> Self {
        let prev = std::env::var(key).ok();
        // SAFETY: restored when this guard drops. Tests that touch the variable are serialized by the guard's lifetime.
        unsafe {
            std::env::set_var(key, value);
        }
        Self { key, prev }
    }
}

impl Drop for EnvRestore {
    fn drop(&mut self) {
        unsafe {
            match &self.prev {
                Some(value) => std::env::set_var(self.key, value),
                None => std::env::remove_var(self.key),
            }
        }
    }
}

#[test]
fn ansi_256_red() {
    assert_eq!(Rgb { r: 255, g: 0, b: 0 }.ansi256(), 196);
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tintfetch-hyfetch-{}-{}-{}",
        std::process::id(),
        name,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn utc(year: i32, month: u32, day: u32) -> SystemTime {
    let days = days_from_civil(year, month, day);
    if days >= 0 {
        UNIX_EPOCH + Duration::from_secs(days as u64 * 86400)
    } else {
        UNIX_EPOCH - Duration::from_secs((-days) as u64 * 86400)
    }
}

fn days_from_civil(mut y: i32, m: u32, d: u32) -> i64 {
    if m <= 2 {
        y -= 1;
    }
    let y = i64::from(y);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * u64::from(mp) + 2) / 5 + u64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}
