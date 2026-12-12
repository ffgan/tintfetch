use std::sync::OnceLock;

const X11_WMS: &[&str] = &[
    "sowm",
    "catwm",
    "fvwm",
    "dwm",
    "2bwm",
    "monsterwm",
    "tinywm",
    "x11fs",
    "xmonad",
    "xfwm4",
    "openbox",
    "i3",
    "mutter",
    "kwin_x11",
    "kwin_wayland",
    "kwin",
    "awesome",
    "bspwm",
    "herbstluftwm",
    "qtile",
    "leftwm",
    "spectrwm",
    "icewm",
    "fluxbox",
    "jwm",
    "pekwm",
    "marco",
    "muffin",
    "compiz",
    "enlightenment",
    "cinnamon",
    "metacity",
    "cwm",
    "stumpwm",
    "sway",
    "Hyprland",
    "wayfire",
    "river",
    "weston",
    "labwc",
    "cage",
];

const WAYLAND_WMS: &[&str] = &[
    "arcan",
    "asc",
    "clayland",
    "dwc",
    "dwl",
    "fireplace",
    "gnome-shell",
    "greenfield",
    "grefsen",
    "hikari",
    "Hyprland",
    "kwin",
    "lipstick",
    "maynard",
    "mazecompositor",
    "motorcar",
    "orbital",
    "orbment",
    "perceptia",
    "river",
    "rustland",
    "sway",
    "ulubis",
    "velox",
    "wavy",
    "way-cooler",
    "wayfire",
    "wayhouse",
    "westeros",
    "westford",
    "weston",
];

pub(crate) fn get_wm(os_name: &str, kernel_name: &str) -> String {
    static WM: OnceLock<String> = OnceLock::new();
    WM.get_or_init(|| detect_wm(os_name, kernel_name)).clone()
}

fn detect_wm(os_name: &str, kernel_name: &str) -> String {
    if os_name == super::WINDOWS {
        let ver = {
            #[cfg(windows)]
            {
                windows_wm_version()
            }
            #[cfg(not(windows))]
            {
                String::new()
            }
        };
        let mut name = "Desktop Window Manager".to_string();
        if !ver.is_empty() {
            name.push(' ');
            name.push_str(&ver);
        }
        return name;
    }

    let mut wm = String::new();
    let xdg_runtime = crate::util::env("XDG_RUNTIME_DIR");
    let mut wayland_display = crate::util::env("WAYLAND_DISPLAY");
    if wayland_display.is_empty() {
        wayland_display = "wayland-0".into();
    }
    let display = crate::util::env("DISPLAY");
    let ps_flags: &[&str] = if kernel_name.contains("OpenBSD") {
        &["x", "-c"]
    } else {
        &["-e"]
    };

    if !xdg_runtime.is_empty() {
        let socket = format!("{xdg_runtime}/{wayland_display}");
        if is_socket(&socket) {
            let mut tmp_pid = String::new();
            let peer = wayland_peer_pid(&socket);
            if peer > 0 {
                tmp_pid = peer.to_string();
            }
            if tmp_pid.is_empty() {
                tmp_pid = try_lsof_or_fuser(&socket);
            }
            if !tmp_pid.is_empty() {
                wm = crate::util::process_name(&tmp_pid);
            } else {
                wm = crate::util::scan_processes(ps_flags, WAYLAND_WMS);
            }
        }
    }

    if wm.is_empty()
        && !display.is_empty()
        && os_name != super::MACOSX
        && os_name != super::MACOS
        && os_name != super::FREEMINT
    {
        wm = crate::util::scan_processes(ps_flags, X11_WMS);
        if wm.is_empty() && crate::util::command_exists("xprop") {
            let id = root_window_id();
            if !id.is_empty() {
                wm = wm_name_from_xprop(&id);
            }
        }
    }

    if wm.is_empty() {
        match os_name {
            super::MACOSX | super::MACOS | super::DARWIN => {
                let ps_line = if let Some(names) = crate::util::process_names() {
                    names.join("\n")
                } else {
                    crate::util::run_command("ps", &["-e"])
                };
                if ps_line.contains("chunkwm") {
                    wm = "chunkwm".into();
                } else if ps_line.contains("kwm") {
                    wm = "Kwm".into();
                } else if ps_line.contains("yabai") {
                    wm = "yabai".into();
                } else if ps_line.contains("Amethyst") {
                    wm = "Amethyst".into();
                } else if ps_line.contains("Spectacle") {
                    wm = "Spectacle".into();
                } else if ps_line.contains("Rectangle") {
                    wm = "Rectangle".into();
                } else {
                    wm = "Quartz Compositor".into();
                }
            }
            super::FREEMINT => {
                let procs = super::sorted_glob("/proc/*");
                for path in procs {
                    let p = path.to_string_lossy();
                    if p.contains("xaaes") || p.contains("xaloader") {
                        wm = "XaAES".into();
                    } else if p.contains("myaes") {
                        wm = "MyAES".into();
                    } else if p.contains("naes") {
                        wm = "N.AES".into();
                    } else if p.contains("geneva") {
                        wm = "Geneva".into();
                    } else {
                        wm = "Atari AES".into();
                    }
                }
            }
            _ => {}
        }
    }

    wm = match wm.as_str() {
        "xfwm4" => "Xfwm4".into(),
        "kwin_x11" | "kwin_wayland" => "KWin".into(),
        "mutter" => "Mutter".into(),
        "openbox" => "Openbox".into(),
        other => other.to_string(),
    };
    if wm.contains("WINDOWMAKER") {
        wm = "wmaker".into();
    }
    if (wm.contains("GNOME") && wm.contains("Shell")) || wm == "gnome-shell" {
        wm = "Mutter".into();
    }
    match wm.as_str() {
        "xfwm4" => "Xfwm4".into(),
        "kwin" | "kwin_x11" | "kwin_wayland" => "KWin".into(),
        other => other.to_string(),
    }
}

