//! UTC dates used in evidence reports.
use crate::{Result, utc_date::calendar_date};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn date(elapsed: Duration) -> Result<String> {
    let (year, month, day) = calendar_date(elapsed.as_secs()).ok_or("UTC year exceeds 9999")?;
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

pub fn today() -> Result<String> {
    date(SystemTime::now().duration_since(UNIX_EPOCH)?)
}

fn rfc3339(elapsed: Duration) -> Result<String> {
    let seconds = elapsed.as_secs();
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    let mut stamp = format!("{}T{hour:02}:{minute:02}:{second:02}", date(elapsed)?);
    if elapsed.subsec_nanos() != 0 {
        let fraction = format!(".{:09}", elapsed.subsec_nanos());
        stamp.push_str(fraction.trim_end_matches('0'));
    }
    stamp.push('Z');
    Ok(stamp)
}

pub fn now() -> Result<String> {
    rfc3339(SystemTime::now().duration_since(UNIX_EPOCH)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_report_dates_and_subseconds() {
        for (secs, nanos, expected) in [
            (0, 0, "1970-01-01T00:00:00Z"),
            (951_782_400, 120_000_000, "2000-02-29T00:00:00.12Z"),
            (4_107_542_400, 1, "2100-03-01T00:00:00.000000001Z"),
            (253_402_300_799, 0, "9999-12-31T23:59:59Z"),
        ] {
            assert_eq!(rfc3339(Duration::new(secs, nanos)).unwrap(), expected);
        }
        assert!(date(Duration::from_secs(253_402_300_800)).is_err());
    }
}
