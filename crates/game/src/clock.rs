//! The date and time on the wall, which only names of files and reports need.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

/// Seconds since 1970, the same everywhere.
pub fn since_1970() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

/// Local time.
pub fn now() -> Moment {
    #[cfg(windows)]
    {
        let mut t = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        Moment { year: t.wYear, month: t.wMonth, day: t.wDay, hour: t.wHour, minute: t.wMinute, second: t.wSecond }
    }
    #[cfg(unix)]
    {
        let seconds = since_1970() as libc::time_t;
        // SAFETY: all of it may be zero, and the system only fills it in.
        let mut t: libc::tm = unsafe { std::mem::zeroed() };
        if unsafe { libc::localtime_r(&seconds, &mut t) }.is_null() {
            return of(since_1970());
        }
        Moment { year: (t.tm_year + 1900) as u16, month: (t.tm_mon + 1) as u16, day: t.tm_mday as u16, hour: t.tm_hour as u16, minute: t.tm_min as u16, second: t.tm_sec as u16 }
    }
}

/// How far local time is ahead of UTC, in minutes.
pub fn offset_minutes() -> i32 {
    let m = now();
    let local = days(m.year.into(), m.month.into(), m.day.into()) * 1440 + i64::from(m.hour) * 60 + i64::from(m.minute);
    let ahead = local - since_1970() as i64 / 60;
    // To the quarter of an hour, which is what time zones go by.
    (ahead as f64 / 15.0).round() as i32 * 15
}

/// Days since 1970, by the usual calculation that starts years in March.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

#[cfg_attr(windows, allow(dead_code))]
pub fn of(seconds: u64) -> Moment {
    let (day, rest) = ((seconds / 86_400) as i64 + 719_468, seconds % 86_400);
    let (era, of_era) = (day.div_euclid(146_097), day.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let part = (5 * of_year + 2) / 153;
    let month = if part < 10 { part + 3 } else { part - 9 };
    Moment {
        year: (year + era * 400 + i64::from(month <= 2)) as u16,
        month: month as u16,
        day: (of_year - (153 * part + 2) / 5 + 1) as u16,
        hour: (rest / 3600) as u16,
        minute: (rest / 60 % 60) as u16,
        second: (rest % 60) as u16,
    }
}

/// For names of files. Sorting them by name sorts them by time.
pub fn stamp() -> String {
    let m = now();
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", m.year, m.month, m.day, m.hour, m.minute, m.second)
}

pub fn readable() -> String {
    let m = now();
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", m.year, m.month, m.day, m.hour, m.minute, m.second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_calendar() {
        assert_eq!(of(0), Moment { year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 });
        assert_eq!(of(951_782_399), Moment { year: 2000, month: 2, day: 28, hour: 23, minute: 59, second: 59 });
        assert_eq!(of(951_782_400), Moment { year: 2000, month: 2, day: 29, hour: 0, minute: 0, second: 0 });
        for day in (0..40_000).step_by(17) {
            let m = of(day * 86_400);
            assert_eq!(days(m.year.into(), m.month.into(), m.day.into()), day as i64);
        }
        assert!(offset_minutes().abs() <= 14 * 60);
    }
}
