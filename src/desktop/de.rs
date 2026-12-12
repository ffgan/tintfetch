use std::sync::OnceLock;

pub(crate) fn get_de(os_name: &str, distro: &str, kernel_name: &str, show_version: &str) -> String {
    static DE: OnceLock<String> = OnceLock::new();
    DE.get_or_init(|| detect_de(os_name, distro, kernel_name, show_version))
        .clone()
}

pub(crate) fn desktop_environment() -> String {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE.get_or_init(detect_desktop_environment).clone()
}

fn detect_desktop_environment() -> String {
    let current = crate::util::env("XDG_CURRENT_DESKTOP");
    if !current.is_empty() {
        return current;
    }
    let blob = if let Some(names) = crate::util::process_names() {
        names.join("\n")
    } else {
        crate::util::run_command("ps", &["-e"])
    };
    if blob.contains("plasmashell") {
        "KDE".into()
    } else if blob.contains("gnome-shell") {
        "Gnome".into()
    } else if blob.contains("cinnamon") {
        "Cinnamon".into()
    } else if blob.contains("xfce") {
        "Xfce".into()
    } else if blob.contains("lxqt") {
        "LXQt".into()
    } else {
        "Unknown".into()
    }
}

fn detect_de(os_name: &str, distro: &str, kernel_name: &str, show_version: &str) -> String {
    let mut de = String::new();
    match os_name {
        super::MACOSX | super::MACOS | super::DARWIN => de = "Aqua".into(),
        super::RAVYNOS => de = "Magma".into(),
        super::WINDOWS => {
            if distro.contains("Windows 10") || distro.contains("Windows 11") {
                de = "Fluent".into();
            } else if distro.contains("Windows 8") {
                de = "Metro".into();
            } else {
                de = "Aero".into();
            }
        }
        super::FREEMINT => {
            for path in super::sorted_glob("/proc/*") {
                let m = path.to_string_lossy();
                if m.contains("thing") {
                    de = "Thing".into();
                } else if m.contains("jinnee") {
                    de = "Jinnee".into();
                } else if m.contains("tera") {
                    de = "Teradesk".into();
                } else if m.contains("neod") {
                    de = "NeoDesk".into();
                } else if m.contains("zdesk") {
                    de = "zDesk".into();
                } else if m.contains("mdesk") {
                    de = "mDesk".into();
                }
            }
        }
        _ => {
            let procs = if let Some(names) = crate::util::process_names() {
                names.join("\n")
            } else {
                crate::util::run_command("ps", &["-e", "-o", "comm="])
            };
            if procs.contains("xfce4-session") {
                de = "Xfce".into();
            } else if procs.contains("gnome-shell") {
                de = "GNOME".into();
            } else if procs.contains("plasmashell") {
                de = "KDE".into();
            } else if procs.contains("cinnamon") {
                de = "Cinnamon".into();
            } else if procs.contains("mate-session") {
                de = "MATE".into();
            } else if procs.contains("lxqt-session") {
                de = "LXQt".into();
            }
            let desktop_session = crate::util::env("DESKTOP_SESSION");
            let xdg_current = crate::util::env("XDG_CURRENT_DESKTOP");
            if desktop_session.contains("regolith") {
                de = "Regolith".into();
            } else if desktop_session == "fly" {
                de = "Fly".into();
            } else if !xdg_current.is_empty() {
                de = xdg_current.replace("X-", "");
                de = de.replace("Budgie:GNOME", "Budgie");
                de = de.replace(":Unity7:ubuntu", "");
            } else if !desktop_session.is_empty() {
                de = std::path::Path::new(&desktop_session)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or(desktop_session);
                if de.eq_ignore_ascii_case("trinity") {
                    de = "Trinity".into();
                }
            } else if !crate::util::env("GNOME_DESKTOP_SESSION_ID").is_empty() {
                de = "GNOME".into();
            } else if !crate::util::env("MATE_DESKTOP_SESSION_ID").is_empty() {
                de = "MATE".into();
            } else if !crate::util::env("TDE_FULL_SESSION").is_empty() {
                de = "Trinity".into();
            }
            let wm_name = super::wm::get_wm(os_name, kernel_name);
            if de == wm_name {
                return String::new();
            }
        }
    }

    if de.is_empty()
        && !crate::util::env("DISPLAY").is_empty()
        && crate::util::command_exists("xprop")
    {
        let out = crate::util::run_command("xprop", &["-root"]);
        if out.contains("KDE_SESSION_VERSION") {
            de = "KDE".into();
        } else if out.contains("xfce4") {
            de = "Xfce4".into();
        } else if out.contains("xfce5") {
            de = "Xfce5".into();
        }
    }

    if de.contains("KDE_SESSION_VERSION") {
        if let Some(ver) = de.split('=').nth(1) {
            de = format!("KDE{ver}");
        }
    } else if de.contains("xfce4") {
        de = "Xfce4".into();
    } else if de.contains("xfce5") {
        de = "Xfce5".into();
    } else if de.to_lowercase().contains("mate") {
        de = "MATE".into();
    } else if de.contains("GNOME") {
        de = "GNOME".into();
    } else if de.contains("MUFFIN") {
        de = "Cinnamon".into();
    }

    let kde_ver = crate::util::env("KDE_SESSION_VERSION");
    if kde_ver.as_str() >= "4" {
        if let Some(idx) = de.find("KDE") {
            de.replace_range(idx..idx + 3, "Plasma");
        }
    }
    if kde_ver.as_str() >= "6" {
        if let Some(idx) = de.find("Plasma") {
            de.replace_range(idx..idx + 6, "Plasma6");
        }
    }

    if show_version == crate::util::ON && !de.is_empty() {
        let (de_ver, kf_ver, qt_ver) = de_version(&de);
        let de_ver = short_version(&de_ver);
        if !de_ver.is_empty() {
            if de.starts_with("Plasma") {
                de = format!("{de} {de_ver} [KF {kf_ver}] [Qt {qt_ver}]");
            } else {
                de = format!("{de} {de_ver}");
            }
        }
    }

    if os_name != super::WINDOWS && !de.is_empty() && !de.contains('(') {
        if !crate::util::env("WAYLAND_DISPLAY").is_empty() {
            de.push_str(" (Wayland)");
        } else {
            let display = crate::util::env("DISPLAY");
            if !display.is_empty()
                && display != "wayland"
                && crate::util::env("XDG_SESSION_TYPE") != "tty"
            {
                de.push_str(" (X11)");
            }
        }
    }
    de
}

