use chrono::{Days, Months, NaiveDate};

use crate::error::{Error, Result};

/// Advance `from` by `count` units of `unit`.
///
/// Month and year steps clamp to the end of the target month, so a task due on
/// the 31st recurring monthly lands on the 30th (or 28th/29th) rather than
/// skipping a month.
pub fn advance(from: NaiveDate, unit: &str, count: i32) -> Result<NaiveDate> {
    if count <= 0 {
        return Err(Error::Invalid("interval count must be positive".into()));
    }
    let count = count as u32;

    let next = match unit {
        "day" => from.checked_add_days(Days::new(count as u64)),
        "week" => from.checked_add_days(Days::new(count as u64 * 7)),
        "month" => from.checked_add_months(Months::new(count)),
        "year" => from.checked_add_months(Months::new(count * 12)),
        other => {
            return Err(Error::Invalid(format!(
                "unknown interval unit '{other}' (expected day, week, month, or year)"
            )))
        }
    };

    next.ok_or_else(|| Error::Invalid("recurrence date overflowed".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn advances_days_and_weeks() {
        assert_eq!(advance(d(2026, 1, 1), "day", 45).unwrap(), d(2026, 2, 15));
        assert_eq!(advance(d(2026, 1, 1), "week", 2).unwrap(), d(2026, 1, 15));
    }

    #[test]
    fn month_step_clamps_to_shorter_months() {
        assert_eq!(advance(d(2026, 1, 31), "month", 1).unwrap(), d(2026, 2, 28));
        assert_eq!(advance(d(2026, 3, 31), "month", 1).unwrap(), d(2026, 4, 30));
    }

    #[test]
    fn year_step_handles_leap_day() {
        assert_eq!(advance(d(2024, 2, 29), "year", 1).unwrap(), d(2025, 2, 28));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(advance(d(2026, 1, 1), "day", 0).is_err());
        assert!(advance(d(2026, 1, 1), "fortnight", 1).is_err());
    }
}
