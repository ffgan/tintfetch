//! Live distribution probe.

use super::os::{self, AIX, DARWIN, HAIKU, ILLUMOS, IRIX, LINUX, SOLARIS, WINDOWS};
use super::release::{self, Files};
use super::runtime::{self, RuntimeSig};
use super::uname::uname;
use super::windows;
use crate::util::{self, AUTO, ON};

pub(crate) fn distro(
    os_name: &str,
    os_arch: &str,
    kernel_machine: &str,
    distro_shorthand: &str,
    ascii_distro: &str,
) -> (String, String) {
    let mut distro = String::new();
    let mut ascii_name = String::new();
    let mut release_name = String::new();
    let mut release_id = String::new();
    let mut release_like = String::new();
    let mut hide_arch = false;
    let mut files = Files::new();
    if os_name != WINDOWS {
        files = collect_release_files();
        enrich_release(&mut files);
    }
    match os_name {
        LINUX | "BSD" | "MINIX" | "Ironclad" | "FreeBSD" | "OpenBSD" | "NetBSD" | "DragonFly"
        | "Bitrig" | "Fiwix" | "QNX" => {
            let (d, a, n, i, l) = release::format_distro(os_name, distro_shorthand, &files);
            distro = d;
            ascii_name = a;
            release_name = n;
            release_id = i;
            release_like = l;
            if os::is_bsd_family(os_name) && (distro == os_name || distro.is_empty()) {
                let rel = uname("-r");
                if !rel.is_empty() && !distro.contains(&rel) {
                    distro = format!("{os_name} {rel}").trim().to_string();
                }
            }
        }
        DARWIN => {
            let product = util::run_command("sw_vers", &["-productName"]);
            let version = util::run_command("sw_vers", &["-productVersion"]);
            let build = util::run_command("sw_vers", &["-buildVersion"]);
            let (d, a, hide) = release::format_apple(&product, &version, &build, distro_shorthand);
            distro = d;
            ascii_name = a;
            hide_arch = hide;
        }
        WINDOWS => {
            let text = windows::windows_current_version();
            distro = windows::windows_distro_name(&text, &windows::windows_long_name());
            ascii_name = windows::windows_art(&distro);
        }
        SOLARIS | ILLUMOS | HAIKU => {
            let (d, a, n, i, l) = release::format_distro(os_name, distro_shorthand, &files);
            distro = d;
            ascii_name = a;
            release_name = n;
            release_id = i;
            release_like = l;
        }
        AIX => {
            let level = util::run_command("oslevel", &[]);
            distro = if level.is_empty() {
                "AIX".into()
            } else if level.to_lowercase().starts_with("aix") {
                level
            } else {
                format!("AIX {level}")
            };
            ascii_name = "AIX".into();
        }
        IRIX => {
            distro = format!("IRIX {}", util::run_command("uname", &["-r"]))
                .trim()
                .to_string();
            ascii_name = "IRIX".into();
        }
        "Interix" => {
            distro = format!("Interix {}", util::run_command("uname", &["-r"]))
                .trim()
                .to_string();
            ascii_name = "Interix".into();
        }
        "digitalUNIX" => {
            distro = format!("digital UNIX {}", util::run_command("uname", &["-r"]))
                .trim()
                .to_string();
            ascii_name = "digitalUNIX".into();
        }
        _ => {
            if os::is_bsd_family(os_name) {
                let (d, a, n, i, l) = release::format_distro(os_name, distro_shorthand, &files);
                distro = d;
                ascii_name = a;
                release_name = n;
                release_id = i;
                release_like = l;
                if distro == os_name || distro.is_empty() {
                    let rel = uname("-r");
                    if !rel.is_empty() && !distro.contains(&rel) {
                        distro = format!("{os_name} {rel}").trim().to_string();
                    }
                }
            }
        }
    }
    if distro.trim().is_empty() {
        distro = os_name.to_string();
    }
    if os_name == LINUX {
        let env = [
            ("TERMUX_VERSION", util::env("TERMUX_VERSION")),
            ("PREFIX", util::env("PREFIX")),
            ("ANDROID_ROOT", util::env("ANDROID_ROOT")),
            ("ANDROID_DATA", util::env("ANDROID_DATA")),
        ];
        let exists = |p: &str| util::path_exists(p);
        let read = |p: &str| runtime::read_small(p);
        let tags = runtime::runtime_tags(&RuntimeSig {
            id: &release_id,
            id_like: &release_like,
            name: &release_name,
            kernel: &runtime::read_small("/proc/version"),
            env: &[
                ("TERMUX_VERSION", env[0].1.as_str()),
                ("PREFIX", env[1].1.as_str()),
                ("ANDROID_ROOT", env[2].1.as_str()),
                ("ANDROID_DATA", env[3].1.as_str()),
            ],
            exists: Some(&exists),
            read: Some(&read),
        });
        distro = runtime::annotate_distro(distro.trim(), &tags);
    }
    let machine_arch = match os_name {
        SOLARIS | ILLUMOS | AIX | HAIKU | IRIX | "FreeMiNT" | "BSD" | "digitalUNIX" => uname("-p"),
        _ if os::is_bsd_family(os_name) => uname("-p"),
        _ => kernel_machine.to_string(),
    };
    if os_arch == ON && !hide_arch {
        distro.push(' ');
        distro.push_str(&machine_arch);
    }
    let mut ascii_distro = ascii_distro.to_string();
    if ascii_distro.is_empty() || ascii_distro == AUTO {
        if !ascii_name.is_empty() {
            ascii_distro = ascii_name;
        } else {
            ascii_distro = distro.trim().to_string();
        }
    }
    (distro.trim().to_string(), ascii_distro.trim().to_string())
}

