//! fastfetch module names and the print_info rows they expand to.

#[derive(Clone, Copy, Debug)]
pub struct Mod {
    pub name: &'static str,
    pub key: &'static str,
    pub label: &'static str,
}

impl Mod {
    fn line(self) -> Vec<String> {
        if self.label.is_empty() {
            vec![self.name.to_string()]
        } else {
            vec![self.label.to_string(), self.name.to_string()]
        }
    }

    fn id(self) -> &'static str {
        if self.key.is_empty() {
            self.name
        } else {
            self.key
        }
    }
}

const FASTFETCH: &[Mod] = &[
    Mod {
        name: "title",
        key: "",
        label: "",
    },
    Mod {
        name: "separator",
        key: "",
        label: "",
    },
    Mod {
        name: "os",
        key: "distro",
        label: "OS",
    },
    Mod {
        name: "host",
        key: "model",
        label: "Host",
    },
    Mod {
        name: "bios",
        key: "",
        label: "BIOS",
    },
    Mod {
        name: "board",
        key: "",
        label: "Board",
    },
    Mod {
        name: "chassis",
        key: "",
        label: "Chassis",
    },
    Mod {
        name: "bootmgr",
        key: "",
        label: "Boot Manager",
    },
    Mod {
        name: "kernel",
        key: "",
        label: "Kernel",
    },
    Mod {
        name: "initsystem",
        key: "",
        label: "Init System",
    },
    Mod {
        name: "uptime",
        key: "",
        label: "Uptime",
    },
    Mod {
        name: "loadavg",
        key: "",
        label: "Load Average",
    },
    Mod {
        name: "processes",
        key: "",
        label: "Processes",
    },
    Mod {
        name: "packages",
        key: "",
        label: "Packages",
    },
    Mod {
        name: "shell",
        key: "",
        label: "Shell",
    },
    Mod {
        name: "editor",
        key: "",
        label: "Editor",
    },
    Mod {
        name: "display",
        key: "resolution",
        label: "Display",
    },
    Mod {
        name: "monitor",
        key: "",
        label: "Monitor",
    },
    Mod {
        name: "brightness",
        key: "",
        label: "Brightness",
    },
    Mod {
        name: "de",
        key: "",
        label: "Desktop Environment",
    },
    Mod {
        name: "wm",
        key: "",
        label: "Window Manager",
    },
    Mod {
        name: "wmtheme",
        key: "wm_theme",
        label: "WM Theme",
    },
    Mod {
        name: "theme",
        key: "",
        label: "Theme",
    },
    Mod {
        name: "icons",
        key: "",
        label: "Icons",
    },
    Mod {
        name: "font",
        key: "",
        label: "Font",
    },
    Mod {
        name: "cursor",
        key: "",
        label: "Cursor",
    },
    Mod {
        name: "wallpaper",
        key: "",
        label: "Wallpaper",
    },
    Mod {
        name: "terminal",
        key: "term",
        label: "Terminal",
    },
    Mod {
        name: "terminalfont",
        key: "term_font",
        label: "Terminal Font",
    },
    Mod {
        name: "terminalsize",
        key: "term_size",
        label: "Terminal Size",
    },
    Mod {
        name: "terminaltheme",
        key: "",
        label: "Terminal Theme",
    },
    Mod {
        name: "cpu",
        key: "",
        label: "CPU",
    },
    Mod {
        name: "cpucache",
        key: "",
        label: "CPU Cache",
    },
    Mod {
        name: "cpuusage",
        key: "",
        label: "CPU Usage",
    },
    Mod {
        name: "gpu",
        key: "",
        label: "GPU",
    },
    Mod {
        name: "opengl",
        key: "",
        label: "OpenGL",
    },
    Mod {
        name: "opencl",
        key: "",
        label: "OpenCL",
    },
    Mod {
        name: "vulkan",
        key: "",
        label: "Vulkan",
    },
    Mod {
        name: "codec",
        key: "",
        label: "Codec",
    },
    Mod {
        name: "memory",
        key: "",
        label: "Memory",
    },
    Mod {
        name: "physicalmemory",
        key: "",
        label: "Physical Memory",
    },
    Mod {
        name: "swap",
        key: "",
        label: "Swap",
    },
    Mod {
        name: "disk",
        key: "",
        label: "Disk",
    },
    Mod {
        name: "diskio",
        key: "",
        label: "Disk I/O",
    },
    Mod {
        name: "physicaldisk",
        key: "",
        label: "Physical Disk",
    },
    Mod {
        name: "btrfs",
        key: "",
        label: "BTRFS",
    },
    Mod {
        name: "zpool",
        key: "",
        label: "Zpool",
    },
    Mod {
        name: "battery",
        key: "",
        label: "Battery",
    },
    Mod {
        name: "poweradapter",
        key: "power_adapter",
        label: "Power Adapter",
    },
    Mod {
        name: "lm",
        key: "",
        label: "Login Manager",
    },
    Mod {
        name: "locale",
        key: "",
        label: "Locale",
    },
    Mod {
        name: "datetime",
        key: "",
        label: "Date & Time",
    },
    Mod {
        name: "localip",
        key: "local_ip",
        label: "Local IP",
    },
    Mod {
        name: "publicip",
        key: "public_ip",
        label: "Public IP",
    },
    Mod {
        name: "dns",
        key: "",
        label: "DNS",
    },
    Mod {
        name: "wifi",
        key: "",
        label: "Wi-Fi",
    },
    Mod {
        name: "netio",
        key: "",
        label: "Network I/O",
    },
    Mod {
        name: "bluetooth",
        key: "",
        label: "Bluetooth",
    },
    Mod {
        name: "bluetoothradio",
        key: "",
        label: "Bluetooth Radio",
    },
    Mod {
        name: "sound",
        key: "",
        label: "Sound",
    },
    Mod {
        name: "media",
        key: "song",
        label: "Media",
    },
    Mod {
        name: "player",
        key: "",
        label: "Media Player",
    },
    Mod {
        name: "camera",
        key: "",
        label: "Camera",
    },
    Mod {
        name: "gamepad",
        key: "",
        label: "Gamepad",
    },
    Mod {
        name: "keyboard",
        key: "",
        label: "Keyboard",
    },
    Mod {
        name: "mouse",
        key: "",
        label: "Mouse",
    },
    Mod {
        name: "tpm",
        key: "",
        label: "TPM",
    },
    Mod {
        name: "weather",
        key: "",
        label: "Weather",
    },
    Mod {
        name: "users",
        key: "",
        label: "Users",
    },
    Mod {
        name: "top",
        key: "",
        label: "Top Processes",
    },
    Mod {
        name: "libc",
        key: "",
        label: "Libc",
    },
    Mod {
        name: "version",
        key: "",
        label: "Version",
    },
    Mod {
        name: "logo",
        key: "",
        label: "Logo",
    },
    Mod {
        name: "custom",
        key: "",
        label: "Custom",
    },
    Mod {
        name: "command",
        key: "",
        label: "Command",
    },
    Mod {
        name: "break",
        key: "line_break",
        label: "",
    },
    Mod {
        name: "colors",
        key: "cols",
        label: "",
    },
];

