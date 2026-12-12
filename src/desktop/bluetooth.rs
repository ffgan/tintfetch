pub(crate) fn bluetooth() -> String {
    if let Some(names) = bluetooth_from_sysfs() {
        return names.join(", ");
    }
    if !crate::util::command_exists("lsusb") {
        return String::new();
    }
    let out = crate::util::exec_output("lsusb", &[]);
    let mut found = Vec::new();
    for line in out.split('\n') {
        if !line.to_lowercase().contains("bluetooth") {
            continue;
        }
        if line.len() >= 34 && line.is_char_boundary(33) {
            let mut name = line[33..].trim().to_string();
            name = trim_suffix(&name, "Bluetooth");
            name = trim_suffix(&name, "bluetooth");
            found.push(name.trim().to_string());
        }
    }
    found.join(", ")
}

fn bluetooth_from_sysfs() -> Option<Vec<String>> {
    if let Some(entries) = super::sorted_names("/sys/class/bluetooth") {
        let mut names = Vec::new();
        for entry in entries {
            let base = format!("/sys/class/bluetooth/{entry}");
            let mut name = read_small(&format!("{base}/device/product"));
            if name.trim().is_empty() {
                name = read_small(&format!("{base}/name"));
            }
            name = clean_bt_name(&name);
            if !name.is_empty() {
                names.push(name);
            }
        }
        return Some(names);
    }
    let entries = super::sorted_names("/sys/bus/usb/devices")?;
    let mut names = Vec::new();
    for entry in entries {
        let prod = read_small(&format!("/sys/bus/usb/devices/{entry}/product"));
        if prod.trim().is_empty() || !prod.to_lowercase().contains("bluetooth") {
            continue;
        }
        let name = clean_bt_name(&prod);
        if !name.is_empty() {
            names.push(name);
        }
    }
    Some(names)
}

fn clean_bt_name(raw: &str) -> String {
    let mut name = raw.trim().to_string();
    name = trim_suffix(&name, "Bluetooth");
    name = trim_suffix(&name, "bluetooth");
    name.trim().to_string()
}

fn read_small(path: &str) -> String {
    crate::util::read_to_string(path)
}

fn trim_suffix(s: &str, suffix: &str) -> String {
    s.strip_suffix(suffix).unwrap_or(s).to_string()
}
