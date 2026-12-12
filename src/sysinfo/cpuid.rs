//! CPUID hypervisor vendor reader.

/// Reads the hypervisor bit and the CPUID vendor string.
/// An empty result means the CPU did not advertise a hypervisor.
pub(crate) fn hypervisor() -> String {
    hypervisor_impl()
}

#[cfg(target_arch = "x86_64")]
fn hypervisor_impl() -> String {
    let (_a, _b, c, _d) = cpuid_regs(1, 0);
    if c & (1 << 31) == 0 {
        return String::new();
    }
    let (_a, b, c2, d) = cpuid_regs(0x4000_0000, 0);
    crate::hw::hypervisor_name(&decode_vendor(b, c2, d))
}

#[cfg(not(target_arch = "x86_64"))]
fn hypervisor_impl() -> String {
    String::new()
}

#[cfg(target_arch = "x86_64")]
fn cpuid_regs(eax: u32, ecx: u32) -> (u32, u32, u32, u32) {
    let r = std::arch::x86_64::__cpuid_count(eax, ecx);
    (r.eax, r.ebx, r.ecx, r.edx)
}

#[cfg(target_arch = "x86_64")]
fn decode_vendor(b: u32, c: u32, d: u32) -> String {
    let mut buf = [0u8; 12];
    buf[0..4].copy_from_slice(&b.to_le_bytes());
    buf[4..8].copy_from_slice(&c.to_le_bytes());
    buf[8..12].copy_from_slice(&d.to_le_bytes());
    String::from_utf8_lossy(&buf).into_owned()
}
