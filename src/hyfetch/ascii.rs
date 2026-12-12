//! Recolor distro ASCII the way hyfetch paints `${cN}` placeholders.

use super::color::{color, ColorProfile};
use super::config::ColorAlign;
use super::rng;

pub(crate) fn recolor(
    asc: &str,
    align: &ColorAlign,
    profile: &ColorProfile,
    mode: &str,
    theme: &str,
) -> Result<String, String> {
    if asc.trim().is_empty() {
        return Ok(String::new());
    }
    let mut align = align.clone();
    match align.mode.as_str() {
        "" | "horizontal" => align.mode = "horizontal".into(),
        "random" => {
            let (lines, _) = normalize(asc);
            return recolor(
                asc,
                &random_alignment(profile, &lines),
                profile,
                mode,
                theme,
            );
        }
        _ => {}
    }
    let (lines, _) = normalize(asc);
    let lines = fill_starting(&lines);
    let reset = color("&~&*", mode);
    match align.mode.as_str() {
        "horizontal" => recolor_horizontal(&lines, &align, profile, mode, theme, &reset),
        "vertical" => recolor_vertical(&lines, profile, mode, &reset),
        "custom" => Ok(recolor_custom(&lines, &align, profile, mode, &reset)),
        _ => recolor_horizontal(&lines, &align, profile, mode, theme, &reset),
    }
}

fn normalize(asc: &str) -> (Vec<String>, usize) {
    let trimmed = asc.trim_end_matches('\n');
    let raw: Vec<&str> = trimmed.split('\n').collect();
    let width = raw
        .iter()
        .map(|line| visible_width(line))
        .max()
        .unwrap_or(0);
    let lines = raw
        .into_iter()
        .map(|line| {
            let pad = width.saturating_sub(visible_width(line));
            format!("{line}{}", " ".repeat(pad))
        })
        .collect();
    (lines, width)
}

fn visible_width(s: &str) -> usize {
    map_placeholders(s, |_| String::new()).chars().count()
}

fn fill_starting(lines: &[String]) -> Vec<String> {
    let mut last = "${c1}".to_string();
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let locs = placeholder_spans(line);
        let starts = if let Some((start, _, _)) = locs.first() {
            line[..*start].trim_end_matches(' ').is_empty()
        } else {
            false
        };
        if starts {
            out.push(line.clone());
        } else {
            out.push(format!("{last}{line}"));
        }
        if let Some((_, _, slot)) = locs.last() {
            last = placeholder(*slot as i32);
        }
    }
    out
}

fn color_slots(lines: &[String]) -> Vec<u8> {
    let mut seen = [false; 7];
    let mut slots = Vec::new();
    for line in lines {
        for (_, _, n) in placeholder_spans(line) {
            if !seen[n as usize] {
                seen[n as usize] = true;
                slots.push(n);
            }
        }
    }
    slots.sort_unstable();
    slots
}

fn random_alignment(profile: &ColorProfile, lines: &[String]) -> ColorAlign {
    let slots = color_slots(lines);
    let colors = profile.unique().colors;
    let mut align = ColorAlign {
        mode: "custom".into(),
        custom_colors: std::collections::BTreeMap::new(),
        fore_back: Vec::new(),
    };
    if slots.is_empty() || colors.is_empty() {
        return align;
    }
    let mut order = Vec::new();
    while order.len() < slots.len() {
        for i in 0..colors.len() {
            order.push(i as i32);
            if order.len() == slots.len() {
                break;
            }
        }
    }
    rng::shuffle(&mut order);
    for (i, slot) in slots.iter().enumerate() {
        align.custom_colors.insert(i32::from(*slot), order[i]);
    }
    align
}

