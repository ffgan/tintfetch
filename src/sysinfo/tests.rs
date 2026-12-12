//! Pure unit tests ported from internal/CLI and internal/hw.
//! Live CPUID and live Windows uname probes stay out; those need the machine.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use super::cpu::{format_cpu_info, format_speed, CpuConfig, CpuInfo};
use super::cpuident::{apply_family_code, identify_cpu};
use super::disk::{container_usage, human_bytes, parse_df_posix, parse_show_list};
use super::extra::color_blocks;
use super::os::{self, classify_kernel, is_bsd_family, os_name, DARWIN, FREEBSD, LINUX, WINDOWS};
use super::packages::{
    count_cargo_installs, count_dirs, count_dirs_except, count_dpkg_file, count_manifest_names,
    count_pkg_db, count_prefixed_lines, pip_meta_name, scoop_app_counts,
};
use super::release::{
    format_apple, format_distro, format_macos, macos_codename, solaris_display, Files,
};
use super::runtime::{
    annotate_distro, iphone_name, logo_key, pick_host, runtime_tags, HostInput, RuntimeSig,
};
use super::uname::uname_machine;
use super::windows::{
    core_label_from_buffer, windows_art, windows_distro_name, windows_hardware_model,
    windows_kernel_version, windows_product,
};

fn files(pairs: &[(&str, &str)]) -> Files {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn cpu_cfg(
    show_cores: bool,
    show_speed: bool,
    show_brand: bool,
    speed_short: bool,
) -> CpuConfig<'static> {
    CpuConfig {
        show_cores,
        show_speed,
        show_temp: false,
        show_brand,
        core_type: "logical",
        speed_type: "bios_limit",
        speed_short,
        temp_unit: "C",
    }
}

fn cpu_info(name: &str, cores: i32, speed: i32, os: &str, counts: bool, label: &str) -> CpuInfo {
    CpuInfo {
        name: name.to_string(),
        cores,
        speed,
        temperature: 0.0,
        os: os.to_string(),
        counts_in_name: counts,
        core_label: label.to_string(),
    }
}

fn host() -> HostInput {
    HostInput {
        android_brand: String::new(),
        android_model: String::new(),
        device_tree: String::new(),
        dmi_vendor: String::new(),
        dmi_product: String::new(),
        dmi_version: String::new(),
        dmi_board_vendor: String::new(),
        dmi_board_name: String::new(),
        sysinfo_model: String::new(),
        kernel: String::new(),
        hypervisor: String::new(),
        wsl: false,
    }
}

