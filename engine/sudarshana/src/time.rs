//! The clock, for the routes that answer about now.

/// Now in UTC: year, month, day, hour, minute, second (whole seconds, as the Python's routes read datetime.now).
pub fn utc_now() -> (i32, i32, i32, i32, i32, i32) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    (y, m, d, (rem / 3600) as i32, (rem % 3600 / 60) as i32, (rem % 60) as i32)
}

/// The proleptic Gregorian date of a count of days from 1970-01-01 (H. Hinnant's civil_from_days).
pub fn civil_from_days(z: i64) -> (i32, i32, i32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((y + i64::from(m <= 2)) as i32, m as i32, d as i32)
}

#[cfg(test)]
mod tests {
    #[test]
    fn epoch_days() {
        assert_eq!(super::civil_from_days(0), (1970, 1, 1));
        assert_eq!(super::civil_from_days(20_424), (2025, 12, 2));
        assert_eq!(super::civil_from_days(-1), (1969, 12, 31));
    }
}
