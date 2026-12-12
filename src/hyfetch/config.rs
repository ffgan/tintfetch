//! `hyfetch.json` load, save, and normalization.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::color::{default_lightness, parse_mode, profile_from_hex, ColorProfile};
use super::rng;
use super::shell::{self, shell_split};

#[derive(Clone, Debug, PartialEq)]
pub struct LightnessPerTheme {
    pub dark: f64,
    pub light: f64,
}

impl LightnessPerTheme {
    pub(crate) fn get(&self, theme: &str) -> f64 {
        if theme == "light" {
            self.light
        } else {
            self.dark
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorAlign {
    pub mode: String,
    pub custom_colors: BTreeMap<i32, i32>,
    pub fore_back: Vec<i32>,
}

impl Default for ColorAlign {
    fn default() -> Self {
        Self {
            mode: "horizontal".into(),
            custom_colors: BTreeMap::new(),
            fore_back: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub preset: Vec<String>,
    pub mode: String,
    pub auto_detect_light_dark: Option<bool>,
    pub light_dark: String,
    pub lightness: Option<f64>,
    pub lightness_per_theme: Option<LightnessPerTheme>,
    pub color_align: ColorAlign,
    pub backend: String,
    pub args: Vec<String>,
    pub distro: String,
    pub pride_month_disable: bool,
    pub custom_ascii_path: String,
    pub custom_presets: BTreeMap<String, Vec<String>>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            preset: vec!["rainbow".into()],
            mode: "8bit".into(),
            auto_detect_light_dark: None,
            light_dark: "dark".into(),
            lightness: None,
            lightness_per_theme: None,
            color_align: ColorAlign::default(),
            backend: "neofetch".into(),
            args: Vec::new(),
            distro: String::new(),
            pride_month_disable: false,
            custom_ascii_path: String::new(),
            custom_presets: BTreeMap::new(),
        }
    }
}

impl Config {
    pub(crate) fn normalize(&mut self) -> Result<(), String> {
        if self.preset.is_empty() {
            self.preset = vec!["rainbow".into()];
        }
        if self.mode.is_empty() {
            self.mode = "8bit".into();
        }
        self.mode = parse_mode(&self.mode)?;
        match self.light_dark.to_lowercase().as_str() {
            "" | "dark" => self.light_dark = "dark".into(),
            "light" => self.light_dark = "light".into(),
            _ => return Err("light_dark should be light or dark".into()),
        }
        if self.color_align.mode.is_empty() {
            self.color_align.mode = "horizontal".into();
        }
        match self.color_align.mode.as_str() {
            "horizontal" | "vertical" | "custom" | "random" => {}
            _ => {
                return Err(
                    "color_align.mode should be horizontal, vertical, custom, or random".into(),
                )
            }
        }
        if self.backend.is_empty() {
            self.backend = "neofetch".into();
        }
        match self.backend.to_lowercase().as_str() {
            "neofetch" | "fastfetch" | "macchina" => {
                self.backend = self.backend.to_lowercase();
            }
            _ => return Err("backend should be neofetch, fastfetch, or macchina".into()),
        }
        if let Some(light) = self.lightness {
            if light < 0.0 || light > 1.0 {
                return Err("lightness must be between 0 and 1".into());
            }
        }
        if self.custom_presets.contains_key("random") {
            return Err("custom preset key `random` is reserved".into());
        }
        Ok(())
    }

    pub(crate) fn custom_profiles(
        &self,
    ) -> Result<std::collections::HashMap<String, ColorProfile>, String> {
        let mut out = std::collections::HashMap::new();
        for (name, colors) in &self.custom_presets {
            let profile =
                profile_from_hex(colors).map_err(|err| format!("custom preset {name}: {err}"))?;
            out.insert(name.clone(), profile);
        }
        Ok(out)
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        let path = if path.is_empty() {
            config_path()
        } else {
            path.to_string()
        };
        let mut cfg = self.clone();
        cfg.normalize()?;
        let parent = Path::new(&path).parent().unwrap_or(Path::new(""));
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        std::fs::write(&path, cfg.to_pretty_json()).map_err(|err| err.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
        }
        Ok(())
    }

    pub(crate) fn pick_preset(&self) -> String {
        match self.preset.len() {
            0 => "rainbow".into(),
            1 => self.preset[0].clone(),
            n => self.preset[rng::rand_index(n)].clone(),
        }
    }

    pub(crate) fn effective_lightness(&self, theme: &str) -> f64 {
        if let Some(per) = &self.lightness_per_theme {
            per.get(theme)
        } else if let Some(light) = self.lightness {
            light
        } else {
            default_lightness(theme)
        }
    }

    fn apply_json(&mut self, value: &Value) -> Result<(), String> {
        let obj = value
            .as_object()
            .ok_or_else(|| "hyfetch.json should be an object".to_string())?;
        if let Some(preset) = obj.get("preset") {
            self.preset = parse_preset_json(preset)?;
        }
        if let Some(mode) = obj.get("mode") {
            if let Some(text) = mode.as_str() {
                self.mode = text.to_string();
            } else if !mode.is_null() {
                return Err("mode should be a string".into());
            }
        }
        if let Some(auto) = obj.get("auto_detect_light_dark") {
            if auto.is_null() {
                self.auto_detect_light_dark = None;
            } else if let Some(flag) = auto.as_bool() {
                self.auto_detect_light_dark = Some(flag);
            } else {
                return Err("auto_detect_light_dark should be a bool".into());
            }
        }
        if let Some(theme) = obj.get("light_dark") {
            if let Some(text) = theme.as_str() {
                self.light_dark = text.to_string();
            } else if !theme.is_null() {
                return Err("light_dark should be a string".into());
            }
        }
        if let Some(light) = obj.get("lightness") {
            if light.is_null() {
                self.lightness = None;
            } else {
                self.lightness = Some(json_f64(light)?);
            }
        }
        if let Some(per) = obj.get("lightness_per_theme") {
            if per.is_null() {
                self.lightness_per_theme = None;
            } else {
                let obj = per
                    .as_object()
                    .ok_or_else(|| "lightness_per_theme should be an object".to_string())?;
                let dark = obj.get("dark").map(json_f64).transpose()?.unwrap_or(0.0);
                let light = obj.get("light").map(json_f64).transpose()?.unwrap_or(0.0);
                self.lightness_per_theme = Some(LightnessPerTheme { dark, light });
            }
        }
        if let Some(align) = obj.get("color_align") {
            self.color_align = parse_align(align)?;
        }
        if let Some(backend) = obj.get("backend") {
            if let Some(text) = backend.as_str() {
                self.backend = text.to_string();
            } else if !backend.is_null() {
                return Err("backend should be a string".into());
            }
        }
        if let Some(args) = obj.get("args") {
            self.args = parse_args_json(args)?;
        }
        if let Some(distro) = obj.get("distro") {
            if let Some(text) = distro.as_str() {
                self.distro = text.to_string();
            } else if !distro.is_null() {
                return Err("distro should be a string".into());
            }
        }
        if let Some(flag) = obj.get("pride_month_disable") {
            if let Some(value) = flag.as_bool() {
                self.pride_month_disable = value;
            } else if !flag.is_null() {
                return Err("pride_month_disable should be a bool".into());
            }
        }
        if let Some(path) = obj.get("custom_ascii_path") {
            if let Some(text) = path.as_str() {
                self.custom_ascii_path = text.to_string();
            } else if !path.is_null() {
                return Err("custom_ascii_path should be a string".into());
            }
        }
        if let Some(custom) = obj.get("custom_presets") {
            self.custom_presets = parse_custom_presets(custom)?;
        }
        Ok(())
    }

    fn to_pretty_json(&self) -> String {
        let mut map = serde_json::Map::new();
        if self.preset.len() == 1 {
            map.insert("preset".into(), Value::String(self.preset[0].clone()));
        } else {
            map.insert("preset".into(), serde_json::json!(self.preset));
        }
        map.insert("mode".into(), Value::String(self.mode.clone()));
        if let Some(auto) = self.auto_detect_light_dark {
            map.insert("auto_detect_light_dark".into(), Value::Bool(auto));
        }
        if !self.light_dark.is_empty() {
            map.insert("light_dark".into(), Value::String(self.light_dark.clone()));
        }
        if let Some(light) = self.lightness {
            map.insert("lightness".into(), serde_json::json!(light));
        }
        if let Some(per) = &self.lightness_per_theme {
            map.insert(
                "lightness_per_theme".into(),
                serde_json::json!({"dark": per.dark, "light": per.light}),
            );
        }
        map.insert("color_align".into(), align_json(&self.color_align));
        map.insert("backend".into(), Value::String(self.backend.clone()));
        if !self.args.is_empty() {
            map.insert("args".into(), Value::String(shell::shell_join(&self.args)));
        }
        if !self.distro.is_empty() {
            map.insert("distro".into(), Value::String(self.distro.clone()));
        }
        map.insert(
            "pride_month_disable".into(),
            Value::Bool(self.pride_month_disable),
        );
        if !self.custom_ascii_path.is_empty() {
            map.insert(
                "custom_ascii_path".into(),
                Value::String(self.custom_ascii_path.clone()),
            );
        }
        if !self.custom_presets.is_empty() {
            let mut presets = serde_json::Map::new();
            for (name, colors) in &self.custom_presets {
                presets.insert(name.clone(), serde_json::json!(colors));
            }
            map.insert("custom_presets".into(), Value::Object(presets));
        }
        pretty_indent(&Value::Object(map))
    }
}

pub fn config_path() -> String {
    if let Some(dir) = env_nonempty("XDG_CONFIG_HOME") {
        return PathBuf::from(dir)
            .join("hyfetch.json")
            .to_string_lossy()
            .into_owned();
    }
    if let Some(home) = home_dir() {
        return PathBuf::from(home)
            .join(".config")
            .join("hyfetch.json")
            .to_string_lossy()
            .into_owned();
    }
    "hyfetch.json".into()
}

pub fn load(path: &str) -> Result<(Config, bool), String> {
    let path = if path.is_empty() {
        config_path()
    } else {
        path.to_string()
    };
    let data = match std::fs::read(&path) {
        Ok(data) => data,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Config::default(), false));
        }
        Err(err) => return Err(format!("open {path}: {err}")),
    };
    let value: Value =
        serde_json::from_slice(&data).map_err(|err| format!("parse {path}: {err}"))?;
    let mut cfg = Config::default();
    cfg.apply_json(&value)
        .map_err(|err| format!("parse {path}: {err}"))?;
    cfg.normalize()?;
    Ok((cfg, true))
}