fn scratch(label: &str) -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("tintfetch-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

static CARGO_ENV: Mutex<()> = Mutex::new(());

fn with_cargo_home(dir: &Path, body: impl FnOnce()) {
    let _guard = CARGO_ENV.lock().unwrap();
    let prev = std::env::var_os("CARGO_HOME");
    unsafe {
        std::env::set_var("CARGO_HOME", dir);
    }
    body();
    unsafe {
        match &prev {
            Some(v) => std::env::set_var("CARGO_HOME", v),
            None => std::env::remove_var("CARGO_HOME"),
        }
    }
}

#[test]
fn format_speed_units() {
    assert_eq!(format_speed(2400, true), "2.4GHz");
    assert_eq!(format_speed(2400, false), "2.400GHz");
    assert_eq!(format_speed(800, false), "800MHz");
}

#[test]
fn format_cpu_info_lines() {
    let xeon = cpu_info("Intel(R) Xeon(R) Processor", 4, 2400, "", false, "");
    assert_eq!(
        format_cpu_info(&xeon, &cpu_cfg(true, true, true, true)),
        "Intel Xeon (4) @ 2.4GHz"
    );
    let win = cpu_info(
        "Intel(R) Core(TM) Ultra 7 270K Plus",
        0,
        3690,
        WINDOWS,
        false,
        "8+16",
    );
    assert_eq!(
        format_cpu_info(&win, &cpu_cfg(true, true, true, true)),
        "Intel(R) Core(TM) Ultra 7 270K Plus (8+16) @ 3.69 GHz"
    );
    let cluster = cpu_info("4x Cortex-A76 + 4x Cortex-A55", 8, 0, "", true, "");
    assert_eq!(
        format_cpu_info(&cluster, &cpu_cfg(true, false, true, false)),
        "4x Cortex-A76 + 4x Cortex-A55"
    );
}

#[test]
fn human_bytes_and_show_list_and_blocks() {
    let n = 7 * 1024 * 1024 * 1024 + 512 * 1024 * 1024;
    assert_eq!(human_bytes(n), "7.5G");
    let mounts = parse_show_list("('/' '/home')");
    assert_eq!(mounts, vec!["/", "/home"]);
    let rows = color_blocks(3, 1, 0, 15);
    assert_eq!(rows.len(), 2);
    assert!(!rows[0].is_empty() && !rows[1].is_empty());
}

#[test]
fn identify_arm_clusters() {
    let cpuinfo = "\
processor : 0\nCPU implementer : 0x41\nCPU part : 0xd0b\nmodel name : ARMv8 Processor rev 1 (v8l)\n\n\
processor : 1\nCPU implementer : 0x41\nCPU part : 0xd0b\n\n\
processor : 2\nCPU implementer : 0x41\nCPU part : 0xd0b\n\n\
processor : 3\nCPU implementer : 0x41\nCPU part : 0xd0b\n\n\
processor : 4\nCPU implementer : 0x41\nCPU part : 0xd05\n\n\
processor : 5\nCPU implementer : 0x41\nCPU part : 0xd05\n\n\
processor : 6\nCPU implementer : 0x41\nCPU part : 0xd05\n\n\
processor : 7\nCPU implementer : 0x41\nCPU part : 0xd05\n";
    let (name, counts) = identify_cpu(cpuinfo, "");
    assert_eq!(name, "4x Cortex-A76 + 4x Cortex-A55");
    assert!(counts);
}

#[test]
fn identify_x86_hygon_zhaoxin() {
    let (name, counts) = identify_cpu(
        "vendor_id : GenuineIntel\nmodel name : Intel(R) Xeon(R) Processor\nflags : hypervisor\n",
        "",
    );
    assert_eq!(name, "Intel(R) Xeon(R) Processor");
    assert!(!counts);
    let (name, _) = identify_cpu("vendor_id : HygonGenuine\n", "");
    assert_eq!(name, "Hygon");
    let (name, _) = identify_cpu("vendor_id : Shanghai\nmodel name : KaiXian KX-U6780A\n", "");
    assert_eq!(name, "Zhaoxin KaiXian KX-U6780A");
}

#[test]
fn identify_riscv_loongson_phytium_tree() {
    let (name, counts) = identify_cpu(
        "processor : 0\nuarch : sifive,u74-mc\nisa : rv64imafdc\n",
        "",
    );
    assert_eq!(name, "SiFive U74");
    assert!(!counts);
    let (name, _) = identify_cpu("Model Name : Loongson-3A5000\n", "");
    assert_eq!(name, "Loongson-3A5000");
    let (name, _) = identify_cpu(
        "processor : 0\nCPU implementer : 0x70\nCPU part : 0x999\nmodel name : ARMv8 Processor rev 0 (v8l)\n",
        "",
    );
    assert_eq!(name, "Phytium 0x999");
    let (name, _) = identify_cpu(
        "processor : 0\nmodel name : ARMv7 Processor rev 4 (v7l)\n",
        "Raspberry Pi 4 Model B\u{0}",
    );
    assert_eq!(name, "Raspberry Pi 4");
    let (name, _) = identify_cpu("Hardware : Rockchip RK3588 EVB\n", "");
    assert_eq!(name, "Rockchip RK3588");
}

#[test]
fn identify_apple_codes() {
    let (name, _) = identify_cpu("model name : 8103\n", "");
    assert_eq!(name, "Apple M1");
    assert_eq!(apply_family_code("6050"), "Apple M5 Pro / Max");
}

#[test]
fn macos_codenames_and_os_names() {
    assert_eq!(macos_codename("15.1"), "macOS Sequoia");
    assert_eq!(macos_codename("26.0"), "macOS Tahoe");
    assert_eq!(macos_codename("14.5"), "macOS Sonoma");
    assert_eq!(macos_codename("16.0"), "macOS");
    assert_eq!(macos_codename("10.16"), "macOS Big Sur");
    assert_eq!(macos_codename("10.16.1"), "macOS Big Sur");
    assert_eq!(macos_codename("10.11.6"), "OS X El Capitan");
    assert_eq!(macos_codename("10.4.11"), "Mac OS X Tiger");
    assert_eq!(macos_codename("10.0.4"), "Mac OS X Cheetah");
    assert_eq!(macos_codename("11.7"), "macOS Big Sur");
    assert_eq!(macos_codename("15.2"), "macOS Sequoia");
    assert_eq!(
        format_macos("10.16", "20A5343j", "off"),
        "macOS Big Sur 10.16 (20A5343j)"
    );
    assert_eq!(
        format_macos("10.4.11", "8S2167", "tiny"),
        "Mac OS X 10.4.11"
    );
    assert_eq!(format_macos("10.11.6", "", "tiny"), "OS X 10.11.6");
    assert_eq!(
        format_macos("12.6.1", "21G217", "on"),
        "macOS Monterey 12.6.1"
    );
    assert_eq!(
        format_macos("12.6.1", "21G217", "tiny"),
        "macOS Monterey 12.6.1"
    );
    assert_eq!(format_macos("10.0.4", "", "off"), "Mac OS X Cheetah 10.0.4");
    let (display, ascii, hide) = format_apple("iPhone OS", "17.4", "21E219", "off");
    assert_eq!(display, "iOS 17.4");
    assert_eq!(ascii, "iOS");
    assert!(hide);
    assert_eq!(os_name("Fuchsia", ""), "Fuchsia");
    assert_eq!(os_name("Darwin", ""), DARWIN);
    assert_eq!(os_name("FreeBSD", ""), FREEBSD);
    assert_eq!(os_name("OpenBSD", ""), "OpenBSD");
    assert_eq!(os_name("HP-UX", ""), "HP-UX");
    assert_eq!(os_name("Windows_NT", ""), WINDOWS);
}

#[test]
fn classify_kernel_families() {
    let cases = [
        ("Linux", LINUX),
        ("GNU", LINUX),
        ("GNU/Linux", LINUX),
        ("GNU/kFreeBSD", FREEBSD),
        ("FreeBSD", FREEBSD),
        ("MidnightBSD", "MidnightBSD"),
        ("DragonFlyBSD", "DragonFly"),
        ("Minix", "MINIX"),
        ("IRIX64", "IRIX"),
        ("HP-UX", "HP-UX"),
        ("SerenityOS", "Serenity"),
        ("Fuchsia", "Fuchsia"),
        ("CYGWIN_NT-10.0", WINDOWS),
        ("SunOS", "SunOS"),
        ("ravynos", "ravynOS"),
        ("HarmonyOS", LINUX),
        ("Fiwix", "Fiwix"),
    ];
    for (input, want) in cases {
        let (got, known) = classify_kernel(input);
        assert!(known, "{input}");
        assert_eq!(got, want, "{input}");
    }
    let (got, known) = classify_kernel("NotAnOS");
    assert!(!known);
    assert_eq!(got, "NotAnOS");
    assert!(is_bsd_family("GhostBSD"));
    assert!(is_bsd_family("DragonFly"));
    assert!(!is_bsd_family(LINUX));
}

#[test]
fn uname_machine_map() {
    let cases = [
        ("amd64", "x86_64"),
        ("386", "i686"),
        ("arm64", "aarch64"),
        ("arm", "armv7l"),
        ("ppc64", "ppc64"),
    ];
    for (arch, want) in cases {
        assert_eq!(uname_machine(arch), want, "{arch}");
    }
}

#[test]
fn uts_string_keeps_high_byte() {
    let mut signed = [0i8; 65];
    let mut unsigned = [0u8; 65];
    for (i, c) in b"Linux".iter().enumerate() {
        signed[i] = *c as i8;
        unsigned[i] = *c;
    }
    signed[5] = 0xE9u8 as i8;
    unsigned[5] = 0xE9;
    let want: String = b"Linux\xE9".iter().copied().map(char::from).collect();
    assert_eq!(super::uname::uts_string_i8(&signed), want);
    assert_eq!(super::uname::uts_string_u8(&unsigned), want);
    assert_eq!(want.chars().nth(5), Some('\u{00E9}'));
}

#[test]
fn parse_df_and_container() {
    let cases = [
        (
            "/dev/vdc         265592036 29023376 236552276      11% /",
            29023376,
            265592036,
            236552276,
            11,
        ),
        (
            "My Disk 1000 200 800 20% /Volumes/My Disk",
            200,
            1000,
            800,
            20,
        ),
        (
            "/dev/disk3s1s1 489620184 11694280 228926040 5% 404862 1144630200 0% /",
            11694280,
            489620184,
            228926040,
            5,
        ),
    ];
    for (line, used, total, avail, percent) in cases {
        let got = parse_df_posix(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(got, (used, total, avail, percent), "{line}");
    }
    assert!(parse_df_posix("not df output").is_err());
    let gib = 1024 * 1024 * 1024;
    assert_eq!(
        container_usage("/", 10 * gib, 466 * gib, 55 * gib, true),
        (411 * gib, 88)
    );
    assert_eq!(
        container_usage("/System/Volumes/Data", 398 * gib, 466 * gib, 55 * gib, true),
        (398 * gib, 85)
    );
    assert_eq!(
        container_usage("/", 10 * gib, 466 * gib, 55 * gib, false),
        (10 * gib, 2)
    );
    assert_eq!(
        container_usage("/", 20 * gib, 100 * gib, 80 * gib, true),
        (20 * gib, 20)
    );
}

#[test]
fn pip_and_package_files() {
    let cases = [
        ("ansible-9.2.0.dist-info", "ansible"),
        ("ansible_core-2.16.3.dist-info", "ansible-core"),
        ("cryptography.egg-info", "cryptography"),
        ("python_apt-2.7.7.egg-info", "python-apt"),
        ("lazr.restfulclient-0.14.6.dist-info", "lazr.restfulclient"),
        ("setuptools", ""),
        ("pip-24.0.dist-info", "pip"),
    ];
    for (input, want) in cases {
        assert_eq!(pip_meta_name(input), want, "{input}");
    }
    let dir = scratch("dpkg");
    let status = dir.join("status");
    std::fs::write(
        &status,
        "Package: a\nStatus: install ok installed\n\nPackage: b\nStatus: deinstall ok config-files\n\nPackage: c\nStatus: not-installed\n\nPackage: d\nStatus: install ok installed\n",
    )
    .unwrap();
    assert_eq!(count_dpkg_file(status.to_str().unwrap()), 2);
    let opkg = dir.join("opkg");
    std::fs::write(
        &opkg,
        "Package: busybox\nVersion: 1\n\nPackage: libc\nVersion: 1\n",
    )
    .unwrap();
    assert_eq!(
        count_prefixed_lines(&[opkg.to_str().unwrap()], "Package:"),
        2
    );
    let manifest = dir.join("manifest.nix");
    std::fs::write(&manifest, "(name \"hello\")\n(name \"coreutils\")\n").unwrap();
    assert_eq!(count_manifest_names(manifest.to_str().unwrap()), 2);
    let pkgs = scratch("dirs");
    std::fs::create_dir(pkgs.join("pkg")).unwrap();
    std::fs::write(pkgs.join("ALPM_DB_VERSION"), "9").unwrap();
    assert_eq!(count_dirs(pkgs.to_str().unwrap()), 1);
    let db = scratch("pkgdb");
    std::fs::create_dir(db.join("curl")).unwrap();
    std::fs::create_dir(db.join("pkg")).unwrap();
    std::fs::write(db.join("local.sqlite"), "not a database").unwrap();
    assert_eq!(count_pkg_db(db.to_str().unwrap()), 2);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&pkgs);
    let _ = std::fs::remove_dir_all(&db);
}

#[test]
fn cargo_and_scoop_counts() {
    let dir = scratch("cargo2");
    with_cargo_home(&dir, || {
        let (n, ok) = count_cargo_installs();
        assert!(!ok, "missing index counted {n}");
        std::fs::write(
            dir.join(".crates2.json"),
            r#"{"installs":{"ripgrep 14.0.0":{"bins":["rg"]},"fd-find 9.0.0":{"bins":["fd"]}}}"#,
        )
        .unwrap();
        let (n, ok) = count_cargo_installs();
        assert!(ok && n == 2, "crates2 {n} {ok}");
    });
    let toml_dir = scratch("cargotoml");
    with_cargo_home(&toml_dir, || {
        std::fs::write(
            toml_dir.join(".crates.toml"),
            "[v1]\n\"ripgrep 14.0.0\" = [\"rg\"]\n",
        )
        .unwrap();
        let (n, ok) = count_cargo_installs();
        assert!(ok && n == 1, "crates.toml {n} {ok}");
    });
    let root = scratch("scoop");
    let home = root.join("home");
    let global = root.join("global");
    for dir in [
        home.join("apps").join("git"),
        home.join("apps").join("scoop"),
        global.join("apps").join("7zip"),
        global.join("apps").join("scoop"),
    ] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let cfg = root.join("config.json");
    let body = format!(
        "{{\"root_path\":\"{}\",\"global_path\":\"{}\"}}",
        home.display().to_string().replace('\\', "/"),
        global.display().to_string().replace('\\', "/")
    );
    std::fs::write(&cfg, body).unwrap();
    let (user, glob) = scoop_app_counts(cfg.to_str().unwrap(), "", "");
    assert_eq!((user, glob), (1, 1));
    let lib = root.join("choco").join("lib");
    std::fs::create_dir_all(lib.join("choco")).unwrap();
    std::fs::create_dir_all(lib.join("git")).unwrap();
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("notes.txt"), "x").unwrap();
    assert_eq!(count_dirs_except(lib.to_str().unwrap(), "choco"), 1);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&toml_dir);
    let _ = std::fs::remove_dir_all(&root);
}

