//! June pride-month animation.

use std::io::IsTerminal;
use std::time::{SystemTime, UNIX_EPOCH};

use super::color::ColorProfile;
use super::config::{cache_path, Config};
use super::presets;

const PRIDE_ASCII: &str = "\
.======================================================.\n\
| .  .              .__       .     .  .       , .   | |\n\
| |__| _.._ ._   .  [__)._.* _| _   |\\/| _ ._ -+-|_  | |\n\
| |  |(_][_)[_)\\_|  |   [  |(_](/,  |  |(_)[ ) | [ ) * |\n\
|        |  |  ._|                                     |\n\
'======================================================'\n\
";

const PRIDE_ASCII_SMALL: &str = "\
.====================.\n\
| Happy Pride Month! |\n\
'===================='\n\
";

const NAMES: [&str; 8] = [
    "rainbow",
    "transgender",
    "bisexual",
    "pansexual",
    "lesbian",
    "nonbinary",
    "asexual",
    "progress",
];

pub fn should_pride(cfg: &Config, force: bool, now: SystemTime) -> bool {
    if cfg.pride_month_disable {
        return false;
    }
    if force {
        return true;
    }
    let (year, month, _) = civil_utc(now);
    if month != 6 {
        return false;
    }
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return false;
    }
    let Ok(path) = cache_path(&format!("animation-displayed-{year}")) else {
        return true;
    };
    std::fs::metadata(path).is_err()
}

pub fn mark_pride_shown(now: SystemTime) {
    let (year, _, _) = civil_utc(now);
    let Ok(path) = cache_path(&format!("animation-displayed-{year}")) else {
        return;
    };
    if let Some(parent) = std::path::Path::new(&path).parent() {
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let _ = std::fs::write(path, "1\n");
}

pub fn pride(mode: &str) {
    let term = std::io::stdout().is_terminal();
    let text = if term { PRIDE_ASCII } else { PRIDE_ASCII_SMALL };
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    let frames = if term { NAMES.len() } else { 1 };
    for frame in 0..frames {
        if frame > 0 {
            print!("\u{1b}[{}A", lines.len());
        }
        let Some(profile) = presets::presets().get(NAMES[frame % NAMES.len()]) else {
            println!("{text}");
            break;
        };
        let spread = match profile.with_length(lines.len()) {
            Ok(spread) => spread,
            Err(_) => {
                println!("{text}");
                break;
            }
        };
        print_frame(&lines, &spread, mode);
        if frame + 1 < frames {
            std::thread::sleep(std::time::Duration::from_millis(90));
        }
    }
    println!();
    println!("Happy pride month!");
    println!("(You can always view the animation again with `tintfetch --june`)");
    println!();
}

fn print_frame(lines: &[&str], spread: &ColorProfile, mode: &str) {
    for (i, line) in lines.iter().enumerate() {
        println!("{}{}\u{1b}[0m", spread.colors[i].ansi(mode, true), line);
    }
}

fn civil_utc(now: SystemTime) -> (i32, u32, u32) {
    civil_from_days(unix_days(now))
}

/// Whole UTC days since the Unix epoch, rounded toward negative infinity.
fn unix_days(now: SystemTime) -> i64 {
    match now.duration_since(UNIX_EPOCH) {
        Ok(duration) => (duration.as_secs() / 86400) as i64,
        Err(err) => {
            let duration = err.duration();
            let secs = duration.as_secs();
            let partial = secs % 86400 != 0 || duration.subsec_nanos() != 0;
            let mut days = (secs / 86400) as i64;
            if partial {
                days += 1;
            }
            -days
        }
    }
}

/// Howard Hinnant's civil-from-days, UTC.
fn civil_from_days(mut z: i64) -> (i32, u32, u32) {
    z += 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}
