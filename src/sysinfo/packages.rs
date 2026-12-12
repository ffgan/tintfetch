//! Installed-package counts from each manager's files.

use std::path::{Path, PathBuf};

use super::os::{
    self, DARWIN, FREEBSD, HAIKU, ILLUMOS, LINUX, MINIX, NETBSD, OPENBSD, SOLARIS, WINDOWS,
};
use super::windows;
use crate::util::{self, OFF, ON};

pub(crate) struct PackageOpts<'a> {
    pub managers: &'a str,
    pub separate: bool,
    pub minimal: bool,
}

struct Probe {
    name: &'static str,
    count: i32,
}

pub(crate) fn packages(os_name: &str, opts: &PackageOpts<'_>) -> String {
    let managers_mode = if opts.managers.is_empty() {
        ON
    } else {
        opts.managers
    };
    let mut names: Vec<&'static str> = Vec::new();
    let mut counts: Vec<i32> = Vec::new();
    let mut add = |name: &'static str, n: i32| {
        names.push(name);
        counts.push(n);
    };
    if !opts.minimal {
        add("pipx", count_pipx());
        add("pip", count_pip());
        add("cargo", count_cargo_installs().0.max(0));
        add("npm", count_npm());
        add("pnpm", count_pnpm());
    }
    match os_name {
        LINUX => {
            add("dpkg", count_dpkg());
            add("pacman", count_dirs("/var/lib/pacman/local"));
            add("apk", count_apk_or_db());
            add("rpm", count_rpm());
            if opts.separate {
                add("flatpak-system", count_dirs("/var/lib/flatpak/app"));
                add("flatpak-user", count_flatpak_user());
            } else {
                add("flatpak", count_flatpak());
            }
            add("snap", count_snap());
            add("brew", count_brew());
            add("opkg", count_opkg());
            add("emerge", count_nested_dirs("/var/db/pkg"));
            add("xbps", count_suffix("/var/db/xbps", ".files"));
            add("slackpkg", count_files("/var/log/packages"));
            add("kiss", count_dirs("/var/db/kiss/installed"));
            add("eopkg", count_eopkg());
            add("linglong", count_dirs("/var/lib/linglong/layers"));
            add("guix", count_guix());
            add("nix", count_nix());
            add("conda", count_conda());
            add("pkgsrc", count_dirs("/usr/pkg/pkgdb"));
            add("pacstall", count_dirs("/var/lib/pacstall/metadata"));
            add("paludis", count_nested_dirs("/var/db/paludis/repositories"));
            add("tazpkg", count_dirs("/var/lib/tazpkg/installed"));
            add("sorcery", count_files("/var/state/sorcery/packages"));
            add("cards", count_files("/var/lib/pkg/db"));
            add("scratch", count_dirs("/var/lib/scratchpkg/db"));
            add(
                "ipkg",
                count_prefixed_lines(
                    &["/usr/lib/ipkg/status", "/var/lib/ipkg/status"],
                    "Package:",
                ),
            );
            add("moss", count_dirs("/var/db/moss/pkgs"));
            let home = util::env("HOME");
            if !home.is_empty() {
                add("am", count_dirs(&format!("{home}/.local/share/am")));
            }
        }
        FREEBSD | "DragonFly" | "BSD" | "MidnightBSD" | "HardenedBSD" | "GhostBSD" | "NomadBSD" => {
            add("pkg", count_freebsd_pkg());
        }
        OPENBSD => add("pkg_add", count_dirs("/var/db/pkg")),
        NETBSD => add("pkgin", count_dirs("/usr/pkg/pkgdb")),
        HAIKU => add("pkgman", count_suffix("/boot/system/packages", ".hpkg")),
        SOLARIS | ILLUMOS => add("pkg", count_dirs("/var/sadm/pkg")),
        MINIX => add("pkgin", count_dirs("/usr/pkg/pkgdb")),
        DARWIN => {
            add("brew", count_brew());
            add("macports", count_macports());
        }
        _ => {
            if os::is_bsd_family(os_name) {
                add("pkg", count_freebsd_pkg());
            }
        }
    }
    let mut found: Vec<Probe> = Vec::new();
    for (name, n) in names.into_iter().zip(counts) {
        if n > 0 {
            found.push(Probe { name, count: n });
        }
    }
    if os_name == WINDOWS {
        add_windows_packages(&mut |name, n| {
            if n > 0 {
                found.push(Probe { name, count: n });
            }
        });
    }
    let total: i32 = found.iter().map(|p| p.count).sum();
    if found.is_empty() || total == 0 {
        return String::new();
    }
    match managers_mode {
        OFF => total.to_string(),
        "tiny" => {
            let names = found.iter().map(|p| p.name).collect::<Vec<_>>().join(", ");
            format!("{total} ({names})")
        }
        _ => found
            .iter()
            .map(|p| format!("{} ({})", p.count, p.name))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn count_apk_or_db() -> i32 {
    let n = count_apk();
    if n > 0 {
        n
    } else {
        count_apk_db()
    }
}

fn count_flatpak_user() -> i32 {
    let mut data = util::env("XDG_DATA_HOME");
    if data.is_empty() {
        data = format!("{}/.local/share", util::env("HOME"));
    }
    count_dirs(&format!("{data}/flatpak/app"))
}

fn count_macports() -> i32 {
    if !util::command_exists("port") {
        return 0;
    }
    util::pkg_count(&["port", "installed"])
}

fn count_dpkg() -> i32 {
    count_dpkg_file("/var/lib/dpkg/status")
}

pub(crate) fn count_dpkg_file(path: &str) -> i32 {
    let Ok(text) = std::fs::read_to_string(path) else {
        return 0;
    };
    text.lines()
        .filter(|line| line.trim_end_matches('\r') == "Status: install ok installed")
        .count() as i32
}

fn count_apk() -> i32 {
    for path in ["/lib/apk/db/installed", "/var/lib/apk/db/installed"] {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        return text.lines().filter(|line| line.starts_with("P:")).count() as i32;
    }
    0
}

fn count_rpm() -> i32 {
    for db in [
        "/usr/lib/sysimage/rpm/rpmdb.sqlite",
        "/var/lib/rpm/rpmdb.sqlite",
    ] {
        if !util::file_exists(db) {
            continue;
        }
        let out = util::run_command("sqlite3", &[db, "SELECT COUNT(*) FROM Packages;"]);
        if let Ok(n) = out.trim().parse::<i32>() {
            if n > 0 {
                return n;
            }
        }
    }
    if util::command_exists("rpm") {
        return util::pkg_count(&["rpm", "-qa", "--nodigest", "--nosignature"]);
    }
    0
}

fn count_flatpak() -> i32 {
    let mut data = util::env("XDG_DATA_HOME");
    if data.is_empty() {
        data = format!("{}/.local/share", util::env("HOME"));
    }
    let dirs = [
        "/var/lib/flatpak/app".to_string(),
        format!("{data}/flatpak/app"),
    ];
    let mut n = 0;
    let mut seen = std::collections::HashSet::new();
    for dir in dirs {
        let real = std::fs::canonicalize(&dir).unwrap_or_else(|_| PathBuf::from(&dir));
        if !seen.insert(real) {
            continue;
        }
        n += count_dirs(&dir);
    }
    n
}

fn count_snap() -> i32 {
    let Ok(entries) = std::fs::read_dir("/snap") else {
        return 0;
    };
    let mut n = 0;
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == "bin" || name == "README" {
            continue;
        }
        n += 1;
    }
    n
}