const EXTRA: &[Mod] = &[
    Mod {
        name: "npu",
        key: "",
        label: "NPU",
    },
    Mod {
        name: "gpu_driver",
        key: "",
        label: "GPU Driver",
    },
    Mod {
        name: "java_ver",
        key: "",
        label: "Java",
    },
    Mod {
        name: "python_ver",
        key: "",
        label: "Python",
    },
    Mod {
        name: "node_ver",
        key: "",
        label: "Node",
    },
    Mod {
        name: "window_size",
        key: "",
        label: "Window Size",
    },
    Mod {
        name: "network",
        key: "",
        label: "Network",
    },
];

fn order() -> impl Iterator<Item = Mod> {
    FASTFETCH.iter().copied().chain(EXTRA.iter().copied())
}

pub fn normalize(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub fn find(name: &str) -> Option<Mod> {
    let want = normalize(name);
    order().find(|m| normalize(m.name) == want || (!m.key.is_empty() && normalize(m.key) == want))
}

pub fn canonical(name: &str) -> String {
    find(name)
        .map(|m| m.id().to_string())
        .unwrap_or_else(|| normalize(name))
}

pub fn names() -> Vec<&'static str> {
    order().map(|m| m.name).collect()
}

pub fn fastfetch_names() -> Vec<&'static str> {
    FASTFETCH.iter().map(|m| m.name).collect()
}

pub fn structure(spec: &str) -> Result<Vec<Vec<String>>, String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Err("empty structure".into());
    }
    if spec.eq_ignore_ascii_case("all") {
        return Ok(order().map(Mod::line).collect());
    }
    let parts: Vec<&str> = spec
        .split(|c: char| c == ':' || c == ',' || c == ' ' || c == '\n')
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("empty structure".into());
    }
    let mut lines = Vec::new();
    for part in parts {
        let m = find(part).ok_or_else(|| format!("unknown module {part:?}"))?;
        lines.push(m.line());
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_includes_fastfetch_and_extra() {
        let rows = structure("all").unwrap();
        assert_eq!(rows.len(), FASTFETCH.len() + EXTRA.len());
        assert_eq!(
            structure("os:host").unwrap()[0],
            vec!["OS".to_string(), "os".into()]
        );
        assert_eq!(canonical("WM Theme"), "wm_theme");
        assert!(structure("nope").is_err());
    }
}
