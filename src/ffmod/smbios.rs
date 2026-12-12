//! SMBIOS type 2, type 3, and type 17 readers.

use super::format::format_bytes;

pub(crate) struct SmbiosIds {
    pub(crate) board_vendor: String,
    pub(crate) board_name: String,
    pub(crate) board_version: String,
    pub(crate) chassis_vendor: String,
    pub(crate) chassis_type: i32,
    pub(crate) chassis_known: bool,
}

impl SmbiosIds {
    pub(crate) fn board(&self) -> String {
        super::sysfs::join_id(&self.board_vendor, &self.board_name, &self.board_version)
    }

    pub(crate) fn chassis(&self) -> String {
        let kind = if self.chassis_known {
            chassis_type(self.chassis_type)
        } else {
            String::new()
        };
        super::sysfs::join_id(&kind, &self.chassis_vendor, "")
    }
}

pub(crate) fn parse_smbios_ids(table: &[u8]) -> SmbiosIds {
    let mut id = SmbiosIds {
        board_vendor: String::new(),
        board_name: String::new(),
        board_version: String::new(),
        chassis_vendor: String::new(),
        chassis_type: 0,
        chassis_known: false,
    };
    walk_smbios(table, |typ, body, raw| match typ {
        2 => {
            if !id.board_name.is_empty() || body.len() < 0x08 {
                return;
            }
            id.board_vendor = smbios_string(raw, body[0x04]);
            id.board_name = smbios_string(raw, body[0x05]);
            id.board_version = smbios_string(raw, body[0x06]);
        }
        3 => {
            if id.chassis_known || body.len() < 0x06 {
                return;
            }
            if body.len() > 0x04 {
                id.chassis_vendor = smbios_string(raw, body[0x04]);
            }
            id.chassis_type = body[0x05] as i32;
            id.chassis_known = true;
        }
        _ => {}
    });
    id
}

pub(crate) fn parse_memory_devices(table: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    walk_smbios(table, |typ, body, raw| {
        if typ != 17 {
            return;
        }
        if let Some(line) = format_memory_device(body, raw) {
            out.push(line);
        }
    });
    out
}

fn walk_smbios(mut table: &[u8], mut visit: impl FnMut(u8, &[u8], &[u8])) {
    while table.len() >= 4 {
        let typ = table[0];
        let length = table[1] as usize;
        if length < 4 || length > table.len() {
            break;
        }
        let body = &table[..length];
        let rest = &table[length..];
        let mut end = 0;
        while end + 1 < rest.len() {
            if rest[end] == 0 && rest[end + 1] == 0 {
                end += 2;
                break;
            }
            end += 1;
        }
        let strings_raw = &rest[..end];
        table = &rest[end..];
        visit(typ, body, strings_raw);
    }
}

fn format_memory_device(body: &[u8], raw_strings: &[u8]) -> Option<String> {
    if body.len() < 0x0E {
        return None;
    }
    let size = u16::from_le_bytes([body[0x0C], body[0x0D]]);
    if size == 0 {
        return None;
    }
    let bytes = if size == 0x7FFF && body.len() >= 0x20 {
        u32::from_le_bytes([body[0x1C], body[0x1D], body[0x1E], body[0x1F]]) as u64 * 1024 * 1024
    } else if size & 0x8000 != 0 {
        u64::from(size & !0x8000) * 1024
    } else {
        u64::from(size) * 1024 * 1024
    };
    if bytes == 0 {
        return None;
    }
    let kind = if body.len() > 0x12 {
        memory_type_name(body[0x12])
    } else {
        String::new()
    };
    let mut speed = 0i32;
    if body.len() >= 0x17 {
        speed = u16::from_le_bytes([body[0x15], body[0x16]]) as i32;
    }
    if speed == 0 && body.len() >= 0x22 {
        speed = u16::from_le_bytes([body[0x20], body[0x21]]) as i32;
    }
    let locator = smbios_string(raw_strings, byte_at(body, 0x10));
    let vendor = smbios_string(raw_strings, byte_at(body, 0x17));
    let form = if body.len() > 0x0E {
        form_factor_name(body[0x0E])
    } else {
        String::new()
    };
    let mut parts = vec![format_bytes(bytes)];
    let mut desc = kind;
    if speed > 0 {
        if !desc.is_empty() {
            desc = format!("{desc}-{speed}");
        } else {
            desc = format!("{speed} MT/s");
        }
    }
    if !desc.is_empty() {
        parts.push(desc);
    }
    if !form.is_empty() && locator.is_empty() {
        parts.push(form);
    }
    if !locator.is_empty() {
        parts.push(locator);
    }
    if !vendor.is_empty() && !vendor.eq_ignore_ascii_case("unknown") {
        parts.push(format!("({vendor})"));
    }
    Some(parts.join(" "))
}

fn byte_at(body: &[u8], off: usize) -> u8 {
    if off >= body.len() {
        0
    } else {
        body[off]
    }
}

fn smbios_string(raw: &[u8], index: u8) -> String {
    if index == 0 {
        return String::new();
    }
    let text = String::from_utf8_lossy(raw);
    let parts: Vec<&str> = text.split('\0').collect();
    if index as usize > parts.len() {
        return String::new();
    }
    parts[index as usize - 1].trim().to_string()
}

fn memory_type_name(n: u8) -> String {
    match n {
        0x01 => "Other",
        0x02 => "Unknown",
        0x03 => "DRAM",
        0x07 => "RAM",
        0x0F => "SDRAM",
        0x12 => "DDR",
        0x13 => "DDR2",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => return String::new(),
    }
    .to_string()
}

fn form_factor_name(n: u8) -> String {
    match n {
        0x03 => "SIMM",
        0x09 => "DIMM",
        0x0D => "SODIMM",
        0x0F => "FB-DIMM",
        _ => return String::new(),
    }
    .to_string()
}

pub(crate) fn chassis_type(n: i32) -> String {
    match n & 0x7f {
        0x01 => "Other",
        0x02 => "Unknown",
        0x03 => "Desktop",
        0x04 => "Low Profile Desktop",
        0x05 => "Pizza Box",
        0x06 => "Mini Tower",
        0x07 => "Tower",
        0x08 => "Portable",
        0x09 => "Laptop",
        0x0A => "Notebook",
        0x0B => "Hand Held",
        0x0C => "Docking Station",
        0x0D => "All in One",
        0x0E => "Sub Notebook",
        0x0F => "Space-saving",
        0x10 => "Lunch Box",
        0x11 => "Main Server Chassis",
        0x12 => "Expansion Chassis",
        0x13 => "SubChassis",
        0x14 => "Bus Expansion Chassis",
        0x15 => "Peripheral Chassis",
        0x16 => "RAID Chassis",
        0x17 => "Rack Mount Chassis",
        0x18 => "Sealed-case PC",
        0x19 => "Multi-system chassis",
        0x1A => "Compact PCI",
        0x1B => "Advanced TCA",
        0x1C => "Blade",
        0x1D => "Blade Enclosure",
        0x1E => "Tablet",
        0x1F => "Convertible",
        0x20 => "Detachable",
        0x21 => "IoT Gateway",
        0x22 => "Embedded PC",
        0x23 => "Mini PC",
        0x24 => "Stick PC",
        _ => "",
    }
    .to_string()
}
