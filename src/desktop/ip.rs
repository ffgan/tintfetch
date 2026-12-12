use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) fn local_ip(iface: &str) -> String {
    #[cfg(windows)]
    {
        return windows_local_ip(iface);
    }
    #[cfg(not(windows))]
    {
        local_ip_unix(iface)
    }
}

#[cfg(not(windows))]
fn local_ip_unix(iface: &str) -> String {
    #[cfg(target_os = "macos")]
    {
        if let Some(text) = darwin_local_ip(iface) {
            return text;
        }
    }
    generic_local_ip(iface)
}

#[cfg(not(windows))]
fn generic_local_ip(iface_name: &str) -> String {
    let iface_name = trim_iface(iface_name);
    let mut name = iface_name.clone();
    if name.is_empty() || name == "auto" {
        name = default_route_iface();
        if name.is_empty() {
            name = platform_route_iface();
        }
    }
    let mut cidr = String::new();
    if !name.is_empty() && name != "auto" {
        cidr = iface_cidr(&name);
    }
    if cidr.is_empty() {
        let (fallback, ip) = first_global_cidr();
        cidr = ip;
        if name.is_empty() || name == "auto" {
            name = fallback;
        }
    }
    format_local_ip(&name, &cidr)
}

#[cfg(not(windows))]
fn format_local_ip(_name: &str, cidr: &str) -> String {
    cidr.split_once('/')
        .map(|(ip, _)| ip)
        .unwrap_or(cidr)
        .to_string()
}

#[cfg(windows)]
fn format_local_ip(name: &str, cidr: &str) -> String {
    if cidr.is_empty() {
        return String::new();
    }
    if name.is_empty() {
        return cidr.to_string();
    }
    format!("({name}) {cidr}")
}

fn trim_iface(iface: &str) -> String {
    iface
        .trim_matches(|c| c == '(' || c == ')' || c == ' ' || c == '\'' || c == '"')
        .to_string()
}

fn default_route_iface() -> String {
    let data = crate::util::read_to_string("/proc/net/route");
    if data.is_empty() && !crate::util::file_exists("/proc/net/route") {
        return String::new();
    }
    let mut best_metric = i32::MAX;
    let mut best = String::new();
    for line in data.split('\n').skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 7 || fields[1] != "00000000" {
            continue;
        }
        let metric = i64::from_str_radix(fields[6], 16).unwrap_or(0) as i32;
        if best.is_empty() || metric < best_metric {
            best = fields[0].to_string();
            best_metric = metric;
        }
    }
    best
}

#[cfg(not(any(windows, target_os = "macos")))]
fn platform_route_iface() -> String {
    String::new()
}

#[cfg(target_os = "macos")]
fn platform_route_iface() -> String {
    parse_route_interface(&crate::util::run_command(
        "route",
        &["-n", "get", "default"],
    ))
}

#[cfg(target_os = "macos")]
fn darwin_local_ip(iface_name: &str) -> Option<String> {
    let requested = trim_iface(iface_name);
    let auto = requested.is_empty() || requested.eq_ignore_ascii_case("auto");
    let name = if auto {
        let route = parse_route_interface(&crate::util::run_command(
            "route",
            &["-n", "get", "default"],
        ));
        if route.is_empty() {
            return None;
        }
        route
    } else {
        requested
    };
    let ip = usable_ipv4_text(&crate::util::run_command("ipconfig", &["getifaddr", &name]));
    if !ip.is_empty() {
        return Some(ip);
    }
    let ip = parse_ifconfig_ipv4(&crate::util::run_command("ifconfig", &[&name]));
    if !ip.is_empty() {
        return Some(ip);
    }
    if auto {
        None
    } else {
        Some(String::new())
    }
}

pub(crate) fn public_ip(host: &str, timeout_sec: &str) -> String {
    let host = host.trim_matches(|c| c == '"' || c == '\'');
    let host = if host.is_empty() {
        "https://ident.me"
    } else {
        host
    };
    let seconds: i64 = timeout_sec.trim().parse().unwrap_or(0);
    let seconds = if seconds <= 0 { 2 } else { seconds };
    let timeout = Duration::from_secs(seconds as u64);
    let body = fetch_body(host, timeout).unwrap_or_default();
    let text = body.trim();
    if text.contains(' ') || text.contains('\n') || text.contains('<') {
        String::new()
    } else {
        text.to_string()
    }
}