const SAMPLE_CURRENT_VERSION: &str = "
HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion
    ProductName    REG_SZ    Windows 10 Pro
    CurrentBuildNumber    REG_SZ    22631
    CurrentMajorVersionNumber    REG_DWORD    0xa
    CurrentMinorVersionNumber    REG_DWORD    0x0
    UBR    REG_DWORD    0xf28
    CurrentVersion    REG_SZ    6.3
";

#[test]
fn windows_registry_parsers() {
    assert_eq!(
        windows_distro_name(SAMPLE_CURRENT_VERSION, ""),
        "Windows 11 Pro"
    );
    assert_eq!(
        windows_kernel_version(SAMPLE_CURRENT_VERSION),
        "10.0.22631.3880"
    );
    let bios = "
HKEY_LOCAL_MACHINE\\HARDWARE\\DESCRIPTION\\System\\BIOS
    SystemManufacturer    REG_SZ    Dell Inc.
    SystemProductName    REG_SZ    Latitude 5420
";
    assert_eq!(windows_hardware_model(bios), "Dell Inc. Latitude 5420");
    let uninstall = "
HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall

HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Git
    DisplayName    REG_SZ    Git

HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Git

HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VSCode
";
    assert_eq!(super::windows::count_reg_subkeys(uninstall), 2);
    let text = format!("{SAMPLE_CURRENT_VERSION}    DisplayVersion    REG_SZ    25H2\n");
    assert_eq!(windows_distro_name(&text, ""), "Windows 11 Pro (25H2)");
    assert_eq!(
        windows_distro_name(&text, "Windows 11 专业版"),
        "Windows 11 专业版 (25H2)"
    );
    assert_eq!(
        windows_product("Microsoft Windows 10 Pro", "22621"),
        "Windows 11 Pro"
    );
    assert_eq!(
        windows_product("Windows 10 Home", "19045"),
        "Windows 10 Home"
    );
    assert_eq!(windows_product("Windows 10 Pro", "9999"), "Windows 10 Pro");
    let arts = [
        ("Windows 11 Pro", "Windows 11"),
        ("Windows 10 Pro", "Windows 10"),
        ("Windows 8.1", "Windows 10"),
        ("Windows 95", "Windows95"),
        ("Windows XP", "Windows"),
        ("Windows 7", "Windows"),
        ("Windows 2000", "Windows"),
    ];
    for (input, want) in arts {
        assert_eq!(windows_art(input), want, "{input}");
    }
}

