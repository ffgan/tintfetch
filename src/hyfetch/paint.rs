//! Paint ASCII with a flag palette and hand it to fastfetch or macchina.

use super::ascii;
use super::cli::Options;
use super::color::ColorProfile;
use super::config::Config;
use super::presets;
use super::shell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaintResult {
    pub lines: Vec<String>,
    pub name: String,
    pub mode: String,
    pub align: String,
    pub color_count: usize,
}

pub fn paint(raw: &str, cfg: &Config, opt: &Options, theme: &str) -> Result<PaintResult, String> {
    let custom = cfg.custom_profiles()?;
    let spec = if opt.preset_set {
        opt.preset.clone()
    } else {
        cfg.pick_preset()
    };
    let (mut profile, name) = presets::resolve_preset(&spec, &custom)?;
    profile = adjusted_profile(&profile, cfg, opt, theme);
    let color_count = profile.colors.len();
    let mut align = cfg.color_align.clone();
    if opt.random_alignment {
        align.mode = "random".into();
    }
    let align_name = align.mode.clone();
    let colored = ascii::recolor(raw, &align, &profile, &cfg.mode, theme)?;
    if colored.is_empty() {
        return Err("ascii art is empty".into());
    }
    Ok(PaintResult {
        lines: colored.split('\n').map(str::to_string).collect(),
        name,
        mode: cfg.mode.clone(),
        align: align_name,
        color_count,
    })
}

fn adjusted_profile(
    profile: &ColorProfile,
    cfg: &Config,
    opt: &Options,
    theme: &str,
) -> ColorProfile {
    if opt.scale_set {
        profile.lighten(opt.scale)
    } else if opt.lightness_set {
        profile.with_lightness(super::color::ASSIGN_REPLACE, opt.lightness)
    } else {
        profile.with_lightness_adaptive(cfg.effective_lightness(theme), theme)
    }
}

pub fn run_fastfetch(art: &str, args: &[String]) -> Result<(), String> {
    let path = crate::util::write_temp("tintfetch-ascii", art)?;
    let result = (|| {
        let mut owned = vec![
            "--file-raw".to_string(),
            path.to_string_lossy().into_owned(),
        ];
        owned.extend(args.iter().cloned());
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        crate::util::run_inherit("fastfetch", &refs)
    })();
    let _ = std::fs::remove_file(&path);
    result
}

pub fn run_macchina(art: &str, args: &[String]) -> Result<(), String> {
    let ascii_path = crate::util::write_temp("tintfetch-ascii", art)?;
    let result = (|| {
        let quoted = shell::go_quote(&ascii_path.to_string_lossy());
        let theme =
            format!("hide_ascii = false\nseparator = \"\"\n\n[custom_ascii]\npath = {quoted}\n");
        let theme_path = crate::util::write_temp("tintfetch-macchina", &theme)?;
        let run = (|| {
            let mut owned = vec![
                "--theme".to_string(),
                theme_path.to_string_lossy().into_owned(),
            ];
            owned.extend(args.iter().cloned());
            let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
            crate::util::run_inherit("macchina", &refs)
        })();
        let _ = std::fs::remove_file(&theme_path);
        run
    })();
    let _ = std::fs::remove_file(&ascii_path);
    result
}