pub(crate) fn cache_path(name: &str) -> Result<String, String> {
    let dir = if let Some(dir) = env_nonempty("XDG_CACHE_HOME") {
        dir
    } else if let Some(home) = home_dir() {
        PathBuf::from(home)
            .join(".cache")
            .to_string_lossy()
            .into_owned()
    } else {
        return Err("no home directory".into());
    };
    Ok(PathBuf::from(dir)
        .join("hyfetch")
        .join(name)
        .to_string_lossy()
        .into_owned())
}

fn env_nonempty(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|value| !value.is_empty())
}

fn home_dir() -> Option<String> {
    if cfg!(windows) {
        env_nonempty("USERPROFILE").or_else(|| {
            let drive = env_nonempty("HOMEDRIVE")?;
            let path = env_nonempty("HOMEPATH")?;
            Some(format!("{drive}{path}"))
        })
    } else {
        env_nonempty("HOME")
    }
}

fn parse_preset_json(value: &Value) -> Result<Vec<String>, String> {
    match value {
        Value::Null => Ok(Vec::new()),
        Value::String(text) => Ok(vec![text.clone()]),
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let text = item
                    .as_str()
                    .ok_or_else(|| "preset list should be strings".to_string())?;
                out.push(text.to_string());
            }
            Ok(out)
        }
        _ => Err("preset should be a string or a list".into()),
    }
}

