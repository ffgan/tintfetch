use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use super::format;
use super::parse;
use super::parse_host;
use super::smbios;
use super::state;

static FIXTURE: Mutex<()> = Mutex::new(());

struct Restore {
    root: String,
    io_ms: u64,
}

impl Restore {
    fn swap(root: &str, io_ms: u64) -> Self {
        let saved = Self {
            root: state::sys_root(),
            io_ms: state::io_sample_ms(),
        };
        state::set_sys_root(root);
        state::set_io_sample_ms(io_ms);
        saved
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        state::set_sys_root(&self.root);
        state::set_io_sample_ms(self.io_ms);
    }
}

fn temp_tree() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tintfetch-ffmod-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn parsers() {
    let dns = parse::parse_dns(
        "# comment\nnameserver 1.1.1.1\nnameserver 2606:4700:4700::1111 # quad9\n",
    );
    assert_eq!(dns, ["1.1.1.1", "2606:4700:4700::1111"]);
    let (a, b, c) = parse::parse_loadavg("0.15 0.10 0.08 1/123 99").unwrap();
    assert_eq!(parse::format_loadavg(a, b, c), "0.15, 0.10, 0.08");
    let (agg, cores) = parse::parse_cpu_stat(
        "cpu  100 0 50 1000 10 5 5 0\ncpu0 40 0 20 400 4 2 2 0\ncpu1 60 0 30 600 6 3 3 0\n",
    )
    .unwrap();
    assert_eq!(cores.len(), 2);
    let next = parse::CpuSample {
        in_use: agg.in_use + 25,
        total: agg.total + 100,
    };
    assert_eq!(parse::usage_percent(agg, next), "25%");
    let cards = parse::parse_sound_cards(
        " 0 [PCH            ]: HDA-Intel - HDA Intel PCH\n                      ALC255 Analog\n",
    );
    assert_eq!(cards, ["HDA Intel PCH"]);
    let links =
        parse::parse_wireless("Inter-| sta-\n face | tus\nwlp3s0: 0000   70.  -40.  -256\n");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].iface, "wlp3s0");
    assert_eq!(links[0].quality, "70");
    let (read, write) = parse::parse_disk_stat("123 0 456 0 789 0 1000 0").unwrap();
    assert_eq!(read, 456 * 512);
    assert_eq!(write, 1000 * 512);
    let kb = parse::parse_keyboards("N: Name=\"AT Translated Set 2 keyboard\"\nH: Handlers=sysrq kbd event0\nB: EV=120013\nB: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe\n\nN: Name=\"Power Button\"\nH: Handlers=kbd event1\nB: EV=3\nB: KEY=0\n\n");
    assert_eq!(kb, ["AT Translated Set 2 keyboard"]);
    let stat =
        parse::parse_proc_stat("12 (my proc) S 1 1 1 0 -1 4202496 0 0 0 0 10 5 0 0 20 0 3 0 0")
            .unwrap();
    assert_eq!(stat.name, "my proc");
    assert_eq!(stat.cpu, 15);
    assert_eq!(stat.threads, 3);
    assert!(!stat.kernel());
    assert_eq!(format::format_bytes(8192 * 1024 * 1024), "8 GiB");
    assert_eq!(
        parse::brightness_percent("80", "100", "intel_backlight"),
        "80% [intel_backlight]"
    );
    assert_eq!(parse::color_fg_bg("15;0"), "fg #ffffff / bg #000000");
    assert_eq!(
        parse::clean_uri("'file:///usr/share/bg.jpg'"),
        "/usr/share/bg.jpg"
    );
    assert_eq!(parse::systemd_version("systemd 255 (255.4)\n+PAM\n"), "255");
    assert_eq!(parse::parse_libc("glibc 2.39", ""), "glibc 2.39");
    let mem = parse::parse_dmidecode_memory("Handle 0x0001\n\tSize: 8 GB\n\tLocator: DIMM A\n\tType: DDR4\n\tSpeed: 3200 MT/s\n\tManufacturer: Samsung\n");
    assert_eq!(mem.len(), 1);
    assert!(mem[0].contains("8 GB"));
    assert!(mem[0].contains("Samsung"));
    assert_eq!(smbios::chassis_type(9), "Laptop");
    assert_eq!(smbios::chassis_type(0x89), "Laptop");
}

