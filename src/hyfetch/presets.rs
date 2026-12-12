//! Built-in flag palettes from `data/hyfetch/presets.json`.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::color::{profile_from_hex, ColorProfile};
use super::rng;

const PRESET_JSON: &str = include_str!("../../data/hyfetch/presets.json");

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum PresetEntry {
    List(Vec<String>),
    Obj {
        colors: Vec<String>,
        #[serde(default)]
        weights: Vec<i32>,
    },
}

pub(crate) fn presets() -> &'static HashMap<String, ColorProfile> {
    static LOADED: OnceLock<HashMap<String, ColorProfile>> = OnceLock::new();
    LOADED.get_or_init(|| load_presets().expect("hyfetch presets"))
}

fn load_presets() -> Result<HashMap<String, ColorProfile>, String> {
    let file: HashMap<String, PresetEntry> =
        serde_json::from_str(PRESET_JSON).map_err(|err| format!("presets: {err}"))?;
    let mut out = HashMap::with_capacity(file.len());
    for (name, entry) in file {
        let (colors, weights) = match entry {
            PresetEntry::List(colors) => (colors, Vec::new()),
            PresetEntry::Obj { colors, weights } => (colors, weights),
        };
        let mut profile =
            profile_from_hex(&colors).map_err(|err| format!("preset {name}: {err}"))?;
        if !weights.is_empty() {
            profile = profile
                .with_weights(&weights)
                .map_err(|err| format!("preset {name}: {err}"))?;
        }
        out.insert(name, profile);
    }
    Ok(out)
}

pub fn preset_names() -> Vec<String> {
    preset_names_with(&HashMap::new())
}

pub(crate) fn preset_names_with(extra: &HashMap<String, ColorProfile>) -> Vec<String> {
    let mut names = Vec::with_capacity(presets().len() + extra.len() + 1);
    let mut seen = std::collections::HashSet::new();
    for name in presets().keys() {
        names.push(name.clone());
        seen.insert(name.clone());
    }
    for name in extra.keys() {
        if seen.insert(name.clone()) {
            names.push(name.clone());
        }
    }
    names.sort();
    names.push("random".into());
    names
}

/// A preset name, `"random"`, a comma-separated list, or comma-separated hex colors.
pub(crate) fn resolve_preset(
    spec: &str,
    custom: &HashMap<String, ColorProfile>,
) -> Result<(ColorProfile, String), String> {
    let mut spec = spec.trim().to_string();
    if spec.is_empty() {
        spec = "rainbow".into();
    }
    if spec.contains('#') {
        let parts = split_list(&spec);
        let profile = profile_from_hex(&parts)?;
        return Ok((profile, spec));
    }
    if spec.contains(',') {
        let parts = split_list(&spec);
        if parts.is_empty() {
            return Err("empty preset list".into());
        }
        let pick = parts[rng::rand_index(parts.len())].clone();
        return resolve_preset(&pick, custom);
    }
    let profiles = merged_profiles(custom);
    if spec == "random" {
        if profiles.is_empty() {
            return Err("preset list is empty".into());
        }
        let mut names: Vec<String> = profiles.keys().cloned().collect();
        names.sort();
        let name = names[rng::rand_index(names.len())].clone();
        let profile = profiles[&name].clone();
        return Ok((profile, name));
    }
    if let Some(profile) = profiles.get(&spec) {
        return Ok((profile.clone(), spec));
    }
    Err(format!(
        "PRESET should be comma-separated hex colors or one of {{{}}}",
        preset_names_with(custom).join(",")
    ))
}

fn merged_profiles(custom: &HashMap<String, ColorProfile>) -> HashMap<String, ColorProfile> {
    let mut out = HashMap::with_capacity(presets().len() + custom.len());
    for (name, profile) in presets() {
        out.insert(name.clone(), profile.clone());
    }
    for (name, profile) in custom {
        out.insert(name.clone(), profile.clone());
    }
    out
}

fn split_list(spec: &str) -> Vec<String> {
    spec.split(|c: char| c == ',' || c == ';' || c == ' ' || c == '\t')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}
