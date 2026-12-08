use mere_time::*;

const OFFSETS: [i32; 5] = [-840, -330, 0, 60, 840];

fn offset(m: i32) -> Offset {
    Offset::from_minutes(m).unwrap()
}

fn spread() -> Vec<Utc> {
    let mut v = vec![Utc(0), Utc(-1), Utc(1), Utc(1_796_748_872_000), Utc(951_782_400_000)];
    let ten_k = 10_000i64 * 365 * 86_400_000;
    let mut x: i64 = -ten_k;
    while x <= ten_k {
        v.push(Utc(x));
        v.push(Utc(x + 123));
        x += ten_k / 997 + 13;
    }
    v
}

#[test]
fn days_round_trip_over_twenty_thousand_years() {
    let first = days_from_civil(-10_000, 1, 1);
    let last = days_from_civil(10_000, 12, 31);
    let mut prev = civil_from_days(first - 1);
    for days in first..=last {
        let (y, m, d) = civil_from_days(days);
        assert_eq!(days_from_civil(y, m, d), days);
        assert!((1..=12).contains(&m) && d >= 1 && d <= days_in_month(y, m));
        // consecutive: the next day is the following day of the month, or the first of the next
        let (py, pm, pd) = prev;
        if d == 1 {
            assert_eq!(pd, days_in_month(py, pm));
        } else {
            assert_eq!((py, pm, pd + 1), (y, m, d));
        }
        prev = (y, m, d);
    }
}

#[test]
fn fixed_days() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2000, 3, 1), 11_017);
    assert_eq!(days_from_civil(1969, 12, 31), -1);
    assert_eq!(civil_from_days(-1), (1969, 12, 31));
    assert_eq!(days_in_month(1900, 2), 28);
    assert_eq!(days_in_month(2000, 2), 29);
    assert_eq!(days_in_month(-4, 2), 29);
}

#[test]
fn weekdays() {
    assert_eq!(weekday_from_days(0), Weekday::Thursday);
    assert_eq!(weekday_from_days(days_from_civil(2026, 12, 8)), Weekday::Tuesday);
    assert_eq!(weekday_from_days(days_from_civil(2000, 2, 29)), Weekday::Tuesday);
    assert_eq!(Utc(-1).weekday(Offset::UTC), Weekday::Wednesday);
}

#[test]
fn minus_one_millisecond() {
    let c = Utc(-1).civil(Offset::UTC);
    assert_eq!((c.year, c.month, c.day), (1969, 12, 31));
    assert_eq!((c.hour, c.minute, c.second, c.milli), (23, 59, 59, 999));
}

#[test]
fn civil_round_trip() {
    for t in spread() {
        for m in OFFSETS {
            let c = t.civil(offset(m));
            assert_eq!(c.to_utc(), t, "{t:?} at {m}");
        }
    }
}

#[test]
fn offset_bounds() {
    assert_eq!(Offset::from_minutes(841), None);
    assert_eq!(Offset::from_minutes(-841), None);
    assert_eq!(Offset::from_minutes(840).unwrap().minutes(), 840);
    assert_eq!(Offset::UTC.minutes(), 0);
}

#[test]
fn iso_golden() {
    assert_eq!(iso(Utc(0), Offset::UTC), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso(Utc(0), offset(60)), "1970-01-01T01:00:00.000+01:00");
    assert_eq!(iso(Utc(0), offset(-330)), "1969-12-31T18:30:00.000-05:30");
    assert_eq!(iso(Utc(-1), Offset::UTC), "1969-12-31T23:59:59.999Z");
    let y10000 = days_from_civil(10_000, 1, 1) * 86_400_000;
    assert_eq!(iso(Utc(y10000), Offset::UTC), "+010000-01-01T00:00:00.000Z");
    let y_1 = days_from_civil(-1, 1, 1) * 86_400_000;
    assert_eq!(iso(Utc(y_1), Offset::UTC), "-000001-01-01T00:00:00.000Z");
    let mut s = String::new();
    write_iso(&mut s, Utc(0), Offset::UTC).unwrap();
    assert_eq!(s, "1970-01-01T00:00:00.000Z");
}

#[test]
fn iso_round_trip() {
    for t in spread() {
        for m in OFFSETS {
            let text = iso(t, offset(m));
            assert_eq!(parse_iso(&text), Ok((t, offset(m))), "{text}");
        }
    }
}

#[test]
fn iso_accepts_variants() {
    let z = Ok((Utc(0), Offset::UTC));
    assert_eq!(parse_iso("1970-01-01T00:00:00Z"), z);
    assert_eq!(parse_iso("1970-01-01t00:00:00z"), z);
    assert_eq!(parse_iso("1970-01-01 00:00:00Z"), z);
    assert_eq!(parse_iso("1970-01-01T00:00:00.0Z"), z);
    assert_eq!(parse_iso("1970-01-01T00:00:00.5Z").unwrap().0, Utc(500));
    assert_eq!(parse_iso("1970-01-01T00:00:00.123456789Z").unwrap().0, Utc(123));
    assert_eq!(parse_iso("1970-01-01T00:00:00.999999999Z").unwrap().0, Utc(999));
    assert_eq!(parse_iso("1970-01-01T01:00:00+01:00"), Ok((Utc(0), offset(60))));
    assert_eq!(parse_iso("+014000-01-01T00:00:00Z").unwrap().0, Utc(days_from_civil(14_000, 1, 1) * 86_400_000));
    assert!(parse_iso("2000-02-29T00:00:00Z").is_ok());
}

