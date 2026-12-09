//! Parsing and formatting of times and durations, and conversions between
//! instants and local dates. All functions are pure; every error is an
//! [`Error::Validation`] whose message can be shown next to the input field.

use chrono::offset::LocalResult;
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};

use crate::error::{Error, Result};

/// Local calendar date of an instant.
pub fn local_date<Tz: TimeZone>(t: DateTime<Utc>, tz: &Tz) -> NaiveDate {
    t.with_timezone(tz).date_naive()
}

/// First instant of a local date. If local midnight does not exist (DST gap),
/// this is the first instant after it that does; if it is ambiguous, the
/// earlier one.
pub fn start_of_day_utc<Tz: TimeZone>(date: NaiveDate, tz: &Tz) -> DateTime<Utc> {
    let midnight = date.and_time(NaiveTime::MIN);
    match tz.from_local_datetime(&midnight) {
        LocalResult::Single(t) => t.with_timezone(&Utc),
        LocalResult::Ambiguous(earlier, _) => earlier.with_timezone(&Utc),
        LocalResult::None => {
            // The clock jumps over midnight. Find the first second whose local
            // date has reached `date`; UTC offsets are always within a day, so
            // the answer lies within a day and a bit of "midnight read as UTC".
            let guess = midnight.and_utc().timestamp();
            let reached = |secs: i64| {
                DateTime::from_timestamp(secs, 0).is_some_and(|t| local_date(t, tz) >= date)
            };
            let (mut low, mut high) = (guess - 26 * 3600, guess + 26 * 3600);
            while low < high {
                let middle = low + (high - low) / 2;
                if reached(middle) {
                    high = middle;
                } else {
                    low = middle + 1;
                }
            }
            DateTime::from_timestamp(low, 0).unwrap_or_else(|| midnight.and_utc())
        }
    }
}

/// Local date and time of day to an instant. An ambiguous time (autumn DST)
/// gives the earlier instant; a time that does not exist (spring DST gap) is
/// an error.
pub fn local_to_utc<Tz: TimeZone>(
    date: NaiveDate,
    time: NaiveTime,
    tz: &Tz,
) -> Result<DateTime<Utc>> {
    match tz.from_local_datetime(&date.and_time(time)) {
        LocalResult::Single(t) => Ok(t.with_timezone(&Utc)),
        LocalResult::Ambiguous(earlier, _) => Ok(earlier.with_timezone(&Utc)),
        LocalResult::None => Err(Error::validation(format!(
            "{} does not exist on {} (daylight saving time).",
            time.format("%H:%M"),
            date.format("%Y-%m-%d"),
        ))),
    }
}

/// Start and end for a manual entry given one date and two times of day.
/// An end after the start is on the same day; an end before the start is on
/// the next day; equal times are an error.
pub fn resolve_manual_times<Tz: TimeZone>(
    date: NaiveDate,
    start: NaiveTime,
    end: NaiveTime,
    tz: &Tz,
) -> Result<(DateTime<Utc>, DateTime<Utc>)> {
    if start == end {
        return Err(Error::validation("Start and end are the same."));
    }
    let end_date = if end > start {
        date
    } else {
        date.checked_add_days(Days::new(1))
            .ok_or_else(|| Error::validation("The date is out of range."))?
    };
    let start_utc = local_to_utc(date, start, tz)?;
    let end_utc = local_to_utc(end_date, end, tz)?;
    if end_utc <= start_utc {
        return Err(Error::validation("End must be after start."));
    }
    Ok((start_utc, end_utc))
}

/// Monday of the week containing `date`.
pub fn week_start(date: NaiveDate) -> NaiveDate {
    let days_since_monday = u64::from(date.weekday().num_days_from_monday());
    date.checked_sub_days(Days::new(days_since_monday))
        .unwrap_or(date)
}

/// `start + seconds`, or an error when the result cannot be represented.
pub fn add_seconds(start: DateTime<Utc>, seconds: i64) -> Result<DateTime<Utc>> {
    TimeDelta::try_seconds(seconds)
        .and_then(|delta| start.checked_add_signed(delta))
        .ok_or_else(|| Error::validation("The duration is too long."))
}

/// Reads a time of day typed by the user: `9`, `930`, `0930`, `9:30`, `9.30`.
pub fn parse_time_of_day(input: &str) -> Result<NaiveTime> {
    let text = input.trim();
    time_of_day(text).ok_or_else(|| {
        Error::validation(format!(
            "Could not read \"{text}\" as a time. Try 9, 930 or 09:30."
        ))
    })
}

