//! User and hostname line.

pub(crate) struct TitleParts {
    pub user: String,
    pub hostname: String,
    pub length: usize,
}

pub(crate) fn title() -> Option<TitleParts> {
    let mut username = crate::util::env("USER");
    if username.is_empty() {
        username = current_user();
        if username.is_empty() {
            let home = crate::util::env("HOME");
            if !home.is_empty() {
                username = home.rsplit('/').next().unwrap_or("").to_string();
            }
        }
    }
    if let Some(i) = username.rfind('\\') {
        username = username[i + 1..].to_string();
    }

    let mut hostname = crate::util::env("HOSTNAME");
    if hostname.is_empty() {
        hostname = system_hostname()?;
    }
    if let Some(idx) = hostname.find('.') {
        hostname.truncate(idx);
    }

    let length = username.len() + hostname.len() + 1;
    Some(TitleParts {
        user: username,
        hostname,
        length,
    })
}

pub(crate) fn system_hostname() -> Option<String> {
    host_name()
}

#[cfg(unix)]
fn current_user() -> String {
    let mut buf = vec![0u8; 16 * 1024];
    let mut pwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut result = std::ptr::null_mut();
    let rc = unsafe {
        libc::getpwuid_r(
            libc::geteuid(),
            pwd.as_mut_ptr(),
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    if rc != 0 || result.is_null() {
        return String::new();
    }
    let pwd = unsafe { pwd.assume_init() };
    if pwd.pw_name.is_null() {
        return String::new();
    }
    unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(not(unix))]
fn current_user() -> String {
    #[cfg(windows)]
    {
        let mut buf = vec![0u16; 256];
        let mut n = buf.len() as u32;
        let r = unsafe {
            crate::util::win_call(
                "advapi32.dll",
                "GetUserNameW",
                &[buf.as_mut_ptr() as usize, &mut n as *mut u32 as usize],
            )
        };
        if r == 0 {
            return String::new();
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        return String::from_utf16_lossy(&buf[..end]);
    }
    #[cfg(not(windows))]
    String::new()
}

#[cfg(unix)]
fn host_name() -> Option<String> {
    let mut buf = [0u8; 256];
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
    if rc != 0 {
        return None;
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Some(String::from_utf8_lossy(&buf[..end]).into_owned())
}

#[cfg(windows)]
fn host_name() -> Option<String> {
    let mut buf = vec![0u16; 256];
    let mut n = buf.len() as u32;
    let r = unsafe {
        crate::util::win_call(
            "kernel32.dll",
            "GetComputerNameW",
            &[buf.as_mut_ptr() as usize, &mut n as *mut u32 as usize],
        )
    };
    if r == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let name = String::from_utf16_lossy(&buf[..end]);
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[cfg(not(any(unix, windows)))]
fn host_name() -> Option<String> {
    let out = crate::util::run_command("hostname", &[]);
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}