fn fetch_body(url: &str, timeout: Duration) -> Option<String> {
    if let Some(parsed) = parse_http_url(url) {
        if !parsed.https {
            if let Some(body) = http_get(&parsed, timeout, 0) {
                return Some(body);
            }
        }
    } else if !url.starts_with("http://") && !url.starts_with("https://") {
        return None;
    }
    fetch_external(url, timeout)
}

struct HttpUrl {
    https: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse_http_url(raw: &str) -> Option<HttpUrl> {
    let (https, rest) = if let Some(rest) = raw.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = raw.strip_prefix("http://") {
        (false, rest)
    } else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let path = if path.is_empty() {
        "/".to_string()
    } else {
        path
    };
    let (host, port) = if let Some(h) = hostport.strip_prefix('[') {
        let end = h.find(']')?;
        let host = h[..end].to_string();
        let after = &h[end + 1..];
        let port = if let Some(p) = after.strip_prefix(':') {
            p.parse().ok()?
        } else if after.is_empty() {
            if https {
                443
            } else {
                80
            }
        } else {
            return None;
        };
        (host, port)
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        if !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()) {
            (h.to_string(), p.parse().ok()?)
        } else {
            (hostport.to_string(), if https { 443 } else { 80 })
        }
    } else {
        (hostport.to_string(), if https { 443 } else { 80 })
    };
    if host.is_empty() {
        return None;
    }
    Some(HttpUrl {
        https,
        host,
        port,
        path,
    })
}

fn http_get(url: &HttpUrl, timeout: Duration, redirects: u8) -> Option<String> {
    if url.https || redirects > 10 {
        return None;
    }
    let deadline = Instant::now() + timeout;
    let addr = format!("{}:{}", url.host, url.port);
    let sock = addr.to_socket_addrs_timeout(deadline)?;
    let mut stream =
        TcpStream::connect_timeout(&sock, deadline.saturating_duration_since(Instant::now()))
            .ok()?;
    let _ = stream.set_read_timeout(Some(deadline.saturating_duration_since(Instant::now())));
    let _ = stream.set_write_timeout(Some(deadline.saturating_duration_since(Instant::now())));
    let host_header = if (url.https && url.port == 443) || (!url.https && url.port == 80) {
        url.host.clone()
    } else {
        format!("{}:{}", url.host, url.port)
    };
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: tintfetch\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        url.path
    );
    stream.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 512];
    while buf.len() < 8192 {
        if Instant::now() >= deadline {
            break;
        }
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => break,
        }
        if http_body(&buf).is_some() && content_satisfied(&buf) {
            break;
        }
    }
    let (status, headers, body) = split_http(&buf)?;
    if matches!(status, 301 | 302 | 303 | 307 | 308) {
        if let Some(loc) = header_value(&headers, "location") {
            let next = resolve_redirect(url, &loc)?;
            let left = deadline.saturating_duration_since(Instant::now());
            if next.https {
                return fetch_external(&format_url(&next), left);
            }
            return http_get(&next, left, redirects + 1);
        }
    }
    let take = body.len().min(256);
    Some(String::from_utf8_lossy(&body[..take]).into_owned())
}

trait ToSocketTimeout {
    fn to_socket_addrs_timeout(&self, deadline: Instant) -> Option<std::net::SocketAddr>;
}

impl ToSocketTimeout for String {
    fn to_socket_addrs_timeout(&self, deadline: Instant) -> Option<std::net::SocketAddr> {
        let addr = self.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(addr.to_socket_addrs().ok().and_then(|mut i| i.next()));
        });
        let wait = deadline.saturating_duration_since(Instant::now());
        rx.recv_timeout(wait).ok().flatten()
    }
}

fn content_satisfied(buf: &[u8]) -> bool {
    let Some((_, headers, body)) = split_http(buf) else {
        return false;
    };
    if let Some(len) = header_value(&headers, "content-length") {
        if let Ok(n) = len.trim().parse::<usize>() {
            return body.len() >= n.min(256);
        }
    }
    false
}

fn split_http(buf: &[u8]) -> Option<(u16, String, Vec<u8>)> {
    let pos = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
    let body = buf[pos + 4..].to_vec();
    let status_line = head.lines().next().unwrap_or("");
    let mut parts = status_line.split_whitespace();
    let _ = parts.next();
    let status: u16 = parts.next()?.parse().ok()?;
    Some((status, head, body))
}

fn http_body(buf: &[u8]) -> Option<()> {
    buf.windows(4).position(|w| w == b"\r\n\r\n").map(|_| ())
}

