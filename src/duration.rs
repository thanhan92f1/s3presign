use crate::Error;

/// Parses an expiry such as `900`, `90s`, `15m`, `12h` or `7d` into seconds.
pub fn parse_duration(s: &str) -> Result<u64, Error> {
    let bad = || Error::InvalidDuration(s.to_string());
    let s_trim = s.trim();
    let (digits, unit) = match s_trim.find(|c: char| !c.is_ascii_digit()) {
        Some(i) => s_trim.split_at(i),
        None => (s_trim, ""),
    };
    if digits.is_empty() {
        return Err(bad());
    }
    let n: u64 = digits.parse().map_err(|_| bad())?;
    let mult = match unit {
        "" | "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(bad()),
    };
    n.checked_mul(mult).ok_or_else(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units() {
        assert_eq!(parse_duration("900").unwrap(), 900);
        assert_eq!(parse_duration("90s").unwrap(), 90);
        assert_eq!(parse_duration("15m").unwrap(), 900);
        assert_eq!(parse_duration("12h").unwrap(), 43_200);
        assert_eq!(parse_duration(" 7d ").unwrap(), 604_800);
    }

    #[test]
    fn rejects_garbage() {
        for s in [
            "",
            "m",
            "1.5h",
            "10w",
            "-5",
            "1h30m",
            "99999999999999999999",
        ] {
            assert!(parse_duration(s).is_err(), "{s:?} should be rejected");
        }
    }
}
