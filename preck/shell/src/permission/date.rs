// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A day, as the profile keeps it (rule PU5: "the day of last use. A day, not a time").
//!
//! It counts days from 1 January 1970 and is written as `2026-12-10`. The calendar is the
//! proleptic Gregorian one; the conversion is the well-known one by days and eras, so that no
//! crate for dates is needed for one number a day.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// A day of the calendar.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Date(i64);

impl Date {
    /// The day of this year, month (1 to 12) and day of the month.
    pub fn from_ymd(year: i64, month: i64, day: i64) -> Date {
        let year = year - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year - era * 400;
        let shifted = if month > 2 { month - 3 } else { month + 9 };
        let day_of_year = (153 * shifted + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        Date(era * 146_097 + day_of_era - 719_468)
    }

    /// The year, the month (1 to 12) and the day of the month.
    pub fn ymd(self) -> (i64, i64, i64) {
        let days = self.0 + 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days - era * 146_097;
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted + 2) / 5 + 1;
        let month = if shifted < 10 {
            shifted + 3
        } else {
            shifted - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        (year, month, day)
    }

    /// Reads `2026-12-10`. Anything else is `None`.
    pub fn parse(text: &str) -> Option<Date> {
        let mut parts = text.trim().split('-');
        let year: i64 = parts.next()?.parse().ok()?;
        let month: i64 = parts.next()?.parse().ok()?;
        let day: i64 = parts.next()?.parse().ok()?;
        if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let date = Date::from_ymd(year, month, day);
        // A day that the month does not have (31 February) is not a day.
        (date.ymd() == (year, month, day)).then_some(date)
    }

    /// The day `days` later (or earlier, if negative).
    pub fn plus(self, days: i64) -> Date {
        Date(self.0 + days)
    }

    /// How many days after `earlier` this day is.
    pub fn days_after(self, earlier: Date) -> i64 {
        self.0 - earlier.0
    }

    /// Today, by the clock of the computer (UTC: a day, not a time, so that the zone matters
    /// for no more than a few hours of one day).
    pub fn today() -> Date {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        Date(i64::try_from(seconds / 86_400).unwrap_or(0))
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.ymd();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_written_and_read_back() {
        for text in [
            "1970-01-01",
            "2000-02-29",
            "2026-12-10",
            "2027-02-04",
            "2100-03-01",
        ] {
            assert_eq!(Date::parse(text).expect("a day").to_string(), text);
        }
        assert_eq!(Date::parse("1970-01-01"), Some(Date(0)));
        assert_eq!(Date::parse("2026-12-10"), Some(Date(20_797)));
    }

    #[test]
    fn what_is_not_a_day_is_not_read() {
        for text in [
            "",
            "2026",
            "2026-13-01",
            "2026-02-31",
            "2026-12-10-1",
            "next week",
        ] {
            assert_eq!(Date::parse(text), None, "{text}");
        }
    }

    #[test]
    fn days_are_counted_across_months_and_years() {
        let first = Date::parse("2026-12-10").expect("a day");
        assert_eq!(first.plus(56).to_string(), "2027-02-04");
        assert_eq!(first.plus(365).to_string(), "2027-12-10");
        assert_eq!(first.plus(56).days_after(first), 56);
        assert_eq!(first.plus(-10).to_string(), "2026-11-30");
    }

    #[test]
    fn today_is_after_the_day_this_was_written() {
        assert!(Date::today() > Date::parse("2026-12-10").expect("a day"));
    }
}