fn header_value(headers: &str, name: &str) -> Option<String> {
    for line in headers.split("\r\n").skip(1) {
        let (k, v) = line.split_once(':')?;
        if k.eq_ignore_ascii_case(name) {
            return Some(v.trim().to_string());
        }
    }
    None
}

fn resolve_redirect(base: &HttpUrl, loc: &str) -> Option<HttpUrl> {
    if loc.starts_with("http://") || loc.starts_with("https://") {
        return parse_http_url(loc);
    }
    let path = if loc.starts_with('/') {
        loc.to_string()
    } else {
        format!("/{}", loc.trim_start_matches('/'))
    };
    Some(HttpUrl {
        https: base.https,
        host: base.host.clone(),
        port: base.port,
        path,
    })
}

fn format_url(url: &HttpUrl) -> String {
    let scheme = if url.https { "https" } else { "http" };
    format!("{scheme}://{}:{}{}", url.host, url.port, url.path)
}

fn fetch_external(url: &str, timeout: Duration) -> Option<String> {
    let secs = timeout.as_secs().max(1).to_string();
    if let Some(body) = run_timed(
        "curl",
        &["-sS", "-L", "--max-redirs", "10", "--max-time", &secs, url],
        timeout,
    ) {
        return Some(String::from_utf8_lossy(&body).into_owned());
    }
    if let Some(body) = run_timed("wget", &["-q", "-O", "-", "-T", &secs, url], timeout) {
        return Some(String::from_utf8_lossy(&body).into_owned());
    }
    None
}

fn run_timed(name: &str, args: &[&str], timeout: Duration) -> Option<Vec<u8>> {
    if !crate::util::command_exists(name) {
        return None;
    }
    let mut child = Command::new(name)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take();
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(out) = stdout.as_mut() {
            let mut tmp = [0u8; 256];
            while buf.len() < 256 {
                let want = (256 - buf.len()).min(tmp.len());
                match out.read(&mut tmp[..want]) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => buf.extend_from_slice(&tmp[..n]),
                }
            }
        }
        buf
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return None;
            }
            Ok(None) => thread::sleep(Duration::from_millis(15)),
            Err(_) => {
                let _ = reader.join();
                return None;
            }
        }
    };
    let buf = reader.join().unwrap_or_default();
    if status.success() {
        Some(buf)
    } else {
        None
    }
}

#[cfg(unix)]
fn iface_cidr(name: &str) -> String {
    let mut found = String::new();
    let _ = with_ifaddrs(|head| unsafe {
        let mut cur = head;
        while !cur.is_null() {
            let ifa = &*cur;
            if cstr_name(ifa.ifa_name) == name {
                if let Some(cidr) = v4_prefix(ifa.ifa_addr, ifa.ifa_netmask) {
                    found = cidr;
                    break;
                }
            }
            cur = ifa.ifa_next;
        }
    });
    found
}

#[cfg(not(unix))]
#[allow(dead_code)]
fn iface_cidr(_name: &str) -> String {
    String::new()
}

#[cfg(unix)]
fn first_global_cidr() -> (String, String) {
    let mut name = String::new();
    let mut cidr = String::new();
    let _ = with_ifaddrs(|head| unsafe {
        let mut cur = head;
        while !cur.is_null() {
            let ifa = &*cur;
            let flags = ifa.ifa_flags;
            let up = flags & (libc::IFF_UP as u32) != 0;
            let loopback = flags & (libc::IFF_LOOPBACK as u32) != 0;
            if up && !loopback {
                if let Some(got) = v4_prefix(ifa.ifa_addr, ifa.ifa_netmask) {
                    name = cstr_name(ifa.ifa_name);
                    cidr = got;
                    break;
                }
            }
            cur = ifa.ifa_next;
        }
    });
    (name, cidr)
}

#[cfg(not(unix))]
#[allow(dead_code)]
fn first_global_cidr() -> (String, String) {
    (String::new(), String::new())
}

#[cfg(unix)]
fn with_ifaddrs(f: impl FnOnce(*mut libc::ifaddrs)) -> Option<()> {
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return None;
        }
        f(head);
        libc::freeifaddrs(head);
    }
    Some(())
}

