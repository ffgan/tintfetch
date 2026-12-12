use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader};

pub(crate) fn gpu(os_name: &str, show_brand: &str, gpu_type: &str) -> String {
    let mut gpu = match os_name {
        super::LINUX => linux_gpu(),
        super::MACOS | super::MACOSX | super::DARWIN => mac_gpu(),
        super::IPHONE => String::new(),
        super::WINDOWS => windows_gpu(),
        super::FREEBSD
        | super::DRAGONFLY
        | "MidnightBSD"
        | "HardenedBSD"
        | "GhostBSD"
        | "NomadBSD" => freebsd_gpu(),
        _ => parse_glx(),
    };
    if show_brand == crate::util::OFF {
        gpu = gpu
            .replace("AMD", "")
            .replace("NVIDIA", "")
            .replace("Intel", "");
        gpu = gpu.trim().to_string();
    }
    filter_gpu_type(&gpu, gpu_type)
}

pub(crate) fn gpu_driver() -> String {
    let mut links = Vec::new();
    for path in super::sorted_glob("/sys/class/drm/card*/device/driver") {
        let Some(card) = path.ancestors().nth(2).and_then(|p| p.file_name()) else {
            continue;
        };
        let card = card.to_string_lossy();
        let Some(rest) = card.strip_prefix("card") else {
            continue;
        };
        if rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() {
            links.push(path);
        }
    }
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for link in links {
        let Some(name) = super::link_base(&link.to_string_lossy()) else {
            continue;
        };
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        names.push(name);
    }
    names.join(", ")
}

fn filter_gpu_type(gpu: &str, kind: &str) -> String {
    if gpu.is_empty() || kind.is_empty() || kind == "all" {
        return gpu.to_string();
    }
    let mut keep = Vec::new();
    for part in split_gpu_list(gpu) {
        let integrated = part.contains("Intel") || part.to_lowercase().contains("integrated");
        match kind {
            "integrated" if integrated => keep.push(part),
            "dedicated" if !integrated => keep.push(part),
            "integrated" | "dedicated" => {}
            _ => keep.push(part),
        }
    }
    keep.join("\n")
}

fn split_gpu_list(gpu: &str) -> Vec<String> {
    let mut parts = Vec::new();
    for line in gpu.split('\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.contains('[') {
            parts.push(line.to_string());
            continue;
        }
        for part in line.split(", ") {
            let part = part.trim();
            if !part.is_empty() {
                parts.push(part.to_string());
            }
        }
    }
    parts
}

fn linux_gpu() -> String {
    let (name, no_pci) = gpu_from_sysfs();
    if !name.is_empty() {
        return name;
    }
    let drm = gpu_from_drm();
    if !drm.is_empty() {
        return drm;
    }
    if no_pci {
        return String::new();
    }
    let out = crate::util::run_command("lspci", &["-mm"]);
    if out.is_empty() {
        return parse_glx();
    }
    let mut seen = HashSet::new();
    let mut gpus = Vec::new();
    for line in out.split('\n') {
        if !(line.contains("Display") || line.contains("3D") || line.contains("VGA")) {
            continue;
        }
        let matches = quoted_fields(line);
        if matches.len() < 3 {
            continue;
        }
        let vendor = &matches[1];
        let device = if matches.len() >= 4 {
            let last = &matches[matches.len() - 1];
            if last.starts_with("Device ") {
                matches[2].clone()
            } else {
                last.clone()
            }
        } else {
            matches[2].clone()
        };
        let info = format!("{vendor} {device}");
        if seen.insert(info.clone()) {
            gpus.push(info);
        }
    }
    if gpus.is_empty() {
        return parse_glx();
    }
    let mut normalized = Vec::new();
    for gpu in gpus {
        if let Some(name) = normalize_lspci(&gpu) {
            normalized.push(name);
        }
    }
    if normalized.is_empty() {
        return parse_glx();
    }
    normalized.join(", ")
}