#[test]
fn iso_rejects() {
    let bad = [
        ("", 0),
        ("26-12-08T00:00:00Z", 0),
        ("2026-13-08T00:00:00Z", 5),
        ("2026-00-08T00:00:00Z", 5),
        ("2026-02-30T00:00:00Z", 8),
        ("2026-12-08T24:00:00Z", 11),
        ("2026-12-08T00:60:00Z", 14),
        ("2026-12-08T00:00:60Z", 17),
        ("2026-12-08T00:00:00+14:01", 19),
        ("2026-12-08T00:00:00-15:00", 19),
        ("2026-12-08T00:00:00+01:60", 19),
        ("2026-12-08T00:00:00", 19),
        ("2026-12-08T00:00:00.Z", 20),
        ("2026-12-08T00:00:00.1234567890Z", 20),
        ("2026-12-08T00:00:00Zx", 20),
        ("2026-12-08X00:00:00Z", 10),
        ("2026-12-08T00:00Z", 16),
        ("-000000-01-01T00:00:00Z", 0),
    ];
    for (text, byte) in bad {
        assert_eq!(parse_iso(text).map_err(|e| e.byte), Err(byte), "{text}");
    }
    assert_eq!(parse_iso("x").unwrap_err().to_string(), "year at byte 0");
}

#[test]
fn rfc5322_appendix() {
    let text = "Fri, 21 Nov 1997 09:55:06 -0600";
    let (t, off) = parse_rfc5322(text).unwrap();
    assert_eq!(off, offset(-360));
    assert_eq!(iso(t, off), "1997-11-21T09:55:06.000-06:00");
    assert_eq!(rfc5322(t, off).unwrap(), text);
}

#[test]
fn rfc5322_forms() {
    let (t, _) = parse_rfc5322("Tue, 08 Dec 2026 16:54:32 +0100").unwrap();
    assert_eq!(iso(t, offset(60)), "2026-12-08T16:54:32.000+01:00");
    assert_eq!(parse_rfc5322("08 Dec 2026 16:54:32 +0100").unwrap().0, t);
    assert_eq!(parse_rfc5322("8 dec 2026 16:54:32 +0100").unwrap().0, t);
    assert_eq!(parse_rfc5322("  tue,\t8   DEC  2026 \t16:54:32  +0100 ").unwrap().0, t);
    let (g, off) = parse_rfc5322("Thu, 1 Jan 1970 00:00:00 GMT").unwrap();
    assert_eq!((g, off), (Utc(0), Offset::UTC));
    assert_eq!(parse_rfc5322("1 Jan 1970 00:00 UT"), Ok((Utc(0), Offset::UTC)));
    assert_eq!(parse_rfc5322("1 Jan 1970 00:00 Z"), Ok((Utc(0), Offset::UTC)));
    assert_eq!(parse_rfc5322("1 Jan 1970 00:01 +0000").unwrap().0, Utc(60_000));
}

#[test]
fn rfc5322_rejects() {
    let bad = [
        ("Mon, 21 Nov 1997 09:55:06 -0600", 0),
        ("Fri 21 Nov 1997 09:55:06 -0600", 0),
        ("32 Nov 1997 09:55:06 -0600", 0),
        ("31 Nov 1997 09:55:06 -0600", 0),
        ("21 Foo 1997 09:55:06 -0600", 3),
        ("21 Nov 97 09:55:06 -0600", 7),
        ("21 Nov 1997 24:55:06 -0600", 12),
        ("21 Nov 1997 09:55:06 -0660", 21),
        ("21 Nov 1997 09:55:06 +1500", 21),
        ("21 Nov 1997 09:55:06 EST", 21),
        ("21 Nov 1997 09:55:06 GMT x", 25),
        ("21 Nov 1997 09:55:06", 20),
        ("", 0),
    ];
    for (text, byte) in bad {
        assert_eq!(parse_rfc5322(text).map_err(|e| e.byte), Err(byte), "{text}");
    }
    assert_eq!(
        parse_rfc5322("Mon, 21 Nov 1997 09:55:06 -0600").unwrap_err().what,
        "weekday does not match the date"
    );
}

#[test]
fn rfc5322_writer_limits() {
    let y10000 = Utc(days_from_civil(10_000, 1, 1) * 86_400_000);
    let e = rfc5322(y10000, Offset::UTC).unwrap_err();
    assert_eq!((e.what, e.byte), ("year outside 0..=9999", 0));
    assert_eq!(rfc5322(Utc(0), offset(-330)).unwrap(), "Wed, 31 Dec 1969 18:30:00 -0530");
}
