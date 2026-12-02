use chrono::TimeZone;

use super::*;

/// Friday 2026-03-06 15:04:05.078 at +05:30.
fn afternoon() -> DateTime<FixedOffset> {
    at(5 * 3600 + 1800, 15, 4, 5, 78)
}

fn at(offset: i32, hour: u32, minute: u32, second: u32, millis: u32) -> DateTime<FixedOffset> {
    let zone = FixedOffset::east_opt(offset).unwrap();
    let time = zone.with_ymd_and_hms(2026, 3, 6, hour, minute, second);
    time.unwrap() + chrono::Duration::milliseconds(millis.into())
}

fn format(pattern: &str) -> String {
    pattern.parse::<Timestamp>().unwrap().format(&afternoon())
}

#[test]
fn the_default_has_date_time_and_milliseconds() {
    let expected = "2026-03-06 15:04:05.078";
    assert_eq!(Timestamp::default().format(&afternoon()), expected);
    assert_eq!(format(""), expected);
}

#[test]
fn years() {
    assert_eq!(format("y yy yyy yyyy yyyyy"), "2026 26 2026 2026 02026");
}

#[test]
fn months_and_quarters() {
    assert_eq!(format("M MM MMM MMMM MMMMM"), "3 03 Mar March M");
    assert_eq!(format("LLL"), "Mar");
    assert_eq!(format("Q QQ q"), "1 01 1");
}

#[test]
fn days() {
    assert_eq!(format("d dd"), "6 06");
    assert_eq!(format("D DD DDD"), "65 65 065");
    assert_eq!(format("E EE EEE EEEE"), "Fri Fri Fri Friday");
}

#[test]
fn hours_in_each_numbering() {
    assert_eq!(format("H HH h hh K KK k kk a"), "15 15 3 03 3 03 15 15 PM");
    let midnight = at(0, 0, 0, 0, 0);
    let hours: Timestamp = "H h K k a".parse().unwrap();
    assert_eq!(hours.format(&midnight), "0 12 0 24 AM");
    assert_eq!(hours.format(&at(0, 12, 0, 0, 0)), "12 12 0 12 PM");
}

#[test]
fn minutes_seconds_and_fractions() {
    assert_eq!(format("m mm s ss"), "4 04 5 05");
    assert_eq!(format("S SS SSS"), "0 07 078");
    let late: Timestamp = "S SS SSS".parse().unwrap();
    assert_eq!(late.format(&at(0, 1, 2, 3, 999)), "9 99 999");
}

#[test]
fn offsets() {
    assert_eq!(format("O OOOO ZZZZ"), "GMT+5:30 GMT+05:30 GMT+05:30");
    let offset: Timestamp = "O OOOO".parse().unwrap();
    assert_eq!(offset.format(&at(-8 * 3600, 1, 0, 0, 0)), "GMT-8 GMT-08:00");
    assert_eq!(offset.format(&at(0, 1, 0, 0, 0)), "GMT GMT");
}

#[test]
fn quoted_text_and_punctuation_are_kept() {
    assert_eq!(format("HH'h'mm'm'"), "15h04m");
    assert_eq!(format("'at' HH:mm"), "at 15:04");
    assert_eq!(format("[HH.mm] #1 é"), "[15.04] #1 é");
    assert_eq!(format("HH''mm"), "15'04");
    assert_eq!(format("'it''s' HH"), "it's 15");
    assert_eq!(format("HH 'open"), "15 open");
}

#[test]
fn unsupported_tokens_are_rejected() {
    for pattern in [
        "YYYY", "T", "HHH", "SSSS", "Z", "OO", "ddd", "x", "w", "G", "yyyyyy", "at HH",
    ] {
        let err = pattern.parse::<Timestamp>().unwrap_err();
        assert!(err.contains("is not supported"), "{pattern}: {err}");
    }
    let err = "HH:mm ww".parse::<Timestamp>().unwrap_err();
    assert!(err.starts_with("`ww`"), "{err}");
}
