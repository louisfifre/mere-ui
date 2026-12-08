//! Civil dates from Unix milliseconds: the moment as a count, read on a clock at a fixed offset,
//! written and read as ISO 8601 / RFC 3339 and RFC 5322.
//!
//! Out of scope, on purpose: reading the clock (the caller gives the milliseconds, so the crate
//! stays pure and testable), time-zone databases and daylight saving (only a fixed offset),
//! leap seconds, and any calendar but the proleptic Gregorian one.

use std::fmt;

/// A moment: milliseconds since 1970-01-01T00:00:00Z, negative before. Leap seconds do not exist here.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Utc(pub i64);

/// A fixed offset from UTC in minutes east, within -14:00..=+14:00.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Offset(i16);

impl Offset {
    pub const UTC: Offset = Offset(0);
    pub const MAX_MINUTES: i16 = 14 * 60;

    pub fn from_minutes(minutes: i32) -> Option<Offset> {
        let max = i32::from(Self::MAX_MINUTES);
        (-max..=max).contains(&minutes).then_some(Offset(minutes as i16))
    }

    pub fn minutes(self) -> i32 {
        i32::from(self.0)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

/// A moment read on a clock at a given offset.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub milli: u16,
    pub offset: Offset,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TimeError {
    pub what: &'static str,
    pub byte: usize,
}

impl fmt::Display for TimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte {}", self.what, self.byte)
    }
}

impl std::error::Error for TimeError {}

