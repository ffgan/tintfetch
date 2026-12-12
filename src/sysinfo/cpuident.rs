//! CPU names from /proc/cpuinfo and device-tree text.

use std::collections::HashMap;

use super::arm;
use super::text::strip_ctl;

pub(crate) fn identify_cpu(cpuinfo: &str, device_tree: &str) -> (String, bool) {
    let blocks = parse_cpuinfo(cpuinfo);
    let mut model = String::new();
    let mut vendor = String::new();
    let mut hardware = String::new();
    let mut uarch = String::new();
    let mut isa = String::new();
    let mut order: Vec<(u32, u32)> = Vec::new();
    let mut counts: HashMap<(u32, u32), i32> = HashMap::new();
    let mut saw_part = false;

    for b in &blocks {
        let m = b.get("model name").map(String::as_str).unwrap_or("");
        if !m.is_empty() && (model.is_empty() || generic_cpu_name(&model)) && !generic_cpu_name(m) {
            model = m.to_string();
        } else if model.is_empty() {
            model = m.to_string();
        }
        if vendor.is_empty() {
            vendor = b.get("vendor_id").cloned().unwrap_or_default();
        }
        if hardware.is_empty() {
            hardware = b.get("hardware").cloned().unwrap_or_default();
        }
        if uarch.is_empty() {
            uarch = b.get("uarch").cloned().unwrap_or_default();
        }
        if isa.is_empty() {
            isa = b.get("isa").cloned().unwrap_or_default();
        }
        let impl_s = b.get("cpu implementer").map(String::as_str).unwrap_or("");
        let part_s = b.get("cpu part").map(String::as_str).unwrap_or("");
        if impl_s.is_empty() || part_s.is_empty() {
            continue;
        }
        let (Ok(impl_id), Ok(part)) = (parse_hex_id(impl_s), parse_hex_id(part_s)) else {
            continue;
        };
        saw_part = true;
        let key = (impl_id, part);
        if !counts.contains_key(&key) {
            order.push(key);
        }
        *counts.entry(key).or_insert(0) += 1;
    }

    if !model.is_empty() {
        let mapped = apply_family_code(&model);
        if !generic_cpu_name(&mapped) {
            return (apply_vendor_prefix(&vendor, &mapped), false);
        }
    }
    if saw_part {
        let multi = order.len() > 1;
        let mut pieces = Vec::new();
        for key in order {
            let part_name = arm::arm_part_name(key.0, key.1)
                .map(|s| s.to_string())
                .unwrap_or_else(|| unknown_part(key.0, key.1));
            if multi {
                pieces.push(format!("{}x {part_name}", counts[&key]));
            } else {
                pieces.push(part_name);
            }
        }
        return (pieces.join(" + "), multi);
    }
    if !uarch.is_empty() {
        return (riscv_name(&uarch), false);
    }
    let soc = soc_from_text(&format!("{hardware}\n{device_tree}"));
    if !soc.is_empty() {
        return (soc, false);
    }
    if !hardware.is_empty() && !generic_cpu_name(&hardware) {
        return (hardware, false);
    }
    let dt = strip_ctl(device_tree);
    if !dt.is_empty() && !generic_cpu_name(&dt) {
        return (dt, false);
    }
    let v = apply_vendor_prefix(&vendor, "");
    if !v.is_empty() {
        return (v, false);
    }
    if !isa.is_empty() {
        return (format!("RISC-V {isa}"), false);
    }
    (String::new(), false)
}

fn unknown_part(impl_id: u32, part: u32) -> String {
    let v = arm::arm_vendor(impl_id);
    if !v.is_empty() {
        format!("{v} {part:#x}")
    } else {
        format!("Unknown {impl_id:#x}:{part:#x}")
    }
}

pub(crate) fn generic_cpu_name(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() {
        return true;
    }
    let low = s.to_lowercase();
    match low.as_str() {
        "unknown" | "processor" | "arm processor" | "cpu" | "n/a" | "none" | "not specified" => {
            return true
        }
        _ => {}
    }
    if low.starts_with("armv") && low.contains("processor") {
        return true;
    }
    s.parse::<i64>().is_ok()
}

fn parse_cpuinfo(text: &str) -> Vec<HashMap<String, String>> {
    let mut blocks = Vec::new();
    let mut cur: HashMap<String, String> = HashMap::new();
    let flush = |cur: &mut HashMap<String, String>, blocks: &mut Vec<HashMap<String, String>>| {
        if cur.is_empty() {
            return;
        }
        blocks.push(std::mem::take(cur));
    };
    for line in text.split('\n') {
        if line.trim().is_empty() {
            flush(&mut cur, &mut blocks);
            continue;
        }
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_lowercase();
        let val = v.trim().to_string();
        if key == "processor" && !cur.is_empty() {
            flush(&mut cur, &mut blocks);
        }
        cur.insert(key, val);
    }
    flush(&mut cur, &mut blocks);
    blocks
}

fn parse_hex_id(s: &str) -> Result<u32, ()> {
    let s = s.trim().to_lowercase();
    let s = s.strip_prefix("0x").unwrap_or(&s);
    u32::from_str_radix(s, 16).map_err(|_| ())
}

pub(crate) fn apply_family_code(model: &str) -> String {
    let s = model.trim();
    let n = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u32>().ok()
    };
    let Some(n) = n else {
        return model.to_string();
    };
    if let Some(name) = apple_family(n) {
        return name.to_string();
    }
    if let Some(name) = qcom_family(n) {
        return name.to_string();
    }
    model.to_string()
}

