//! Small string helpers shared by the detectors.

pub(crate) fn strip_ctl(s: &str) -> String {
    let s = s.split('\0').next().unwrap_or("");
    s.trim().to_string()
}

pub(crate) fn clean_model_name(model: &str) -> String {
    let junk = [
        "To be filled by O.E.M.",
        "To Be Filled",
        "OEM",
        "Not Applicable",
        "System Product Name",
        "System Version",
        "Undefined",
        "Default string",
        "Not Specified",
        "Type1ProductConfigId",
        "INVALID",
        "All Series",
        "\u{FFFD}",
    ];
    let mut model = model.to_string();
    for bad in junk {
        model = model.replace(bad, "");
    }
    model.trim().to_string()
}

pub(crate) fn first_non_empty(values: &[&str]) -> String {
    for v in values {
        let t = v.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    String::new()
}

pub(crate) fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// First `\d+(?:\.\d+)*` in `s`.
pub(crate) fn first_version(s: &str) -> String {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let mut end = i;
            loop {
                if i >= b.len() || b[i] != b'.' {
                    break;
                }
                i += 1;
                if i >= b.len() || !b[i].is_ascii_digit() {
                    break;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                end = i;
            }
            return s[start..end].to_string();
        }
        i += 1;
    }
    String::new()
}

/// First `[0-9]+\.[0-9]+(?:\.[0-9]+)?`.
pub(crate) fn find_dotted_version(s: &str) -> String {
    match scan_dotted(s, false) {
        Some((start, end)) => s[start..end].to_string(),
        None => String::new(),
    }
}

/// First `v?\d+\.\d+(?:\.\d+)?`, keeping a leading `v` when it was consumed.
pub(crate) fn find_tool_version(s: &str) -> String {
    match scan_dotted(s, true) {
        Some((start, end)) => s[start..end].to_string(),
        None => String::new(),
    }
}

fn scan_dotted(s: &str, allow_v: bool) -> Option<(usize, usize)> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        if allow_v && b[i] == b'v' {
            i += 1;
            if i >= b.len() || !b[i].is_ascii_digit() {
                i = start + 1;
                continue;
            }
        }
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j == i || j >= b.len() || b[j] != b'.' {
            i = if allow_v && start < i {
                start + 1
            } else {
                i + 1
            };
            continue;
        }
        j += 1;
        let d2 = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j == d2 {
            i = if allow_v && start < i {
                start + 1
            } else {
                i + 1
            };
            continue;
        }
        if j < b.len() && b[j] == b'.' {
            let mut k = j + 1;
            let d3 = k;
            while k < b.len() && b[k].is_ascii_digit() {
                k += 1;
            }
            if k > d3 {
                return Some((start, k));
            }
        }
        return Some((start, j));
    }
    None
}

pub(crate) fn base_name(path: &str) -> &str {
    let seps: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    path.rsplit(seps).next().unwrap_or(path)
}

pub(crate) fn trim_exe(name: &str) -> &str {
    if name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".exe") {
        &name[..name.len() - 4]
    } else {
        name
    }
}