fn is_socket(path: &str) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        std::fs::metadata(path)
            .map(|m| m.file_type().is_socket())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

#[cfg(not(target_os = "linux"))]
fn wayland_peer_pid(_path: &str) -> i32 {
    0
}

#[cfg(target_os = "linux")]
fn wayland_peer_pid(path: &str) -> i32 {
    let bytes = path.as_bytes();
    if bytes.contains(&0) || bytes.len() >= 108 {
        return 0;
    }
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
        if fd < 0 {
            return 0;
        }
        let flags = libc::fcntl(fd, libc::F_GETFL, 0);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (i, b) in bytes.iter().enumerate() {
            addr.sun_path[i] = *b as libc::c_char;
        }
        let len = (std::mem::size_of::<libc::sa_family_t>() + bytes.len() + 1) as libc::socklen_t;
        let rc = libc::connect(fd, &addr as *const _ as *const libc::sockaddr, len);
        if rc < 0 {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if err != libc::EINPROGRESS && err != libc::EAGAIN && err != libc::EWOULDBLOCK {
                libc::close(fd);
                return 0;
            }
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLOUT,
                revents: 0,
            };
            let pr = libc::poll(&mut pfd, 1, 50);
            if pr <= 0 {
                libc::close(fd);
                return 0;
            }
            let mut soerr: libc::c_int = 0;
            let mut slen = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
            libc::getsockopt(
                fd,
                libc::SOL_SOCKET,
                libc::SO_ERROR,
                &mut soerr as *mut _ as *mut libc::c_void,
                &mut slen,
            );
            if soerr != 0 {
                libc::close(fd);
                return 0;
            }
        }
        let mut cred: libc::ucred = std::mem::zeroed();
        let mut clen = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let gr = libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut _ as *mut libc::c_void,
            &mut clen,
        );
        libc::close(fd);
        if gr == 0 && cred.pid > 0 {
            cred.pid
        } else {
            0
        }
    }
}

fn try_lsof_or_fuser(path: &str) -> String {
    if crate::util::command_exists("lsof") {
        return crate::util::run_command("lsof", &["-t", path]);
    }
    if crate::util::command_exists("fuser") {
        let out = crate::util::run_command("fuser", &[path]);
        let parts: Vec<&str> = out.split_whitespace().collect();
        if let Some(last) = parts.last() {
            return (*last).to_string();
        }
    }
    String::new()
}

fn root_window_id() -> String {
    let out = crate::util::run_command("xprop", &["-root", "-notype", "_NET_SUPPORTING_WM_CHECK"]);
    out.split_whitespace().next_back().unwrap_or("").to_string()
}

fn wm_name_from_xprop(id: &str) -> String {
    let out = crate::util::run_command("xprop", &["-id", id, "-notype", "_NET_WM_NAME"]);
    let Some(i) = out.find('"') else {
        return String::new();
    };
    let rest = &out[i + 1..];
    match rest.find('"') {
        Some(j) => rest[..j].to_string(),
        None => rest.trim().to_string(),
    }
}

#[cfg(windows)]
fn windows_wm_version() -> String {
    let mut root = crate::util::env("SystemRoot");
    if root.is_empty() {
        root = r"C:\Windows".into();
    }
    file_version(&format!(r"{root}\System32\dwm.exe"))
}

#[cfg(windows)]
fn file_version(path: &str) -> String {
    let wide = crate::util::utf16z(path);
    let size = unsafe {
        crate::util::win_call(
            "version.dll",
            "GetFileVersionInfoSizeW",
            &[wide.as_ptr() as usize, 0],
        )
    };
    if size == 0 {
        return String::new();
    }
    let mut buf = vec![0u8; size];
    let r = unsafe {
        crate::util::win_call(
            "version.dll",
            "GetFileVersionInfoW",
            &[wide.as_ptr() as usize, 0, size, buf.as_mut_ptr() as usize],
        )
    };
    if r == 0 {
        return String::new();
    }
    let sig = [0xBDu8, 0x04, 0xEF, 0xFE];
    let Some(idx) = buf.windows(4).position(|w| w == sig) else {
        return String::new();
    };
    if idx + 16 > buf.len() {
        return String::new();
    }
    let ms = u32::from_le_bytes(buf[idx + 8..idx + 12].try_into().unwrap());
    let ls = u32::from_le_bytes(buf[idx + 12..idx + 16].try_into().unwrap());
    format!("{}.{}.{}.{}", ms >> 16, ms & 0xFFFF, ls >> 16, ls & 0xFFFF)
}
