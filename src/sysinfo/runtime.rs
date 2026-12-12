//! Host model selection and layered runtime tags.

use super::text::{clean_model_name, strip_ctl};
use crate::util::{self, path_exists};

pub(crate) struct HostInput {
    pub android_brand: String,
    pub android_model: String,
    pub device_tree: String,
    pub dmi_vendor: String,
    pub dmi_product: String,
    pub dmi_version: String,
    pub dmi_board_vendor: String,
    pub dmi_board_name: String,
    pub sysinfo_model: String,
    pub kernel: String,
    pub hypervisor: String,
    pub wsl: bool,
}

pub(crate) fn pick_host(input: &HostInput) -> String {
    let brand = meaningful(&input.android_brand);
    let model = meaningful(&input.android_model);
    if !brand.is_empty() || !model.is_empty() {
        return format!("{brand} {model}").trim().to_string();
    }
    let dt = meaningful(&strip_ctl(&input.device_tree));
    if !dt.is_empty() {
        return dt;
    }
    let vendor = meaningful(&input.dmi_vendor);
    let product = meaningful(&input.dmi_product);
    let version = meaningful(&input.dmi_version);
    if !vendor.is_empty() || !product.is_empty() {
        let mut model = format!("{vendor} {product}").trim().to_string();
        if !version.is_empty() && !model.contains(&version) {
            model = format!("{model} {version}").trim().to_string();
        }
        return finish_host(&model);
    }
    let bv = meaningful(&input.dmi_board_vendor);
    let bn = meaningful(&input.dmi_board_name);
    if !bv.is_empty() || !bn.is_empty() {
        return finish_host(&format!("{bv} {bn}").trim().to_string());
    }
    let sysinfo = meaningful(&input.sysinfo_model);
    if !sysinfo.is_empty() {
        return finish_host(&sysinfo);
    }
    if input.wsl || wsl_from_kernel(&input.kernel) {
        return "Windows Subsystem for Linux".into();
    }
    let h = input.hypervisor.trim();
    if !h.is_empty() {
        return h.to_string();
    }
    String::new()
}

fn finish_host(model: &str) -> String {
    let model = clean_model_name(model);
    if model.starts_with("Standard PC") {
        format!("KVM/QEMU ({model})")
    } else if model.starts_with("OpenBSD") {
        format!("vmm ({model})")
    } else {
        model.trim().to_string()
    }
}

fn meaningful(s: &str) -> String {
    let s = strip_ctl(s);
    let s = clean_model_name(&s);
    if s.is_empty() {
        return String::new();
    }
    match s.to_lowercase().as_str() {
        "none"
        | "n/a"
        | "na"
        | "unknown"
        | "not available"
        | "not specified"
        | "to be filled by o.e.m."
        | "default string"
        | "system product name"
        | "system manufacturer"
        | "chassis"
        | "empty"
        | "invalid"
        | "oem" => {
            return String::new();
        }
        _ => {}
    }
    if s.trim_matches(|c| c == '0' || c == ' ').is_empty() {
        return String::new();
    }
    s
}

fn wsl_from_kernel(kernel: &str) -> bool {
    kernel.to_lowercase().contains("microsoft")
}

pub(crate) struct RuntimeSig<'a> {
    pub id: &'a str,
    pub id_like: &'a str,
    pub name: &'a str,
    pub kernel: &'a str,
    pub env: &'a [(&'a str, &'a str)],
    pub exists: Option<&'a dyn Fn(&str) -> bool>,
    pub read: Option<&'a dyn Fn(&str) -> String>,
}

pub(crate) fn runtime_tags(sig: &RuntimeSig<'_>) -> Vec<String> {
    let exists = |p: &str| sig.exists.map(|f| f(p)).unwrap_or(false);
    let read = |p: &str| sig.read.map(|f| f(p)).unwrap_or_default();
    let env = |k: &str| {
        sig.env
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| *v)
            .unwrap_or("")
    };
    let id = sig.id.to_lowercase();
    let name = format!("{} {} {}", sig.name, sig.id, sig.id_like).to_lowercase();
    let mut tags = Vec::new();
    let mut add = |tag: &str, on: bool| {
        if on {
            tags.push(tag.to_string());
        }
    };
    let termux = !env("TERMUX_VERSION").is_empty()
        || env("PREFIX").contains("com.termux")
        || exists("/data/data/com.termux/files/usr");
    let android = !env("ANDROID_ROOT").is_empty()
        || !env("ANDROID_DATA").is_empty()
        || exists("/system/build.prop");
    add("Termux", termux);
    add("Android", android && !termux);
    let kernel = sig.kernel.to_lowercase();
    let wsl2 = kernel.contains("wsl2") || kernel.contains("microsoft-standard");
    let wsl = wsl2 || kernel.contains("microsoft");
    add("WSL2", wsl2);
    add("WSL1", wsl && !wsl2);
    add("Docker", exists("/.dockerenv"));
    add("Podman", exists("/run/.containerenv"));
    add(
        "Kubernetes",
        exists("/var/run/secrets/kubernetes.io")
            || exists("/var/run/secrets/kubernetes.io/serviceaccount"),
    );
    let lsb = read("/etc/lsb-release").to_lowercase();
    let chrome = lsb.contains("chromeos");
    add("Crostini", exists("/dev/.cros_milestone") && !chrome);
    add("ChromeOS", chrome && !name.contains("chrome"));
    add(
        "OpenWrt",
        (id == "openwrt" || exists("/etc/openwrt_release"))
            && !name.contains("openwrt")
            && !name.contains("wrt"),
    );
    let debianish = id == "debian" || sig.id_like.contains("debian") || name.contains("debian");
    add(
        "Proxmox",
        exists("/etc/pve") && debianish && !name.contains("proxmox"),
    );
    let dt = read("/sys/firmware/devicetree/base/model").to_lowercase();
    let rpi = exists("/etc/rpi-issue") || dt.contains("raspberry");
    add(
        "Raspberry Pi OS",
        rpi && debianish && !name.contains("raspberry") && id != "raspbian" && id != "raspios",
    );
    add(
        "Bedrock",
        exists("/bedrock/etc/bedrock-release") && !name.contains("bedrock"),
    );
    tags
}