#[cfg(target_pointer_width = "64")]
#[test]
fn core_label_two_classes() {
    let mut buf = Vec::new();
    let entry = |buf: &mut Vec<u8>, class: u8| {
        let mut b = vec![0u8; 48];
        b[4..8].copy_from_slice(&48u32.to_le_bytes());
        b[9] = class;
        b[30..32].copy_from_slice(&1u16.to_le_bytes());
        b[32..40].copy_from_slice(&1u64.to_le_bytes());
        buf.extend_from_slice(&b);
    };
    for _ in 0..8 {
        entry(&mut buf, 1);
    }
    for _ in 0..16 {
        entry(&mut buf, 0);
    }
    assert_eq!(core_label_from_buffer(&buf), "8+16");
    assert_eq!(core_label_from_buffer(&buf[..48]), "");
}

#[test]
fn pick_host_and_runtime_tags() {
    let mut h = host();
    h.dmi_product = "To be filled by O.E.M.".into();
    h.hypervisor = "KVM".into();
    assert_eq!(pick_host(&h), "KVM");
    let mut h = host();
    h.device_tree = "Raspberry Pi 4 Model B\u{0}extra".into();
    h.hypervisor = "KVM".into();
    assert_eq!(pick_host(&h), "Raspberry Pi 4 Model B");
    let mut h = host();
    h.android_brand = "Xiaomi".into();
    h.android_model = "2201123G".into();
    h.dmi_product = "Standard PC".into();
    assert_eq!(pick_host(&h), "Xiaomi 2201123G");
    let mut h = host();
    h.kernel = "Linux version 5.15.90.1-microsoft-standard-WSL2".into();
    h.hypervisor = "KVM".into();
    assert_eq!(pick_host(&h), "Windows Subsystem for Linux");
    let mut h = host();
    h.dmi_product = "Standard PC (i440FX + PIIX, 1996)".into();
    assert_eq!(
        pick_host(&h),
        "KVM/QEMU (Standard PC (i440FX + PIIX, 1996))"
    );

    let none_exists = |_: &str| false;
    let none = runtime_tags(&RuntimeSig {
        id: "ubuntu",
        id_like: "",
        name: "Ubuntu",
        kernel: "Linux version 6.12.94+",
        env: &[],
        exists: Some(&none_exists),
        read: None,
    });
    assert!(none.is_empty(), "{none:?}");
    let wsl = runtime_tags(&RuntimeSig {
        id: "ubuntu",
        id_like: "",
        name: "Ubuntu",
        kernel: "5.15.90.1-microsoft-standard-WSL2",
        env: &[],
        exists: None,
        read: None,
    });
    assert_eq!(wsl, vec!["WSL2".to_string()]);
    let wsl1 = runtime_tags(&RuntimeSig {
        id: "ubuntu",
        id_like: "",
        name: "Ubuntu",
        kernel: "4.4.0-19041-Microsoft",
        env: &[],
        exists: None,
        read: None,
    });
    assert_eq!(wsl1, vec!["WSL1".to_string()]);
    let docker_exists = |p: &str| p == "/.dockerenv" || p == "/etc/pve";
    let docker = runtime_tags(&RuntimeSig {
        id: "debian",
        id_like: "",
        name: "Debian",
        kernel: "",
        env: &[],
        exists: Some(&docker_exists),
        read: None,
    });
    assert_eq!(docker, vec!["Docker".to_string(), "Proxmox".to_string()]);
    let env = [("TERMUX_VERSION", "0.118"), ("ANDROID_ROOT", "/system")];
    let termux = runtime_tags(&RuntimeSig {
        id: "",
        id_like: "",
        name: "",
        kernel: "",
        env: &env,
        exists: None,
        read: None,
    });
    assert_eq!(termux, vec!["Termux".to_string()]);
}