fn count_brew() -> i32 {
    let mut dirs = Vec::new();
    let cellar = util::env("HOMEBREW_CELLAR");
    if !cellar.is_empty() {
        dirs.push(cellar);
    }
    dirs.push("/home/linuxbrew/.linuxbrew/Cellar".into());
    dirs.push("/opt/homebrew/Cellar".into());
    dirs.push("/usr/local/Cellar".into());
    dirs.push(format!("{}/.linuxbrew/Cellar", util::env("HOME")));
    for dir in &dirs {
        let n = count_dirs(dir);
        if n > 0 {
            return n;
        }
    }
    if !util::command_exists("brew") {
        return 0;
    }
    let root = util::run_command("brew", &["--cellar"]);
    if root.is_empty() {
        return 0;
    }
    count_dirs(root.trim())
}

fn count_pipx() -> i32 {
    count_dirs(&format!("{}/.local/share/pipx/venvs", util::env("HOME")))
}

fn count_pnpm() -> i32 {
    let pattern = format!(
        "{}/.local/share/pnpm/global/5/node_modules/*",
        util::env("HOME")
    );
    util::glob_len(&pattern) as i32
}

fn count_npm() -> i32 {
    let mut dirs = vec![
        "/usr/lib/node_modules".to_string(),
        "/usr/local/lib/node_modules".into(),
        "/usr/lib64/node_modules".into(),
    ];
    let prefix = util::env("NPM_CONFIG_PREFIX");
    if !prefix.is_empty() {
        dirs.push(format!("{prefix}/lib/node_modules"));
    }
    dirs.push(format!(
        "{}/.npm-global/lib/node_modules",
        util::env("HOME")
    ));
    for dir in dirs {
        let mut n = count_dirs(&dir);
        if n == 0 {
            continue;
        }
        if util::path_exists(&format!("{dir}/.bin")) {
            n -= 1;
        }
        if n > 0 {
            return n;
        }
    }
    0
}

