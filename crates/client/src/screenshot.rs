//! Saving screenshots, with Beta's file names and chat messages.

use crate::plug::Image;
use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::Path;

/// (year, month, day, hour, minute, second) in local time.
type DateTime = (u16, u16, u16, u16, u16, u16);

pub fn write_png(path: &Path, image: &Image) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let rgb: Vec<u8> = image.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), image.width, image.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(())
}

/// Save to `screenshots/` under `dir` and return the line to show in chat.
pub fn save_numbered(dir: &Path, image: &Image) -> String {
    let folder = dir.join("screenshots");
    let name = free_name(&stamp(local_time()), |name| folder.join(name).exists());
    match write_png(&folder.join(&name), image) {
        Ok(()) => format!("Saved screenshot as {name}"),
        Err(e) => format!("Failed to save: {e}"),
    }
}

/// Local time minus UTC at a moment, both in milliseconds. Summer time counts by that moment, not by today.
#[cfg(windows)]
pub fn utc_offset(at: i64) -> i64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn FileTimeToSystemTime(file: *const u64, system: *mut [u16; 8]) -> i32;
        fn SystemTimeToTzSpecificLocalTimeEx(zone: *const u8, utc: *const [u16; 8], local: *mut [u16; 8]) -> i32;
        fn SystemTimeToFileTime(system: *const [u16; 8], file: *mut u64) -> i32;
    }
    // File times count tenths of a microsecond from 1601.
    let Some(utc) = at.checked_add(11_644_473_600_000).and_then(|ms| u64::try_from(ms).ok()?.checked_mul(10_000)) else { return 0 };
    let (mut system, mut there, mut local) = ([0u16; 8], [0u16; 8], 0u64);
    // The one with Ex knows the rules of every year, as Java does, and not only those of this year.
    // SAFETY: FILETIME is 64 bits and SYSTEMTIME eight u16 values; no zone means the user's own.
    let ok = unsafe {
        FileTimeToSystemTime(&utc, &mut system) != 0
            && SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &system, &mut there) != 0
            && SystemTimeToFileTime(&there, &mut local) != 0
    };
    if ok { (local as i64 - utc as i64) / 10_000 } else { 0 }
}

/// None, because the standard library has no time zones.
#[cfg(not(windows))]
pub fn utc_offset(_at: i64) -> i64 {
    0
}

fn stamp((year, month, day, hour, minute, second): DateTime) -> String {
    format!("{year:04}-{month:02}-{day:02}_{hour:02}.{minute:02}.{second:02}")
}

/// The first name not taken: `stamp.png`, `stamp_2.png`, `stamp_3.png` and so on.
fn free_name(stamp: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = format!("{stamp}.png");
    let mut number = 1;
    while taken(&name) {
        number += 1;
        name = format!("{stamp}_{number}.png");
    }
    name
}

#[cfg(windows)]
fn local_time() -> DateTime {
    #[link(name = "kernel32")]
    extern "system" {
        /// Fills year, month, weekday, day, hour, minute, second and milliseconds.
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    // SAFETY: SYSTEMTIME is exactly eight u16 values, and the call only writes to it.
    unsafe { GetLocalTime(&mut t) };
    (t[0], t[1], t[3], t[4], t[5], t[6])
}

/// UTC, because the standard library has no time zones.
#[cfg(not(windows))]
fn local_time() -> DateTime {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // Days to a date in the proleptic Gregorian calendar, counting years from March.
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let m = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * m + 2) / 5 + 1;
    let month = if m < 10 { m + 3 } else { m - 9 };
    let year = year_of_era + era * 400 + (month <= 2) as u64;
    (year as u16, month as u16, day as u16, (rest / 3600) as u16, (rest / 60 % 60) as u16, (rest % 60) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_do_not_collide() {
        let stamp = stamp((2011, 7, 8, 9, 5, 3));
        assert_eq!(stamp, "2011-07-08_09.05.03");
        assert_eq!(free_name(&stamp, |_| false), "2011-07-08_09.05.03.png");
        let taken = ["2011-07-08_09.05.03.png", "2011-07-08_09.05.03_2.png"];
        assert_eq!(free_name(&stamp, |n| taken.contains(&n)), "2011-07-08_09.05.03_3.png");
    }

    #[test]
    fn offsets_are_those_of_a_time_zone() {
        for month in 0..12 {
            let offset = utc_offset(1_784_116_800_000 + month * 30 * 86_400_000);
            assert!(offset % 900_000 == 0 && offset.abs() <= 14 * 3_600_000, "{offset}");
        }
    }

    #[test]
    fn local_time_is_plausible() {
        let t = local_time();
        assert!(t.0 >= 2024 && (1..=12).contains(&t.1) && (1..=31).contains(&t.2) && t.3 < 24);
    }
}