pub(crate) fn short_version(s: &str) -> String {
    let s = s.trim().split('\n').next().unwrap_or("").trim();
    if s.is_empty() {
        return String::new();
    }
    find_version(s).unwrap_or_else(|| s.to_string())
}

fn find_version(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'.' {
                let mut j = i + 1;
                if j < bytes.len() && bytes[j].is_ascii_digit() {
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    if j < bytes.len() && bytes[j] == b'.' {
                        let mut k = j + 1;
                        if k < bytes.len() && bytes[k].is_ascii_digit() {
                            while k < bytes.len() && bytes[k].is_ascii_digit() {
                                k += 1;
                            }
                            return Some(s[start..k].to_string());
                        }
                    }
                    return Some(s[start..j].to_string());
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

fn de_version(name: &str) -> (String, String, String) {
    let (de_ver, kf_ver, qt_ver) = if name.starts_with("Plasma6") {
        let de_ver = crate::util::run_command("plasmashell", &["--version"]);
        let (kf, qt) = parse_kf_qt(&crate::util::run_command("kinfo", &[]));
        (de_ver, kf, qt)
    } else if name.starts_with("Plasma") {
        let de_ver = crate::util::run_command("plasmashell", &["--version"]);
        let (kf, qt) = parse_kf_qt(&crate::util::run_command("kf5-config", &["--version"]));
        (de_ver, kf, qt)
    } else if name.starts_with("MATE") {
        (
            crate::util::run_command("mate-session", &["--version"]),
            String::new(),
            String::new(),
        )
    } else if name.starts_with("Xfce") {
        (
            crate::util::run_command("xfce4-session", &["--version"]),
            String::new(),
            String::new(),
        )
    } else if name.starts_with("GNOME") {
        (
            crate::util::run_command("gnome-shell", &["--version"]),
            String::new(),
            String::new(),
        )
    } else if name.starts_with("Cinnamon") {
        (
            crate::util::run_command("cinnamon", &["--version"]),
            String::new(),
            String::new(),
        )
    } else if name.starts_with("Budgie") {
        (
            crate::util::run_command("budgie-desktop", &["--version"]),
            String::new(),
            String::new(),
        )
    } else if name.starts_with("LXQt") {
        (
            crate::util::run_command("lxqt-session", &["--version"]),
            String::new(),
            String::new(),
        )
    } else if name.starts_with("Trinity") {
        (
            crate::util::run_command("tde-config", &["--version"]),
            String::new(),
            String::new(),
        )
    } else if name.starts_with("Unity") {
        (
            crate::util::run_command("unity", &["--version"]),
            String::new(),
            String::new(),
        )
    } else {
        (String::new(), String::new(), String::new())
    };
    (
        de_ver.trim().to_string(),
        kf_ver.trim().to_string(),
        qt_ver.trim().to_string(),
    )
}

fn parse_kf_qt(info: &str) -> (String, String) {
    let mut kf = String::new();
    let mut qt = String::new();
    for line in info.split('\n') {
        if line.contains("KDE Frameworks") {
            if let Some((_, v)) = line.split_once(':') {
                kf = v.trim().to_string();
            }
        }
        if line.contains("Qt") {
            if let Some((_, v)) = line.split_once(':') {
                qt = v.trim().to_string();
            }
        }
    }
    (kf, qt)
}