#[test]
fn boot_and_memory() {
    let desc = ['B' as u16, 'o' as u16, 'o' as u16, 't' as u16];
    let mut body = vec![0u8; 6 + desc.len() * 2 + 2];
    body[0..4].copy_from_slice(&1u32.to_le_bytes());
    for (i, c) in desc.iter().enumerate() {
        body[6 + i * 2..6 + i * 2 + 2].copy_from_slice(&c.to_le_bytes());
    }
    let mut file = vec![1, 0, 0, 0];
    file.extend(body);
    assert_eq!(parse::parse_boot_name(&file), "Boot");
    let current = [0u8, 0, 0, 0, 0x34, 0x12];
    assert_eq!(parse::parse_boot_order(&current), Some(0x1234));
    assert_eq!(parse::parse_secure_boot(&[0, 0, 0, 0, 1]), Some(true));

    let mut dev = vec![0u8; 0x22];
    dev[0] = 17;
    dev[1] = 0x22;
    dev[0x0C..0x0E].copy_from_slice(&8192u16.to_le_bytes());
    dev[0x0E] = 0x09;
    dev[0x10] = 1;
    dev[0x12] = 0x1A;
    dev[0x15..0x17].copy_from_slice(&3200u16.to_le_bytes());
    dev[0x17] = 2;
    let mut raw = dev;
    raw.extend_from_slice(b"DIMM A\x00Samsung\x00\x00");
    raw.extend_from_slice(&[127, 4, 0, 0, 0, 0]);
    let lines = smbios::parse_memory_devices(&raw);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("8 GiB"), "{}", lines[0]);
    assert!(lines[0].contains("DDR4-3200"), "{}", lines[0]);
    assert!(lines[0].contains("Samsung"), "{}", lines[0]);
}

#[test]
fn edid_name() {
    let mut edid = vec![0u8; 128];
    edid[0] = 0x00;
    edid[1] = 0xFF;
    edid[21] = 60;
    edid[22] = 34;
    edid[54] = 0;
    edid[55] = 0;
    edid[56] = 0;
    edid[57] = 0xFC;
    edid[59..59 + b"Dell U2720\n  ".len()].copy_from_slice(b"Dell U2720\n  ");
    let (name, w, h) = parse::parse_edid(&edid);
    assert_eq!(name, "Dell U2720");
    assert_eq!(w, 600);
    assert_eq!(h, 340);
}