fn collect_release_files() -> Files {
    let mut files = Files::new();
    let put = |files: &mut Files, key: &str, path: &str, keep_empty: bool| {
        if files.contains_key(key) || !util::file_exists(path) {
            return;
        }
        let content = runtime::read_small(path);
        if content.trim().is_empty() && !keep_empty {
            return;
        }
        files.insert(key.to_string(), content);
    };
    put(&mut files, "os-release", "/etc/os-release", false);
    put(&mut files, "os-release", "/usr/lib/os-release", false);
    put(&mut files, "os-release", "/etc/initrd-release", false);
    put(&mut files, "lsb-release", "/etc/lsb-release", false);
    put(&mut files, "openwrt_release", "/etc/openwrt_release", false);
    put(&mut files, "alpine-release", "/etc/alpine-release", false);
    put(&mut files, "artix-release", "/etc/artix-release", true);
    put(&mut files, "arch-release", "/etc/arch-release", true);
    put(&mut files, "gentoo-release", "/etc/gentoo-release", false);
    put(
        &mut files,
        "slackware-version",
        "/etc/slackware-version",
        false,
    );
    put(&mut files, "suse-release", "/etc/SuSE-release", false);
    put(&mut files, "fedora-release", "/etc/fedora-release", false);
    put(&mut files, "centos-release", "/etc/centos-release", false);
    put(&mut files, "redhat-release", "/etc/redhat-release", false);
    put(&mut files, "system-release", "/etc/system-release", false);
    put(&mut files, "debian_version", "/etc/debian_version", false);
    put(&mut files, "bedrock", "/bedrock/etc/bedrock-release", false);
    put(&mut files, "build.prop", "/system/build.prop", false);
    put(&mut files, "os-release", "/system/etc/os-release", false);
    put(&mut files, "haiku-version", "/boot/system/version", false);
    put(&mut files, "solaris-release", "/etc/release", false);
    put(&mut files, "smartos-product", "/etc/product", false);
    put(&mut files, "armbian-release", "/etc/armbian-release", false);
    put(&mut files, "redstar-release", "/etc/redstar-release", false);
    put(
        &mut files,
        "siduction-version",
        "/etc/siduction-version",
        false,
    );
    put(&mut files, "gobo-version", "/etc/GoboLinuxVersion", false);
    put(&mut files, "sde-version", "/etc/SDE-VERSION", false);
    put(&mut files, "mcst-version", "/etc/mcst_version", false);
    put(
        &mut files,
        "angstrom-version",
        "/etc/angstrom-version",
        false,
    );
    put(
        &mut files,
        "frugalware-release",
        "/etc/frugalware-release",
        false,
    );
    put(&mut files, "pardus-release", "/etc/pardus-release", false);
    put(&mut files, "mageia-release", "/etc/mageia-release", false);
    put(
        &mut files,
        "mandriva-release",
        "/etc/mandriva-release",
        false,
    );
    put(
        &mut files,
        "mandriva-release",
        "/etc/mandrake-release",
        false,
    );
    put(&mut files, "meego-release", "/etc/meego-release", false);
    put(&mut files, "sabayon-release", "/etc/sabayon-release", false);
    put(
        &mut files,
        "bluewhite64-version",
        "/etc/bluewhite64-version",
        false,
    );
    put(&mut files, "crux-release", "/etc/crux-release", false);
    put(&mut files, "tizen-release", "/etc/tizen-release", false);
    put(&mut files, "krass-version", "/etc/KrassOS.version", false);
    put(&mut files, "manjaro-release", "/etc/manjaro-release", false);
    put(&mut files, "q4os-version", "/etc/q4os_version", false);
    put(&mut files, "nixos-marker", "/etc/NIXOS", true);
    put(
        &mut files,
        "linspire-version",
        "/etc/linspire-version",
        false,
    );
    put(
        &mut files,
        "lindows-version",
        "/etc/lindowsos-version",
        false,
    );
    put(&mut files, "astra-version", "/etc/astra_version", false);
    put(&mut files, "vzlinux-release", "/etc/vzlinux-release", false);
    put(&mut files, "slitaz-release", "/etc/slitaz-release", false);
    put(
        &mut files,
        "opnsense-version",
        "/usr/local/opnsense/version/opnsense",
        false,
    );
    put(&mut files, "synology-version", "/etc/VERSION", false);
    put(&mut files, "floflis-release", "/etc/floflis-release", true);
    put(
        &mut files,
        "qnx-props",
        "/pps/services/deviceproperties",
        false,
    );
    put(&mut files, "qnx-version", "/base/etc/os.version", false);
    put(&mut files, "issue", "/etc/issue", false);
    files
}

