use mere_json::{parse, write, write_into, write_pretty, Value};

fn sample() -> Value {
    let s = |t: &str| Value::String(t.to_string());
    Value::Object(vec![
        ("null".into(), Value::Null),
        ("yes".into(), Value::Bool(true)),
        ("no".into(), Value::Bool(false)),
        ("int".into(), Value::Number(3.0)),
        ("neg".into(), Value::Number(-12.0)),
        ("frac".into(), Value::Number(0.25)),
        ("big".into(), Value::Number(1e21)),
        ("small".into(), Value::Number(1.5e-7)),
        ("text".into(), s("q\" b\\ s/ \n\r\t\u{8}\u{c}\u{1}\u{1f} é 😀")),
        ("none".into(), Value::Array(vec![])),
        ("empty".into(), Value::Object(vec![])),
        ("list".into(), Value::Array(vec![Value::Object(vec![("k".into(), Value::Number(1.0))]), s("x")])),
    ])
}

const COMPACT: &str = "{\"null\":null,\"yes\":true,\"no\":false,\"int\":3,\"neg\":-12,\"frac\":0.25,\"big\":1e21,\
\"small\":1.5e-7,\"text\":\"q\\\" b\\\\ s/ \\n\\r\\t\\b\\f\\u0001\\u001f é 😀\",\"none\":[],\"empty\":{},\
\"list\":[{\"k\":1},\"x\"]}";

const PRETTY: &str = "{
  \"null\": null,
  \"yes\": true,
  \"no\": false,
  \"int\": 3,
  \"neg\": -12,
  \"frac\": 0.25,
  \"big\": 1e21,
  \"small\": 1.5e-7,
  \"text\": \"q\\\" b\\\\ s/ \\n\\r\\t\\b\\f\\u0001\\u001f é 😀\",
  \"none\": [],
  \"empty\": {},
  \"list\": [
    {
      \"k\": 1
    },
    \"x\"
  ]
}";

#[test]
fn golden() {
    assert_eq!(write(&sample()), COMPACT);
    assert_eq!(write_pretty(&sample()), PRETTY);
    let mut out = String::from(">");
    write_into(&mut out, &sample());
    assert_eq!(out, format!(">{COMPACT}"));
}

#[test]
fn text_round_trips() {
    assert_eq!(parse(&write(&sample())).unwrap(), sample());
    assert_eq!(parse(&write_pretty(&sample())).unwrap(), sample());
}

#[test]
fn special_numbers() {
    assert_eq!(write(&Value::Number(f64::NAN)), "null");
    assert_eq!(write(&Value::Number(f64::INFINITY)), "null");
    assert_eq!(write(&Value::Number(f64::NEG_INFINITY)), "null");
    assert_eq!(write(&Value::Number(-0.0)), "0");
}

fn same_bits(x: f64) {
    let text = write(&Value::Number(x));
    match parse(&text) {
        Ok(Value::Number(y)) => assert_eq!(x.to_bits(), y.to_bits(), "{x:e} written {text}"),
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn numbers_round_trip_bit_for_bit() {
    let mut state = 0x9e3779b97f4a7c15u64;
    let mut checked = 0;
    while checked < 100_000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let x = f64::from_bits(state);
        if x.is_finite() && x.to_bits() != (-0.0f64).to_bits() {
            same_bits(x);
            checked += 1;
        }
    }
    let two53 = 9007199254740992.0;
    for x in [f64::MAX, f64::MIN, f64::MIN_POSITIVE, 5e-324, two53, two53 + 2.0, 0.1, 1.0 / 3.0, 1e20, 1e-6, 1e-7] {
        same_bits(x);
    }
}
