//! Flag colors, 8-bit/truecolor codes, and OKHSL lightness.

use super::okhsl::{clamp01, okhsl_to_srgb, srgb_to_okhsl};

pub(crate) const ASSIGN_REPLACE: i32 = 0;
pub(crate) const ASSIGN_CLAMP_MIN: i32 = 1;
pub(crate) const ASSIGN_CLAMP_MAX: i32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub(crate) fn ansi(self, mode: &str, foreground: bool) -> String {
        let ch = if foreground { "38" } else { "48" };
        if mode == "rgb" {
            format!("\u{1b}[{ch};2;{};{};{}m", self.r, self.g, self.b)
        } else {
            format!("\u{1b}[{ch};5;{}m", self.ansi256())
        }
    }

    /// Hyfetch's Python 256-color quantizer.
    pub(crate) fn ansi256(self) -> i32 {
        let r = f64::from(self.r);
        let g = f64::from(self.g);
        let b = f64::from(self.b);
        let mut sep = 42.5;
        let gray = loop {
            if r < sep || g < sep || b < sep {
                break r < sep && g < sep && b < sep;
            }
            sep += 42.5;
        };
        if gray {
            232 + ((r + g + b) / 33.0) as i32
        } else {
            16 + ((r / 256.0 * 6.0) as i32) * 36
                + ((g / 256.0 * 6.0) as i32) * 6
                + (b / 256.0 * 6.0) as i32
        }
    }

    pub(crate) fn assign_lightness(self, kind: i32, light: f64) -> Rgb {
        let (h, s, mut l) = srgb_to_okhsl(self.r, self.g, self.b);
        match kind {
            ASSIGN_REPLACE => l = light,
            ASSIGN_CLAMP_MIN => {
                if l < light {
                    l = light;
                }
            }
            ASSIGN_CLAMP_MAX => {
                if l > light {
                    l = light;
                }
            }
            _ => {}
        }
        let (r, g, b) = okhsl_to_srgb(h, s, clamp01(l));
        Rgb { r, g, b }
    }

    fn lighten(self, multiplier: f64) -> Rgb {
        let (_, _, l) = srgb_to_okhsl(self.r, self.g, self.b);
        self.assign_lightness(ASSIGN_REPLACE, clamp01(l * multiplier))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ColorProfile {
    pub colors: Vec<Rgb>,
}

impl ColorProfile {
    pub(crate) fn with_weights(&self, weights: &[i32]) -> Result<ColorProfile, String> {
        if weights.len() != self.colors.len() {
            return Err("weights should have the same number of elements as colors".into());
        }
        let mut out = Vec::new();
        for (i, &w) in weights.iter().enumerate() {
            if w < 0 {
                return Err("negative weight".into());
            }
            for _ in 0..w {
                out.push(self.colors[i]);
            }
        }
        if out.is_empty() {
            return Err("weights produced an empty profile".into());
        }
        Ok(ColorProfile { colors: out })
    }

    /// Spread the palette the way hyfetch does: repeat every color, give an odd
    /// leftover slot to the center, and share remaining even slots with the borders.
    pub(crate) fn with_length(&self, length: usize) -> Result<ColorProfile, String> {
        if length == 0 {
            return Err("length must be positive".into());
        }
        if self.colors.is_empty() {
            return Err("color profile is empty".into());
        }
        let orig = self.colors.len();
        let repeats = (length / orig) as i32;
        let mut weights = vec![repeats; orig];
        let mut extras = (length % orig) as i32;
        let center = orig / 2;
        if extras % 2 == 1 {
            weights[center] += 1;
            extras -= 1;
        }
        let mut border = 0;
        while border < extras / 2 {
            weights[border as usize] += 1;
            weights[orig - 1 - border as usize] += 1;
            border += 1;
        }
        self.with_weights(&weights)
    }

    pub(crate) fn color_text(
        &self,
        txt: &str,
        mode: &str,
        foreground: bool,
        space_only: bool,
    ) -> Result<String, String> {
        let runes: Vec<char> = txt.chars().collect();
        if runes.is_empty() {
            return Ok(String::new());
        }
        let spread = self.with_length(runes.len())?;
        let mut buf = String::new();
        for (i, r) in runes.iter().enumerate() {
            if space_only && *r != ' ' {
                if i > 0 && runes[i - 1] == ' ' {
                    buf.push_str("\u{1b}[39;49m");
                }
                buf.push(*r);
                continue;
            }
            buf.push_str(&spread.colors[i].ansi(mode, foreground));
            buf.push(*r);
        }
        buf.push_str("\u{1b}[39;49m");
        Ok(buf)
    }

    pub(crate) fn lighten(&self, multiplier: f64) -> ColorProfile {
        ColorProfile {
            colors: self.colors.iter().map(|c| c.lighten(multiplier)).collect(),
        }
    }

    pub(crate) fn with_lightness(&self, kind: i32, light: f64) -> ColorProfile {
        ColorProfile {
            colors: self
                .colors
                .iter()
                .map(|c| c.assign_lightness(kind, light))
                .collect(),
        }
    }

    pub(crate) fn with_lightness_adaptive(&self, light: f64, theme: &str) -> ColorProfile {
        if theme == "light" {
            self.with_lightness(ASSIGN_CLAMP_MAX, light)
        } else {
            self.with_lightness(ASSIGN_CLAMP_MIN, light)
        }
    }

    pub(crate) fn unique(&self) -> ColorProfile {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for c in &self.colors {
            if seen.insert(*c) {
                out.push(*c);
            }
        }
        ColorProfile { colors: out }
    }
}

pub(crate) fn profile_from_hex(colors: &[String]) -> Result<ColorProfile, String> {
    if colors.is_empty() {
        return Err("hex color list cannot be empty".into());
    }
    let mut out = Vec::with_capacity(colors.len());
    for raw in colors {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        if !raw.starts_with('#') && raw.len() != 3 && raw.len() != 6 {
            return Err(format!("invalid hex color: {raw}"));
        }
        out.push(parse_hex(raw)?);
    }
    if out.is_empty() {
        return Err("hex color list cannot be empty".into());
    }
    Ok(ColorProfile { colors: out })
}

pub(crate) fn parse_hex(input: &str) -> Result<Rgb, String> {
    let trimmed = input.trim();
    let stripped = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let expanded;
    let s = if stripped.len() == 3 {
        let b = stripped.as_bytes();
        expanded = format!(
            "{0}{0}{1}{1}{2}{2}",
            b[0] as char, b[1] as char, b[2] as char
        );
        expanded.as_str()
    } else {
        stripped
    };
    if s.len() != 6 || !s.chars().all(is_hex) {
        return Err(format!("invalid hex color: {s}"));
    }
    let n = u32::from_str_radix(s, 16).map_err(|_| format!("invalid hex color: {s}"))?;
    Ok(Rgb {
        r: (n >> 16) as u8,
        g: (n >> 8) as u8,
        b: n as u8,
    })
}

fn is_hex(c: char) -> bool {
    c.is_ascii_hexdigit()
}

pub(crate) fn parse_mode(s: &str) -> Result<String, String> {
    match s.trim().to_lowercase().as_str() {
        "8bit" | "256" | "ansi256" => Ok("8bit".into()),
        "rgb" | "truecolor" | "24bit" => Ok("rgb".into()),
        _ => Err("MODE should be one of {8bit,rgb}".into()),
    }
}

pub(crate) fn parse_lightness(s: &str) -> Result<f64, String> {
    match s.trim().parse::<f64>() {
        Ok(n) if !(n < 0.0 || n > 1.0) => Ok(n),
        _ => Err(format!(
            "invalid lightness {}, expected a value between 0 and 1",
            super::shell::go_quote(s)
        )),
    }
}

pub(crate) fn default_lightness(theme: &str) -> f64 {
    if theme == "light" {
        0.4
    } else {
        0.65
    }
}

/// Replace hyfetch's extended Minecraft color codes.
pub(crate) fn color(msg: &str, mode: &str) -> String {
    let msg = replace_basic_codes(msg);
    apply_rgb_codes(msg, mode)
}

fn replace_basic_codes(msg: &str) -> String {
    let mut out = String::with_capacity(msg.len());
    let mut chars = msg.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if let Some(next) = chars.peek().copied() {
                if let Some(rep) = basic_code(next) {
                    chars.next();
                    out.push_str(rep);
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

fn basic_code(c: char) -> Option<&'static str> {
    Some(match c {
        '0' => "\u{1b}[38;5;0m",
        '1' => "\u{1b}[38;5;4m",
        '2' => "\u{1b}[38;5;2m",
        '3' => "\u{1b}[38;5;6m",
        '4' => "\u{1b}[38;5;1m",
        '5' => "\u{1b}[38;5;5m",
        '6' => "\u{1b}[38;5;3m",
        '7' => "\u{1b}[38;5;7m",
        '8' => "\u{1b}[38;5;8m",
        '9' => "\u{1b}[38;5;12m",
        'a' => "\u{1b}[38;5;10m",
        'b' => "\u{1b}[38;5;14m",
        'c' => "\u{1b}[38;5;9m",
        'd' => "\u{1b}[38;5;13m",
        'e' => "\u{1b}[38;5;11m",
        'f' => "\u{1b}[38;5;15m",
        'l' => "\u{1b}[1m",
        'o' => "\u{1b}[3m",
        'n' => "\u{1b}[4m",
        'k' => "\u{1b}[8m",
        'm' => "\u{1b}[9m",
        'r' => "\u{1b}[0m",
        '-' => "\n",
        '~' => "\u{1b}[39m",
        '*' => "\u{1b}[49m",
        'L' => "\u{1b}[22m",
        'O' => "\u{1b}[23m",
        'N' => "\u{1b}[24m",
        'K' => "\u{1b}[28m",
        'M' => "\u{1b}[29m",
        _ => return None,
    })
}

fn apply_rgb_codes(mut msg: String, mode: &str) -> String {
    for prefix in ["&tintfetch(", "&gb("] {
        loop {
            let Some(i) = msg.find(prefix) else {
                break;
            };
            let Some(rel) = msg[i..].find(')') else {
                break;
            };
            let end = i + rel;
            let code_start = i + 4;
            if code_start > end || !msg.is_char_boundary(code_start) {
                break;
            }
            let fore = msg.as_bytes().get(i + 2).copied() == Some(b'f');
            let code = msg[code_start..end].to_string();
            let Ok(rgb) = parse_minecraft_rgb(&code) else {
                break;
            };
            msg = format!("{}{}{}", &msg[..i], rgb.ansi(mode, fore), &msg[end + 1..]);
        }
    }
    msg
}

fn parse_minecraft_rgb(code: &str) -> Result<Rgb, String> {
    if code.starts_with('#') {
        return parse_hex(code);
    }
    let code = code.replace([',', ';'], " ");
    let fields: Vec<&str> = code.split_whitespace().collect();
    if fields.len() != 3 {
        return Err(format!("rgb code {}", super::shell::go_quote(&code)));
    }
    let mut nums = [0u8; 3];
    for (i, field) in fields.iter().enumerate() {
        let n: i32 = field
            .parse()
            .map_err(|_| format!("rgb code {}", super::shell::go_quote(&code)))?;
        if !(0..=255).contains(&n) {
            return Err(format!("rgb code {}", super::shell::go_quote(&code)));
        }
        nums[i] = n as u8;
    }
    Ok(Rgb {
        r: nums[0],
        g: nums[1],
        b: nums[2],
    })
}