#[cfg(unix)]
unsafe fn cstr_name(ptr: *mut libc::c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(unix)]
unsafe fn v4_prefix(addr: *const libc::sockaddr, mask: *const libc::sockaddr) -> Option<String> {
    let ip = unsafe { sockaddr_ipv4(addr) }?;
    let mask = unsafe { sockaddr_ipv4(mask) };
    let text = match mask {
        Some(mask) => addr_cidr(ip, mask),
        None if go_global_unicast(ip) => ip.to_string(),
        None => String::new(),
    };
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

#[cfg(unix)]
unsafe fn sockaddr_ipv4(sa: *const libc::sockaddr) -> Option<Ipv4Addr> {
    if sa.is_null() {
        return None;
    }
    unsafe {
        if (*sa).sa_family as i32 != libc::AF_INET {
            return None;
        }
        let p = sa as *const u8;
        Some(Ipv4Addr::new(*p.add(4), *p.add(5), *p.add(6), *p.add(7)))
    }
}

pub(crate) fn ipv4_prefix(addr: u32, mask: u32) -> String {
    let ip = Ipv4Addr::new(
        addr as u8,
        (addr >> 8) as u8,
        (addr >> 16) as u8,
        (addr >> 24) as u8,
    );
    if !go_global_unicast(ip) {
        return String::new();
    }
    let mask = Ipv4Addr::new(
        mask as u8,
        (mask >> 8) as u8,
        (mask >> 16) as u8,
        (mask >> 24) as u8,
    );
    addr_cidr(ip, mask)
}

pub(crate) fn addr_cidr(ip: Ipv4Addr, mask: Ipv4Addr) -> String {
    if !go_global_unicast(ip) {
        return String::new();
    }
    match mask_prefix(mask) {
        Some(ones) => format!("{ip}/{ones}"),
        None => ip.to_string(),
    }
}

fn go_global_unicast(ip: Ipv4Addr) -> bool {
    !ip.is_unspecified()
        && !ip.is_loopback()
        && !ip.is_multicast()
        && !ip.is_link_local()
        && !ip.is_broadcast()
}

fn mask_prefix(mask: Ipv4Addr) -> Option<u32> {
    let bits = u32::from_be_bytes(mask.octets());
    let ones = bits.leading_ones();
    if ones == 0 {
        return None;
    }
    if ones == 32 || bits << ones == 0 {
        Some(ones)
    } else {
        None
    }
}

pub(crate) fn parse_route_interface(text: &str) -> String {
    for line in text.split('\n') {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim() != "interface" {
            continue;
        }
        return value.split_whitespace().next().unwrap_or("").to_string();
    }
    String::new()
}

pub(crate) fn parse_ifconfig_ipv4(text: &str) -> String {
    for line in text.split('\n') {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 2 || fields[0] != "inet" {
            continue;
        }
        let ip = usable_ipv4_text(fields[1].strip_prefix("addr:").unwrap_or(fields[1]));
        if !ip.is_empty() {
            return ip;
        }
    }
    String::new()
}

pub(crate) fn usable_ipv4_text(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let ip_text = text.split_once('/').map(|(ip, _)| ip).unwrap_or(text);
    let Some(parsed) = ip_text.parse::<std::net::IpAddr>().ok() else {
        return String::new();
    };
    let Some(ip4) = parsed_to_v4(parsed) else {
        return String::new();
    };
    if !go_global_unicast(ip4) {
        return String::new();
    }
    ip4.to_string()
}

fn parsed_to_v4(ip: std::net::IpAddr) -> Option<Ipv4Addr> {
    match ip {
        std::net::IpAddr::V4(v4) => Some(v4),
        std::net::IpAddr::V6(v6) => v6.to_ipv4(),
    }
}

#[cfg(windows)]
fn windows_local_ip(requested: &str) -> String {
    let requested = trim_iface(requested);
    let rows = ip_addr_rows();
    if !requested.is_empty() && !requested.eq_ignore_ascii_case("auto") {
        for row in &rows {
            let alias = alias_for_index(row.idx);
            if alias.eq_ignore_ascii_case(&requested) {
                return format_local_ip(&alias, &row.cidr);
            }
        }
        return String::new();
    }
    if let Some(idx) = best_interface_index() {
        for row in &rows {
            if row.idx == idx {
                return format_local_ip(&alias_for_index(idx), &row.cidr);
            }
        }
    }
    if let Some(row) = rows.first() {
        return format_local_ip(&alias_for_index(row.idx), &row.cidr);
    }
    String::new()
}

#[cfg(windows)]
struct IpRow {
    idx: u32,
    cidr: String,
}

#[cfg(windows)]
fn ip_addr_rows() -> Vec<IpRow> {
    let mut size: u32 = 0;
    unsafe {
        crate::util::win_call(
            "iphlpapi.dll",
            "GetIpAddrTable",
            &[0, &mut size as *mut u32 as usize, 0],
        );
    }
    if size < 4 || size > (1 << 20) {
        return Vec::new();
    }
    let mut buf = vec![0u8; size as usize];
    let r = unsafe {
        crate::util::win_call(
            "iphlpapi.dll",
            "GetIpAddrTable",
            &[buf.as_mut_ptr() as usize, &mut size as *mut u32 as usize, 0],
        )
    };
    if r != 0 || buf.len() < 4 {
        return Vec::new();
    }
    let n = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    const ROW: usize = 24;
    let mut rows = Vec::new();
    for i in 0..n {
        let off = 4 + i as usize * ROW;
        if off + 12 > buf.len() {
            break;
        }
        let addr = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
        let idx = u32::from_le_bytes(buf[off + 4..off + 8].try_into().unwrap());
        let mask = u32::from_le_bytes(buf[off + 8..off + 12].try_into().unwrap());
        let cidr = ipv4_prefix(addr, mask);
        if cidr.is_empty() {
            continue;
        }
        rows.push(IpRow { idx, cidr });
    }
    rows
}

#[cfg(windows)]
fn best_interface_index() -> Option<u32> {
    let mut idx: u32 = 0;
    let dest = (8u32 << 24) | (8 << 16) | (8 << 8) | 8;
    let r = unsafe {
        crate::util::win_call(
            "iphlpapi.dll",
            "GetBestInterface",
            &[dest as usize, &mut idx as *mut u32 as usize],
        )
    };
    if r != 0 || idx == 0 {
        None
    } else {
        Some(idx)
    }
}

#[cfg(windows)]
fn alias_for_index(idx: u32) -> String {
    let mut luid: u64 = 0;
    let r = unsafe {
        crate::util::win_call(
            "iphlpapi.dll",
            "ConvertInterfaceIndexToLuid",
            &[idx as usize, &mut luid as *mut u64 as usize],
        )
    };
    if r != 0 {
        return String::new();
    }
    let mut buf = [0u16; 256];
    let r = unsafe {
        crate::util::win_call(
            "iphlpapi.dll",
            "ConvertInterfaceLuidToAlias",
            &[
                &luid as *const u64 as usize,
                buf.as_mut_ptr() as usize,
                buf.len(),
            ],
        )
    };
    if r != 0 {
        return String::new();
    }
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_prefix_cases() {
        let addr = 172u32 | (19 << 8) | (66 << 16) | (187 << 24);
        let mask = 255u32 | (255 << 8) | (252 << 16);
        assert_eq!(ipv4_prefix(addr, mask), "172.19.66.187/22");
        let loopback = 127u32 | (1 << 24);
        assert_eq!(ipv4_prefix(loopback, 0xffff_ffff), "");
        assert_eq!(ipv4_prefix(0, 0), "");
        let link_local = 169u32 | (254 << 8) | (1 << 16) | (8 << 24);
        assert_eq!(ipv4_prefix(link_local, 0xffff_0000), "");
    }

    #[test]
    fn parse_route_interface_cases() {
        let text = "
   route to: default
destination: default
    gateway: 192.168.1.1
  interface: en0
      flags: <UP,GATEWAY,DONE,STATIC,PRCLONING,GLOBAL>
";
        assert_eq!(parse_route_interface(text), "en0");
        assert_eq!(parse_route_interface("interface:\n"), "");
    }

    #[test]
    fn parse_ifconfig_ipv4_cases() {
        let text = "
en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
	inet 169.254.22.8 netmask 0xffff0000 broadcast 169.254.255.255
	inet 10.1.2.3 netmask 0xffffff00 broadcast 10.1.2.255
";
        assert_eq!(parse_ifconfig_ipv4(text), "10.1.2.3");
        assert_eq!(usable_ipv4_text("169.254.1.1"), "");
        assert_eq!(usable_ipv4_text("10.0.0.8"), "10.0.0.8");
    }

    #[test]
    fn addr_cidr_skips_link_local() {
        assert_eq!(
            addr_cidr(Ipv4Addr::new(169, 254, 4, 5), Ipv4Addr::new(255, 255, 0, 0)),
            ""
        );
        assert_eq!(
            addr_cidr(
                Ipv4Addr::new(192, 168, 0, 20),
                Ipv4Addr::new(255, 255, 255, 0)
            ),
            "192.168.0.20/24"
        );
    }
}
