//! Logo on the left, info rows on the right.

use std::io::{self, Write};

pub fn show(art: &[String], rows: &[String], gap: i32) {
    let gap = gap.max(0) as usize;
    let width = art.iter().map(|line| visible_len(line)).max().unwrap_or(0);
    let n = art.len().max(rows.len());
    if n == 0 {
        return;
    }
    let gap_text = " ".repeat(gap);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for i in 0..n {
        let left = art.get(i).map(String::as_str).unwrap_or("");
        let right = rows.get(i).map(String::as_str).unwrap_or("");
        if art.is_empty() {
            let _ = writeln!(out, "{right}");
            continue;
        }
        let pad = width.saturating_sub(visible_len(left));
        let _ = writeln!(out, "{left}\u{1b}[0m{}{gap_text}{right}", " ".repeat(pad));
    }
}

pub fn visible_len(s: &str) -> usize {
    strip_ansi(s).chars().count()
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            i += 2;
            while i < bytes.len() && bytes[i].is_ascii_digit()
                || (i < bytes.len() && bytes[i] == b';')
            {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'm' {
                i += 1;
            }
            continue;
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}