fn count_pip() -> i32 {
    let home = util::env("HOME");
    let globs = [
        "/usr/lib/python3/dist-packages".to_string(),
        "/usr/lib/python3.*/dist-packages".into(),
        "/usr/lib/python3.*/site-packages".into(),
        "/usr/local/lib/python3.*/dist-packages".into(),
        "/usr/local/lib/python3.*/site-packages".into(),
        format!("{home}/.local/lib/python3.*/site-packages"),
    ];
    let mut names = std::collections::HashSet::new();
    let mut seen_dir = std::collections::HashSet::new();
    for pattern in &globs {
        for dir in util::glob_paths(pattern) {
            let real = std::fs::canonicalize(&dir).unwrap_or(dir.clone());
            if !seen_dir.insert(real) {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = pip_meta_name(&entry.file_name().to_string_lossy());
                if name.is_empty() || name == "pip" {
                    continue;
                }
                names.insert(name);
            }
        }
    }
    names.len() as i32
}

pub(crate) fn pip_meta_name(base: &str) -> String {
    let name = if let Some(name) = base.strip_suffix(".dist-info") {
        name
    } else if let Some(name) = base.strip_suffix(".egg-info") {
        name
    } else {
        return String::new();
    };
    let mut name = name.to_string();
    if let Some(i) = name.rfind('-') {
        let rest = &name[i + 1..];
        if rest.starts_with(|c: char| c.is_ascii_digit()) && !rest.is_empty() {
            name.truncate(i);
        }
    }
    name.to_lowercase().replace('_', "-")
}

pub(crate) fn count_prefixed_lines(paths: &[&str], prefix: &str) -> i32 {
    for path in paths {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        return text.lines().filter(|line| line.starts_with(prefix)).count() as i32;
    }
    0
}

fn count_apk_db() -> i32 {
    count_prefixed_lines(
        &[
            "/lib/apk/db/installed",
            "/var/lib/apk/db/installed",
            "/usr/lib/apk/db/installed",
        ],
        "P:",
    )
}

