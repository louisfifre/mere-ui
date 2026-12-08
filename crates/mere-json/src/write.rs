use crate::Value;
use std::fmt::Write;

/// Compact text: no space at all.
pub fn write(value: &Value) -> String {
    let mut out = String::new();
    write_into(&mut out, value);
    out
}

/// Two-space indent, one member or item per line, no trailing newline.
pub fn write_pretty(value: &Value) -> String {
    let mut out = String::new();
    emit(&mut out, value, Some(0));
    out
}

/// Compact text appended to `out`, which is the only thing that grows.
pub fn write_into(out: &mut String, value: &Value) {
    emit(out, value, None);
}

fn newline(out: &mut String, depth: usize) {
    out.push('\n');
    for _ in 0..depth {
        out.push_str("  ");
    }
}

// `indent` is the current depth when pretty, None when compact.
fn emit(out: &mut String, value: &Value, indent: Option<usize>) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(x) => number(out, *x),
        Value::String(s) => string(out, s),
        Value::Array(items) => {
            if items.is_empty() {
                return out.push_str("[]");
            }
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if let Some(d) = indent {
                    newline(out, d + 1);
                }
                emit(out, item, indent.map(|d| d + 1));
            }
            if let Some(d) = indent {
                newline(out, d);
            }
            out.push(']');
        }
        Value::Object(members) => {
            if members.is_empty() {
                return out.push_str("{}");
            }
            out.push('{');
            for (i, (key, item)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if let Some(d) = indent {
                    newline(out, d + 1);
                }
                string(out, key);
                out.push(':');
                if indent.is_some() {
                    out.push(' ');
                }
                emit(out, item, indent.map(|d| d + 1));
            }
            if let Some(d) = indent {
                newline(out, d);
            }
            out.push('}');
        }
    }
}

/// A number is a double: whole values up to 2^53 are written as integers, larger integers are not carried
/// (an application writes such a value as a decimal string). The rest is the shortest text that reads back to
/// the same bits, in plain digits from 1e-6 up to 1e21 and in exponent form outside, as ECMAScript does.
/// A non-finite value is written `null`.
fn number(out: &mut String, x: f64) {
    if !x.is_finite() {
        out.push_str("null");
    } else if x.fract() == 0.0 && x.abs() <= 9007199254740992.0 {
        let _ = write!(out, "{}", x as i64);
    } else if (1e-6..1e21).contains(&x.abs()) {
        let _ = write!(out, "{x}");
    } else {
        let _ = write!(out, "{x:e}");
    }
}

fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