#[test]
fn logo_keys_and_iphone() {
    let cases = [
        ("UOS", "uos", "Uos"),
        ("Kylin", "kylin", "Ubuntu Kylin"),
        ("openKylin", "openkylin", "openKylin"),
        ("openEuler", "openeuler", "openEuler"),
        ("HarmonyOS", "harmonyos", "HarmonyOS"),
        ("OpenHarmony", "openharmony", "HarmonyOS"),
        ("HyperOS", "hyperos", "Android"),
        ("Anolis OS", "anolis", "CentOS"),
        ("OpenCloudOS", "opencloudos", "CentOS"),
        ("Loongnix", "loongnix", "Debian"),
        ("OpenWrt", "openwrt", "Wrt"),
        ("Raspberry Pi OS", "debian", "Raspbian"),
        ("Rocky Linux", "rocky", "rocky"),
        ("Ubuntu", "ubuntu", ""),
        ("Arch Linux", "archlinux", "Arch"),
        ("openSUSE", "opensuse-leap", "openSUSE Leap"),
        ("GhostBSD", "ghostbsd", "GhostBSD"),
    ];
    for (name, id, want) in cases {
        assert_eq!(logo_key(name, id), want, "{name}/{id}");
    }
    assert_eq!(
        annotate_distro("Ubuntu 24.04", &["WSL2".into()]),
        "Ubuntu 24.04 (WSL2)"
    );
    assert_eq!(annotate_distro("Ubuntu 24.04", &[]), "Ubuntu 24.04");
    assert_eq!(iphone_name("iPhone17,1"), "iPhone 16 Pro");
    assert_eq!(iphone_name("iPhone99,1"), "iPhone99,1");
}

