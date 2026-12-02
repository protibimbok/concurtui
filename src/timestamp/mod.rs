//! The format of `{time}` in a prefix, from `--timestamp-format`.
//!
//! Patterns use the Unicode date field symbols: `yyyy-MM-dd HH:mm:ss.SSS`.

use std::fmt::Write;
use std::str::FromStr;

use chrono::{DateTime, Datelike, FixedOffset, Timelike};

const DEFAULT: &str = "yyyy-MM-dd HH:mm:ss.SSS";

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timestamp(Vec<Part>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    /// A field and how many letters it was written with.
    Field(Field, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Year,
    Quarter,
    Month,
    Day,
    DayOfYear,
    Weekday,
    Period,
    /// 1 to 12.
    Hour12,
    /// 0 to 23.
    Hour23,
    /// 0 to 11.
    Hour11,
    /// 1 to 24.
    Hour24,
    Minute,
    Second,
    Fraction,
    Offset,
}

impl Default for Timestamp {
    fn default() -> Self {
        DEFAULT.parse().expect("the default format is valid")
    }
}

impl FromStr for Timestamp {
    type Err = String;

    fn from_str(pattern: &str) -> Result<Self, Self::Err> {
        if pattern.is_empty() {
            return DEFAULT.parse();
        }
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut chars = pattern.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\'' {
                // Quoted text is taken as it is; two quotes are one quote.
                if chars.next_if_eq(&'\'').is_some() {
                    text.push('\'');
                    continue;
                }
                while let Some(c) = chars.next() {
                    if c != '\'' {
                        text.push(c);
                    } else if chars.next_if_eq(&'\'').is_some() {
                        text.push('\'');
                    } else {
                        break;
                    }
                }
            } else if c.is_ascii_alphabetic() {
                let mut len = 1;
                while chars.next_if_eq(&c).is_some() {
                    len += 1;
                }
                if !text.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut text)));
                }
                parts.push(Part::Field(field(c, len)?, len));
            } else {
                text.push(c);
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(Self(parts))
    }
}

fn field(letter: char, len: usize) -> Result<Field, String> {
    let (field, lengths): (Field, &[usize]) = match letter {
        'y' => (Field::Year, &[1, 2, 3, 4, 5]),
        'Q' | 'q' => (Field::Quarter, &[1, 2]),
        'M' | 'L' => (Field::Month, &[1, 2, 3, 4, 5]),
        'd' => (Field::Day, &[1, 2]),
        'D' => (Field::DayOfYear, &[1, 2, 3]),
        'E' => (Field::Weekday, &[1, 2, 3, 4]),
        'a' => (Field::Period, &[1, 2, 3]),
        'h' => (Field::Hour12, &[1, 2]),
        'H' => (Field::Hour23, &[1, 2]),
        'K' => (Field::Hour11, &[1, 2]),
        'k' => (Field::Hour24, &[1, 2]),
        'm' => (Field::Minute, &[1, 2]),
        's' => (Field::Second, &[1, 2]),
        'S' => (Field::Fraction, &[1, 2, 3]),
        'O' => (Field::Offset, &[1, 4]),
        'Z' => (Field::Offset, &[4]),
        _ => return Err(unsupported(letter, len)),
    };
    if lengths.contains(&len) {
        Ok(field)
    } else {
        Err(unsupported(letter, len))
    }
}

fn unsupported(letter: char, len: usize) -> String {
    let token = letter.to_string().repeat(len);
    format!(
        "`{token}` is not supported: use y, Q, M, d, D, E, a, h, H, K, k, m, s, S, O or \
         ZZZZ, and put other text in 'single quotes'"
    )
}

impl Timestamp {
    pub fn format(&self, time: &DateTime<FixedOffset>) -> String {
        let mut out = String::new();
        for part in &self.0 {
            match part {
                Part::Text(text) => out.push_str(text),
                Part::Field(field, len) => write_field(&mut out, *field, *len, time),
            }
        }
        out
    }
}

fn write_field(out: &mut String, field: Field, len: usize, time: &DateTime<FixedOffset>) {
    // Month and weekday names: short, long, or just the first letter.
    let name = |name: &'static str| match len {
        4 => name,
        5 => &name[..1],
        _ => &name[..3],
    };
    let number = match field {
        Field::Year if len == 2 => time.year().rem_euclid(100),
        Field::Year => time.year(),
        Field::Quarter => time.month0().cast_signed() / 3 + 1,
        Field::Month if len > 2 => {
            return out.push_str(name(MONTHS[time.month0() as usize]));
        }
        Field::Month => time.month().cast_signed(),
        Field::Day => time.day().cast_signed(),
        Field::DayOfYear => time.ordinal().cast_signed(),
        Field::Weekday => {
            let day = time.weekday().num_days_from_monday() as usize;
            return out.push_str(name(WEEKDAYS[day]));
        }
        Field::Period => {
            return out.push_str(if time.hour() < 12 { "AM" } else { "PM" });
        }
        Field::Hour12 => time.hour12().1.cast_signed(),
        Field::Hour23 => time.hour().cast_signed(),
        Field::Hour11 => (time.hour() % 12).cast_signed(),
        Field::Hour24 => ((time.hour() + 23) % 24 + 1).cast_signed(),
        Field::Minute => time.minute().cast_signed(),
        Field::Second => time.second().cast_signed(),
        Field::Fraction => {
            // A leap second is reported as a second of 1000 ms or more.
            let millis = time.timestamp_subsec_millis().min(999).cast_signed();
            millis / [100, 10, 1][len - 1]
        }
        Field::Offset => return write_offset(out, len, time.offset().local_minus_utc()),
    };
    // Infallible: writing to a `String`.
    let _ = write!(out, "{number:0len$}");
}

/// `GMT+5:30` when short, `GMT+05:30` when long, and `GMT` without an offset.
fn write_offset(out: &mut String, len: usize, seconds: i32) {
    out.push_str("GMT");
    if seconds == 0 {
        return;
    }
    let sign = if seconds < 0 { '-' } else { '+' };
    let (hours, minutes) = (seconds.abs() / 3600, seconds.abs() / 60 % 60);
    // Infallible: writing to a `String`.
    let _ = if len == 4 {
        write!(out, "{sign}{hours:02}:{minutes:02}")
    } else if minutes == 0 {
        write!(out, "{sign}{hours}")
    } else {
        write!(out, "{sign}{hours}:{minutes:02}")
    };
}

#[cfg(test)]
mod tests;