fn quoted_fields(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            out.push(line[start..i].to_string());
            if i < bytes.len() {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

fn normalize_lspci(original: &str) -> Option<String> {
    let mut gpu = original.to_string();
    if gpu.contains("Advanced") {
        let brand = if gpu.contains("AMD") && gpu.contains("ATI") {
            "AMD ATI"
        } else if gpu.contains("AMD") {
            "AMD"
        } else if gpu.contains("ATI") {
            "ATI"
        } else {
            ""
        };
        gpu = gpu
            .replace("[AMD/ATI]", "")
            .replace("[AMD]", "")
            .replace("OEM", "")
            .replace("Advanced Micro Devices, Inc.", "");
        if let Some(idx) = gpu.find('[') {
            gpu = gpu[idx + 1..].to_string();
            if let Some(end) = gpu.find(']') {
                gpu = gpu[..end].to_string();
            }
        }
        return Some(format!("{brand} {}", gpu.trim()));
    }
    if gpu.contains("NVIDIA") {
        if let Some(idx) = gpu.find("NVIDIA") {
            gpu = gpu[idx..].to_string();
        }
        if let Some(idx) = gpu.find('[') {
            gpu = gpu[idx + 1..].to_string();
            if let Some(end) = gpu.find(']') {
                gpu = gpu[..end].to_string();
            }
        }
        return Some(format!("NVIDIA {}", gpu.trim()));
    }
    if gpu.contains("Intel") {
        if let Some(idx) = gpu.find("Intel") {
            gpu = gpu[idx..].to_string();
        }
        gpu = gpu
            .replace("(R)", "")
            .replace("Corporation", "")
            .replace("Integrated Graphics Controller", "");
        if let Some(idx) = gpu.find('(') {
            gpu = gpu[..idx].to_string();
        }
        if original.contains("Xeon") {
            gpu = "Intel HD Graphics".into();
        }
        let gpu = gpu.trim().to_string();
        if gpu.is_empty() || gpu == "Intel" {
            return Some("Intel Integrated Graphics".into());
        }
        return Some(gpu);
    }
    if gpu.contains("MCST") && gpu.contains("MGA2") {
        return Some("MCST MGA2".into());
    }
    if gpu.contains("VirtualBox") {
        return Some("VirtualBox Graphics Adapter".into());
    }
    None
}

fn parse_glx() -> String {
    let out = crate::util::run_command("glxinfo", &["-B"]);
    for line in out.split('\n') {
        if line.contains("OpenGL renderer string") {
            return line
                .trim_start_matches("OpenGL renderer string:")
                .trim()
                .to_string();
        }
    }
    String::new()
}

fn mac_gpu() -> String {
    if crate::util::run_command("uname", &["-m"]) == "arm64" {
        let chip = crate::util::run_command("system_profiler", &["SPDisplaysDataType"]);
        let chipset = parse_system_profiler(&chip, "Chipset Model");
        let cores = parse_system_profiler(&chip, "Total Number of Cores");
        if !chipset.is_empty() {
            return format!("{chipset} ({cores} cores)");
        }
    }
    let out = crate::util::run_command("system_profiler", &["SPDisplaysDataType"]);
    parse_system_profiler(&out, "Chipset Model")
}

fn parse_system_profiler(data: &str, key: &str) -> String {
    let mut buf = String::new();
    for line in data.split('\n') {
        if line.contains(key) {
            if let Some((_, val)) = line.split_once(':') {
                buf.push_str(val.trim());
                buf.push_str(", ");
            }
        }
    }
    buf.strip_suffix(", ").unwrap_or(&buf).to_string()
}

fn freebsd_gpu() -> String {
    let out = crate::util::run_command("pciconf", &["-lv"]);
    for line in out.split('\n') {
        if line.contains("device") {
            if let Some((_, val)) = line.split_once('=') {
                return val.trim().to_string();
            }
        }
    }
    String::new()
}

fn windows_gpu() -> String {
    if let Some(items) = windows_registry_gpus() {
        return format_windows_gpu_items(&items);
    }
    let out = crate::util::run_command(
        "reg.exe",
        &[
            "query",
            r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}",
            "/s",
        ],
    );
    format_windows_gpus(&out)
}

fn windows_registry_gpus() -> Option<Vec<WindowsGpu>> {
    const CLASS: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let subs = crate::util::reg_subkeys(crate::util::HKLM, CLASS)?;
    let mut items = Vec::new();
    for sub in subs {
        if !digits_only(&sub) {
            continue;
        }
        let path = format!("{CLASS}\\{sub}");
        let Some(name) = crate::util::reg_string(crate::util::HKLM, &path, "DriverDesc") else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let mut mem =
            crate::util::reg_uint64(crate::util::HKLM, &path, "HardwareInformation.qwMemorySize")
                .unwrap_or(0);
        if mem == 0 {
            mem =
                crate::util::reg_uint64(crate::util::HKLM, &path, "HardwareInformation.MemorySize")
                    .unwrap_or(0);
        }
        items.push(WindowsGpu { name, mem });
    }
    Some(items)
}

fn digits_only(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

fn format_windows_gpus(out: &str) -> String {
    format_windows_gpu_items(&parse_windows_gpus(out))
}

fn format_windows_gpu_items(items: &[WindowsGpu]) -> String {
    let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
    let keep: HashSet<String> = prefer_real_gpus(&names).into_iter().collect();
    let mut lines = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        if !keep.contains(&item.name) || !seen.insert(item.name.clone()) {
            continue;
        }
        lines.push(format_windows_gpu_line(&item.name, item.mem));
    }
    lines.join("\n")
}

struct WindowsGpu {
    name: String,
    mem: u64,
}

fn parse_windows_gpus(out: &str) -> Vec<WindowsGpu> {
    let mut items = Vec::new();
    let mut cur: Option<WindowsGpu> = None;
    let mut pending = 0u64;
    for line in out.split('\n') {
        if line.trim_start().starts_with("HKEY_") {
            flush_gpu(&mut cur, &mut items);
            pending = 0;
            continue;
        }
        let name = section_value(line, "DriverDesc");
        if !name.is_empty() {
            flush_gpu(&mut cur, &mut items);
            cur = Some(WindowsGpu { name, mem: pending });
            pending = 0;
            continue;
        }
        let mut mem = reg_uint64_text(&section_value(line, "HardwareInformation.qwMemorySize"));
        if mem == 0 {
            mem = reg_uint64_text(&section_value(line, "HardwareInformation.MemorySize"));
        }
        if mem == 0 {
            continue;
        }
        if let Some(item) = cur.as_mut() {
            if item.mem == 0 {
                item.mem = mem;
            }
        } else {
            pending = mem;
        }
    }
    flush_gpu(&mut cur, &mut items);
    items
}

fn flush_gpu(cur: &mut Option<WindowsGpu>, items: &mut Vec<WindowsGpu>) {
    if let Some(item) = cur.take() {
        if !item.name.is_empty() {
            items.push(item);
        }
    }
}

fn section_value(section: &str, name: &str) -> String {
    for line in section.split('\n') {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let mut reg = None;
        for (i, field) in fields.iter().enumerate() {
            if field.starts_with("REG_") {
                reg = Some(i);
                break;
            }
        }
        let Some(reg) = reg else {
            continue;
        };
        if reg == 0 || reg + 1 >= fields.len() {
            continue;
        }
        if fields[..reg].join(" ") == name {
            return fields[reg + 1..].join(" ");
        }
    }
    String::new()
}

fn reg_uint64_text(s: &str) -> u64 {
    let s = s.trim();
    if s.is_empty() {
        return 0;
    }
    if s.len() >= 2 && s[..2].eq_ignore_ascii_case("0x") {
        u64::from_str_radix(&s[2..], 16).unwrap_or(0)
    } else {
        s.parse().unwrap_or(0)
    }
}

fn format_windows_gpu_line(name: &str, mem: u64) -> String {
    let kind = windows_gpu_kind(name);
    if kind == "Virtual" {
        return name.to_string();
    }
    let mut line = name.to_string();
    if mem > 0 {
        line.push_str(" (");
        line.push_str(&format_gpu_mem(mem));
        line.push(')');
    }
    if !kind.is_empty() {
        line.push_str(" [");
        line.push_str(kind);
        line.push(']');
    }
    line
}

fn windows_gpu_kind(name: &str) -> &'static str {
    let low = name.to_lowercase();
    if low.contains("virtual")
        || low.contains("mumu")
        || low.contains("basic display")
        || low.contains("remote display")
        || low.contains("indirect")
    {
        "Virtual"
    } else if low.contains("arc") {
        "Discrete"
    } else if low.contains("intel") {
        "Integrated"
    } else if low.contains("nvidia")
        || low.contains("geforce")
        || low.contains("quadro")
        || low.contains("radeon")
        || low.contains("amd")
    {
        "Discrete"
    } else {
        ""
    }
}