pub(crate) fn logo_key(name: &str, id: &str) -> String {
    let key = id.trim().to_lowercase();
    let low_name = name.trim().to_lowercase();
    if let Some(art) = distro_logo_id(&key) {
        return art.to_string();
    }
    let mapped = match key.as_str() {
        "uos" | "uniontech" => Some("Uos"),
        "openkylin" => Some("openKylin"),
        "kylin" => Some("Ubuntu Kylin"),
        "openeuler" | "euleros" => Some("openEuler"),
        "harmonyos" | "openharmony" => Some("HarmonyOS"),
        "hyperos" => Some("Android"),
        "anolis" | "opencloudos" => Some("CentOS"),
        "loongnix" => Some("Debian"),
        "openwrt" => Some("Wrt"),
        "raspbian" | "raspios" | "raspberrypi" => Some("Raspbian"),
        "rocky" => Some("rocky"),
        _ => None,
    };
    if let Some(art) = mapped {
        return art.to_string();
    }
    if low_name.contains("raspberry pi os") {
        "Raspbian".into()
    } else if low_name.contains("rocky linux") {
        "rocky".into()
    } else if low_name.contains("openharmony") || low_name.contains("harmonyos") {
        "HarmonyOS".into()
    } else if low_name.contains("hyperos") {
        "Android".into()
    } else if low_name.contains("openkylin") {
        "openKylin".into()
    } else if low_name.contains("kylin") {
        "Ubuntu Kylin".into()
    } else if low_name.contains("openeuler") {
        "openEuler".into()
    } else if low_name.contains("openwrt") {
        "Wrt".into()
    } else if low_name == "uos" || low_name.starts_with("uos ") {
        "Uos".into()
    } else if low_name.contains("loongnix") {
        "Debian".into()
    } else if low_name.contains("anolis") || low_name.contains("opencloudos") {
        "CentOS".into()
    } else {
        String::new()
    }
}

fn distro_logo_id(key: &str) -> Option<&'static str> {
    Some(match key {
        "amzn" | "amazonlinux" => "Amazon",
        "ol" | "oraclelinux" => "Oracle",
        "ubuntu-mate" | "ubuntumate" => "Ubuntu MATE",
        "ubuntu-budgie" | "ubuntubudgie" => "Ubuntu Budgie",
        "ubuntu-studio" | "ubuntustudio" => "Ubuntu Studio",
        "ubuntu-cinnamon" | "ubuntucinnamon" => "Ubuntu Cinnamon",
        "ubuntu-kylin" | "ubuntukylin" => "Ubuntu Kylin",
        "ubuntu-touch" => "Ubuntu Touch",
        "ubuntu-sway" | "ubuntusway" => "Ubuntu Sway",
        "linuxlite" | "linux-lite" => "Linux Lite",
        "fedora-silverblue" | "silverblue" => "Fedora Silverblue",
        "fedora-kinoite" | "kinoite" => "Fedora Kinoite",
        "fedora-sericea" | "sericea" => "Fedora Sericea",
        "fedora-coreos" => "Fedora CoreOS",
        "clear-linux-os" | "clearlinux" => "Clear Linux OS",
        "cbl-mariner" | "mariner" => "CBL-Mariner",
        "opensuse-slowroll" | "slowroll" => "openSUSE Tumbleweed-Slowroll",
        "sles" | "sled" | "suse" => "SUSE",
        "aosc" | "aosc-os" => "AOSC OS",
        "archlabs" => "ARCHlabs",
        "crystal-linux" => "Crystal Linux",
        "rebornos" => "Reborn OS",
        "ultramarine" => "Ultramarine Linux",
        "sourcemage" => "Source Mage",
        "rhinolinux" | "rhino" => "Rhino Linux",
        "vanillaos" => "Vanilla",
        "parrotos" => "Parrot",
        "sailfishos" => "Sailfish",
        "chromeos" | "chromiumos" => "Chrom",
        "pmos" => "PostMarketOS",
        "mx-linux" => "MX",
        "midnightbsd" | "pfsense" => "FreeBSD",
        "astra" | "astralinux" => "Astra Linux",
        "miraclelinux" => "MIRACLE LINUX",
        "calculate" | "calculate-linux" => "Calculate",
        "lfs" | "linuxfromscratch" => "LinuxFromScratch",
        "instantos" => "instantOS",
        "kde-neon" | "neon" => "KDE",
        "linuxmint" => "Linux Mint",
        "pop" => "Pop!_OS",
        "archlinux" | "archlinuxarm" | "archarm" | "alarm" => "Arch",
        "manjaro-arm" => "Manjaro",
        "sles_sap" | "suse_sap" => "SUSE",
        "opensuse-leap" => "openSUSE Leap",
        "opensuse-tumbleweed" => "openSUSE Tumbleweed",
        "opensuse-microos" | "suse-microos" => "openSUSE",
        "guixsystem" => "Guix",
        "azurelinux" => "CBL-Mariner",
        "immortalwrt" | "librewrt" => "Wrt",
        "pidora" => "Fedora",
        "ghostbsd" => "GhostBSD",
        "hardenedbsd" => "HardenedBSD",
        "nomadbsd" => "NomadBSD",
        "opnsense" => "OPNsense",
        "omnios" => "OmniOS",
        "openindiana" => "OpenIndiana",
        "smartos" => "SmartOS",
        _ => return None,
    })
}