fn time_of_day(text: &str) -> Option<NaiveTime> {
    let (hour, minute) = match text.split_once([':', '.']) {
        Some((hour, minute)) => {
            if !(1..=2).contains(&hour.len()) || minute.len() != 2 {
                return None;
            }
            (digits(hour)?, digits(minute)?)
        }
        None => match text.len() {
            1 | 2 => (digits(text)?, 0),
            3 | 4 => {
                let (hour, minute) = text.split_at_checked(text.len() - 2)?;
                (digits(hour)?, digits(minute)?)
            }
            _ => return None,
        },
    };
    NaiveTime::from_hms_opt(u32::try_from(hour).ok()?, u32::try_from(minute).ok()?, 0)
}

/// A non-empty run of ASCII digits as a number. `None` for anything else,
/// including numbers too large for an `i64`.
fn digits(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Reads a duration typed by the user and returns whole seconds, always more
/// than zero: `1:30`, `1:30:15`, `90m`, `1h 30m`, `45 min`, `0.25h`, or a
/// plain number of hours such as `2`, `1.5` or `1,5`.
pub fn parse_duration(input: &str) -> Result<i64> {
    let text = input.trim();
    let unreadable = || {
        Error::validation(format!(
            "Could not read \"{text}\" as a duration. Try 1:30, 1.5 or 1h 30m."
        ))
    };
    let not_positive = || Error::validation("Duration must be greater than zero.");

    let cleaned = text.to_lowercase().replace(',', ".");
    // A readable negative duration gets the more helpful message.
    if let Some(rest) = cleaned.strip_prefix('-') {
        return match duration_seconds(rest.trim_start()) {
            Some(_) => Err(not_positive()),
            None => Err(unreadable()),
        };
    }
    match duration_seconds(&cleaned) {
        Some(seconds) if seconds > 0 => Ok(seconds),
        Some(_) => Err(not_positive()),
        None => Err(unreadable()),
    }
}

/// The non-negative duration written in `text`, or `None` if unreadable.
fn duration_seconds(text: &str) -> Option<i64> {
    if text.contains(':') {
        clock_duration(text)
    } else if text.bytes().any(|b| b.is_ascii_alphabetic()) {
        unit_duration(text)
    } else {
        decimal_times(text, 3600)
    }
}

/// `H:MM` or `H:MM:SS`.
fn clock_duration(text: &str) -> Option<i64> {
    let mut parts = text.split(':');
    let hours = digits(parts.next()?)?;
    let minutes = two_digits_below_sixty(parts.next()?)?;
    let seconds = match parts.next() {
        Some(part) => two_digits_below_sixty(part)?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    hours.checked_mul(3600)?.checked_add(minutes * 60 + seconds)
}

fn two_digits_below_sixty(text: &str) -> Option<i64> {
    if text.len() != 2 {
        return None;
    }
    digits(text).filter(|value| *value < 60)
}

/// A number followed by a unit, one or more times: hours, then minutes, then
/// seconds. Only hours may have decimals.
fn unit_duration(text: &str) -> Option<i64> {
    let mut rest = text;
    let mut total: i64 = 0;
    let mut last_rank = 0;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let number_len = rest
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(rest.len());
        let (number, after_number) = rest.split_at(number_len);
        let after_number = after_number.trim_start();
        let unit_len = after_number
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(after_number.len());
        let (unit, after_unit) = after_number.split_at(unit_len);

        let (rank, seconds) = match unit {
            "h" => (1, decimal_times(number, 3600)?),
            "m" | "min" => (2, digits(number)?.checked_mul(60)?),
            "s" => (3, digits(number)?),
            _ => return None,
        };
        if rank <= last_rank {
            return None;
        }
        last_rank = rank;
        total = total.checked_add(seconds)?;
        rest = after_unit;
    }
    (last_rank > 0).then_some(total)
}

/// A non-negative decimal number such as `2`, `1.5` or `.25`, multiplied by
/// `factor` and rounded to a whole number. Done in integers so that the
/// result is exact.
fn decimal_times(text: &str, factor: i64) -> Option<i64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    if text.contains('.') && fraction.is_empty() {
        return None;
    }
    let whole = if whole.is_empty() { 0 } else { digits(whole)? };
    let fraction_part = if fraction.is_empty() {
        0
    } else {
        if fraction.len() > 9 {
            return None;
        }
        let scale = 10_i64.pow(u32::try_from(fraction.len()).ok()?);
        (digits(fraction)?.checked_mul(factor)? + scale / 2) / scale
    };
    whole.checked_mul(factor)?.checked_add(fraction_part)
}

