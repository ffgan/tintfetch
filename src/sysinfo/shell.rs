//! Shell and editor lines.

use super::text::{base_name, find_dotted_version, trim_exe};
use crate::util::{self, ON};

pub(crate) fn shell(path_opt: &str, version_opt: &str) -> String {
    let shell_env = util::env("SHELL");
    if shell_env.is_empty() {
        return String::new();
    }
    let mut shell = match path_opt {
        ON => format!("{shell_env} "),
        crate::util::OFF => format!("{} ", trim_exe(base_name(&shell_env))),
        _ => String::new(),
    };
    if version_opt != ON {
        return shell;
    }
    let shell_name = trim_exe(base_name(&shell_env)).to_string();
    match shell_name.as_str() {
        "sh" | "ash" | "dash" | "es" => {}
        _ => shell.push_str(&version_of_shell(&shell_env, &shell_name)),
    }
    shell = shell.replace(", version", "");
    shell = shell.replace("xonsh/", "xonsh ");
    if let Some(idx) = shell.find("options") {
        shell.truncate(idx);
    }
    shell = strip_parens(&shell);
    shell.trim().to_string()
}

fn version_of_shell(shell_path: &str, shell_name: &str) -> String {
    if shell_path.is_empty() {
        return String::new();
    }
    let mut out = util::run_command(shell_path, &["--version"]);
    if out.is_empty() {
        out = util::exec_output(shell_path, &["--version"]);
    }
    let line = out.split(['\r', '\n']).next().unwrap_or("").trim();
    if line.is_empty() {
        return String::new();
    }
    let ver = find_dotted_version(line);
    if !ver.is_empty() {
        return ver;
    }
    line.replace(shell_name, "").trim().to_string()
}

fn strip_parens(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        if let Some(close) = rest[open + 1..].find(')') {
            rest = &rest[open + 1 + close + 1..];
        } else {
            out.push_str(&rest[open..]);
            return out;
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn editor(path_opt: &str, version_opt: &str) -> String {
    let mut editor_full = util::env("VISUAL");
    if editor_full.is_empty() {
        editor_full = util::env("EDITOR");
    }
    if editor_full.is_empty() {
        return String::new();
    }
    let Some(found) = util::look_path(&editor_full) else {
        return String::new();
    };
    editor_full = found.to_string_lossy().into_owned();
    if let Ok(meta) = std::fs::symlink_metadata(&editor_full) {
        if meta.file_type().is_symlink() {
            if let Ok(resolved) = std::fs::canonicalize(&editor_full) {
                editor_full = resolved.to_string_lossy().into_owned();
            }
        }
    }
    let editor = match path_opt {
        ON => format!("{editor_full} "),
        crate::util::OFF => format!("{} ", base_name(&editor_full)),
        _ => format!("{editor_full} "),
    };
    if version_opt != ON {
        return editor.trim().to_string();
    }
    let editor_name = base_name(&editor_full).to_string();
    let args: &[&str] = match editor_name.as_str() {
        "nano" | "vim" | "nvim" | "micro" | "emacs" => &["--version"],
        "kak" => &["-version"],
        "ne" => &["-h"],
        _ => return editor.trim().to_string(),
    };
    let mut editor_v = util::run_command(&editor_full, args);
    if let Some(idx) = editor_v.find('\n') {
        editor_v.truncate(idx);
    }
    editor_v = editor_v.replacen("Version: ", "", 1);
    let mut name = editor_name.clone();
    if editor_v
        .to_lowercase()
        .contains(&editor_name.to_lowercase())
    {
        name.clear();
    }
    let mut editor = format!("{name} {editor_v}").trim().to_string();
    editor = editor.replacen(", version", "", 1);
    if let Some(idx) = editor.find("options") {
        editor.truncate(idx);
    }
    if let Some(idx) = editor.find('(') {
        editor.truncate(idx);
    }
    editor.trim().to_string()
}