fn format_gpu_mem(n: u64) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;
    if n >= GIB {
        format!("{:.2} GiB", n as f64 / GIB as f64)
    } else if n >= MIB {
        format!("{:.2} MiB", n as f64 / MIB as f64)
    } else if n == 0 {
        String::new()
    } else {
        format!("{} KiB", n / 1024)
    }
}

fn prefer_real_gpus(gpus: &[String]) -> Vec<String> {
    let mut real = Vec::new();
    for gpu in gpus {
        let low = gpu.to_lowercase();
        if low.contains("microsoft basic display") || low.contains("microsoft remote display") {
            continue;
        }
        real.push(gpu.clone());
    }
    if !real.is_empty() {
        real
    } else {
        gpus.to_vec()
    }
}

fn gpu_from_sysfs() -> (String, bool) {
    let Some(entries) = super::sorted_names("/sys/bus/pci/devices") else {
        return (String::new(), false);
    };
    let mut found = Vec::new();
    let mut seen_id = HashSet::new();
    for entry in entries {
        let base = format!("/sys/bus/pci/devices/{entry}");
        let class = crate::util::read_to_string(&format!("{base}/class"))
            .trim()
            .to_lowercase();
        if !class.starts_with("0x03") {
            continue;
        }
        let id = PciId {
            vendor: norm_pci(&crate::util::read_to_string(&format!("{base}/vendor"))),
            device: norm_pci(&crate::util::read_to_string(&format!("{base}/device"))),
        };
        if id.vendor.is_empty() || id.device.is_empty() || !seen_id.insert(id.clone()) {
            continue;
        }
        found.push(id);
    }
    if found.is_empty() {
        return (String::new(), true);
    }
    let Some(names) = lookup_pci_names(&found) else {
        let fallback = names_from_vendors(&found);
        if !fallback.is_empty() {
            return (fallback, true);
        }
        return (String::new(), false);
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for id in &found {
        let Some(name) = names.get(id) else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() || !seen.insert(name.to_string()) {
            continue;
        }
        out.push(name.to_string());
    }
    let joined = out.join(", ");
    if !joined.is_empty() {
        return (joined, true);
    }
    let fallback = names_from_vendors(&found);
    if !fallback.is_empty() {
        return (fallback, true);
    }
    (String::new(), false)
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct PciId {
    vendor: String,
    device: String,
}

fn norm_pci(id: &str) -> String {
    let mut id = id.trim().to_lowercase();
    if let Some(rest) = id.strip_prefix("0x") {
        id = rest.to_string();
    }
    if id.len() > 4 {
        id = id[id.len() - 4..].to_string();
    }
    id
}

fn lookup_pci_names(ids: &[PciId]) -> Option<HashMap<PciId, String>> {
    let mut needed: HashMap<String, HashSet<String>> = HashMap::new();
    for id in ids {
        needed
            .entry(id.vendor.clone())
            .or_default()
            .insert(id.device.clone());
    }
    let mut file = None;
    for path in [
        "/usr/share/hwdata/pci.ids",
        "/usr/share/misc/pci.ids",
        "/usr/share/pci.ids",
    ] {
        if let Ok(opened) = std::fs::File::open(path) {
            file = Some(opened);
            break;
        }
    }
    let file = file?;
    let mut names = HashMap::new();
    let reader = BufReader::new(file);
    let mut vendor_id = String::new();
    let mut vendor_name = String::new();
    for line in reader.lines().map_while(Result::ok) {
        if line.is_empty() || line.starts_with('#') || line.starts_with("\t\t") {
            continue;
        }
        if let Some(rest) = line.strip_prefix('\t') {
            if vendor_id.is_empty() || !needed.contains_key(&vendor_id) {
                continue;
            }
            if rest.len() < 4 {
                continue;
            }
            let dev_id = rest[..4].to_lowercase();
            let Some(want) = needed.get(&vendor_id) else {
                continue;
            };
            if !want.contains(&dev_id) {
                continue;
            }
            names.insert(
                PciId {
                    vendor: vendor_id.clone(),
                    device: dev_id,
                },
                format!("{vendor_name} {}", rest[4..].trim()),
            );
            continue;
        }
        if line.len() < 4 {
            continue;
        }
        let id = line[..4].to_lowercase();
        if needed.contains_key(&id) {
            vendor_id = id;
            vendor_name = line[4..].trim().to_string();
        } else {
            vendor_id.clear();
            vendor_name.clear();
        }
    }
    Some(names)
}

fn names_from_vendors(ids: &[PciId]) -> String {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for id in ids {
        let Some(vendor) = known_vendor(&id.vendor) else {
            continue;
        };
        let label = match vendor {
            "Intel" | "AMD" | "NVIDIA" => format!("{vendor} Graphics"),
            "VirtIO" => "VirtIO GPU".into(),
            "QEMU" => "QEMU VGA".into(),
            "VMware" => "VMware SVGA".into(),
            "VirtualBox" => "VirtualBox Graphics Adapter".into(),
            "Hyper-V" => "Hyper-V Video".into(),
            other => other.to_string(),
        };
        let label = format!("{label} ({}:{})", id.vendor, id.device);
        if seen.insert(label.clone()) {
            out.push(label);
        }
    }
    out.join(", ")
}

fn known_vendor(id: &str) -> Option<&'static str> {
    Some(match id {
        "8086" => "Intel",
        "1002" | "1022" => "AMD",
        "10de" => "NVIDIA",
        "1af4" => "VirtIO",
        "1234" => "QEMU",
        "15ad" => "VMware",
        "80ee" => "VirtualBox",
        "1414" => "Hyper-V",
        "1ed5" => "Moore Threads",
        "1ee0" => "Biren",
        "0014" => "Loongson",
        "19e5" => "HiSilicon",
        "1d94" => "Hygon",
        "1d17" => "Zhaoxin",
        "14e4" => "Broadcom",
        "17cb" => "Qualcomm",
        _ => return None,
    })
}

fn gpu_from_drm() -> String {
    let Some(entries) = super::sorted_names("/sys/class/drm") else {
        return String::new();
    };
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for entry in entries {
        if !entry.starts_with("card") || entry.contains('-') {
            continue;
        }
        let link = format!("/sys/class/drm/{entry}/device/driver");
        let Some(driver) = super::link_base(&link) else {
            continue;
        };
        let Some(name) = drm_driver_name(&driver) else {
            continue;
        };
        if seen.insert(name.to_string()) {
            names.push(name.to_string());
        }
    }
    names.join(", ")
}

fn drm_driver_name(driver: &str) -> Option<&'static str> {
    Some(match driver {
        "i915" | "xe" => "Intel Graphics",
        "amdgpu" | "radeon" => "AMD Graphics",
        "nouveau" | "nvidia" => "NVIDIA Graphics",
        "panfrost" | "panthor" | "lima" | "mali" => "Mali",
        "vc4" | "v3d" => "VideoCore",
        "msm" => "Adreno",
        "virtio_gpu" => "VirtIO GPU",
        "vmwgfx" => "VMware SVGA",
        "bochs-drm" => "Bochs",
        "qxl" => "QXL",
        "apple" => "Apple Graphics",
        "loongson" => "Loongson Graphics",
        "etnaviv" => "Vivante",
        "imx-drm" => "i.MX",
        "rockchip" => "Rockchip",
        "meson" => "Amlogic",
        "sun4i-drm" => "Allwinner",
        "ast" => "ASPEED",
        "mgag200" => "Matrox",
        "hibmc" => "HiSilicon",
        "phytium" => "Phytium",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_windows_gpus_cases() {
        let both = "
    DriverDesc    REG_SZ    Microsoft Basic Display Adapter
    DriverDesc    REG_SZ    NVIDIA GeForce RTX 3060
    DriverDesc    REG_SZ    NVIDIA GeForce RTX 3060
";
        assert_eq!(
            format_windows_gpus(both),
            "NVIDIA GeForce RTX 3060 [Discrete]"
        );
        let basic = "
    DriverDesc    REG_SZ    Microsoft Basic Display Adapter
";
        assert_eq!(
            format_windows_gpus(basic),
            "Microsoft Basic Display Adapter"
        );
        let intel = "
HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0000
    DriverDesc    REG_SZ    Intel(R) Graphics
    HardwareInformation.qwMemorySize    REG_QWORD    0x8000000

HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0001
    DriverDesc    REG_SZ    MuMu Virtual Display Adapter
";
        let got = format_windows_gpus(intel);
        let want = "Intel(R) Graphics (128.00 MiB) [Integrated]\nMuMu Virtual Display Adapter";
        assert_eq!(got, want);
    }
}
