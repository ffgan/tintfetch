//! neofetch-compatible `config.conf` and the explicit Bash config path.

use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::util::{AUTO, OFF, ON};

macro_rules! config_fields {
    ($($field:ident : $tag:literal = $default:expr),* $(,)?) => {
        #[derive(Clone, Debug)]
        pub struct Config {
            $(pub $field: String,)*
            pub info_list: Vec<Vec<String>>,
        }

        const FIELD_TAGS: &[&str] = &[ $($tag),* ];

        impl Config {
            pub fn default_config() -> Self {
                Self {
                    $($field: $default.to_string(),)*
                    info_list: default_info_list(),
                }
            }

            pub fn field_mut(&mut self, key: &str) -> Option<&mut String> {
                let key = if key == "mem_precision" { "memory_precision" } else { key };
                match key {
                    $($tag => Some(&mut self.$field),)*
                    _ => None,
                }
            }

            pub fn field(&self, key: &str) -> Option<&str> {
                let key = if key == "mem_precision" { "memory_precision" } else { key };
                match key {
                    $($tag => Some(self.$field.as_str()),)*
                    _ => None,
                }
            }

            pub fn tags() -> &'static [&'static str] {
                FIELD_TAGS
            }
        }
    };
}

config_fields! {
    title_fqdn: "title_fqdn" = OFF,
    kernel_shorthand: "kernel_shorthand" = ON,
    distro_shorthand: "distro_shorthand" = OFF,
    os_arch: "os_arch" = ON,
    uptime_shorthand: "uptime_shorthand" = ON,
    memory_percent: "memory_percent" = ON,
    memory_unit: "memory_unit" = "gib",
    memory_precision: "memory_precision" = "2",
    package_managers: "package_managers" = ON,
    package_separate: "package_separate" = ON,
    package_minimal: "package_minimal" = "",
    shell_path: "shell_path" = OFF,
    shell_version: "shell_version" = ON,
    editor_path: "editor_path" = OFF,
    editor_version: "editor_version" = ON,
    speed_type: "speed_type" = "bios_limit",
    speed_shorthand: "speed_shorthand" = ON,
    cpu_brand: "cpu_brand" = ON,
    cpu_speed: "cpu_speed" = ON,
    cpu_cores: "cpu_cores" = "logical",
    cpu_temp: "cpu_temp" = OFF,
    gpu_brand: "gpu_brand" = ON,
    gpu_type: "gpu_type" = "all",
    refresh_rate: "refresh_rate" = ON,
    gtk_shorthand: "gtk_shorthand" = OFF,
    gtk2: "gtk2" = ON,
    gtk3: "gtk3" = ON,
    qt: "qt" = ON,
    public_ip_host: "public_ip_host" = "https://ident.me",
    public_ip_timeout: "public_ip_timeout" = "2",
    local_ip_interface: "local_ip_interface" = "('auto')",
    de_version: "de_version" = ON,
    disk_show: "disk_show" = "('/')",
    disk_subtitle: "disk_subtitle" = "mount",
    disk_percent: "disk_percent" = ON,
    music_player: "music_player" = AUTO,
    song_format: "song_format" = "%artist% - %album% - %title%",
    song_shorthand: "song_shorthand" = OFF,
    mpc_args: "mpc_args" = "()",
    colors: "colors" = "(distro)",
    bold: "bold" = ON,
    underline_enabled: "underline_enabled" = ON,
    underline_char: "underline_char" = "-",
    separator: "separator" = ":",
    block_range: "block_range" = "(0 15)",
    color_blocks: "color_blocks" = ON,
    block_width: "block_width" = "3",
    block_height: "block_height" = "1",
    col_offset: "col_offset" = AUTO,
    bar_char_elapsed: "bar_char_elapsed" = "-",
    bar_char_total: "bar_char_total" = "=",
    bar_border: "bar_border" = ON,
    bar_length: "bar_length" = "15",
    bar_color_elapsed: "bar_color_elapsed" = "distro",
    bar_color_total: "bar_color_total" = "distro",
    memory_display: "memory_display" = OFF,
    battery_display: "battery_display" = OFF,
    disk_display: "disk_display" = OFF,
    image_backend: "image_backend" = "ascii",
    image_source: "image_source" = AUTO,
    ascii_distro: "ascii_distro" = AUTO,
    ascii_colors: "ascii_colors" = "(distro)",
    ascii_bold: "ascii_bold" = ON,
    image_loop: "image_loop" = OFF,
    thumbnail_dir: "thumbnail_dir" = "${XDG_CACHE_HOME:-${HOME}/.cache}/thumbnails/neofetch",
    crop_mode: "crop_mode" = "normal",
    crop_offset: "crop_offset" = "center",
    image_size: "image_size" = AUTO,
    catimg_size: "catimg_size" = "2",
    gap: "gap" = "3",
    yoffset: "yoffset" = "0",
    xoffset: "xoffset" = "0",
    background_color: "background_color" = "",
    stdout: "stdout" = AUTO,
    custom: "custom" = "",
    command: "command" = "",
    weather_location: "weather_location" = "",
    weather_format: "weather_format" = "%t - %C (%l)",
    separator_string: "separator_string" = "",
}