fn apply_vendor_prefix(vendor: &str, model: &str) -> String {
    match vendor {
        "HygonGenuine" => {
            if model.is_empty() || generic_cpu_name(model) {
                return "Hygon".into();
            }
            if !model.to_lowercase().contains("hygon") {
                return format!("Hygon {model}");
            }
        }
        "CentaurHauls" | "Shanghai" => {
            if model.is_empty() || generic_cpu_name(model) {
                return "Zhaoxin".into();
            }
            if !model.to_lowercase().contains("zhaoxin") {
                return format!("Zhaoxin {model}");
            }
        }
        _ => {}
    }
    model.to_string()
}

fn apple_family(n: u32) -> Option<&'static str> {
    Some(match n {
        8103 => "Apple M1",
        6000 => "Apple M1 Pro",
        6001 => "Apple M1 Max",
        6002 => "Apple M1 Ultra",
        8112 => "Apple M2",
        6020 => "Apple M2 Pro",
        6021 => "Apple M2 Max",
        6022 => "Apple M2 Ultra",
        8122 => "Apple M3",
        6030 => "Apple M3 Pro",
        6031 => "Apple M3 Max",
        6034 => "Apple M3 Max",
        8132 => "Apple M4",
        6040 => "Apple M4 Pro",
        6041 => "Apple M4 Max",
        8140 => "Apple A18 Pro",
        8142 => "Apple M5",
        6050 => "Apple M5 Pro / Max",
        _ => return None,
    })
}

fn qcom_family(n: u32) -> Option<&'static str> {
    Some(match n {
        7180 => "Qualcomm Snapdragon 7c",
        7280 => "Qualcomm Snapdragon 7c+ Gen 3",
        8180 => "Qualcomm Snapdragon 8cx Gen 2 5G",
        8280 => "Qualcomm Snapdragon 8cx Gen 3",
        _ => return None,
    })
}

fn riscv_name(uarch: &str) -> String {
    let mut u = uarch.trim().to_lowercase();
    if let Some(stripped) = u.strip_suffix("-mc") {
        u = stripped.to_string();
    }
    if let Some(name) = riscv_uarch(&u) {
        return name.to_string();
    }
    if let Some((vendor, core)) = u.split_once(',') {
        return format!("{} {}", title_word(vendor), core.to_uppercase());
    }
    uarch.trim().to_string()
}

fn riscv_uarch(u: &str) -> Option<&'static str> {
    Some(match u {
        "sifive,u74" => "SiFive U74",
        "sifive,u54" => "SiFive U54",
        "sifive,u54-mc" => "SiFive U54",
        "sifive,e31" => "SiFive E31",
        "sifive,e51" => "SiFive E51",
        "thead,c910" => "T-Head C910",
        "thead,c906" => "T-Head C906",
        "xiangshan,nanhu" => "XiangShan Nanhu",
        "xiangshan,kunminghu" => "XiangShan Kunminghu",
        "spacemit,x60" => "SpacemiT X60",
        "sophgo,sg2042" => "Sophgo SG2042",
        "starfive,jh7110" => "StarFive JH7110",
        "andes,ax45" => "Andes AX45",
        _ => return None,
    })
}

fn title_word(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn soc_from_text(s: &str) -> String {
    let low = strip_ctl(s).to_lowercase();
    if low.contains("raspberry pi 5") || low.contains("bcm2712") {
        "Raspberry Pi 5".into()
    } else if low.contains("raspberry pi 4") || low.contains("bcm2711") {
        "Raspberry Pi 4".into()
    } else if low.contains("raspberry pi 3") || low.contains("bcm2837") {
        "Raspberry Pi 3".into()
    } else if low.contains("raspberry pi zero 2") {
        "Raspberry Pi Zero 2".into()
    } else if low.contains("raspberry pi zero") {
        "Raspberry Pi Zero".into()
    } else if low.contains("rk3588") {
        "Rockchip RK3588".into()
    } else if low.contains("rk3399") {
        "Rockchip RK3399".into()
    } else if low.contains("rk3568") {
        "Rockchip RK3568".into()
    } else if low.contains("rk3566") {
        "Rockchip RK3566".into()
    } else if low.contains("rk3328") {
        "Rockchip RK3328".into()
    } else if low.contains("rk3288") {
        "Rockchip RK3288".into()
    } else if low.contains("th1520") {
        "T-Head TH1520".into()
    } else if low.contains("sg2042") {
        "Sophgo SG2042".into()
    } else if low.contains("jh7110") {
        "StarFive JH7110".into()
    } else if low.contains("jh7100") {
        "StarFive JH7100".into()
    } else if low.contains("spacemit") {
        if low.contains("k1") {
            "SpacemiT K1".into()
        } else {
            "SpacemiT".into()
        }
    } else if low.contains("kunpeng") {
        "HiSilicon Kunpeng".into()
    } else if low.contains("kirin") {
        "HiSilicon Kirin".into()
    } else if low.contains("phytium")
        || low.contains("ft-2000")
        || low.contains("ft2000")
        || low.contains("d2000")
    {
        if low.contains("d2000") {
            "Phytium D2000".into()
        } else if low.contains("ft-2000") || low.contains("ft2000") {
            "Phytium FT-2000".into()
        } else {
            "Phytium".into()
        }
    } else if low.contains("s912") {
        "Amlogic S912".into()
    } else if low.contains("s905") {
        "Amlogic S905".into()
    } else if low.contains("amlogic") {
        "Amlogic".into()
    } else if low.contains("allwinner") || low.contains("sun50i") || low.contains("sun8i") {
        "Allwinner".into()
    } else {
        String::new()
    }
}
