//! Kernel name classification.

use crate::util::command_output;

pub(crate) const LINUX: &str = "Linux";
pub(crate) const MAC_OS_X: &str = "Mac OS X";
pub(crate) const MACOS: &str = "macOS";
pub(crate) const IPHONE: &str = "iPhone OS";
pub(crate) const WINDOWS: &str = "Windows";
pub(crate) const INTERIX: &str = "Interix";
pub(crate) const HAIKU: &str = "Haiku";
pub(crate) const FREEBSD: &str = "FreeBSD";
pub(crate) const DRAGONFLY: &str = "DragonFly";
pub(crate) const DARWIN: &str = "Darwin";
pub(crate) const SUNOS: &str = "SunOS";
pub(crate) const ILLUMOS: &str = "illumos";
pub(crate) const SOLARIS: &str = "Solaris";
pub(crate) const MINIX: &str = "MINIX";
pub(crate) const AIX: &str = "AIX";
pub(crate) const IRIX: &str = "IRIX";
pub(crate) const FREEMINT: &str = "FreeMiNT";
pub(crate) const IRONCLAD: &str = "Ironclad";
pub(crate) const DIGITAL_UNIX: &str = "digitalUNIX";
pub(crate) const BITRIG: &str = "Bitrig";
pub(crate) const BSD: &str = "BSD";
pub(crate) const RAVYNOS: &str = "ravynOS";
pub(crate) const NETBSD: &str = "NetBSD";
pub(crate) const OPENBSD: &str = "OpenBSD";

pub(crate) fn os_name(kernel_name: &str, _darwin_name: &str) -> String {
    let (name, known) = classify_kernel(kernel_name);
    if name == SUNOS {
        return refine_sunos();
    }
    if !known {
        eprintln!("tintfetch: unknown OS {kernel_name:?}, showing the kernel name");
    }
    name
}

pub(crate) fn classify_kernel(kernel_name: &str) -> (String, bool) {
    let raw = kernel_name.trim();
    let key = raw.to_lowercase();
    let named = match key.as_str() {
        "darwin" | "xnu" => Some(DARWIN),
        "sunos" => Some(SUNOS),
        "haiku" => Some(HAIKU),
        "minix" | "minix3" => Some(MINIX),
        "aix" => Some(AIX),
        "irix" | "irix64" => Some(IRIX),
        "freemint" | "mint" | "tos" => Some(FREEMINT),
        "interix" => Some(INTERIX),
        "ironclad" => Some(IRONCLAD),
        "osf1" | "tru64" | "digitalunix" | "digital unix" => Some(DIGITAL_UNIX),
        "linux" | "harmonyos" | "openharmony" => Some(LINUX),
        "fiwix" => Some("Fiwix"),
        "ravynos" => Some(RAVYNOS),
        "dragonfly" | "dragonflybsd" => Some(DRAGONFLY),
        "freebsd" | "kfreebsd" | "gnukfreebsd" => Some(FREEBSD),
        "openbsd" => Some(OPENBSD),
        "netbsd" => Some(NETBSD),
        "bitrig" => Some(BITRIG),
        "bsd" => Some(BSD),
        _ => None,
    };
    if let Some(name) = named {
        return (name.to_string(), true);
    }
    if key.contains("kfreebsd") {
        return (FREEBSD.to_string(), true);
    }
    if key.starts_with("gnu") {
        return (LINUX.to_string(), true);
    }
    if key.ends_with("bsd") {
        return (raw.to_string(), true);
    }
    let upper = raw.to_uppercase();
    if upper.starts_with("CYGWIN")
        || upper.starts_with("MSYS")
        || upper.starts_with("MINGW")
        || key == "windows_nt"
        || key == "windows"
    {
        return (WINDOWS.to_string(), true);
    }
    if let Some(canon) = other_os(&key) {
        return (canon.to_string(), true);
    }
    (raw.to_string(), false)
}

pub(crate) fn is_bsd_family(os_name: &str) -> bool {
    match os_name.to_lowercase().as_str() {
        "freebsd" | "openbsd" | "netbsd" | "dragonfly" | "bitrig" | "bsd" | "midnightbsd"
        | "hardenedbsd" | "ghostbsd" | "nomadbsd" => true,
        other => other.ends_with("bsd"),
    }
}

fn other_os(key: &str) -> Option<&'static str> {
    Some(match key {
        "hp-ux" | "hpux" => "HP-UX",
        "qnx" | "qnxnto" | "neutrino" => "QNX",
        "os/2" | "os2" => "OS/2",
        "ecomstation" => "eComStation",
        "arcaos" => "ArcaOS",
        "reactos" => "ReactOS",
        "morphos" => "MorphOS",
        "aros" => "AROS",
        "amigaos" => "AmigaOS",
        "syllable" => "Syllable",
        "serenity" | "serenityos" => "Serenity",
        "redox" => "Redox",
        "fuchsia" | "zircon" => "Fuchsia",
        "sco_sv" | "openserver" => "SCO_SV",
        "unixware" | "openunix" => "UnixWare",
        "nonstop" => "NonStop",
        "plan9" | "9front" => "Plan 9",
        "sortix" => "Sortix",
        "helenos" => "HelenOS",
        "managarm" => "managarm",
        "toaru" | "misaka" => "ToaruOS",
        "genode" => "Genode",
        "sel4" => "seL4",
        "nuttx" => "NuttX",
        "zephyr" => "Zephyr",
        "vxworks" => "VxWorks",
        "integrity" => "INTEGRITY",
        "lynxos" => "LynxOS",
        "pikeos" => "PikeOS",
        "rtems" => "RTEMS",
        "contiki" => "Contiki",
        "riot" => "RIOT",
        "freedos" => "FreeDOS",
        "kolibrios" => "KolibriOS",
        "menuetos" => "MenuetOS",
        "templeos" => "TempleOS",
        "risc os" | "riscos" => "RISC OS",
        "beos" => "BeOS",
        "zeta" => "Zeta",
        "skyos" => "SkyOS",
        "visopsys" => "Visopsys",
        "inferno" => "Inferno",
        "atheos" => "AtheOS",
        "symbian" => "Symbian",
        "palmos" => "PalmOS",
        _ => return None,
    })
}

fn refine_sunos() -> String {
    let Ok(out) = command_output("uname", &["-o"]) else {
        return SOLARIS.to_string();
    };
    let low = String::from_utf8_lossy(&out).trim().to_lowercase();
    if low.is_empty() || low == "sunos" || low.contains("solaris") {
        return SOLARIS.to_string();
    }
    if low.contains("illumos")
        || low.contains("smartos")
        || low.contains("omnios")
        || low.contains("tribblix")
        || low.contains("openindiana")
        || low.contains("dilos")
        || low.contains("napp-it")
        || low.contains("xstreamos")
    {
        return ILLUMOS.to_string();
    }
    SOLARIS.to_string()
}