fn default_info_list() -> Vec<Vec<String>> {
    let rows: &[&[&str]] = &[
        &["title"],
        &["underline"],
        &["OS", "distro"],
        &["Host", "model"],
        &["Kernel", "kernel"],
        &["Uptime", "uptime"],
        &["Packages", "packages"],
        &["Shell", "shell"],
        &["Editor", "editor"],
        &["Resolution", "resolution"],
        &["DE", "de"],
        &["WM", "wm"],
        &["WM Theme", "wm_theme"],
        &["Theme", "theme"],
        &["Icons", "icons"],
        &["Cursor", "cursor"],
        &["Font", "font"],
        &["Terminal", "term"],
        &["Terminal Font", "term_font"],
        &["CPU", "cpu"],
        &["GPU", "gpu"],
        &["NPU", "npu"],
        &["GPU Driver", "gpu_driver"],
        &["Memory", "memory"],
        &["Swap", "swap"],
        &["Disk", "disk"],
        &["Battery", "battery"],
        &["Power Adapter", "power_adapter"],
        &["Local IP", "local_ip"],
        &["Locale", "locale"],
        &["Users", "users"],
        &["Network", "network"],
        &["Bluetooth", "bluetooth"],
        &["BIOS", "bios"],
        &["cols"],
    ];
    rows.iter()
        .map(|row| row.iter().map(|s| (*s).to_string()).collect())
        .collect()
}

pub fn load_config(path: &str) -> Result<Config, String> {
    let mut config = Config::default_config();
    if path.is_empty() {
        return Ok(config);
    }
    let data = std::fs::read_to_string(path).map_err(|err| {
        if err.kind() == io::ErrorKind::NotFound {
            format!("config file does not exist, {err}")
        } else {
            format!("read config file: {err}")
        }
    })?;
    parse_config(&data, &mut config).map_err(|err| format!("parse config file: {err}"))?;
    Ok(config)
}

pub fn parse_config(data: &str, config: &mut Config) -> Result<(), String> {
    let real: Vec<&str> = data
        .split('\n')
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty() && !trimmed.starts_with('#')
        })
        .collect();
    let mut start = None;
    let mut end = None;
    for (i, line) in real.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed == "print_info() {" || trimmed == "print_info(){" {
            start = Some(i);
        }
        if trimmed == "}" && start.is_some() && end.is_none() {
            end = Some(i);
        }
    }
    let (Some(start), Some(end)) = (start, end) else {
        return apply_assignments(config, &real);
    };
    if end < start {
        return apply_assignments(config, &real);
    }
    config.info_list.clear();
    for line in real.iter().take(end).skip(start + 1) {
        let mut items: Vec<String> = if line.contains('"') {
            line.split('"')
                .map(|item| item.trim().to_string())
                .collect()
        } else {
            line.split(' ').map(|s| s.to_string()).collect()
        };
        let mut kind = String::new();
        let mut tmp = Vec::new();
        for item in items.drain(..) {
            let item = item.trim().replace('"', "");
            if item.is_empty() {
                continue;
            }
            if item == "info" || item == "prin" {
                kind = item;
                continue;
            }
            tmp.push(item);
        }
        if kind == "prin" {
            match tmp.len() {
                0 => continue,
                1 => config.info_list.push(vec!["prin".into(), tmp[0].clone()]),
                _ => config.info_list.push(vec![
                    tmp[0].clone(),
                    "prin".into(),
                    tmp[tmp.len() - 1].clone(),
                ]),
            }
            continue;
        }
        config.info_list.push(tmp);
    }
    apply_assignments(config, &real[end + 1..])
}

fn apply_assignments(config: &mut Config, lines: &[&str]) -> Result<(), String> {
    for line in lines {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = clean_config_value(value);
        if let Some(slot) = config.field_mut(key) {
            *slot = value;
        }
    }
    Ok(())
}

