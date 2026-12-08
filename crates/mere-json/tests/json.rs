use mere_json::{self, Value};

#[test]
fn json_reads_every_kind_of_value() {
    let text = "\u{feff} { \"a\": null, \"b\": [true, false, -1.5e2, 0, 3],\n \"c\": {\"d\": \"x\\ny\\u00e9\\ud83d\\ude80\\\"\\\\\\/\\b\\f\\r\\t\"}, \"a\": 1 } ";
    let value = mere_json::parse(text).unwrap();
    assert_eq!(value.get("a"), Some(&Value::Null));
    assert_eq!(
        value.get("b").unwrap().as_array().unwrap(),
        &[Value::Bool(true), Value::Bool(false), Value::Number(-150.0), Value::Number(0.0), Value::Number(3.0)]
    );
    let d = value.get("c").unwrap().get("d").unwrap().as_str().unwrap();
    assert_eq!(d, "x\ny\u{e9}\u{1f680}\"\\/\u{8}\u{c}\r\t");
    assert_eq!(value.get("missing"), None);
    let Value::Object(members) = &value else { panic!("not an object") };
    assert_eq!(members.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "a"]);
}

#[test]
fn json_rejects_malformed_text() {
    for bad in ["{} x", "\"open", "\"\\q\"", "[1,]", "{\"a\" 1}", "", "\"\\ud83d\"", "01x"] {
        assert!(mere_json::parse(bad).is_err(), "{bad:?} should fail");
    }
    let e = mere_json::parse("[1] 2").unwrap_err();
    assert_eq!((e.what, e.byte), ("trailing characters", 4));
}
