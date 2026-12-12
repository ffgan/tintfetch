pub(crate) fn bios(os_name: &str) -> String {
    if !os_name.contains(super::LINUX) {
        return String::new();
    }
    let vendor = crate::util::read_file_trim("/sys/devices/virtual/dmi/id/bios_vendor");
    if vendor.is_empty() {
        return String::new();
    }
    let mut bios = vendor;
    let rel = crate::util::read_file_trim("/sys/devices/virtual/dmi/id/bios_release");
    if !rel.is_empty() {
        bios.push(' ');
        bios.push_str(&rel);
    }
    let date = crate::util::read_file_trim("/sys/devices/virtual/dmi/id/bios_date");
    if !date.is_empty() {
        bios.push_str(" (");
        bios.push_str(&date);
        bios.push(')');
    }
    bios
}