fn parse_args_json(value: &Value) -> Result<Vec<String>, String> {
    match value {
        Value::Null => Ok(Vec::new()),
        Value::String(text) => {
            if text.trim().is_empty() {
                Ok(Vec::new())
            } else {
                shell_split(text)
            }
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let text = item
                    .as_str()
                    .ok_or_else(|| "args should be strings".to_string())?;
                out.push(text.to_string());
            }
            Ok(out)
        }
        _ => Err("args should be a string or a list".into()),
    }
}

fn parse_custom_presets(value: &Value) -> Result<BTreeMap<String, Vec<String>>, String> {
    if value.is_null() {
        return Ok(BTreeMap::new());
    }
    let obj = value
        .as_object()
        .ok_or_else(|| "custom_presets should be an object".to_string())?;
    let mut out = BTreeMap::new();
    for (name, colors) in obj {
        if colors.is_null() {
            out.insert(name.clone(), Vec::new());
            continue;
        }
        let arr = colors
            .as_array()
            .ok_or_else(|| format!("custom preset {name} should be a list of colors"))?;
        let mut list = Vec::with_capacity(arr.len());
        for color in arr {
            let text = color
                .as_str()
                .ok_or_else(|| format!("custom preset {name} should be a list of colors"))?;
            list.push(text.to_string());
        }
        out.insert(name.clone(), list);
    }
    Ok(out)
}