pub(crate) fn annotate_distro(distro: &str, tags: &[String]) -> String {
    if tags.is_empty() {
        return distro.to_string();
    }
    format!("{distro} ({})", tags.join(", "))
}

pub(crate) fn read_small(path: &str) -> String {
    match std::fs::read(path) {
        Ok(b) if b.len() <= 256 * 1024 => String::from_utf8_lossy(&b).into_owned(),
        _ => String::new(),
    }
}

pub(crate) fn linux_host_input() -> HostInput {
    let mut input = HostInput {
        android_brand: String::new(),
        android_model: String::new(),
        device_tree: read_small("/sys/firmware/devicetree/base/model"),
        dmi_vendor: read_small("/sys/devices/virtual/dmi/id/sys_vendor"),
        dmi_product: read_small("/sys/devices/virtual/dmi/id/product_name"),
        dmi_version: read_small("/sys/devices/virtual/dmi/id/product_version"),
        dmi_board_vendor: read_small("/sys/devices/virtual/dmi/id/board_vendor"),
        dmi_board_name: read_small("/sys/devices/virtual/dmi/id/board_name"),
        sysinfo_model: read_small("/tmp/sysinfo/model"),
        kernel: read_small("/proc/version"),
        hypervisor: super::cpuid::hypervisor(),
        wsl: false,
    };
    if path_exists("/system/build.prop") || !util::env("ANDROID_ROOT").is_empty() {
        let (brand, model) = android_product();
        input.android_brand = brand;
        input.android_model = model;
    }
    input
}

fn android_product() -> (String, String) {
    let mut props: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for path in ["/system/build.prop", "/vendor/build.prop"] {
        for line in read_small(path).split('\n') {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            props
                .entry(k.to_string())
                .or_insert_with(|| v.trim().to_string());
        }
    }
    let mut brand = props.get("ro.product.brand").cloned().unwrap_or_default();
    let mut model = props.get("ro.product.model").cloned().unwrap_or_default();
    if brand.is_empty() && model.is_empty() && util::command_exists("getprop") {
        brand = util::run_command("getprop", &["ro.product.brand"]);
        model = util::run_command("getprop", &["ro.product.model"]);
    }
    (brand, model)
}

pub(crate) fn iphone_name(machine: &str) -> String {
    let name = match machine {
        "iPhone14,2" => "iPhone 13 Pro",
        "iPhone14,3" => "iPhone 13 Pro Max",
        "iPhone14,4" => "iPhone 13 mini",
        "iPhone14,5" => "iPhone 13",
        "iPhone14,6" => "iPhone SE (3rd generation)",
        "iPhone14,7" => "iPhone 14",
        "iPhone14,8" => "iPhone 14 Plus",
        "iPhone15,2" => "iPhone 14 Pro",
        "iPhone15,3" => "iPhone 14 Pro Max",
        "iPhone15,4" => "iPhone 15",
        "iPhone15,5" => "iPhone 15 Plus",
        "iPhone16,1" => "iPhone 15 Pro",
        "iPhone16,2" => "iPhone 15 Pro Max",
        "iPhone17,1" => "iPhone 16 Pro",
        "iPhone17,2" => "iPhone 16 Pro Max",
        "iPhone17,3" => "iPhone 16",
        "iPhone17,4" => "iPhone 16 Plus",
        _ => return machine.to_string(),
    };
    name.to_string()
}