pub(crate) fn count_pkg_db(root: &str) -> i32 {
    let db = Path::new(root).join("local.sqlite");
    if let Ok(st) = std::fs::metadata(&db) {
        if st.is_file() && util::command_exists("sqlite3") {
            if let Ok(out) = util::command_output(
                "sqlite3",
                &[
                    db.to_string_lossy().as_ref(),
                    "SELECT COUNT(*) FROM packages;",
                ],
            ) {
                if let Ok(n) = String::from_utf8_lossy(&out).trim().parse::<i32>() {
                    return n;
                }
            }
        }
    }
    count_dirs(root)
}

fn count_freebsd_pkg() -> i32 {
    count_pkg_db("/var/db/pkg")
}

fn count_opkg() -> i32 {
    count_prefixed_lines(
        &["/var/lib/opkg/status", "/usr/lib/opkg/status"],
        "Package:",
    )
}

pub(crate) fn count_nested_dirs(root: &str) -> i32 {
    let Ok(cats) = std::fs::read_dir(root) else {
        return 0;
    };
    let mut n = 0;
    for cat in cats.flatten() {
        let Ok(ft) = cat.file_type() else {
            continue;
        };
        if !ft.is_dir() {
            continue;
        }
        let name = cat.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        n += count_dirs(&cat.path().to_string_lossy());
    }
    n
}

pub(crate) fn count_dirs(path: &str) -> i32 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .count() as i32
}

fn count_eopkg() -> i32 {
    for dir in ["/var/lib/eopkg/package", "/var/lib/pisi/package"] {
        let n = count_files(dir);
        if n > 0 {
            return n;
        }
    }
    0
}

fn count_files(dir: &str) -> i32 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.file_type().map(|t| !t.is_dir()).unwrap_or(false))
        .count() as i32
}

fn count_guix() -> i32 {
    let home = util::env("HOME");
    let user = util::env("USER");
    let paths = [
        format!("{home}/.guix-profile/manifest"),
        format!("/var/guix/profiles/per-user/{user}/guix-profile/manifest"),
    ];
    for path in &paths {
        let n = count_manifest_names(path);
        if n > 0 {
            return n;
        }
    }
    0
}

fn count_nix() -> i32 {
    let home = util::env("HOME");
    let user = util::env("USER");
    let paths = [
        format!("{home}/.nix-profile/manifest.nix"),
        format!("/nix/var/nix/profiles/per-user/{user}/profile/manifest.nix"),
    ];
    for path in &paths {
        let n = count_manifest_names(path);
        if n > 0 {
            return n;
        }
    }
    0
}

pub(crate) fn count_manifest_names(path: &str) -> i32 {
    let Ok(info) = std::fs::metadata(path) else {
        return 0;
    };
    if info.len() > (2 << 20) || info.is_dir() {
        return 0;
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return 0;
    };
    text.matches("(name ").count() as i32
}

fn count_conda() -> i32 {
    let home = util::env("HOME");
    let mut dirs = vec![util::env("CONDA_PREFIX")];
    for name in ["miniconda3", "anaconda3", "miniforge3", "mambaforge"] {
        dirs.push(format!("{home}/{name}"));
    }
    dirs.push("/opt/conda".into());
    for dir in dirs {
        if dir.is_empty() {
            continue;
        }
        let n = count_suffix(&format!("{dir}/conda-meta"), ".json");
        if n > 0 {
            return n;
        }
    }
    0
}

pub(crate) fn count_cargo_installs() -> (i32, bool) {
    let mut home = util::env("CARGO_HOME");
    if home.is_empty() {
        let h = util::env("HOME");
        if !h.is_empty() {
            home = format!("{h}/.cargo");
        } else {
            let h = util::env("USERPROFILE");
            if !h.is_empty() {
                home = format!("{h}/.cargo");
            }
        }
    }
    if home.is_empty() {
        return (-1, false);
    }
    if let Ok(data) = std::fs::read(format!("{home}/.crates2.json")) {
        return (
            data.windows(6).filter(|w| *w == b"\"bins\"").count() as i32,
            true,
        );
    }
    let Ok(text) = std::fs::read_to_string(format!("{home}/.crates.toml")) else {
        return (-1, false);
    };
    let n = text
        .lines()
        .filter(|line| line.trim_start().starts_with('"'))
        .count() as i32;
    (n, true)
}

