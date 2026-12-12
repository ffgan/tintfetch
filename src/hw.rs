//! CPUID hypervisor vendor labels.

pub fn hypervisor_name(raw: &str) -> String {
    let s = raw.trim_end_matches(['\0', ' ']);
    if s == "KVMKVMKVM" || s.starts_with("KVMKVM") {
        "KVM".into()
    } else if s == "Microsoft Hv" {
        "Microsoft Hyper-V".into()
    } else if s.starts_with("VMware") {
        "VMware".into()
    } else if s.starts_with("XenVMM") {
        "Xen".into()
    } else if s.starts_with("TCGTCG") {
        "QEMU TCG".into()
    } else if s.starts_with("bhyve") {
        "bhyve".into()
    } else if s.starts_with("ACRN") {
        "ACRN".into()
    } else if s.starts_with("prl hyperv") {
        "Parallels".into()
    } else if s.is_empty() {
        "Virtual Machine".into()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(hypervisor_name("KVMKVMKVM\0\0"), "KVM");
        assert_eq!(hypervisor_name("Microsoft Hv"), "Microsoft Hyper-V");
        assert_eq!(hypervisor_name("VMwareVMware"), "VMware");
        assert_eq!(hypervisor_name(""), "Virtual Machine");
        assert_eq!(hypervisor_name("OtherVendor"), "OtherVendor");
    }
}