fn clean_config_value(value: &str) -> String {
    let mut value = value.trim().to_string();
    if let Some(i) = comment_index(&value) {
        value = value[..i].trim().to_string();
    }
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let (a, b) = (bytes[0], bytes[bytes.len() - 1]);
        if (a == b'"' && b == b'"') || (a == b'\'' && b == b'\'') {
            value = value[1..value.len() - 1].to_string();
        }
    }
    value.trim().to_string()
}

fn comment_index(value: &str) -> Option<usize> {
    let mut single = false;
    let mut double = false;
    for (i, byte) in value.bytes().enumerate() {
        match byte {
            b'\'' if !double => single = !single,
            b'"' if !single => double = !double,
            b'#' if !single && !double => return Some(i),
            _ => {}
        }
    }
    None
}

pub fn validate(config: &Config) -> Result<(), String> {
    let bounds = [
        ("memory_precision", 0, 6),
        ("bar_length", 1, 200),
        ("block_width", 1, 100),
        ("block_height", 1, 100),
        ("gap", 0, 100),
        ("xoffset", 0, 10000),
        ("yoffset", 0, 10000),
        ("public_ip_timeout", 1, 60),
    ];
    for (key, lo, hi) in bounds {
        let value = config
            .field(key)
            .ok_or_else(|| format!("missing configuration field {key}"))?;
        let n: i32 = value
            .parse()
            .map_err(|_| format!("{key} must be an integer in {lo}..{hi}"))?;
        if n < lo || n > hi {
            return Err(format!("{key} must be an integer in {lo}..{hi}"));
        }
    }
    for row in &config.info_list {
        if row.is_empty() || row.len() > 3 {
            return Err("invalid info row".into());
        }
    }
    Ok(())
}

pub fn write_default(mut w: impl Write) {
    let cfg = Config::default_config();
    let _ = writeln!(
        w,
        "# tintfetch config. The print_info block chooses the lines, in order."
    );
    let _ = writeln!(w, "print_info() {{");
    for line in &cfg.info_list {
        match line.len() {
            0 => continue,
            1 => {
                let _ = writeln!(w, "    info {}", line[0]);
            }
            _ => {
                let _ = writeln!(w, "    info \"{}\" {}", line[0], line[line.len() - 1]);
            }
        }
    }
    let _ = writeln!(w, "}}");
    let _ = writeln!(w);
    for tag in Config::tags() {
        let text = cfg.field(tag).unwrap_or("");
        if text.is_empty() || text.contains([' ', '(', ')']) {
            let _ = writeln!(w, "{tag}={}", quote_if_needed(text));
        } else {
            let _ = writeln!(w, "{tag}={}", go_quote(text));
        }
    }
}

fn quote_if_needed(text: &str) -> String {
    if text.is_empty() {
        return "\"\"".into();
    }
    if text.starts_with('(') {
        return text.to_string();
    }
    go_quote(text)
}