fn count_installed_programs() -> i32 {
    let keys = [
        (
            util::HKLM,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            util::HKLM,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            util::HKCU,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];
    let mut n = 0;
    for (root, path) in keys {
        if let Some(subs) = util::reg_subkeys(root, path) {
            n += subs.len() as i32;
            continue;
        }
        let hive = if root == util::HKCU { "HKCU" } else { "HKLM" };
        n += windows::count_reg_subkeys(&util::run_command(
            "reg.exe",
            &["query", &format!(r"{hive}\{path}")],
        ));
    }
    n
}

fn add_windows_packages(add: &mut dyn FnMut(&'static str, i32)) {
    let mut home = util::env("USERPROFILE");
    if home.is_empty() {
        home = util::env("HOME");
    }
    let mut pdata = util::env("ProgramData");
    let cfg = if home.is_empty() {
        String::new()
    } else {
        format!("{home}/.config/scoop/config.json")
    };
    let (user, global) = scoop_app_counts(&cfg, &home, &pdata);
    if global > 0 {
        add("scoop-user", user);
        add("scoop-global", global);
    } else {
        add("scoop", user);
    }
    let mut choco_root = util::env("ChocolateyInstall");
    if choco_root.is_empty() && util::command_exists("choco") {
        if pdata.is_empty() {
            pdata = r"C:\ProgramData".into();
        }
        choco_root = format!("{pdata}/chocolatey");
    }
    if !choco_root.is_empty() {
        add(
            "choco",
            count_dirs_except(&format!("{choco_root}/lib"), "choco"),
        );
    }
    add("pacman", count_msys_pacman());
    add("programs", count_installed_programs());
}

pub(crate) fn scoop_app_counts(config_path: &str, home: &str, program_data: &str) -> (i32, i32) {
    let mut root = String::new();
    let mut global_root = String::new();
    if !config_path.is_empty() {
        if let Ok(data) = std::fs::read_to_string(config_path) {
            if let Ok(cfg) = serde_json::from_str::<serde_json::Value>(&data) {
                if let Some(v) = cfg.get("root_path").and_then(|v| v.as_str()) {
                    root = v.to_string();
                }
                if let Some(v) = cfg.get("global_path").and_then(|v| v.as_str()) {
                    global_root = v.to_string();
                }
            }
        }
    }
    if root.is_empty() && !home.is_empty() {
        root = format!("{home}/scoop");
    }
    let user = if root.is_empty() {
        0
    } else {
        count_dirs_except(&format!("{root}/apps"), "scoop")
    };
    if global_root.is_empty() && !program_data.is_empty() {
        global_root = format!("{program_data}/scoop");
    }
    let global = if global_root.is_empty() {
        0
    } else {
        count_dirs_except(&format!("{global_root}/apps"), "scoop")
    };
    (user, global)
}

fn count_msys_pacman() -> i32 {
    let prefix = util::env("MSYSTEM_PREFIX");
    if prefix.is_empty() {
        return 0;
    }
    count_dirs(&format!("{prefix}/../var/lib/pacman/local"))
}

pub(crate) fn count_dirs_except(path: &str, skip: &str) -> i32 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut n = 0;
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        if !skip.is_empty()
            && entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(skip)
        {
            continue;
        }
        n += 1;
    }
    n
}

fn count_suffix(dir: &str, suffix: &str) -> i32 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            e.file_type().map(|t| !t.is_dir()).unwrap_or(false)
                && e.file_name().to_string_lossy().ends_with(suffix)
        })
        .count() as i32
}
