//! POSIX-ish splitting, matching hyfetch's `shellSplit` / `shellJoin`.

pub(crate) fn shell_split(s: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut quote: Option<char> = None;
    let mut escape = false;
    for r in s.chars() {
        if escape {
            buf.push(r);
            escape = false;
            continue;
        }
        if r == '\\' && quote != Some('\'') {
            escape = true;
            continue;
        }
        if quote == Some(r) {
            quote = None;
            out.push(std::mem::take(&mut buf));
            continue;
        }
        if quote.is_some() {
            buf.push(r);
            continue;
        }
        if r == '\'' || r == '"' {
            quote = Some(r);
            continue;
        }
        if r == ' ' || r == '\t' || r == '\n' {
            if !buf.is_empty() {
                out.push(std::mem::take(&mut buf));
            }
            continue;
        }
        buf.push(r);
    }
    if escape || quote.is_some() {
        return Err("unterminated string".into());
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    Ok(out)
}

pub(crate) fn shell_join(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            if arg.is_empty()
                || arg
                    .chars()
                    .any(|c| matches!(c, ' ' | '\t' | '\n' | '"' | '\'' | '\\'))
            {
                format!("'{}'", arg.replace('\'', r"'\''"))
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Go `strconv.Quote` / `%q` for printable paths and short error strings.
pub(crate) fn go_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' | '"' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