fn parse_align(value: &Value) -> Result<ColorAlign, String> {
    if value.is_null() {
        return Ok(ColorAlign {
            mode: String::new(),
            custom_colors: BTreeMap::new(),
            fore_back: Vec::new(),
        });
    }
    let obj = value
        .as_object()
        .ok_or_else(|| "color_align should be an object".to_string())?;
    let mode = obj
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let fore_back = match obj.get("fore_back") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(json_i32(item)?);
            }
            out
        }
        Some(_) => return Err("fore_back should be a list".into()),
    };
    let mut custom_colors = BTreeMap::new();
    if let Some(raw) = obj.get("custom_colors") {
        if !raw.is_null() {
            if let Some(map) = raw.as_object() {
                if let Some(parsed) = parse_color_map(map) {
                    custom_colors = parsed;
                }
            } else if let Some(list) = raw.as_array() {
                if let Some(parsed) = parse_color_list(list) {
                    custom_colors = parsed;
                }
            }
        }
    }
    Ok(ColorAlign {
        mode,
        custom_colors,
        fore_back,
    })
}

fn parse_color_map(map: &serde_json::Map<String, Value>) -> Option<BTreeMap<i32, i32>> {
    let mut out = BTreeMap::new();
    for (key, value) in map {
        let n = json_i32(value).ok()?;
        if let Some(slot) = scan_int(key) {
            out.insert(slot, n);
        }
    }
    Some(out)
}

fn parse_color_list(list: &[Value]) -> Option<BTreeMap<i32, i32>> {
    let mut out = BTreeMap::new();
    for (i, value) in list.iter().enumerate() {
        out.insert(i as i32 + 1, json_i32(value).ok()?);
    }
    Some(out)
}

/// `fmt.Sscan` of an int: a leading number is enough, so `"1.5"` yields 1.
fn scan_int(s: &str) -> Option<i32> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    if bytes[0] == b'+' || bytes[0] == b'-' {
        i = 1;
    }
    if i >= bytes.len() || !bytes[i].is_ascii_digit() {
        return None;
    }
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    s[..i].parse().ok()
}

fn json_f64(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .ok_or_else(|| "expected a number".to_string())
}

fn json_i32(value: &Value) -> Result<i32, String> {
    let n = value
        .as_i64()
        .ok_or_else(|| "expected an integer".to_string())?;
    i32::try_from(n).map_err(|_| "expected an integer".into())
}

fn align_json(align: &ColorAlign) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("mode".into(), Value::String(align.mode.clone()));
    if !align.custom_colors.is_empty() {
        let mut keys: Vec<i32> = align.custom_colors.keys().copied().collect();
        keys.sort_by_key(|key| key.to_string());
        let mut colors = serde_json::Map::new();
        for key in keys {
            colors.insert(
                key.to_string(),
                serde_json::json!(align.custom_colors[&key]),
            );
        }
        map.insert("custom_colors".into(), Value::Object(colors));
    }
    if !align.fore_back.is_empty() {
        map.insert("fore_back".into(), serde_json::json!(align.fore_back));
    }
    Value::Object(map)
}

fn pretty_indent(value: &Value) -> String {
    let raw = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into());
    let mut out = String::new();
    for line in raw.split_inclusive('\n') {
        let spaces = line.chars().take_while(|c| *c == ' ').count();
        out.push_str(&" ".repeat(spaces * 2));
        out.push_str(&line[spaces..]);
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}