fn enrich_release(files: &mut Files) {
    if !util::env("BEDROCK_RESTRICT").is_empty() {
        files.insert("bedrock-restrict".into(), "1".into());
    }
    let xdg = util::env("XDG_CONFIG_DIRS");
    if !xdg.is_empty() {
        files.insert("xdg-config-dirs".into(), xdg);
    }
    if !files.contains_key("proc-version") {
        let v = runtime::read_small("/proc/version");
        if !v.is_empty() {
            files.insert("proc-version".into(), v);
        }
    }
    if util::path_exists("/dev/cros_ec") {
        files.insert("cros-ec".into(), "1".into());
    }
    if util::command_exists("lsb_release") {
        if !files.contains_key("lsb-si") {
            files.insert("lsb-si".into(), util::run_command("lsb_release", &["-si"]));
        }
        if !files.contains_key("lsb-sd") {
            files.insert("lsb-sd".into(), util::run_command("lsb_release", &["-sd"]));
        }
        if !files.contains_key("lsb-sic") {
            files.insert(
                "lsb-sic".into(),
                util::run_command("lsb_release", &["-sic"]),
            );
        }
        if !files.contains_key("lsb-src") {
            files.insert(
                "lsb-src".into(),
                util::run_command("lsb_release", &["-src"]),
            );
        }
    }
    if util::command_exists("pveversion") && !files.contains_key("pveversion") {
        files.insert("pveversion".into(), util::run_command("pveversion", &[]));
    }
    if util::command_exists("nixos-version") && !files.contains_key("nixos-version") {
        files.insert(
            "nixos-version".into(),
            util::run_command("nixos-version", &[]),
        );
    }
    if util::command_exists("crux") && !files.contains_key("crux") {
        files.insert("crux".into(), util::run_command("crux", &[]));
    }
    if util::command_exists("guix") && !files.contains_key("guix-version") {
        let fields: Vec<String> = util::run_command("guix", &["-V"])
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        if let Some(last) = fields.last() {
            files.insert("guix-version".into(), last.clone());
        }
    }
    if util::command_exists("anise") {
        files.insert("anise".into(), "1".into());
    }
    if util::path_exists("/usr/bin/nomadbsd-sysinfo") {
        files.insert("nomadbsd".into(), "1".into());
    }
    if util::file_exists("/etc/pcbsd-lang") {
        files.insert("pcbsd".into(), "1".into());
    }
    if util::file_exists("/etc/trueos-lang") {
        files.insert("trueos".into(), "1".into());
    }
    if util::file_exists("/etc/pacbsd-release") {
        files.insert("pacbsd".into(), "1".into());
    }
    if util::file_exists("/etc/hbsd-update.conf") {
        files.insert("hardenedbsd".into(), "1".into());
    }
    if util::glob_len("/usr/bin/*peropesis*") > 0 {
        files.insert("peropesis".into(), "1".into());
    }
    let kernel = util::run_command("uname", &["-s"]);
    if kernel.eq_ignore_ascii_case("HarmonyOS") {
        files.insert("kernel-name".into(), "HarmonyOS".into());
        if util::command_exists("param") {
            let mut ver = util::run_command("param", &["get", "const.ohos.fullname"]);
            if let Some(rest) = ver.strip_prefix("OpenHarmony-") {
                ver = rest.to_string();
            }
            if ver.trim().is_empty() {
                ver = util::run_command("param", &["get", "const.product.software.version"]);
            }
            files.insert("harmony-version".into(), ver.trim().to_string());
        }
    }
    if kernel.eq_ignore_ascii_case("OpenBSD")
        && util::command_exists("sysctl")
        && !files.contains_key("openbsd-version")
    {
        files.insert(
            "openbsd-version".into(),
            util::run_command("sysctl", &["-n", "kern.version"]),
        );
    }
    if files
        .get("proc-version")
        .map(|s| s.to_lowercase().contains("microsoft"))
        .unwrap_or(false)
        && util::command_exists("reg.exe")
    {
        let product = windows::reg_value(
            &util::run_command(
                "reg.exe",
                &[
                    "query",
                    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                    "/v",
                    "ProductName",
                ],
            ),
            "ProductName",
        );
        let build = windows::reg_value(
            &util::run_command(
                "reg.exe",
                &[
                    "query",
                    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                    "/v",
                    "CurrentBuildNumber",
                ],
            ),
            "CurrentBuildNumber",
        );
        if !product.is_empty() {
            files.insert(
                "windows-product".into(),
                windows::windows_product(&product, &build),
            );
        }
    }
    if files.contains_key("lsb-release") && !files.contains_key("chrome-milestone") {
        let info =
            release::parse_os_release(files.get("lsb-release").map(String::as_str).unwrap_or(""));
        files.insert(
            "chrome-milestone".into(),
            info.get("CHROMEOS_RELEASE_CHROME_MILESTONE")
                .cloned()
                .unwrap_or_default(),
        );
    }
}
