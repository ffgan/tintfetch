use std::collections::HashMap;

pub(crate) fn network(os_name: &str) -> String {
    if os_name.contains(super::LINUX) {
        return network_linux();
    }
    if os_name == super::DARWIN || os_name.contains(super::MACOSX) || os_name.contains(super::MACOS)
    {
        return network_mac();
    }
    if super::bsd_family(os_name) {
        return network_bsd();
    }
    String::new()
}

fn network_bsd() -> String {
    let out = crate::util::run_command("ifconfig", &["-l"]);
    if out.is_empty() {
        return String::new();
    }
    let mut parts = Vec::new();
    for name in out.split_whitespace() {
        if name == "lo0" || name == "lo" || name.starts_with("pflog") || name.starts_with("pfsync")
        {
            continue;
        }
        parts.push(name.to_string());
    }
    parts.join(", ")
}

fn network_linux() -> String {
    let mut parts = Vec::new();
    for iface in super::sorted_glob("/sys/class/net/*") {
        let name = iface
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name == "lo" {
            continue;
        }
        let oper = crate::util::read_file_trim(&iface.join("operstate").to_string_lossy());
        if oper != "up" {
            continue;
        }
        if !crate::util::path_exists(&iface.join("device").to_string_lossy()) {
            continue;
        }
        let mut label = name.clone();
        if crate::util::path_exists(&iface.join("phy80211").to_string_lossy()) {
            label = format!("{name} (Wi-Fi)");
            let phy = crate::util::read_file_trim(&iface.join("phy80211/name").to_string_lossy());
            if !phy.is_empty() {
                if let Some(out) = super::command_text("iw", &[&phy, "info"]) {
                    if out.contains("VHT Capabilities") {
                        label = format!("{name} (Wi-Fi 6)");
                    }
                }
            }
        } else {
            let speed = crate::util::read_file_trim(&iface.join("speed").to_string_lossy());
            if let Some(formatted) = format_link_speed(&speed) {
                label = format!("{name} @ {formatted}");
            }
        }
        parts.push(label);
    }
    parts.join(", ")
}

fn format_link_speed(speed: &str) -> Option<String> {
    if speed.is_empty() || speed == "-1" {
        return None;
    }
    let Ok(val) = speed.parse::<i32>() else {
        return None;
    };
    if val <= 0 {
        return None;
    }
    if val % 1000 == 0 {
        Some(format!("{} Gbps", val / 1000))
    } else {
        Some(format!("{val} Mbps"))
    }
}

fn network_mac() -> String {
    let active = crate::util::exec_output("route", &["get", "default"]);
    let Some(active_network) = find_interface_word(&active) else {
        return "Unknown".into();
    };
    let hw_ports = crate::util::exec_output("networksetup", &["-listallhardwareports"]);
    let active_name = hardware_port(&hw_ports, &active_network);
    let (phy_mode, link_speed) = if active_name == "Wi-Fi" {
        let Ok(out) = crate::util::command_output(
            "system_profiler",
            &["-detailLevel", "basic", "-xml", "SPAirPortDataType"],
        ) else {
            return String::new();
        };
        let text = String::from_utf8_lossy(&out);
        let Ok(tmp) = crate::util::write_temp("tintfetch-network-", &text) else {
            return String::new();
        };
        let path = tmp.to_string_lossy().to_string();
        let phy_mode = plist_buddy_print(
            &path,
            "0:_items:0:spairport_airport_interfaces:0:spairport_current_network_information:spairport_network_phymode",
        );
        let mut link_speed = plist_buddy_print(
            &path,
            "0:_items:0:spairport_airport_interfaces:0:spairport_current_network_information:spairport_network_rate",
        );
        let _ = std::fs::remove_file(&tmp);
        if !link_speed.is_empty() {
            link_speed.push_str(" Mbps");
        }
        (phy_mode, link_speed)
    } else {
        let out = crate::util::exec_output("ifconfig", &[&active_network]);
        (String::new(), media_speed(&out))
    };
    let mut network = format!("{active_network}: {active_name}");
    if !phy_mode.is_empty() {
        network.push_str(&format!(" ({phy_mode})"));
    }
    if !link_speed.is_empty() {
        network.push_str(&format!(" @ {link_speed}"));
    }
    network
}

fn plist_buddy_print(file: &str, key: &str) -> String {
    crate::util::run_command("PlistBuddy", &["-c", &format!("Print {key}"), file])
}

fn find_interface_word(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let needle = b"interface: ";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let start = i + needle.len();
            let mut end = start;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            if end > start {
                return Some(text[start..end].to_string());
            }
        }
        i += 1;
    }
    None
}

fn hardware_port(text: &str, device: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let want = format!("Device: {device}");
    for pair in lines.windows(2) {
        let port_line = pair[0].trim_end_matches('\r').trim();
        let dev_line = pair[1].trim_end_matches('\r').trim();
        if dev_line == want {
            if let Some(name) = port_line.strip_prefix("Hardware Port: ") {
                return name.to_string();
            }
        }
    }
    String::new()
}

fn media_speed(text: &str) -> String {
    for line in text.split('\n') {
        let Some(idx) = line.find("media:") else {
            continue;
        };
        let rest = &line[idx + "media:".len()..];
        let Some(open) = rest.rfind('(') else {
            continue;
        };
        let after = &rest[open + 1..];
        if let Some(end) = after.find(')') {
            if end > 0 {
                return after[..end].to_string();
            }
        }
    }
    String::new()
}

#[allow(dead_code)]
fn format_networks(list: &[String]) -> String {
    let mut counts: HashMap<&str, i32> = HashMap::new();
    for n in list {
        *counts.entry(n.as_str()).or_insert(0) += 1;
    }
    let mut pairs: Vec<(&str, i32)> = counts.into_iter().collect();
    pairs.sort_by(|a, b| b.0.cmp(a.0));
    let mut result = String::new();
    for (n, count) in pairs {
        if count > 1 {
            result.push_str(&format!("{count}x "));
        }
        if n == "Wifi" {
            result.push_str("Wifi; ");
        } else if n == "6" {
            result.push_str("Wifi6; ");
        } else if n == "-1" || n.is_empty() {
            result.push_str("Unknown; ");
        } else {
            let val: i32 = n.parse().unwrap_or(0);
            if n == "2500" {
                result.push_str("2.5 Gbps; ");
            } else if val % 1000 == 0 {
                let label = n.strip_suffix("000").unwrap_or(n);
                result.push_str(&format!("{label} Gbps; "));
            } else {
                result.push_str(&format!("{val} Mbps; "));
            }
        }
    }
    result.strip_suffix("; ").unwrap_or(&result).to_string()
}
