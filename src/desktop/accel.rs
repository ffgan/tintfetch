use std::collections::HashSet;

pub(crate) fn npu() -> String {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |s: &str| {
        let s = s.trim();
        if s.is_empty() || !seen.insert(s.to_string()) {
            return;
        }
        out.push(s.to_string());
    };

    if let Some(entries) = super::sorted_names("/sys/class/accel") {
        for entry in entries {
            let link = format!("/sys/class/accel/{entry}/device/driver");
            if let Some(base) = super::link_base(&link) {
                add(accel_driver_name(&base));
            }
        }
    }
    if glob_exists("/dev/davinci*") {
        add("Huawei Ascend");
    }
    if glob_exists("/dev/cambricon*") || glob_exists("/dev/cambricon_dev*") {
        add("Cambricon");
    }
    if glob_exists("/dev/rknpu*") {
        add("Rockchip NPU");
    }
    if driver_bound("intel_vpu") {
        add("Intel NPU");
    }
    if driver_bound("amdxdna") {
        add("AMD XDNA");
    }
    out.join(", ")
}

fn accel_driver_name(driver: &str) -> &str {
    match driver {
        "intel_vpu" => "Intel NPU",
        "amdxdna" => "AMD XDNA",
        "rknpu" => "Rockchip NPU",
        "davinci" | "devdrv" => "Huawei Ascend",
        "cambricon" | "cambricon_drv" => "Cambricon",
        "" => "",
        other => other,
    }
}

fn glob_exists(pattern: &str) -> bool {
    crate::util::glob_len(pattern) > 0
}

fn driver_bound(name: &str) -> bool {
    if let Some(entries) = super::sorted_names("/sys/bus/pci/devices") {
        for entry in entries {
            let link = format!("/sys/bus/pci/devices/{entry}/driver");
            if super::link_base(&link).as_deref() == Some(name) {
                return true;
            }
        }
    }
    std::fs::metadata(format!("/sys/module/{name}"))
        .map(|m| m.is_dir())
        .unwrap_or(false)
}