fn go_quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\x{c:02x}", c = c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Executes a trusted Bash config. Callers must require an explicit opt-in.
pub fn load_shell_config(path: &str, diagnostics: &mut impl Write) -> Result<Config, String> {
    let path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    let mut config = Config::default_config();
    let mut keys: Vec<&str> = Config::tags().to_vec();
    keys.sort_unstable();
    let mut script = String::from("set -e\n");
    for key in &keys {
        let value = config.field(key).unwrap_or("");
        script.push_str(&format!("{key}={}\n", shell_quote(value)));
    }
    script.push_str("source \"$1\" >&2\n");
    for key in &keys {
        if *key == "disk_show" || *key == "local_ip_interface" {
            script.push_str(&format!(
                "if [[ $(declare -p {key}) == 'declare -a '* ]]; then printf -v tintfetch_value '%q ' \"${{{key}[@]}}\"; tintfetch_value=\"(${{tintfetch_value}})\"; else tintfetch_value=\"${{{key}}}\"; fi\n"
            ));
            script.push_str(&format!(
                "printf 'F\\0%s\\0%s\\0' {} \"$tintfetch_value\"\n",
                shell_quote(key)
            ));
        } else {
            script.push_str(&format!(
                "printf 'F\\0%s\\0%s\\0' {} \"${{{key}[*]}}\"\n",
                shell_quote(key)
            ));
        }
    }
    script.push_str(
        "info() { if (( $# == 1 )); then printf 'I\\0\\0%s\\0' \"$1\"; elif (( $# == 2 )); then printf 'I\\0%s\\0%s\\0' \"$1\" \"$2\"; else return 1; fi; }\n",
    );
    script.push_str(
        "if declare -F print_info >/dev/null; then printf 'R\\0\\0\\0'; print_info; fi\n",
    );

    let mut child = Command::new("bash")
        .args([
            "--noprofile",
            "--norc",
            "-c",
            &script,
            "tintfetch-config",
            &path.to_string_lossy(),
        ])
        .env_remove("BASH_ENV")
        .env_remove("ENV")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("execute shell config: {e}"))?;
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("execute shell config: timed out".into());
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = std::io::Read::read_to_end(&mut out, &mut stdout);
    }
    if let Some(mut err) = child.stderr.take() {
        let _ = std::io::Read::read_to_end(&mut err, &mut stderr);
    }
    let _ = diagnostics.write_all(&stderr);
    if !status.success() {
        return Err(format!("execute shell config: {status}"));
    }
    if stdout.last() != Some(&0) || (stdout.len() - usize::from(!stdout.is_empty())) % 3 != 0 {
        // Split on NUL. The buffer must end with NUL and contain triples.
    }
    let mut parts: Vec<&[u8]> = stdout.split(|b| *b == 0).collect();
    if parts.last().is_some_and(|p| p.is_empty()) {
        parts.pop();
    }
    if parts.len() % 3 != 0 {
        return Err("invalid shell config output".into());
    }
    for chunk in parts.chunks(3) {
        let kind = String::from_utf8_lossy(chunk[0]);
        let key = String::from_utf8_lossy(chunk[1]);
        let value = String::from_utf8_lossy(chunk[2]);
        match kind.as_ref() {
            "F" => {
                let slot = config
                    .field_mut(&key)
                    .ok_or_else(|| format!("unknown shell config key {key:?}"))?;
                *slot = value.into_owned();
            }
            "R" => config.info_list.clear(),
            "I" => {
                if key.is_empty() {
                    config.info_list.push(vec![value.into_owned()]);
                } else {
                    config
                        .info_list
                        .push(vec![key.into_owned(), value.into_owned()]);
                }
            }
            _ => {
                return Err("unsupported output from shell print_info; use only info calls".into())
            }
        }
    }
    validate(&config)?;
    let _ = Path::new(".");
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_overrides_defaults() {
        let mut cfg = Config::default_config();
        let data = r#"
# comment
print_info() {
    info title
    info "OS" distro
    info cols
}

kernel_shorthand="off" # keep the name
memory_unit="mib"
color_blocks="off"
disk_show=('/')
"#;
        parse_config(data, &mut cfg).unwrap();
        assert_eq!(cfg.kernel_shorthand, "off");
        assert_eq!(cfg.memory_unit, "mib");
        assert_eq!(cfg.color_blocks, "off");
        assert_eq!(cfg.info_list.len(), 3);
        assert_eq!(
            cfg.info_list[1],
            vec!["OS".to_string(), "distro".to_string()]
        );
    }

    #[test]
    fn parse_prin() {
        let mut cfg = Config::default_config();
        let data = r#"
print_info() {
    prin "Hello" "world"
    prin "just text"
    info "Board" board
}
"#;
        parse_config(data, &mut cfg).unwrap();
        assert_eq!(cfg.info_list.len(), 3);
        assert_eq!(
            cfg.info_list[0],
            vec!["Hello".to_string(), "prin".into(), "world".into()]
        );
        assert_eq!(
            cfg.info_list[1],
            vec!["prin".to_string(), "just text".into()]
        );
        assert_eq!(cfg.info_list[2][1], "board");
        parse_config(
            "print_info() {\n    info title\n}\nweather_location=\"Singapore\"\ncommand=\"uname -r\"\n",
            &mut cfg,
        )
        .unwrap();
        assert_eq!(cfg.weather_location, "Singapore");
        assert_eq!(cfg.command, "uname -r");
    }

    #[test]
    fn parse_without_print_info_keeps_rows() {
        let mut cfg = Config::default_config();
        let before = cfg.info_list.len();
        parse_config("gap=\"4\"\n", &mut cfg).unwrap();
        assert_eq!(cfg.gap, "4");
        assert_eq!(cfg.info_list.len(), before);
    }

    #[test]
    fn shell_config_captures_assignment() {
        if !crate::util::command_exists("bash") {
            return;
        }
        let dir = std::env::temp_dir().join(format!("tintfetch-shell-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("trusted.conf");
        std::fs::write(
            &path,
            "cpu_cores=$(printf physical)\nprint_info() { info 'My OS' distro; }\n",
        )
        .unwrap();
        let mut sink = Vec::new();
        let cfg = load_shell_config(path.to_str().unwrap(), &mut sink).unwrap();
        assert_eq!(cfg.cpu_cores, "physical");
        assert_eq!(
            cfg.info_list,
            vec![vec!["My OS".to_string(), "distro".into()]]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
