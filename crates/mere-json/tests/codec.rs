use mere_json::{field, field_or, parse, write, Decode, DecodeError, Encode, Value};

#[derive(Debug, PartialEq)]
struct Place {
    name: String,
    height: i32,
    tags: Vec<String>,
    note: Option<String>,
}

#[derive(Debug, PartialEq)]
struct Atlas {
    places: Vec<Place>,
}

impl Encode for Place {
    fn encode(&self) -> Value {
        Value::Object(vec![
            ("name".into(), self.name.encode()),
            ("height".into(), self.height.encode()),
            ("tags".into(), self.tags.encode()),
            ("note".into(), self.note.encode()),
        ])
    }
}
impl Decode for Place {
    fn decode(v: &Value) -> Result<Place, DecodeError> {
        Ok(Place {
            name: field(v, "name")?,
            height: field(v, "height")?,
            tags: field_or(v, "tags", Vec::new())?,
            note: field_or(v, "note", None)?,
        })
    }
}
impl Encode for Atlas {
    fn encode(&self) -> Value {
        Value::Object(vec![("places".into(), self.places.encode())])
    }
}
impl Decode for Atlas {
    fn decode(v: &Value) -> Result<Atlas, DecodeError> {
        Ok(Atlas { places: field(v, "places")? })
    }
}

fn place(name: &str, note: Option<&str>) -> Place {
    Place { name: name.into(), height: -40, tags: vec!["a".into(), "b".into()], note: note.map(String::from) }
}

fn decode_text(text: &str) -> Result<Atlas, DecodeError> {
    Atlas::decode(&parse(text).unwrap())
}

#[test]
fn struct_round_trips() {
    let atlas = Atlas { places: vec![place("one", None), place("two", Some("n"))] };
    let back = Atlas::decode(&parse(&write(&atlas.encode())).unwrap()).unwrap();
    assert_eq!(back, atlas);
}

#[test]
fn defaults_fill_missing_and_null() {
    let atlas = decode_text(r#"{"places":[{"name":"x","height":1,"tags":null}]}"#).unwrap();
    assert_eq!(atlas.places[0].tags, Vec::<String>::new());
    assert_eq!(atlas.places[0].note, None);
}

#[test]
fn errors_carry_their_path() {
    let text = r#"{"places":[{"name":"a","height":1},{"name":"b","height":2},{"name":5,"height":3}]}"#;
    let e = decode_text(text).unwrap_err();
    assert_eq!(e.to_string(), "$.places[2].name: expected a string");
    assert_eq!((e.path().as_str(), e.what()), ("$.places[2].name", "expected a string"));
    let e = decode_text(r#"{"places":[{"name":"a"}]}"#).unwrap_err();
    assert_eq!(e.to_string(), "$.places[0].height: missing member");
    let e = decode_text(r#"{"places":[{"name":"a","height":3000000000}]}"#).unwrap_err();
    assert_eq!(e.to_string(), "$.places[0].height: integer out of range");
    let e = decode_text(r#"{"places":[{"name":"a","height":1.5}]}"#).unwrap_err();
    assert_eq!(e.to_string(), "$.places[0].height: expected an integer");
    assert_eq!(decode_text("[]").unwrap_err().to_string(), "$: expected an object");
    assert_eq!(decode_text(r#"{"places":1}"#).unwrap_err().to_string(), "$.places: expected an array");
}

#[test]
fn scalars() {
    let n = |x: f64| Value::Number(x);
    assert_eq!(bool::decode(&n(1.0)).unwrap_err().what(), "expected a boolean");
    assert_eq!(f64::decode(&Value::Null).unwrap_err().what(), "expected a number");
    assert_eq!(u32::decode(&n(-1.0)).unwrap_err().what(), "integer out of range");
    assert_eq!(i64::decode(&n(1e300)).unwrap_err().what(), "integer out of range");
    assert_eq!(usize::decode(&n(f64::NAN)).unwrap_err().what(), "expected an integer");
    assert_eq!(i64::decode(&n(-9007199254740992.0)).unwrap(), -9007199254740992);
    assert_eq!(f32::decode(&n(0.5)).unwrap(), 0.5f32);
    assert_eq!(write(&f64::NAN.encode()), "null");
    assert_eq!(Option::<i32>::decode(&Value::Null).unwrap(), None);
}
