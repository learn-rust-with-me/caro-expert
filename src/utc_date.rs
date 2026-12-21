/// Gregorian year, month and day for a Unix timestamp, through year 9999.
pub fn calendar_date(seconds: u64) -> Option<(u64, u64, u64)> {
    let mut days = seconds / 86_400;
    if days > 2_932_896 {
        return None;
    }
    // Every 400 Gregorian years contain exactly 146097 days.
    let mut year = 1970 + 400 * (days / 146_097);
    days %= 146_097;
    loop {
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let year_len = 365 + u64::from(leap);
        if days < year_len {
            let months = [
                31,
                28 + u64::from(leap),
                31,
                30,
                31,
                30,
                31,
                31,
                30,
                31,
                30,
                31,
            ];
            for (month, length) in months.into_iter().enumerate() {
                if days < length {
                    return Some((year, month as u64 + 1, days + 1));
                }
                days -= length;
            }
            unreachable!("days lies within the selected year");
        }
        days -= year_len;
        year += 1;
    }
}
