use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Error;

/// A UTC instant with one-second precision, as used in SigV4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

impl Timestamp {
    /// The current time from the system clock.
    pub fn now() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self::from_unix(secs)
    }

    /// Converts seconds since the Unix epoch.
    pub fn from_unix(secs: u64) -> Self {
        let days = (secs / 86_400) as i64;
        let rem = secs % 86_400;
        let (year, month, day) = civil_from_days(days);
        Timestamp {
            year,
            month,
            day,
            hour: (rem / 3600) as u32,
            minute: (rem % 3600 / 60) as u32,
            second: (rem % 60) as u32,
        }
    }

    /// Parses the SigV4 `X-Amz-Date` form, e.g. `20130524T000000Z`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let bad = || Error::InvalidTimestamp(s.to_string());
        let b = s.as_bytes();
        if b.len() != 16 || b[8] != b'T' || b[15] != b'Z' {
            return Err(bad());
        }
        let num = |range: std::ops::Range<usize>| -> Result<u32, Error> {
            let part = &s[range];
            if !part.bytes().all(|c| c.is_ascii_digit()) {
                return Err(bad());
            }
            part.parse().map_err(|_| bad())
        };
        let t = Timestamp {
            year: i64::from(num(0..4)?),
            month: num(4..6)?,
            day: num(6..8)?,
            hour: num(9..11)?,
            minute: num(11..13)?,
            second: num(13..15)?,
        };
        let max_day = days_in_month(t.year, t.month);
        if t.month == 0 || t.month > 12 || t.day == 0 || t.day > max_day {
            return Err(bad());
        }
        if t.hour > 23 || t.minute > 59 || t.second > 59 {
            return Err(bad());
        }
        Ok(t)
    }

    /// `YYYYMMDD`, the date part of the credential scope.
    pub fn date_stamp(&self) -> String {
        format!("{:04}{:02}{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Display for Timestamp {
    /// Formats as `YYYYMMDDTHHMMSSZ`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Howard Hinnant's days-to-civil algorithm for the proleptic Gregorian
/// calendar.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m_signed = if mp < 10 { mp + 3 } else { mp - 9 };
    let m = m_signed as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_conversion() {
        assert_eq!(Timestamp::from_unix(0).to_string(), "19700101T000000Z");
        assert_eq!(
            Timestamp::from_unix(1_369_353_600).to_string(),
            "20130524T000000Z"
        );
        assert_eq!(
            Timestamp::from_unix(951_868_799).to_string(),
            "20000229T235959Z"
        );
        assert_eq!(
            Timestamp::from_unix(4_107_542_400).to_string(),
            "21000301T000000Z"
        );
    }

    #[test]
    fn parse_round_trip() {
        let t = Timestamp::parse("20240229T123456Z").unwrap();
        assert_eq!(t.to_string(), "20240229T123456Z");
        assert_eq!(t.date_stamp(), "20240229");
    }

    #[test]
    fn parse_rejects_invalid() {
        for s in [
            "",
            "20130524",
            "20130524T000000",
            "20130524 000000Z",
            "20231301T000000Z",
            "20230229T000000Z",
            "20230100T000000Z",
            "20230101T240000Z",
            "20230101T006000Z",
            "2023-1-01T000000Z",
            "+0230101T000000Z",
        ] {
            assert!(Timestamp::parse(s).is_err(), "{s:?} should be rejected");
        }
    }
}