/// `1:05:09`, `0:00:07`, `12:00:00`. Negative input is shown as zero.
pub fn format_hms(seconds: i64) -> String {
    let seconds = seconds.max(0);
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

/// `1:05`, `0:00`. Seconds are truncated. Negative input is shown as zero.
pub fn format_hm(seconds: i64) -> String {
    let seconds = seconds.max(0);
    format!("{}:{:02}", seconds / 3600, seconds % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use chrono::FixedOffset;
    use chrono_tz::Europe::Stockholm;

    use super::*;

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn time(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    fn utc(text: &str) -> DateTime<Utc> {
        chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
            .unwrap()
            .and_utc()
    }

    fn plus_one() -> FixedOffset {
        FixedOffset::east_opt(3600).unwrap()
    }

    fn message<T: std::fmt::Debug>(result: Result<T>) -> String {
        match result {
            Err(Error::Validation(message)) => message,
            other => panic!("expected a validation error, got {other:?}"),
        }
    }

    #[test]
    fn time_of_day_examples() {
        let cases = [
            ("9", (9, 0)),
            ("09", (9, 0)),
            ("0", (0, 0)),
            ("17", (17, 0)),
            ("23", (23, 0)),
            ("930", (9, 30)),
            ("0930", (9, 30)),
            ("1745", (17, 45)),
            ("000", (0, 0)),
            ("2359", (23, 59)),
            ("9:30", (9, 30)),
            ("09:30", (9, 30)),
            ("9.30", (9, 30)),
            ("09.30", (9, 30)),
            ("0:00", (0, 0)),
            ("23:59", (23, 59)),
            ("  9:30  ", (9, 30)),
        ];
        for (input, (hour, minute)) in cases {
            assert_eq!(
                parse_time_of_day(input).unwrap(),
                time(hour, minute),
                "{input}"
            );
        }
    }

    #[test]
    fn time_of_day_errors() {
        for input in [
            "24", "9:60", "12345", "9:3", "abc", "", "  ", "25:00", "2400", "960", "9:30:00", "9:",
            ":30", "-9", "+9", "9 30", "9:3o", "123:00", "٩",
        ] {
            assert!(parse_time_of_day(input).is_err(), "{input:?}");
        }
        assert_eq!(
            message(parse_time_of_day(" 25:00 ")),
            "Could not read \"25:00\" as a time. Try 9, 930 or 09:30."
        );
    }

    #[test]
    fn duration_examples() {
        let cases = [
            ("1:30", 5400),
            ("0:45", 2700),
            ("1:30:15", 5415),
            ("0:00:01", 1),
            ("100:00", 360_000),
            ("90m", 5400),
            ("1h30m", 5400),
            ("1h 30m", 5400),
            ("45 min", 2700),
            ("45min", 2700),
            ("0.25h", 900),
            ("0,25h", 900),
            ("1.5h", 5400),
            ("2h", 7200),
            ("1h30m15s", 5415),
            ("1 h 30 m 15 s", 5415),
            ("90s", 90),
            ("1h 15s", 3615),
            ("1H 30M", 5400),
            ("2", 7200),
            ("1.5", 5400),
            ("1,5", 5400),
            (".5", 1800),
            ("0.001", 4),
            ("  2  ", 7200),
        ];
        for (input, seconds) in cases {
            assert_eq!(parse_duration(input).unwrap(), seconds, "{input}");
        }
    }

    #[test]
    fn duration_errors() {
        let unreadable = [
            "abc",
            "",
            "  ",
            "1:75",
            "1:5",
            "1:30:75",
            "1:2:3:4",
            ":30",
            "1h30",
            "30m1h",
            "1h1h",
            "1.5m",
            "1.5s",
            "h",
            "1x",
            "1.",
            ".",
            "1..5",
            "1.5.2",
            "1 30",
            "-abc",
            "--1",
            "99999999999999999999",
        ];
        for input in unreadable {
            assert!(
                message(parse_duration(input)).starts_with("Could not read"),
                "{input:?}"
            );
        }
        assert_eq!(
            message(parse_duration(" abc ")),
            "Could not read \"abc\" as a duration. Try 1:30, 1.5 or 1h 30m."
        );

        for input in [
            "0", "0:00", "0h", "0m", "0.0", "-1", "-1:30", "- 2h", "0.0001",
        ] {
            assert_eq!(
                message(parse_duration(input)),
                "Duration must be greater than zero.",
                "{input:?}"
            );
        }
    }

    #[test]
    fn formatting() {
        assert_eq!(format_hms(3909), "1:05:09");
        assert_eq!(format_hms(7), "0:00:07");
        assert_eq!(format_hms(43_200), "12:00:00");
        assert_eq!(format_hms(360_000), "100:00:00");
        assert_eq!(format_hms(-5), "0:00:00");
        assert_eq!(format_hm(3909), "1:05");
        assert_eq!(format_hm(0), "0:00");
        assert_eq!(format_hm(59), "0:00");
        assert_eq!(format_hm(-5), "0:00");
    }

    #[test]
    fn week_starts_on_monday() {
        assert_eq!(week_start(date("2026-12-09")), date("2026-12-07"));
        assert_eq!(week_start(date("2026-12-07")), date("2026-12-07"));
        assert_eq!(week_start(date("2026-12-13")), date("2026-12-07"));
    }

    #[test]
    fn local_dates_follow_the_time_zone() {
        let tz = plus_one();
        assert_eq!(
            local_date(utc("2026-12-07 23:30:00"), &tz),
            date("2026-12-08")
        );
        assert_eq!(
            local_date(utc("2026-12-07 22:59:59"), &tz),
            date("2026-12-07")
        );
        assert_eq!(
            start_of_day_utc(date("2026-12-08"), &tz),
            utc("2026-12-07 23:00:00")
        );
        assert_eq!(
            local_to_utc(date("2026-12-08"), time(9, 0), &tz).unwrap(),
            utc("2026-12-08 08:00:00")
        );
    }

    #[test]
    fn manual_times() {
        let tz = plus_one();
        let day = date("2026-12-08");

        let (start, end) = resolve_manual_times(day, time(9, 0), time(10, 30), &tz).unwrap();
        assert_eq!(start, utc("2026-12-08 08:00:00"));
        assert_eq!((end - start).num_seconds(), 5400);

        let (start, end) = resolve_manual_times(day, time(23, 0), time(1, 0), &tz).unwrap();
        assert_eq!((end - start).num_seconds(), 7200);
        assert_eq!(local_date(start, &tz), day);
        assert_eq!(local_date(end, &tz), date("2026-12-09"));

        assert_eq!(
            message(resolve_manual_times(day, time(9, 0), time(9, 0), &tz)),
            "Start and end are the same."
        );
    }

    #[test]
    fn daylight_saving_time_in_stockholm() {
        // Spring: 02:00–03:00 does not exist on 2027-03-28.
        assert_eq!(
            message(local_to_utc(date("2027-03-28"), time(2, 30), &Stockholm)),
            "02:30 does not exist on 2027-03-28 (daylight saving time)."
        );
        // Autumn: 02:00–03:00 happens twice on 2027-10-31; the earlier one wins.
        assert_eq!(
            local_to_utc(date("2027-10-31"), time(2, 30), &Stockholm).unwrap(),
            utc("2027-10-31 00:30:00")
        );
        // 01:00–04:00 across the spring gap is two hours of real time.
        let (start, end) =
            resolve_manual_times(date("2027-03-28"), time(1, 0), time(4, 0), &Stockholm).unwrap();
        assert_eq!((end - start).num_seconds(), 7200);

        assert_eq!(
            start_of_day_utc(date("2027-03-28"), &Stockholm),
            utc("2027-03-27 23:00:00")
        );
        assert_eq!(
            start_of_day_utc(date("2027-03-29"), &Stockholm),
            utc("2027-03-28 22:00:00")
        );
    }

    #[test]
    fn start_of_day_when_midnight_does_not_exist() {
        // Santiago moved its clocks forward at midnight: 2019-09-08 began at 01:00.
        let tz = chrono_tz::America::Santiago;
        let start = start_of_day_utc(date("2019-09-08"), &tz);
        assert_eq!(start, utc("2019-09-08 04:00:00"));
        assert_eq!(local_date(start, &tz), date("2019-09-08"));
        assert_eq!(
            local_date(start - TimeDelta::seconds(1), &tz),
            date("2019-09-07")
        );
    }

    #[test]
    fn adding_seconds_does_not_overflow() {
        assert_eq!(
            add_seconds(utc("2026-12-08 09:00:00"), 5400).unwrap(),
            utc("2026-12-08 10:30:00")
        );
        assert_eq!(
            message(add_seconds(utc("2026-12-08 09:00:00"), i64::MAX)),
            "The duration is too long."
        );
    }
}