fn recolor_horizontal(
    lines: &[String],
    align: &ColorAlign,
    profile: &ColorProfile,
    mode: &str,
    theme: &str,
    reset: &str,
) -> Result<String, String> {
    let mut joined = lines.join("\n");
    if !align.fore_back.is_empty() {
        let fore = theme_foreground(theme);
        joined = replace_all(&joined, &placeholder(align.fore_back[0]), &fore);
    }
    let lines: Vec<String> = joined.split('\n').map(|s| s.to_string()).collect();
    let spread = profile.with_length(lines.len())?;
    let mut out = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let paint = spread.colors[i].ansi(mode, true);
        let line = if align.fore_back.len() >= 2 && align.fore_back[1] != 0 {
            let replaced = replace_all(line, &placeholder(align.fore_back[1]), &paint);
            map_placeholders(&replaced, |_| String::new())
        } else {
            map_placeholders(line, |_| paint.clone())
        };
        out.push(format!("{line}{reset}"));
    }
    Ok(out.join("\n"))
}

fn recolor_vertical(
    lines: &[String],
    profile: &ColorProfile,
    mode: &str,
    reset: &str,
) -> Result<String, String> {
    let plain = map_placeholders(&lines.join("\n"), |_| String::new());
    let mut out = Vec::new();
    for line in plain.split('\n') {
        if line.is_empty() {
            out.push(String::new());
            continue;
        }
        let colored = profile.color_text(line, mode, true, false)?;
        out.push(format!("{colored}{reset}"));
    }
    Ok(out.join("\n"))
}

fn recolor_custom(
    lines: &[String],
    align: &ColorAlign,
    profile: &ColorProfile,
    mode: &str,
    reset: &str,
) -> String {
    let colors = profile.unique().colors;
    if colors.is_empty() {
        return lines.join("\n");
    }
    let slots = color_slots(lines);
    let mut replace = std::collections::HashMap::new();
    for slot in slots {
        let mut pi = if let Some(&value) = align.custom_colors.get(&i32::from(slot)) {
            value
        } else if let Some(&value) = align.custom_colors.get(&(((i32::from(slot) - 1) % 2) + 1)) {
            value
        } else {
            i32::from(slot) - 1
        };
        if pi < 0 {
            pi = 0;
        }
        let idx = (pi as usize) % colors.len();
        replace.insert(slot, colors[idx].ansi(mode, true));
    }
    let joined = map_placeholders(&lines.join("\n"), |slot| {
        replace.get(&slot).cloned().unwrap_or_default()
    });
    joined
        .split('\n')
        .map(|line| format!("{line}{reset}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn placeholder(n: i32) -> String {
    if !(1..=6).contains(&n) {
        String::new()
    } else {
        format!("${{c{n}}}")
    }
}

fn theme_foreground(theme: &str) -> String {
    if theme == "light" {
        color("&0", "8bit")
    } else {
        color("&f", "8bit")
    }
}

/// `strings.ReplaceAll`. An empty `old` inserts `new` around every char.
fn replace_all(s: &str, old: &str, new: &str) -> String {
    if old.is_empty() {
        let mut out = String::new();
        out.push_str(new);
        for c in s.chars() {
            out.push(c);
            out.push_str(new);
        }
        return out;
    }
    s.replace(old, new)
}

fn placeholder_spans(s: &str) -> Vec<(usize, usize, u8)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if let Some(slot) = slot_at(b, i) {
            out.push((i, i + 5, slot));
            i += 5;
        } else {
            i += 1;
        }
    }
    out
}

fn map_placeholders(s: &str, mut f: impl FnMut(u8) -> String) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if let Some(slot) = slot_at(b, i) {
            out.push_str(&f(slot));
            i += 5;
        } else {
            let ch = s[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8().max(1);
        }
    }
    out
}

fn slot_at(b: &[u8], i: usize) -> Option<u8> {
    if i + 5 <= b.len()
        && b[i] == b'$'
        && b[i + 1] == b'{'
        && b[i + 2] == b'c'
        && b[i + 4] == b'}'
        && (b'1'..=b'6').contains(&b[i + 3])
    {
        Some(b[i + 3] - b'0')
    } else {
        None
    }
}