const MS_DAY: i64 = 86_400_000;
const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];
const DAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = i64::from(if month > 2 { month - 3 } else { month + 9 });
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The inverse of [`days_from_civil`].
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// 1970-01-01 was a Thursday.
pub fn weekday_from_days(days: i64) -> Weekday {
    WEEKDAYS[(days + 3).rem_euclid(7) as usize]
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Utc {
    pub fn civil(self, offset: Offset) -> Civil {
        let local = self.0.saturating_add(i64::from(offset.minutes()) * 60_000);
        let days = local.div_euclid(MS_DAY);
        let ms = local.rem_euclid(MS_DAY);
        let (year, month, day) = civil_from_days(days);
        Civil {
            year,
            month: month as u8,
            day: day as u8,
            hour: (ms / 3_600_000) as u8,
            minute: (ms / 60_000 % 60) as u8,
            second: (ms / 1000 % 60) as u8,
            milli: (ms % 1000) as u16,
            offset,
        }
    }

    pub fn weekday(self, offset: Offset) -> Weekday {
        self.civil(offset).weekday()
    }
}

impl Civil {
    pub fn to_utc(self) -> Utc {
        let days = days_from_civil(self.year, u32::from(self.month), u32::from(self.day));
        let local = days * MS_DAY
            + i64::from(self.hour) * 3_600_000
            + i64::from(self.minute) * 60_000
            + i64::from(self.second) * 1000
            + i64::from(self.milli);
        Utc(local - i64::from(self.offset.minutes()) * 60_000)
    }

    pub fn weekday(self) -> Weekday {
        weekday_from_days(days_from_civil(self.year, u32::from(self.month), u32::from(self.day)))
    }
}

/// ISO 8601 / RFC 3339 form, always with milliseconds: `2026-12-08T16:54:32.000+01:00`, `Z` for offset 0.
/// A year outside 0..=9999 is written with a sign and at least six digits (`+010000`, `-000001`), as ECMAScript does.
pub fn write_iso(out: &mut impl fmt::Write, t: Utc, offset: Offset) -> fmt::Result {
    let c = t.civil(offset);
    if (0..=9999).contains(&c.year) {
        write!(out, "{:04}", c.year)?;
    } else {
        write!(out, "{}{:06}", if c.year < 0 { '-' } else { '+' }, c.year.unsigned_abs())?;
    }
    write!(
        out,
        "-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}",
        c.month, c.day, c.hour, c.minute, c.second, c.milli
    )?;
    let m = offset.minutes();
    if m == 0 {
        out.write_char('Z')
    } else {
        write!(out, "{}{:02}:{:02}", if m < 0 { '-' } else { '+' }, m.abs() / 60, m.abs() % 60)
    }
}

pub fn iso(t: Utc, offset: Offset) -> String {
    let mut s = String::with_capacity(32);
    write_iso(&mut s, t, offset).expect("a String takes every write");
    s
}

fn err<T>(what: &'static str, byte: usize) -> Result<T, TimeError> {
    Err(TimeError { what, byte })
}

/// Exactly `n` ASCII digits at `at`.
fn digits(b: &[u8], at: usize, n: usize, what: &'static str) -> Result<u32, TimeError> {
    match b.get(at..at + n) {
        Some(d) if d.iter().all(u8::is_ascii_digit) => Ok(d.iter().fold(0, |a, &c| a * 10 + u32::from(c - b'0'))),
        _ => err(what, at),
    }
}

fn expect(b: &[u8], at: usize, ok: impl Fn(u8) -> bool, what: &'static str) -> Result<(), TimeError> {
    if b.get(at).is_some_and(|&c| ok(c)) { Ok(()) } else { err(what, at) }
}

fn in_range(v: u32, lo: u32, hi: u32, what: &'static str, at: usize) -> Result<u32, TimeError> {
    if (lo..=hi).contains(&v) { Ok(v) } else { err(what, at) }
}

#[allow(clippy::too_many_arguments)]
fn assemble(year: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32, ms: u32, off: Offset) -> Utc {
    Civil {
        year,
        month: mo as u8,
        day: d as u8,
        hour: h as u8,
        minute: mi as u8,
        second: s as u8,
        milli: ms as u16,
        offset: off,
    }
    .to_utc()
}

/// Reads `YYYY-MM-DD(T|t| )HH:MM:SS[.f{1,9}](Z|z|±HH:MM)`, the expanded year form too. Fraction digits beyond
/// the third are dropped (truncated, not rounded). Rejects every out-of-range field (month 13, Feb 30, hour 24,
/// second 60, offset beyond ±14:00) with the byte where the bad field starts. Does not allocate.
pub fn parse_iso(text: &str) -> Result<(Utc, Offset), TimeError> {
    let b = text.as_bytes();
    let (year, mut p) = match b.first() {
        Some(&c @ (b'+' | b'-')) => {
            let y = i64::from(digits(b, 1, 6, "year")?);
            if c == b'-' {
                if y == 0 {
                    return err("year", 0);
                }
                (-y, 7)
            } else {
                (y, 7)
            }
        }
        _ => (i64::from(digits(b, 0, 4, "year")?), 4),
    };
    expect(b, p, |c| c == b'-', "expected '-'")?;
    let mo = in_range(digits(b, p + 1, 2, "month")?, 1, 12, "month", p + 1)?;
    p += 3;
    expect(b, p, |c| c == b'-', "expected '-'")?;
    let d = digits(b, p + 1, 2, "day")?;
    in_range(d, 1, days_in_month(year, mo), "day", p + 1)?;
    p += 3;
    expect(b, p, |c| matches!(c, b'T' | b't' | b' '), "expected 'T'")?;
    let h = in_range(digits(b, p + 1, 2, "hour")?, 0, 23, "hour", p + 1)?;
    p += 3;
    expect(b, p, |c| c == b':', "expected ':'")?;
    let mi = in_range(digits(b, p + 1, 2, "minute")?, 0, 59, "minute", p + 1)?;
    p += 3;
    expect(b, p, |c| c == b':', "expected ':'")?;
    let s = in_range(digits(b, p + 1, 2, "second")?, 0, 59, "second", p + 1)?;
    p += 3;
    let mut ms = 0;
    if b.get(p) == Some(&b'.') {
        p += 1;
        let start = p;
        let mut scale = 100;
        while let Some(&c) = b.get(p).filter(|c| c.is_ascii_digit()) {
            if p - start >= 9 {
                return err("fraction", start);
            }
            ms += u32::from(c - b'0') * scale;
            scale /= 10;
            p += 1;
        }
        if p == start {
            return err("fraction", start);
        }
    }
    let offset = match b.get(p) {
        Some(b'Z' | b'z') => {
            p += 1;
            Offset::UTC
        }
        Some(&c @ (b'+' | b'-')) => {
            let oh = digits(b, p + 1, 2, "offset")?;
            expect(b, p + 3, |c| c == b':', "expected ':'")?;
            let om = digits(b, p + 4, 2, "offset")?;
            let total = (oh * 60 + om) as i32;
            if om > 59 {
                return err("offset", p);
            }
            let Some(off) = Offset::from_minutes(if c == b'-' { -total } else { total }) else {
                return err("offset", p);
            };
            p += 6;
            off
        }
        _ => return err("expected an offset", p),
    };
    if p != b.len() {
        return err("trailing text", p);
    }
    Ok((assemble(year, mo, d, h, mi, s, ms, offset), offset))
}

/// RFC 5322 date-time: `Tue, 08 Dec 2026 16:54:32 +0100` (day always two digits, offset ±HHMM, milliseconds dropped).
/// Err (what = "year outside 0..=9999", byte 0) for a year RFC 5322 cannot write.
pub fn rfc5322(t: Utc, offset: Offset) -> Result<String, TimeError> {
    let c = t.civil(offset);
    if !(0..=9999).contains(&c.year) {
        return err("year outside 0..=9999", 0);
    }
    let m = offset.minutes();
    Ok(format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} {}{:02}{:02}",
        DAY_NAMES[c.weekday() as usize],
        c.day,
        MONTH_NAMES[usize::from(c.month) - 1],
        c.year,
        c.hour,
        c.minute,
        c.second,
        if m < 0 { '-' } else { '+' },
        m.abs() / 60,
        m.abs() % 60
    ))
}

