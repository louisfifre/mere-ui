use crate::Value;
use std::fmt;

/// A type that can turn itself into a `Value`.
pub trait Encode {
    fn encode(&self) -> Value;
}

/// A type that can be read back from a `Value`.
pub trait Decode: Sized {
    fn decode(value: &Value) -> Result<Self, DecodeError>;
}

/// Where in the document decoding failed and what was expected: `$.places[2].name: expected a string`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodeError {
    // Innermost first: segments are added as decoding unwinds, and printed in reverse.
    segments: Vec<Segment>,
    what: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Segment {
    Key(String),
    Index(usize),
}

impl DecodeError {
    pub fn new(what: impl Into<String>) -> DecodeError {
        DecodeError { segments: Vec::new(), what: what.into() }
    }

    pub fn at_key(mut self, key: &str) -> DecodeError {
        self.segments.push(Segment::Key(key.to_string()));
        self
    }

    pub fn at_index(mut self, index: usize) -> DecodeError {
        self.segments.push(Segment::Index(index));
        self
    }

    pub fn path(&self) -> String {
        let mut path = String::from("$");
        for segment in self.segments.iter().rev() {
            match segment {
                Segment::Key(k) => {
                    path.push('.');
                    path.push_str(k);
                }
                Segment::Index(i) => path.push_str(&format!("[{i}]")),
            }
        }
        path
    }

    pub fn what(&self) -> &str {
        &self.what
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path(), self.what)
    }
}

impl std::error::Error for DecodeError {}

/// The member `key` of an object, decoded; the error carries the key in its path.
pub fn field<T: Decode>(object: &Value, key: &str) -> Result<T, DecodeError> {
    let members = object.as_object().ok_or_else(|| DecodeError::new("expected an object"))?;
    match members.iter().find(|(k, _)| k == key) {
        Some((_, v)) => T::decode(v).map_err(|e| e.at_key(key)),
        None => Err(DecodeError::new("missing member").at_key(key)),
    }
}

/// The same, giving `default` when the member is missing or null.
pub fn field_or<T: Decode>(object: &Value, key: &str, default: T) -> Result<T, DecodeError> {
    match object.get(key) {
        None | Some(Value::Null) => {
            if object.as_object().is_none() {
                return Err(DecodeError::new("expected an object"));
            }
            Ok(default)
        }
        Some(v) => T::decode(v).map_err(|e| e.at_key(key)),
    }
}

impl Encode for bool {
    fn encode(&self) -> Value {
        Value::Bool(*self)
    }
}
impl Decode for bool {
    fn decode(value: &Value) -> Result<bool, DecodeError> {
        value.as_bool().ok_or_else(|| DecodeError::new("expected a boolean"))
    }
}

impl Encode for f64 {
    fn encode(&self) -> Value {
        Value::Number(*self)
    }
}
impl Decode for f64 {
    fn decode(value: &Value) -> Result<f64, DecodeError> {
        value.as_f64().ok_or_else(|| DecodeError::new("expected a number"))
    }
}

impl Encode for f32 {
    fn encode(&self) -> Value {
        Value::Number(*self as f64)
    }
}
impl Decode for f32 {
    fn decode(value: &Value) -> Result<f32, DecodeError> {
        f64::decode(value).map(|x| x as f32)
    }
}

// A whole number the writer can carry exactly, beyond which a double no longer counts units.
const EXACT: f64 = 9007199254740992.0;

fn integer(value: &Value) -> Result<i64, DecodeError> {
    let x = f64::decode(value)?;
    if !x.is_finite() || x.fract() != 0.0 {
        return Err(DecodeError::new("expected an integer"));
    }
    if x.abs() > EXACT {
        return Err(DecodeError::new("integer out of range"));
    }
    Ok(x as i64)
}

macro_rules! integers {
    ($($t:ty),*) => {$(
        impl Encode for $t {
            fn encode(&self) -> Value {
                Value::Number(*self as f64)
            }
        }
        impl Decode for $t {
            fn decode(value: &Value) -> Result<$t, DecodeError> {
                <$t>::try_from(integer(value)?).map_err(|_| DecodeError::new("integer out of range"))
            }
        }
    )*};
}
integers!(i64, i32, u32, usize);

impl Encode for String {
    fn encode(&self) -> Value {
        Value::String(self.clone())
    }
}
impl Decode for String {
    fn decode(value: &Value) -> Result<String, DecodeError> {
        value.as_str().map(String::from).ok_or_else(|| DecodeError::new("expected a string"))
    }
}

impl Encode for str {
    fn encode(&self) -> Value {
        Value::String(self.to_string())
    }
}

impl Encode for Value {
    fn encode(&self) -> Value {
        self.clone()
    }
}
impl Decode for Value {
    fn decode(value: &Value) -> Result<Value, DecodeError> {
        Ok(value.clone())
    }
}

impl<T: Encode> Encode for Option<T> {
    fn encode(&self) -> Value {
        self.as_ref().map_or(Value::Null, T::encode)
    }
}
impl<T: Decode> Decode for Option<T> {
    fn decode(value: &Value) -> Result<Option<T>, DecodeError> {
        match value {
            Value::Null => Ok(None),
            v => T::decode(v).map(Some),
        }
    }
}

impl<T: Encode> Encode for Vec<T> {
    fn encode(&self) -> Value {
        Value::Array(self.iter().map(T::encode).collect())
    }
}
impl<T: Decode> Decode for Vec<T> {
    fn decode(value: &Value) -> Result<Vec<T>, DecodeError> {
        let items = value.as_array().ok_or_else(|| DecodeError::new("expected an array"))?;
        items.iter().enumerate().map(|(i, v)| T::decode(v).map_err(|e| e.at_index(i))).collect()
    }
}