#[test]
fn early_distros_beat_os_release() {
    let (display, ascii, _, id, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "NAME=Debian\nID=debian\nPRETTY_NAME=\"Debian GNU/Linux\"\n",
            ),
            ("redstar-release", "Red Star OS release 3.0\n"),
        ]),
    );
    assert_eq!(display, "Red Star OS 3.0");
    assert_eq!(ascii, "Red Star");
    assert_eq!(id, "redstar");
    let (display, _, _, _, _) = format_distro(
        LINUX,
        "tiny",
        &files(&[("redstar-release", "Red Star OS release 3.0\n")]),
    );
    assert_eq!(display, "Red Star OS");

    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "PRETTY_NAME=\"Ubuntu 22.04.2 LTS\"\nNAME=Ubuntu\n",
            ),
            ("bedrock", "Bedrock Linux 0.7.20 Poki\n"),
            ("bedrock-restrict", ""),
        ]),
    );
    assert!(display.contains("Bedrock Linux 0.7.20"), "{display}");
    assert_eq!(ascii, "Bedrock");
    let (display, _, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "PRETTY_NAME=\"Ubuntu 22.04\"\nNAME=Ubuntu\nID=ubuntu\n",
            ),
            ("bedrock", "Bedrock Linux\n"),
            ("bedrock-restrict", "1"),
        ]),
    );
    assert_eq!(display, "Ubuntu 22.04");

    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "PRETTY_NAME=\"Debian GNU/Linux 12\"\nNAME=Debian\n",
            ),
            (
                "armbian-release",
                "VERSION=23.02.2\nDISTRIBUTION_CODENAME=jammy\n",
            ),
        ]),
    );
    assert_eq!(display, "Armbian jammy (23.02.2)");
    assert_eq!(ascii, "Armbian");

    let (display, ascii, _, _, _) =
        format_distro(LINUX, "off", &files(&[("astra-version", "2.12.45\n")]));
    assert_eq!(display, "Astra Linux 2.12.45 ALCE");
    assert!(ascii.contains("ALCE"), "{ascii}");
    let (display, _, _, _, _) = format_distro(LINUX, "on", &files(&[("astra-version", "1.7.4\n")]));
    assert_eq!(display, "Astra Linux");

    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            ("os-release", "NAME=NixOS\nID=nixos\nVERSION=23.11\n"),
            ("nixos-marker", ""),
            ("nixos-version", "23.11.1234.abcdef"),
        ]),
    );
    assert_eq!(display, "NixOS 23.11.1234.abcdef");
    assert_eq!(ascii, "NixOS");

    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[("pveversion", "pve-manager/8.1.4/ec5affc9e41f1d1d\n")]),
    );
    assert_eq!(display, "Proxmox VE 8.1.4");
    assert_eq!(ascii, "Proxmox");
    let (display, _, _, _, _) = format_distro(
        LINUX,
        "tiny",
        &files(&[("pveversion", "pve-manager/8.1.4/x")]),
    );
    assert_eq!(display, "Proxmox VE");
}

