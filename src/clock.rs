//! Wall clock in Unix seconds, the device's UTC offset, and the calendar breakdown.

#[cfg(not(target_arch = "wasm32"))]
pub fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// wasm has no SystemTime (it panics); miniquad's date::now() is JS Date there.
#[cfg(target_arch = "wasm32")]
pub fn now_unix_secs() -> u64 {
    macroquad::miniquad::date::now() as u64
}

/// Seconds east of UTC of the device's timezone at `unix` (DST included), or
/// `None` when the platform can't tell.
#[cfg(not(target_arch = "wasm32"))]
pub fn local_offset_secs(unix: u64) -> Option<i32> {
    use chrono::{Offset, TimeZone};
    let at = chrono::Local
        .timestamp_opt(i64::try_from(unix).ok()?, 0)
        .single()?;
    Some(at.offset().fix().local_minus_utc())
}

#[cfg(target_arch = "wasm32")]
pub fn local_offset_secs(unix: u64) -> Option<i32> {
    crate::web::utc_offset_minutes(unix).map(|m| m * 60)
}

/// `unix` shifted by `offset_secs`, for feeding a local time into [`civil_from_unix`].
pub fn shift(unix: u64, offset_secs: i32) -> u64 {
    unix.saturating_add_signed(i64::from(offset_secs))
}

/// Unix seconds -> (year, month, day, hour, minute, second) in UTC.
pub fn civil_from_unix(secs: u64) -> (u32, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, rem / 3_600, (rem % 3_600) / 60, rem % 60)
}

/// Days since 1970-01-01 -> (year, month, day), proleptic Gregorian (Howard Hinnant's
/// civil_from_days).
fn civil_from_days(z: i64) -> (u32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as u32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_match_known_unix_times() {
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(civil_from_unix(86_399), (1970, 1, 1, 23, 59, 59));
        assert_eq!(civil_from_unix(86_400), (1970, 1, 2, 0, 0, 0));
        // 2000-02-29 (leap day) and 2038-01-19 03:14:07 (i32::MAX).
        assert_eq!(civil_from_unix(951_782_400), (2000, 2, 29, 0, 0, 0));
        assert_eq!(civil_from_unix(2_147_483_647), (2038, 1, 19, 3, 14, 7));
        // 2024-12-31 23:59:59 UTC.
        assert_eq!(civil_from_unix(1_735_689_599), (2024, 12, 31, 23, 59, 59));
    }
}
