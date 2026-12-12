//! Distribution names from release files.

use std::collections::HashMap;

use super::os::{self, AIX, BSD, ILLUMOS, MINIX, OPENBSD, SOLARIS};
use super::text::{collapse_ws, first_non_empty, first_version};
use super::windows;

pub(crate) type Files = HashMap<String, String>;

fn get<'a>(files: &'a Files, key: &str) -> &'a str {
    files.get(key).map(String::as_str).unwrap_or("")
}

pub(crate) fn parse_os_release(content: &str) -> HashMap<String, String> {
    let mut info = HashMap::new();
    for line in content.split('\n') {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        info.insert(
            k.to_string(),
            v.trim().trim_matches(|c| c == '"' || c == '\'').to_string(),
        );
    }
    info
}

pub(crate) fn format_distro(
    os_name: &str,
    shorthand: &str,
    files: &Files,
) -> (String, String, String, String, String) {
    let (display, ascii, name, id, id_like) = format_release(os_name, shorthand, files);
    let (display, ascii) = finish_distro(&display, &ascii, &name, shorthand, files);
    (display, ascii, name, id, id_like)
}

fn format_release(
    os_name: &str,
    shorthand: &str,
    files: &Files,
) -> (String, String, String, String, String) {
    if let Some(hit) = early_distro(shorthand, files) {
        return hit;
    }
    if let Some(text) = files.get("os-release") {
        if !text.is_empty() {
            let info = parse_os_release(text);
            let mut name = info.get("NAME").cloned().unwrap_or_default();
            if name.is_empty() {
                name = info.get("ID").cloned().unwrap_or_default();
            }
            let id = info.get("ID").cloned().unwrap_or_default();
            let id_like = info.get("ID_LIKE").cloned().unwrap_or_default();
            let mut version = info.get("VERSION").cloned().unwrap_or_default();
            if version.is_empty() {
                version = info.get("VERSION_ID").cloned().unwrap_or_default();
            }
            let pretty = info.get("PRETTY_NAME").cloned().unwrap_or_default();
            let code = info.get("UBUNTU_CODENAME").cloned().unwrap_or_default();
            let display = match shorthand {
                "tiny" => {
                    if !name.is_empty() {
                        name.clone()
                    } else {
                        info.get("TAILS_PRODUCT_NAME").cloned().unwrap_or_default()
                    }
                }
                "on" => format!("{name} {version}").trim().to_string(),
                _ => {
                    let mut display = if !pretty.is_empty() {
                        pretty.clone()
                    } else {
                        format!("{name} {version}").trim().to_string()
                    };
                    let blob = format!("{name} {id}").to_lowercase();
                    if !code.is_empty()
                        && !display.to_lowercase().contains(&code.to_lowercase())
                        && blob.contains("ubuntu")
                    {
                        display = format!("{display} {code}").trim().to_string();
                    }
                    display
                }
            };
            let ascii = distro_art_name(&name, &id, &id_like, &pretty);
            return (display, ascii, name, id, id_like);
        }
    }
    if let Some(text) = files.get("lsb-release").filter(|t| !t.is_empty()) {
        let info = parse_os_release(text);
        let mut id = first_non_empty(&[
            info.get("DISTRIB_ID").map(String::as_str).unwrap_or(""),
            info.get("CHROMEOS_RELEASE_NAME")
                .map(String::as_str)
                .unwrap_or(""),
        ]);
        let version = first_non_empty(&[
            info.get("DISTRIB_RELEASE")
                .map(String::as_str)
                .unwrap_or(""),
            info.get("CHROMEOS_RELEASE_VERSION")
                .map(String::as_str)
                .unwrap_or(""),
        ]);
        let pretty = info.get("DISTRIB_DESCRIPTION").cloned().unwrap_or_default();
        let mut name = id.clone();
        if text.to_lowercase().contains("chromeos")
            || info
                .get("CHROMEOS_RELEASE_NAME")
                .is_some_and(|s| !s.is_empty())
        {
            name = "Chrome OS".into();
            id = "chromeos".into();
        }
        let display = match shorthand {
            "tiny" => name.clone(),
            "on" => format!("{name} {version}").trim().to_string(),
            _ => first_non_empty(&[&pretty, &format!("{name} {version}").trim().to_string()]),
        };
        let ascii = distro_art_name(&name, &id, "", &pretty);
        return (display, ascii, name, id, String::new());
    }
    if let Some(text) = files.get("openwrt_release").filter(|t| !t.is_empty()) {
        let info = parse_os_release(text);
        let mut name = info.get("DISTRIB_ID").cloned().unwrap_or_default();
        if name.is_empty() {
            name = "OpenWrt".into();
        }
        let id = "openwrt".to_string();
        let version = info.get("DISTRIB_RELEASE").cloned().unwrap_or_default();
        let pretty = info.get("DISTRIB_DESCRIPTION").cloned().unwrap_or_default();
        let display = release_display(shorthand, &name, &version, &pretty);
        let ascii = distro_art_name(&name, &id, "", &pretty);
        return (display, ascii, name, id, String::new());
    }
    if let Some(text) = files.get("alpine-release") {
        if !text.trim().is_empty() {
            let name = "Alpine".to_string();
            let display = release_display(shorthand, &name, text.trim(), "");
            return (
                display,
                "Alpine".into(),
                name,
                "alpine".into(),
                String::new(),
            );
        }
    }
    if files.contains_key("artix-release") {
        return (
            "Artix Linux".into(),
            "Artix".into(),
            "Artix Linux".into(),
            "artix".into(),
            String::new(),
        );
    }
    if files.contains_key("arch-release") {
        return (
            "Arch Linux".into(),
            "Arch".into(),
            "Arch Linux".into(),
            "arch".into(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "gentoo-release") {
        return (
            text,
            "Gentoo".into(),
            "Gentoo".into(),
            "gentoo".into(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "slackware-version") {
        let display = if text.to_lowercase().contains("slackware") {
            text
        } else {
            format!("Slackware {text}")
        };
        return (
            display,
            "Slackware".into(),
            "Slackware".into(),
            "slackware".into(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "suse-release") {
        let low = text.to_lowercase();
        let (name, id, art) =
            if low.contains("enterprise") || low.contains("sles") || low.contains("sled") {
                ("SUSE", "sles", "SUSE")
            } else {
                ("openSUSE", "opensuse", "openSUSE")
            };
        return (text, art.into(), name.into(), id.into(), String::new());
    }
    for key in [
        "fedora-release",
        "centos-release",
        "redhat-release",
        "system-release",
    ] {
        if let Some(text) = non_empty(files, key) {
            let id = key.trim_end_matches("-release").to_string();
            let art = redhat_art(&text);
            return (text.clone(), art, text, id, String::new());
        }
    }
    if let Some(text) = non_empty(files, "debian_version") {
        return (
            format!("Debian {text}"),
            "Debian".into(),
            "Debian".into(),
            "debian".into(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "bedrock") {
        let display = first_non_empty(&[&text, "Bedrock Linux"]);
        return (
            display,
            "Bedrock".into(),
            "Bedrock Linux".into(),
            "bedrock".into(),
            String::new(),
        );
    }
    if let Some(text) = files.get("build.prop").filter(|t| !t.is_empty()) {
        let props = parse_os_release(text);
        let ver = props
            .get("ro.build.version.release")
            .cloned()
            .unwrap_or_default();
        return (
            format!("Android {ver}").trim().to_string(),
            "Android".into(),
            "Android".into(),
            "android".into(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "haiku-version") {
        let line = text.split('\n').next().unwrap_or("").trim();
        let display = if line.to_lowercase().starts_with("haiku") {
            line.to_string()
        } else {
            format!("Haiku {line}")
        };
        return (
            display,
            "Haiku".into(),
            "Haiku".into(),
            "haiku".into(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "solaris-release") {
        let mut name = os_name.to_string();
        if name.is_empty() {
            name = "Solaris".into();
        }
        let line = text.split('\n').next().unwrap_or("").trim().to_string();
        let art = solaris_art(&line, &name);
        return (
            solaris_display(&line, shorthand),
            art,
            name.clone(),
            name.to_lowercase(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "smartos-product") {
        let name = smartos_name(&text);
        return (
            name.clone(),
            "SmartOS".into(),
            name,
            "smartos".into(),
            String::new(),
        );
    }
    if let Some(text) = non_empty(files, "freebsd-version") {
        return (
            format!("FreeBSD {text}"),
            "FreeBSD".into(),
            "FreeBSD".into(),
            "freebsd".into(),
            String::new(),
        );
    }
    if let Some(text) = files.get("armbian-release").filter(|t| !t.is_empty()) {
        let info = parse_os_release(text);
        let pretty = info.get("PRETTY_NAME").cloned().unwrap_or_default();
        let board = info.get("BOARD_NAME").cloned().unwrap_or_default();
        let name = first_non_empty(&[&pretty, &board, "Armbian"]);
        let version = info.get("VERSION").cloned().unwrap_or_default();
        let mut display = release_display(shorthand, "Armbian", &version, &pretty);
        if (shorthand.is_empty() || (shorthand != "tiny" && shorthand != "on"))
            && !pretty.is_empty()
        {
            display = first_non_empty(&[&pretty, &display]);
        }
        return (
            display,
            "Armbian".into(),
            name,
            "armbian".into(),
            String::new(),
        );
    }
    if let Some(hit) = legacy_release(shorthand, files) {
        return hit;
    }
    if let Some(hit) = late_distro(os_name, shorthand, files) {
        return (hit.0, hit.1, hit.2, hit.3, String::new());
    }
    if let Some(text) = clean_issue(get(files, "issue")) {
        if !text.is_empty() {
            return (
                text.clone(),
                text.clone(),
                text,
                String::new(),
                String::new(),
            );
        }
    }
    if os::is_bsd_family(os_name)
        || os_name == os::HAIKU
        || os_name == SOLARIS
        || os_name == ILLUMOS
        || os_name == AIX
        || os_name == MINIX
    {
        return (
            os_name.to_string(),
            os_name.to_string(),
            os_name.to_string(),
            os_name.to_lowercase(),
            String::new(),
        );
    }
    (
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    )
}

fn non_empty(files: &Files, key: &str) -> Option<String> {
    let text = get(files, key).trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

fn early_distro(
    shorthand: &str,
    files: &Files,
) -> Option<(String, String, String, String, String)> {
    if files.is_empty() {
        return None;
    }
    let short = shorthand == "on" || shorthand == "tiny";
    if get(files, "kernel-name").eq_ignore_ascii_case("HarmonyOS") {
        let name = "HarmonyOS";
        let mut display = name.to_string();
        if !short {
            let ver = get(files, "harmony-version").trim();
            if !ver.is_empty() {
                display = format!("{name} {ver}");
            }
        }
        return Some((
            display,
            "HarmonyOS".into(),
            name.into(),
            "harmonyos".into(),
            String::new(),
        ));
    }
    let bedrock = get(files, "bedrock").trim();
    if !bedrock.is_empty() && get(files, "bedrock-restrict").is_empty() {
        let name = "Bedrock Linux";
        let display = if short {
            name.to_string()
        } else {
            bedrock.to_string()
        };
        return Some((
            display,
            "Bedrock".into(),
            name.into(),
            "bedrock".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "redstar-release") {
        let name = "Red Star OS";
        let mut display = name.to_string();
        if !short {
            let ver = first_version(&text);
            if !ver.is_empty() {
                display = format!("{name} {ver}");
            }
        }
        return Some((
            display,
            "Red Star".into(),
            name.into(),
            "redstar".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "krass-version") {
        let name = "KrassOS";
        let mut display = name.to_string();
        if !short {
            let ver = release_word(&text, "release", 1);
            if !ver.is_empty() {
                display = format!("{name} {ver}");
            }
        }
        return Some((
            display,
            "KrassOS".into(),
            name.into(),
            "krassos".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "armbian-release") {
        return Some((
            armbian_name(&text),
            "Armbian".into(),
            "Armbian".into(),
            "armbian".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "manjaro-release") {
        let name = "Manjaro Linux";
        let mut display = name.to_string();
        if !short {
            let src = get(files, "lsb-src").trim();
            if !src.is_empty() {
                display = format!("{name} {src}");
            } else {
                let ver = first_version(&text);
                if !ver.is_empty() {
                    display = format!("{name} {ver}");
                }
            }
        }
        return Some((
            display,
            "Manjaro".into(),
            name.into(),
            "manjaro".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "siduction-version") {
        let name = "Siduction";
        let mut display = name.to_string();
        if !short {
            let mut detail = get(files, "lsb-sic").trim().to_string();
            if detail.is_empty() {
                detail = text.split('\n').next().unwrap_or("").trim().to_string();
            }
            if !detail.is_empty() {
                display = format!("{name} ({detail})");
            }
        }
        return Some((
            display,
            "Siduction".into(),
            name.into(),
            "siduction".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "q4os-version") {
        let name = "Q4OS";
        let display = if short {
            name.to_string()
        } else {
            format!("{name} {}", text.split('\n').next().unwrap_or("").trim())
                .trim()
                .to_string()
        };
        return Some((
            display,
            "Q4OS".into(),
            name.into(),
            "q4os".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "mcst-version") {
        let name = "OS Elbrus";
        let display = if short {
            name.to_string()
        } else {
            format!("{name} {}", text.split('\n').next().unwrap_or("").trim())
                .trim()
                .to_string()
        };
        return Some((
            display,
            "OS Elbrus".into(),
            name.into(),
            "elbrus".into(),
            String::new(),
        ));
    }
    if files.contains_key("nixos-marker") {
        let info = parse_os_release(get(files, "os-release"));
        let mut name = info.get("NAME").cloned().unwrap_or_default();
        if name.is_empty() {
            name = "NixOS".into();
        }
        let version = info.get("VERSION").cloned().unwrap_or_default();
        let display = match shorthand {
            "tiny" => name.clone(),
            "on" => format!("{name} {version}").trim().to_string(),
            _ => {
                let mut ver = get(files, "nixos-version").trim().to_string();
                if ver.is_empty() {
                    ver = version;
                }
                format!("{name} {ver}").trim().to_string()
            }
        };
        return Some((display, "NixOS".into(), name, "nixos".into(), String::new()));
    }
    if let Some(text) = non_empty(files, "linspire-version") {
        let name = "Linspire";
        let mut display = name.to_string();
        if !short {
            let ver = release_word(&text, "version", 1);
            if !ver.is_empty() {
                display = format!("{name} {ver}");
            }
        }
        return Some((
            display,
            "Linspire".into(),
            name.into(),
            "linspire".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "lindows-version") {
        let name = "LindowsOS";
        let mut display = name.to_string();
        if !short {
            let ver = format!(
                "{} {}",
                release_word(&text, "version", 1),
                release_word(&text, "version", 2)
            )
            .trim()
            .to_string();
            if !ver.is_empty() {
                display = format!("{name} {ver}").trim().to_string();
            }
        }
        return Some((
            display,
            "Lindows".into(),
            name.into(),
            "lindows".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "astra-version") {
        let name = "Astra Linux";
        let ver = first_version(&text);
        let code = if ver.starts_with("2.12") {
            "ALCE"
        } else {
            "ALSE"
        };
        let display = if short {
            name.to_string()
        } else {
            format!("{name} {ver} {code}").trim().to_string()
        };
        return Some((
            display.clone(),
            display,
            name.into(),
            "astra".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "pveversion") {
        return Some((
            proxmox_name(&text, shorthand),
            "Proxmox".into(),
            "Proxmox VE".into(),
            "proxmox".into(),
            String::new(),
        ));
    }
    if let Some(text) = non_empty(files, "twistver") {
        let display = twist_name(&text, shorthand, files);
        let ascii = distro_art_name(&display, "", "", &display);
        return Some((
            display.clone(),
            ascii,
            display,
            String::new(),
            String::new(),
        ));
    }
    if !get(files, "anise").is_empty() {
        let info = parse_os_release(get(files, "os-release"));
        let name = first_non_empty(&[
            info.get("NAME").map(String::as_str).unwrap_or(""),
            info.get("DISTRIB_DESCRIPTION")
                .map(String::as_str)
                .unwrap_or(""),
            "MacaroniOS",
        ]);
        let ver = first_non_empty(&[
            info.get("VERSION").map(String::as_str).unwrap_or(""),
            info.get("DISTRIB_RELEASE")
                .map(String::as_str)
                .unwrap_or(""),
        ]);
        let display = if short {
            name.clone()
        } else {
            format!("{name} {ver}").trim().to_string()
        };
        return Some((
            display,
            "MacaroniOS".into(),
            name,
            "macaronios".into(),
            String::new(),
        ));
    }
    let si = get(files, "lsb-si").trim().to_string();
    let sd = get(files, "lsb-sd").trim().to_string();
    if !si.is_empty() || !sd.is_empty() {
        let low = si.to_lowercase();
        let info = parse_os_release(get(files, "os-release"));
        if low.contains("kslinux") && !get(files, "os-release").is_empty() {
            let name = first_non_empty(&[
                info.get("NAME").map(String::as_str).unwrap_or(""),
                "KSLinux",
            ]);
            let version = info.get("VERSION").cloned().unwrap_or_default();
            let display = if short {
                name.clone()
            } else {
                format!("{name} {version}").trim().to_string()
            };
            return Some((
                display,
                "KSLinux".into(),
                name,
                "kslinux".into(),
                String::new(),
            ));
        }
        if !get(files, "debian_version").trim().is_empty()
            && !get(files, "os-release").is_empty()
            && !low.contains("buntu")
            && !low.contains("neon")
        {
            let name = first_non_empty(&[
                info.get("NAME").map(String::as_str).unwrap_or(""),
                si.as_str(),
                "Debian",
            ]);
            let id = first_non_empty(&[
                info.get("ID").map(String::as_str).unwrap_or(""),
                low.as_str(),
            ]);
            let ver = get(files, "debian_version").trim().to_string();
            let display = match shorthand {
                "on" => name.clone(),
                "tiny" => first_non_empty(&[si.as_str(), name.as_str()]),
                _ => {
                    let mut display = format!("{name} {ver}").trim().to_string();
                    if let Some(code) = info.get("VERSION_CODENAME") {
                        if !code.is_empty() {
                            display.push_str(" (");
                            display.push_str(code);
                            display.push(')');
                        }
                    }
                    display
                }
            };
            let id_like = info.get("ID_LIKE").cloned().unwrap_or_default();
            let ascii = distro_art_name(&name, &id, &id_like, &display);
            return Some((display, ascii, name, id, id_like));
        }
        let name = first_non_empty(&[si.as_str(), sd.as_str()]);
        let display = if short {
            name.clone()
        } else {
            first_non_empty(&[sd.as_str(), si.as_str()])
        };
        let ascii = distro_art_name(&name, &si.to_lowercase(), "", &display);
        return Some((display, ascii, name, si.to_lowercase(), String::new()));
    }
    None
}

fn late_distro(
    os_name: &str,
    shorthand: &str,
    files: &Files,
) -> Option<(String, String, String, String)> {
    if files.is_empty() {
        return None;
    }
    if let Some(text) = non_empty(files, "crux") {
        let mut display = text;
        match shorthand {
            "on" => display = display.replace("version", ""),
            "tiny" => {
                if let Some(i) = display.to_lowercase().find("version") {
                    display.truncate(i);
                }
            }
            _ => {}
        }
        return Some((
            collapse_ws(&display),
            "CRUX".into(),
            "CRUX".into(),
            "crux".into(),
        ));
    }
    if let Some(text) = non_empty(files, "slitaz-release") {
        let line = text.split('\n').next().unwrap_or("").trim();
        return Some((
            format!("SliTaz {line}").trim().to_string(),
            "SliTaz".into(),
            "SliTaz".into(),
            "slitaz".into(),
        ));
    }
    if let Some(text) = non_empty(files, "android-release") {
        return Some((
            format!("Android {text}").trim().to_string(),
            "Android".into(),
            "Android".into(),
            "android".into(),
        ));
    }
    if non_empty(files, "vzlinux-release").is_some() {
        return Some((
            "VzLinux".into(),
            "VzLinux".into(),
            "VzLinux".into(),
            "vzlinux".into(),
        ));
    }
    if let Some(ver) = non_empty(files, "guix-version") {
        let name = "Guix System";
        let display = if shorthand == "on" || shorthand == "tiny" {
            name.to_string()
        } else {
            format!("{name} {ver}").trim().to_string()
        };
        return Some((display, "Guix".into(), name.into(), "guix".into()));
    }
    if let Some(text) = non_empty(files, "openbsd-version") {
        if os_name == OPENBSD || os_name.is_empty() || os_name == BSD {
            let fields: Vec<&str> = text.split_whitespace().collect();
            let display = if fields.len() >= 2 {
                format!("{} {}", fields[0], fields[1])
            } else {
                text
            };
            return Some((
                display,
                "OpenBSD".into(),
                "OpenBSD".into(),
                "openbsd".into(),
            ));
        }
    }
    if let Some(text) = files.get("synology-version") {
        if !text.trim().is_empty() {
            let info = parse_os_release(text);
            if let Some(pv) = info.get("productversion").filter(|s| !s.is_empty()) {
                let mut display = format!("Synology DSM {pv}");
                if let Some(build) = info.get("buildnumber").filter(|s| !s.is_empty()) {
                    display.push('-');
                    display.push_str(build);
                }
                if let Some(sf) = info.get("smallfixnumber") {
                    if !sf.is_empty() && sf != "0" {
                        display.push_str(" Update ");
                        display.push_str(sf);
                    }
                }
                return Some((
                    display,
                    "Synology".into(),
                    "Synology DSM".into(),
                    "synology".into(),
                ));
            }
        }
    }
    if !get(files, "peropesis").is_empty() {
        return Some((
            "Peropesis".into(),
            "Peropesis".into(),
            "Peropesis".into(),
            "peropesis".into(),
        ));
    }
    if let Some(text) = non_empty(files, "opnsense-version") {
        let name = "OPNsense";
        if shorthand == "on" || shorthand == "tiny" {
            return Some((
                name.into(),
                "OPNsense".into(),
                name.into(),
                "opnsense".into(),
            ));
        }
        let ver = text.split('-').next().unwrap_or(&text);
        return Some((
            format!("{name} {ver}").trim().to_string(),
            "OPNsense".into(),
            name.into(),
            "opnsense".into(),
        ));
    }
    let props = get(files, "qnx-props");
    let ver = get(files, "qnx-version").trim();
    if !props.is_empty() || !ver.is_empty() {
        return Some((
            qnx_name(props, ver),
            "QNX".into(),
            "QNX".into(),
            "qnx".into(),
        ));
    }
    if !get(files, "pcbsd").is_empty() {
        return Some((
            "PCBSD".into(),
            "PCBSD".into(),
            "PCBSD".into(),
            "pcbsd".into(),
        ));
    }
    if !get(files, "trueos").is_empty() {
        return Some((
            "TrueOS".into(),
            "TrueOS".into(),
            "TrueOS".into(),
            "trueos".into(),
        ));
    }
    if !get(files, "pacbsd").is_empty() {
        return Some((
            "PacBSD".into(),
            "PacBSD".into(),
            "PacBSD".into(),
            "pacbsd".into(),
        ));
    }
    if !get(files, "hardenedbsd").is_empty() {
        return Some((
            "HardenedBSD".into(),
            "HardenedBSD".into(),
            "HardenedBSD".into(),
            "hardenedbsd".into(),
        ));
    }
    None
}

fn finish_distro(
    display: &str,
    ascii: &str,
    name: &str,
    shorthand: &str,
    files: &Files,
) -> (String, String) {
    let mut display = display
        .strip_prefix("NAME=")
        .unwrap_or(display)
        .trim()
        .to_string();
    display = collapse_ws(&display.replace("Enterprise Server", ""));
    let mut ascii = ascii.to_string();
    if display.starts_with("Ubuntu") {
        if !get(files, "floflis-release").trim().is_empty() {
            return ("Floflis".into(), "Floflis".into());
        }
        let flav = ubuntu_flavor(get(files, "xdg-config-dirs"));
        if !flav.is_empty() && !display.contains(flav) {
            display = display.replacen("Ubuntu", flav, 1);
            ascii = flav.to_string();
        }
    }
    if display.starts_with("Fedora") || name.eq_ignore_ascii_case("Fedora") {
        if let Some((rewritten, art)) = fedora_variant(&display, shorthand, files) {
            if !rewritten.is_empty() {
                display = rewritten;
            }
            ascii = art;
        }
    }
    if display.starts_with("FreeBSD") && !get(files, "nomadbsd").is_empty() {
        return ("NomadBSD".into(), "NomadBSD".into());
    }
    let proc = get(files, "proc-version").to_lowercase();
    if proc.contains("microsoft") {
        let win = get(files, "windows-product").trim();
        if !win.is_empty() && !display.contains("Windows") {
            match shorthand {
                "on" => display = format!("{display} [{win}]"),
                "tiny" => {
                    display = win.to_string();
                    ascii = windows::windows_art(win);
                }
                _ => display = format!("{display} on {win}"),
            }
        }
    }
    if proc.contains("chrome-bot") || !get(files, "cros-ec").is_empty() {
        if !display.to_lowercase().contains("chrome") {
            let ver = get(files, "chrome-milestone").trim();
            display = match shorthand {
                "tiny" => "Chrome OS".into(),
                "on" => format!("Chrome OS {ver}").trim().to_string(),
                _ => format!("Chrome OS {ver} {display}").trim().to_string(),
            };
            ascii = "Chrom".into();
        }
    }
    (display.trim().to_string(), ascii)
}

fn ubuntu_flavor(xdg: &str) -> &'static str {
    let low = xdg.to_lowercase();
    if low.contains("studio") {
        "Ubuntu Studio"
    } else if low.contains("kde") || low.contains("plasma") {
        "Kubuntu"
    } else if low.contains("mate") {
        "Ubuntu MATE"
    } else if low.contains("xubuntu") {
        "Xubuntu"
    } else if low.contains("lubuntu") {
        "Lubuntu"
    } else if low.contains("budgie") {
        "Ubuntu Budgie"
    } else if low.contains("cinnamon") {
        "Ubuntu Cinnamon"
    } else if low.contains("ubuntusway") {
        "Ubuntu Sway"
    } else if low.contains("ukui") {
        "Ubuntu Kylin"
    } else {
        ""
    }
}

fn fedora_variant(display: &str, shorthand: &str, files: &Files) -> Option<(String, String)> {
    let info = parse_os_release(get(files, "os-release"));
    let variant = info.get("VARIANT").cloned().unwrap_or_default();
    if !matches!(
        variant.as_str(),
        "CoreOS" | "Kinoite" | "Sericea" | "Silverblue"
    ) {
        return None;
    }
    let art = format!("Fedora {variant}");
    let rewritten = match shorthand {
        "tiny" => variant.clone(),
        "on" => format!(
            "{art} {}",
            info.get("VERSION_ID").map(String::as_str).unwrap_or("")
        )
        .trim()
        .to_string(),
        _ => {
            if display.contains(&variant) {
                String::new()
            } else {
                let ostree = first_non_empty(&[
                    info.get("OSTREE_VERSION").map(String::as_str).unwrap_or(""),
                    get(files, "ostree-version"),
                    info.get("VERSION_ID").map(String::as_str).unwrap_or(""),
                ]);
                format!("{art} {ostree}").trim().to_string()
            }
        }
    };
    Some((rewritten, art))
}

fn armbian_name(text: &str) -> String {
    let info = parse_os_release(text);
    let code = info
        .get("DISTRIBUTION_CODENAME")
        .cloned()
        .unwrap_or_default();
    let ver = info.get("VERSION").cloned().unwrap_or_default();
    if code.is_empty() && ver.is_empty() {
        if let Some(pretty) = info.get("PRETTY_NAME").filter(|s| !s.is_empty()) {
            return pretty.clone();
        }
        return "Armbian".into();
    }
    let mut display = format!("Armbian {code}").trim().to_string();
    if !ver.is_empty() {
        display.push_str(" (");
        display.push_str(&ver);
        display.push(')');
    }
    display
}

fn proxmox_name(out: &str, shorthand: &str) -> String {
    if shorthand == "on" || shorthand == "tiny" {
        return "Proxmox VE".into();
    }
    let mut out = out.trim().trim_start_matches("pve-manager/");
    if let Some(i) = out.find('/') {
        out = &out[..i];
    }
    format!("Proxmox VE {out}").trim().to_string()
}

fn twist_name(base: &str, shorthand: &str, files: &Files) -> String {
    let base = base.trim();
    let arm = get(files, "armbian-release").trim();
    if !arm.is_empty() {
        let info = parse_os_release(arm);
        let ver = info.get("VERSION").map(String::as_str).unwrap_or("");
        let code = info
            .get("DISTRIBUTION_CODENAME")
            .map(String::as_str)
            .unwrap_or("");
        return match shorthand {
            "on" => format!("{base} (Armbian {ver})").trim().to_string(),
            "tiny" => format!("{base} (Armbian)"),
            _ => format!("{base} (Armbian {ver} {code})").trim().to_string(),
        };
    }
    let info = parse_os_release(get(files, "os-release"));
    match shorthand {
        "on" => format!(
            "{base} ({} {})",
            info.get("NAME").map(String::as_str).unwrap_or(""),
            info.get("VERSION_ID").map(String::as_str).unwrap_or("")
        )
        .trim()
        .to_string(),
        "tiny" => format!(
            "{base} ({})",
            first_non_empty(&[info.get("NAME").map(String::as_str).unwrap_or(""), "Linux"])
        )
        .trim()
        .to_string(),
        _ => format!(
            "{base} ({})",
            first_non_empty(&[
                info.get("PRETTY_NAME").map(String::as_str).unwrap_or(""),
                info.get("NAME").map(String::as_str).unwrap_or(""),
            ])
        )
        .trim()
        .to_string(),
    }
}

fn qnx_name(props: &str, version: &str) -> String {
    let mut name = String::new();
    for line in props.split('\n') {
        if let Some((key, val)) = line.split_once("::") {
            if key.trim() == "device_os" {
                name = val.trim().to_string();
            }
        }
    }
    if name.is_empty() {
        name = "QNX".into();
    }
    if !version.is_empty() {
        format!("{name} ({version})")
    } else {
        name
    }
}

pub(crate) fn solaris_display(line: &str, shorthand: &str) -> String {
    let mut line = line.split('\n').next().unwrap_or("").trim().to_string();
    if let Some(i) = line.find('(') {
        line = line[..i].trim().to_string();
    }
    let fields: Vec<&str> = line.split_whitespace().collect();
    if fields.is_empty() {
        return line;
    }
    match shorthand {
        "on" | "tiny" => {
            if fields.len() >= 3 {
                format!("{} {}", fields[0], fields[2])
            } else {
                fields.join(" ")
            }
        }
        _ => {
            if fields.len() >= 3 {
                fields[..3].join(" ")
            } else {
                fields.join(" ")
            }
        }
    }
}

fn release_word(text: &str, needle: &str, index: usize) -> String {
    for line in text.split('\n') {
        if line.to_lowercase().contains(&needle.to_lowercase()) {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if index < fields.len() {
                return fields[index].to_string();
            }
        }
    }
    let fields: Vec<&str> = text.split_whitespace().collect();
    if index < fields.len() && fields.len() > 1 {
        return fields[index].to_string();
    }
    if index == 0 {
        return text.trim().to_string();
    }
    String::new()
}

pub(crate) fn format_apple(
    product: &str,
    version: &str,
    build: &str,
    shorthand: &str,
) -> (String, String, bool) {
    let low = product.trim().to_lowercase();
    let version = version.trim();
    let build = build.trim();
    if low.contains("iphone") || low.contains("ipad") || low == "ios" {
        return (
            format!("iOS {version}").trim().to_string(),
            "iOS".into(),
            true,
        );
    }
    if product.is_empty() || low.contains("mac") {
        return (
            format_macos(version, build, shorthand),
            super::os::DARWIN.into(),
            false,
        );
    }
    (
        format!("{} {version}", product.trim()).trim().to_string(),
        product.trim().to_string(),
        false,
    )
}

pub(crate) fn format_macos(version: &str, build: &str, shorthand: &str) -> String {
    let version = version.trim();
    let build = build.trim();
    let codename = macos_codename(version);
    match shorthand {
        "tiny" => {
            if version.starts_with("10.") || version.starts_with("11.") {
                format!("{} {version}", mac_family(version))
                    .trim()
                    .to_string()
            } else {
                format!("{} {version}", macos_codename(version))
                    .trim()
                    .to_string()
            }
        }
        "on" => format!("{codename} {version}").trim().to_string(),
        _ => {
            let mut display = format!("{codename} {version}").trim().to_string();
            if !build.is_empty() {
                display.push_str(" (");
                display.push_str(build);
                display.push(')');
            }
            display
        }
    }
}

fn mac_family(version: &str) -> &'static str {
    let early = version.starts_with("10.0")
        || version.starts_with("10.1")
        || version.starts_with("10.2")
        || version.starts_with("10.3")
        || version.starts_with("10.4")
        || version.starts_with("10.5")
        || version.starts_with("10.6")
        || version.starts_with("10.7");
    if early
        && !version.starts_with("10.10")
        && !version.starts_with("10.11")
        && !version.starts_with("10.12")
        && !version.starts_with("10.13")
        && !version.starts_with("10.14")
        && !version.starts_with("10.15")
        && !version.starts_with("10.16")
    {
        return "Mac OS X";
    }
    if version.starts_with("10.8")
        || version.starts_with("10.9")
        || version.starts_with("10.10")
        || version.starts_with("10.11")
    {
        "OS X"
    } else {
        "macOS"
    }
}

pub(crate) fn macos_codename(version: &str) -> &'static str {
    if version.starts_with("10.16") {
        "macOS Big Sur"
    } else if version.starts_with("10.15") {
        "macOS Catalina"
    } else if version.starts_with("10.14") {
        "macOS Mojave"
    } else if version.starts_with("10.13") {
        "macOS High Sierra"
    } else if version.starts_with("10.12") {
        "macOS Sierra"
    } else if version.starts_with("10.11") {
        "OS X El Capitan"
    } else if version.starts_with("10.10") {
        "OS X Yosemite"
    } else if version.starts_with("10.9") {
        "OS X Mavericks"
    } else if version.starts_with("10.8") {
        "OS X Mountain Lion"
    } else if version.starts_with("10.7") {
        "Mac OS X Lion"
    } else if version.starts_with("10.6") {
        "Mac OS X Snow Leopard"
    } else if version.starts_with("10.5") {
        "Mac OS X Leopard"
    } else if version.starts_with("10.4") {
        "Mac OS X Tiger"
    } else if version.starts_with("10.3") {
        "Mac OS X Panther"
    } else if version.starts_with("10.2") {
        "Mac OS X Jaguar"
    } else if version.starts_with("10.1") {
        "Mac OS X Puma"
    } else if version.starts_with("10.0") {
        "Mac OS X Cheetah"
    } else if version.starts_with("11") {
        "macOS Big Sur"
    } else if version.starts_with("12") {
        "macOS Monterey"
    } else if version.starts_with("13") {
        "macOS Ventura"
    } else if version.starts_with("14") {
        "macOS Sonoma"
    } else if version.starts_with("15") {
        "macOS Sequoia"
    } else if version.starts_with("26") {
        "macOS Tahoe"
    } else {
        "macOS"
    }
}

fn legacy_release(
    shorthand: &str,
    files: &Files,
) -> Option<(String, String, String, String, String)> {
    let specs = [
        ("redstar-release", "Red Star OS", "Red Star OS"),
        ("siduction-version", "Siduction", "Siduction"),
        ("gobo-version", "GoboLinux", "GoboLinux"),
        ("sde-version", "SDE", "SDE"),
        ("mcst-version", "OS Elbrus", "OS Elbrus"),
        ("angstrom-version", "Ångström", "Ångström"),
        ("frugalware-release", "Frugalware", "Frugalware"),
        ("pardus-release", "Pardus", "Pardus"),
        ("mageia-release", "Mageia", "Mageia"),
        ("mandriva-release", "Mandriva", "Mandriva"),
        ("meego-release", "MeeGo", "MeeGo"),
        ("sabayon-release", "Sabayon", "Sabayon"),
        ("bluewhite64-version", "Bluewhite64", "Bluewhite64"),
        ("crux-release", "CRUX", "CRUX"),
        ("tizen-release", "Tizen", "Tizen"),
    ];
    for (key, name, art) in specs {
        let Some(text) = non_empty(files, key) else {
            continue;
        };
        let ver = text.split('\n').next().unwrap_or("").trim().to_string();
        let mut display = release_display(shorthand, name, &ver, "");
        if shorthand != "tiny"
            && shorthand != "on"
            && ver.to_lowercase().contains(&name.to_lowercase())
        {
            display = ver;
        }
        let id = name.to_lowercase().replace(' ', "");
        return Some((display, art.into(), name.into(), id, String::new()));
    }
    None
}

fn redhat_art(text: &str) -> String {
    let low = text.to_lowercase();
    if low.contains("centos") {
        "CentOS".into()
    } else if low.contains("fedora") {
        "Fedora".into()
    } else if low.contains("alma") {
        "AlmaLinux".into()
    } else if low.contains("rocky") {
        "rocky".into()
    } else if low.contains("amazon") {
        "Amazon".into()
    } else if low.contains("oracle") {
        "Oracle".into()
    } else if low.contains("red hat") || low.contains("redhat") {
        "RHEL".into()
    } else {
        text.to_string()
    }
}

fn solaris_art(line: &str, os_name: &str) -> String {
    let low = line.to_lowercase();
    if low.contains("omnios") {
        "OmniOS".into()
    } else if low.contains("openindiana") {
        "OpenIndiana".into()
    } else if low.contains("smartos") {
        "SmartOS".into()
    } else if os_name == ILLUMOS {
        os_name.to_string()
    } else {
        SOLARIS.into()
    }
}

fn smartos_name(text: &str) -> String {
    for line in text.split('\n') {
        let line = line.trim();
        if line.to_lowercase().starts_with("name:") {
            if let Some((_, name)) = line.split_once(':') {
                let name = name.trim();
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
    }
    "SmartOS".into()
}

fn clean_issue(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    let line = text.split('\n').next().unwrap_or("").trim();
    let line = line
        .replace("\\n", "")
        .replace("\\l", "")
        .replace("\\r", "")
        .replace("\\m", "")
        .replace("\\s", "")
        .replace("\\v", "")
        .replace("\\S", "")
        .replace("\\t", " ")
        .replace("\\\\", "\\");
    Some(collapse_ws(&line))
}

fn release_display(shorthand: &str, name: &str, version: &str, pretty: &str) -> String {
    match shorthand {
        "tiny" => name.to_string(),
        "on" => format!("{name} {version}").trim().to_string(),
        _ => {
            if !pretty.is_empty() {
                pretty.to_string()
            } else {
                format!("{name} {version}").trim().to_string()
            }
        }
    }
}

fn distro_art_name(name: &str, id: &str, id_like: &str, pretty: &str) -> String {
    let key = super::runtime::logo_key(name, id);
    if !key.is_empty() {
        return key;
    }
    let token = id_like.split_whitespace().next().unwrap_or("");
    let key = super::runtime::logo_key("", token);
    if !key.is_empty() {
        return key;
    }
    first_non_empty(&[name, id, pretty])
}
