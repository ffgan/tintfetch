//! Nerd-font distro glyphs from `data/hyfetch/font_logos.json`.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::config::cache_path;

const FONT_JSON: &str = include_str!("../../data/hyfetch/font_logos.json");

fn logos() -> &'static HashMap<String, String> {
    static LOADED: OnceLock<HashMap<String, String>> = OnceLock::new();
    LOADED.get_or_init(|| {
        let raw: HashMap<String, String> =
            serde_json::from_str(FONT_JSON).expect("hyfetch font logos");
        raw.into_iter()
            .map(|(name, glyph)| (name.to_lowercase(), glyph))
            .collect()
    })
}

pub fn font_logo(distro: &str) -> Result<String, String> {
    if let Ok(path) = cache_path("font_logo") {
        if let Ok(data) = std::fs::read(&path) {
            if !data.is_empty() {
                if let Ok(text) = String::from_utf8(data) {
                    return Ok(text);
                }
            }
        }
    }
    let logos = logos();
    let distro = distro.trim().to_lowercase();
    let matched = match_font(logos, &distro);
    if matched.is_empty() {
        return Err(format!(
            "no font logo found for distro {}",
            super::shell::go_quote(&distro)
        ));
    }
    let glyph = logos.get(&matched).cloned().ok_or_else(|| {
        format!(
            "no font logo found for distro {}",
            super::shell::go_quote(&distro)
        )
    })?;
    if let Ok(path) = cache_path("font_logo") {
        if let Some(parent) = std::path::Path::new(&path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, glyph.as_bytes());
    }
    Ok(glyph)
}

fn match_font(logos: &HashMap<String, String>, distro: &str) -> String {
    let mut best = String::new();
    for name in logos.keys() {
        if distro.contains(name.as_str()) && name.len() > best.len() {
            best = name.clone();
        }
    }
    if !best.is_empty() {
        return best;
    }
    for name in logos.keys() {
        if !distro.is_empty() && name.contains(distro) && name.len() > best.len() {
            best = name.clone();
        }
    }
    if !best.is_empty() {
        return best;
    }
    for name in logos.keys() {
        for part in name.split_whitespace() {
            if part.len() >= 3 && distro.contains(part) && name.len() > best.len() {
                best = name.clone();
            }
        }
    }
    best
}