#[test]
fn lsb_late_and_release_files() {
    let (display, ascii, _, id, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "NAME=Debian\nID=debian\nVERSION_CODENAME=bookworm\nPRETTY_NAME=\"Debian GNU/Linux 12\"\n",
            ),
            ("debian_version", "12.7\n"),
            ("lsb-si", "Debian"),
            ("lsb-sd", "Debian GNU/Linux 12 (bookworm)"),
        ]),
    );
    assert_eq!(display, "Debian 12.7 (bookworm)");
    assert_eq!(ascii, "Debian");
    assert_eq!(id, "debian");
    let (display, _, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "NAME=Ubuntu\nID=ubuntu\nPRETTY_NAME=\"Ubuntu Custom\"\n",
            ),
            ("lsb-si", "Ubuntu"),
            ("lsb-sd", "Ubuntu 22.04.3 LTS"),
        ]),
    );
    assert_eq!(display, "Ubuntu 22.04.3 LTS");

    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "NAME=Ubuntu\nID=ubuntu\nPRETTY_NAME=\"Ubuntu 24.04 LTS\"\n",
            ),
            ("xdg-config-dirs", "/etc/xdg/xdg-plasma:/etc/xdg"),
        ]),
    );
    assert_eq!(display, "Kubuntu 24.04 LTS");
    assert_eq!(ascii, "Kubuntu");

    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[(
            "os-release",
            "NAME=Fedora Linux\nID=fedora\nVERSION_ID=40\nVARIANT=Silverblue\nPRETTY_NAME=\"Fedora Linux 40 (Silverblue)\"\n",
        )]),
    );
    assert_eq!(display, "Fedora Linux 40 (Silverblue)");
    assert_eq!(ascii, "Fedora Silverblue");

    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[
            (
                "os-release",
                "NAME=Ubuntu\nID=ubuntu\nPRETTY_NAME=\"Ubuntu 22.04 LTS\"\n",
            ),
            ("proc-version", "Linux version 5.15.90.1-microsoft-standard"),
            ("windows-product", "Windows 11 Pro"),
        ]),
    );
    assert_eq!(display, "Ubuntu 22.04 LTS on Windows 11 Pro");
    assert_eq!(ascii, "Ubuntu");
    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "tiny",
        &files(&[
            (
                "os-release",
                "NAME=Ubuntu\nID=ubuntu\nPRETTY_NAME=\"Ubuntu 22.04 LTS\"\n",
            ),
            ("proc-version", "Linux version 5.15-Microsoft"),
            ("windows-product", "Windows 10 Home"),
        ]),
    );
    assert_eq!(display, "Windows 10 Home");
    assert_eq!(ascii, "Windows 10");

    let (display, ascii, _, _, _) =
        format_distro(LINUX, "off", &files(&[("slitaz-release", "5.0\n")]));
    assert_eq!(display, "SliTaz 5.0");
    assert_eq!(ascii, "SliTaz");
    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[(
            "synology-version",
            "productversion=\"7.2\"\nbuildnumber=\"64570\"\nsmallfixnumber=\"1\"\n",
        )]),
    );
    assert_eq!(display, "Synology DSM 7.2-64570 Update 1");
    assert_eq!(ascii, "Synology");
    let (display, ascii, _, _, _) = format_distro(
        "QNX",
        "off",
        &files(&[
            ("qnx-props", "device_os::QNX Neutrino\n"),
            ("qnx-version", "7.1.0"),
        ]),
    );
    assert_eq!(display, "QNX Neutrino (7.1.0)");
    assert_eq!(ascii, "QNX");
    let (display, ascii, _, _, _) = format_distro(
        "OpenBSD",
        "off",
        &files(&[(
            "openbsd-version",
            "OpenBSD 7.5 (GENERIC.MP) #123: Fri Mar 1",
        )]),
    );
    assert_eq!(display, "OpenBSD 7.5");
    assert_eq!(ascii, "OpenBSD");
    let (display, _, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[("redhat-release", "Red Hat Enterprise Server release 5\n")]),
    );
    assert_eq!(display, "Red Hat release 5");
    let line = "Oracle Solaris 11.4 SPARC";
    assert_eq!(solaris_display(line, "on"), "Oracle 11.4");
    assert_eq!(solaris_display(line, "off"), "Oracle Solaris 11.4");
}