/// The next run of non-blank bytes after spaces and tabs: its start and text.
fn token<'a>(text: &'a str, p: &mut usize) -> Option<(usize, &'a str)> {
    let b = text.as_bytes();
    while matches!(b.get(*p), Some(b' ' | b'\t')) {
        *p += 1;
    }
    let start = *p;
    while b.get(*p).is_some_and(|c| !matches!(c, b' ' | b'\t')) {
        *p += 1;
    }
    (start != *p).then(|| (start, &text[start..*p]))
}

fn name_index(names: &[&str], s: &str) -> Option<usize> {
    names.iter().position(|n| n.eq_ignore_ascii_case(s))
}

/// Reads `[Day, ]D[D] Mon YYYY HH:MM[:SS] zone`, runs of spaces or tabs allowed between tokens, the month and day
/// names in English and case-insensitive, zone ±HHMM or `GMT`/`UT`/`Z` (offset 0). A given day name must agree
/// with the date, else Err "weekday does not match the date". Does not allocate.
pub fn parse_rfc5322(text: &str) -> Result<(Utc, Offset), TimeError> {
    let mut p = 0;
    let Some((mut at, mut tok)) = token(text, &mut p) else {
        return err("empty text", 0);
    };
    let mut named = None;
    if tok.as_bytes()[0].is_ascii_alphabetic() {
        let day = tok.strip_suffix(',').and_then(|n| name_index(&DAY_NAMES, n));
        let Some(day) = day else { return err("day name", at) };
        named = Some((day, at));
        let Some(next) = token(text, &mut p) else { return err("day", text.len()) };
        (at, tok) = next;
    }
    let tb = tok.as_bytes();
    if !(1..=2).contains(&tb.len()) || !tb.iter().all(u8::is_ascii_digit) {
        return err("day", at);
    }
    let d = tok.parse::<u32>().unwrap_or(0);
    let day_at = at;
    let Some((at, tok)) = token(text, &mut p) else { return err("month", text.len()) };
    let Some(mo) = name_index(&MONTH_NAMES, tok) else { return err("month", at) };
    let mo = mo as u32 + 1;
    let Some((at, tok)) = token(text, &mut p) else { return err("year", text.len()) };
    let year = i64::from(digits(tok.as_bytes(), 0, 4, "year").map_err(|e| TimeError { byte: at + e.byte, ..e })?);
    if tok.len() != 4 {
        return err("year", at);
    }
    if d < 1 || d > days_in_month(year, mo) {
        return err("day", day_at);
    }
    let Some((at, tok)) = token(text, &mut p) else { return err("time", text.len()) };
    let tb = tok.as_bytes();
    let at_off = |e: TimeError| TimeError { byte: at + e.byte, ..e };
    let h = in_range(digits(tb, 0, 2, "hour").map_err(at_off)?, 0, 23, "hour", at)?;
    if tb.get(2) != Some(&b':') {
        return err("expected ':'", at + 2);
    }
    let mi = in_range(digits(tb, 3, 2, "minute").map_err(at_off)?, 0, 59, "minute", at + 3)?;
    let s = match tb.len() {
        5 => 0,
        8 if tb[5] == b':' => in_range(digits(tb, 6, 2, "second").map_err(at_off)?, 0, 59, "second", at + 6)?,
        _ => return err("time", at),
    };
    let Some((at, tok)) = token(text, &mut p) else { return err("zone", text.len()) };
    let zb = tok.as_bytes();
    let offset = if ["GMT", "UT", "Z"].iter().any(|z| z.eq_ignore_ascii_case(tok)) {
        Offset::UTC
    } else if matches!(zb.first(), Some(b'+' | b'-')) && zb.len() == 5 {
        let hh = digits(zb, 1, 2, "zone").map_err(|e| TimeError { byte: at + e.byte, ..e })?;
        let mm = digits(zb, 3, 2, "zone").map_err(|e| TimeError { byte: at + e.byte, ..e })?;
        let total = (hh * 60 + mm) as i32;
        match Offset::from_minutes(if zb[0] == b'-' { -total } else { total }) {
            Some(o) if mm < 60 => o,
            _ => return err("zone", at),
        }
    } else {
        return err("zone", at);
    };
    if let Some((at, _)) = token(text, &mut p) {
        return err("trailing text", at);
    }
    if let Some((day, at)) = named
        && weekday_from_days(days_from_civil(year, mo, d)) as usize != day
    {
        return err("weekday does not match the date", at);
    }
    Ok((assemble(year, mo, d, h, mi, s, 0, offset), offset))
}