#[test]
fn cpu_cache_fixture() {
    let _guard = FIXTURE.lock().unwrap_or_else(|e| e.into_inner());
    let root = temp_tree();
    let base = root.join("sys/devices/system/cpu/cpu0/cache/index0");
    fs::create_dir_all(&base).unwrap();
    fs::write(base.join("level"), "1\n").unwrap();
    fs::write(base.join("size"), "32K\n").unwrap();
    fs::write(base.join("type"), "Data\n").unwrap();
    fs::write(base.join("shared_cpu_list"), "0\n").unwrap();
    let other = root.join("sys/devices/system/cpu/cpu1/cache/index0");
    fs::create_dir_all(&other).unwrap();
    for name in ["level", "size", "type"] {
        fs::copy(base.join(name), other.join(name)).unwrap();
    }
    fs::write(other.join("shared_cpu_list"), "1\n").unwrap();
    let _restore = Restore::swap(&root.to_string_lossy(), state::io_sample_ms());
    assert_eq!(super::cpu_cache(), "L1: 2x 32 KiB (D)");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn host_parsers() {
    let got = parse_host::parse_dns_list("1.1.1.1, 8.8.8.8; 2606:4700:4700::1111");
    assert_eq!(got.len(), 3);
    assert_eq!(got[2], "2606:4700:4700::1111");
    let (a, b, c) = parse_host::parse_brace_loadavg("{ 1.50 0.80 0.40 }").unwrap();
    assert_eq!(parse::format_loadavg(a, b, c), "1.50, 0.80, 0.40");
    let sample = parse_host::parse_cp_time("10 1 5 2 82").unwrap();
    assert_eq!(sample.in_use, 18);
    assert_eq!(sample.total, 100);
    let links = parse_host::parse_netstat_ib("Name Mtu Network Address Ipkts Ierrs Ibytes Opkts Oerrs Obytes Coll\nen0 1500 <Link> aa 1 0 2048 1 0 1024 0\nlo0 16384 <Link> 1 0 10 1 0 10 0\n");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].name, "en0");
    assert_eq!(links[0].rx, 2048);
    assert_eq!(links[0].tx, 1024);
    let rates = parse_host::parse_iostat("device r/s w/s kr/s kw/s\nada0 1 2 4 8\n");
    assert_eq!(rates.len(), 1);
    assert_eq!(rates[0].name, "ada0");
    assert_eq!(rates[0].read, 4.0 * 1024.0);
    assert_eq!(rates[0].write, 8.0 * 1024.0);
    let mac =
        parse_host::parse_iostat("              disk0\n    KB/t tps  MB/s\n   0.00   0  1.00\n");
    assert_eq!(mac.len(), 1);
    assert!(mac[0].combined);
    assert_eq!(mac[0].read, 1024.0 * 1024.0);
    let disks = parse_host::parse_diskutil("**********\nWhole: Yes\nVirtual: No\nDevice / Media Name: APPLE SSD\nDisk Size: 500.3 GB (1048576 Bytes)\n");
    assert_eq!(disks, ["APPLE SSD (1 MiB)"]);
    let geom = parse_host::parse_geom_disk(
        "Geom name: ada0\nMediasize: 1048576 (1M)\ndescr: Samsung SSD\n",
    );
    assert_eq!(geom, ["Samsung SSD ada0 (1 MiB)"]);
    let cams = parse_host::parse_camcontrol("<Samsung SSD 860> at scbus0 (ada0,pass0)\n");
    assert_eq!(cams, ["Samsung SSD 860"]);
    let wifi = parse_host::parse_netsh_wifi(
        "Name : Wi-Fi\nState : connected\nSSID : Home\nSignal : 90%\n",
    );
    assert_eq!(wifi, ["Home (90%)"]);
    assert_eq!(
        parse_host::parse_airport_ssid("Current Wi-Fi Network: Cafe"),
        "Cafe"
    );
    assert_eq!(
        parse_host::parse_airport_ssid("You are not associated with an AirPort network."),
        ""
    );
    assert_eq!(
        parse_host::clean_pnp_desc(r"@keyboard.inf,%std%;USB Keyboard"),
        "USB Keyboard"
    );
    assert!(parse_host::looks_like_gamepad("Xbox Wireless Controller"));
    assert_eq!(parse_host::apple_chassis("MacBookPro18,3"), "Laptop");
    let (vendor, model, board) = parse_host::parse_ioreg_platform("\"manufacturer\" = <\"Apple Inc.\">\n\"model\" = <4d6163426f6f6b50726f31382c33>\n\"board-id\" = <\"Mac-ABC\">\n");
    assert_eq!(vendor, "Apple Inc.");
    assert_eq!(model, "MacBookPro18,3");
    assert_eq!(board, "Mac-ABC");
    let mem = parse_host::format_memory_profile("Memory:\n\n    BANK 0:\n\n      Size: 8 GB\n      Type: DDR4\n      Speed: 3200 MHz\n      Manufacturer: Samsung\n");
    assert_eq!(mem, ["8 GB DDR4-3200 (Samsung)"]);
    let cache = parse_host::cache_from_sysctl(4, 32 * 1024, 32 * 1024, 256 * 1024, 8 * 1024 * 1024);
    assert!(cache.contains("L1:"), "{cache}");
    assert!(cache.contains("4x"), "{cache}");
    assert!(cache.contains("L3:"), "{cache}");
    let top = parse_host::parse_ps_top(" 20.0 WindowServer\n  1.0 kernel_task\n  0.4 Finder\n");
    assert_eq!(top, ["WindowServer", "Finder"]);
    let (n, threads, have) = parse_host::parse_ps_count("launchd 2\nFinder 4\n");
    assert_eq!(n, 2);
    assert_eq!(threads, 6);
    assert!(have);
    let board_body = {
        let mut body = vec![2u8, 8, 0, 0, 1, 2, 3, 0];
        body.extend_from_slice(b"Vendor\x00Board\x00v1\x00\x00");
        body
    };
    let chassis_body = {
        let mut body = vec![3u8, 6, 0, 0, 1, 9];
        body.extend_from_slice(b"Frame\x00\x00");
        body
    };
    let mut table = board_body;
    table.extend(chassis_body);
    let id = smbios::parse_smbios_ids(&table);
    assert_eq!(id.board(), "Vendor Board v1");
    assert_eq!(id.chassis(), "Laptop Frame");
    let snd = parse_host::parse_sndstat("pcm0: <Realtek ALC1220> (play) default\n");
    assert_eq!(snd, ["Realtek ALC1220 (default)"]);
    let ssid = parse_host::parse_ifconfig_ssid("wlan0: flags=8843\n\tssid Home\n");
    assert_eq!(ssid, ["Home (wlan0)"]);
}

#[test]
fn disk_io_totals() {
    let _guard = FIXTURE.lock().unwrap_or_else(|e| e.into_inner());
    let root = temp_tree();
    let base = root.join("sys/block/sda/device");
    fs::create_dir_all(&base).unwrap();
    fs::write(base.join("model"), "Samsung SSD\n").unwrap();
    fs::write(root.join("sys/block/sda/size"), "2048\n").unwrap();
    fs::write(root.join("sys/block/sda/stat"), "0 0 100 0 0 0 50 0\n").unwrap();
    let _restore = Restore::swap(&root.to_string_lossy(), 0);
    assert_eq!(super::physical_disk(), "Samsung SSD sda (1 MiB)");
    assert_eq!(super::disk_io(), "Samsung SSD sda: 50 KiB (R) - 25 KiB (W)");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn host_loadavg() {
    let _guard = FIXTURE.lock().unwrap_or_else(|e| e.into_inner());
    if fs::metadata("/proc/loadavg").is_err() {
        return;
    }
    assert_eq!(state::sys_root(), "/");
    let got = super::loadavg();
    assert_eq!(got.matches(',').count(), 2, "{got}");
}