#[test]
fn format_distro_os_release_and_legacy() {
    let ubuntu = files(&[
        (
            "os-release",
            "NAME=\"Ubuntu\"\nVERSION=\"24.04.5 LTS (Noble Numbat)\"\nID=ubuntu\nID_LIKE=debian\nPRETTY_NAME=\"Ubuntu 24.04.5 LTS\"\n",
        ),
        ("debian_version", "trixie/sid\n"),
        ("issue", "Ubuntu 24.04.5 LTS \\n \\l"),
    ]);
    let (display, ascii, _, id, like) = format_distro(LINUX, "off", &ubuntu);
    assert_eq!(display, "Ubuntu 24.04.5 LTS");
    assert_eq!(id, "ubuntu");
    assert_eq!(like, "debian");
    assert_eq!(ascii, "Ubuntu");

    let alpine = files(&[(
        "os-release",
        "NAME=Alpine\nID=alpine\nVERSION_ID=3.20.3\nPRETTY_NAME=\"Alpine Linux 3.20.3\"\n",
    )]);
    assert_eq!(format_distro(LINUX, "tiny", &alpine).0, "Alpine");
    assert_eq!(format_distro(LINUX, "on", &alpine).0, "Alpine 3.20.3");

    let empty: HashMap<String, String> = HashMap::new();
    let (display, ascii, _, _, _) = format_distro(FREEBSD, "off", &empty);
    assert_eq!(display, "FreeBSD");
    assert_eq!(ascii, "FreeBSD");
    let (display, ascii, _, _, _) =
        format_distro(LINUX, "off", &files(&[("alpine-release", "3.19.1\n")]));
    assert_eq!(display, "Alpine 3.19.1");
    assert_eq!(ascii, "Alpine");
    let (display, ascii, _, _, _) =
        format_distro(LINUX, "off", &files(&[("debian_version", "12.7\n")]));
    assert_eq!(display, "Debian 12.7");
    assert_eq!(ascii, "Debian");
    let (display, ascii, _, _, _) = format_distro(LINUX, "off", &files(&[("arch-release", "")]));
    assert_eq!(display, "Arch Linux");
    assert_eq!(ascii, "Arch");
    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[("artix-release", ""), ("arch-release", "")]),
    );
    assert_eq!(display, "Artix Linux");
    assert_eq!(ascii, "Artix");
    let (display, ascii, _, id, _) = format_distro(
        LINUX,
        "off",
        &files(&[(
            "openwrt_release",
            "DISTRIB_ID='OpenWrt'\nDISTRIB_RELEASE='23.05.3'\nDISTRIB_DESCRIPTION='OpenWrt 23.05.3'\n",
        )]),
    );
    assert_eq!(display, "OpenWrt 23.05.3");
    assert_eq!(ascii, "Wrt");
    assert_eq!(id, "openwrt");
    let (display, ascii, _, id, _) = format_distro(
        LINUX,
        "off",
        &files(&[(
            "lsb-release",
            "DISTRIB_ID=ChromeOS\nDISTRIB_RELEASE=123\nCHROMEOS_RELEASE_NAME=Chrome OS\n",
        )]),
    );
    assert!(display.contains("Chrome OS"), "{display}");
    assert_eq!(ascii, "Chrom");
    assert_eq!(id, "chromeos");
    let (display, ascii, _, id, _) = format_distro(
        LINUX,
        "off",
        &files(&[(
            "os-release",
            "NAME=\"Amazon Linux\"\nID=amzn\nVERSION_ID=2023\nPRETTY_NAME=\"Amazon Linux 2023\"\n",
        )]),
    );
    assert_eq!(display, "Amazon Linux 2023");
    assert_eq!(ascii, "Amazon");
    assert_eq!(id, "amzn");
    let (display, ascii, _, _, _) =
        format_distro(LINUX, "off", &files(&[("gobo-version", "017\n")]));
    assert_eq!(display, "GoboLinux 017");
    assert_eq!(ascii, "GoboLinux");
    let (display, ascii, _, _, _) = format_distro(
        LINUX,
        "off",
        &files(&[("redhat-release", "Red Hat Enterprise Linux release 6.10\n")]),
    );
    assert_eq!(ascii, "RHEL");
    assert!(display.contains("Red Hat"), "{display}");
    let (display, ascii, _, _, _) = format_distro(
        os::ILLUMOS,
        "off",
        &files(&[("smartos-product", "Name: SmartOS\nImage: 20240101\n")]),
    );
    assert_eq!(display, "SmartOS");
    assert_eq!(ascii, "SmartOS");
    let (display, _, _, _, _) =
        format_distro(LINUX, "off", &files(&[("issue", "Welcome \\n \\l")]));
    assert_eq!(display, "Welcome");
}
