//! Canonical JSON (RFC 8785, JCS) for the subset Genesis writes, and the
//! hashes built on it.
//!
//! Two files with the same meaning give the same bytes, whatever their
//! key order or whitespace. Numbers are integers only: JCS writes numbers
//! as IEEE doubles, so a `u64` above 2^53 would change silently. Callers
//! write such values (seeds, salts) as decimal strings.

use serde_json::Value;
use std::cmp::Ordering;
use std::fmt::Write as _;

/// Largest integer a double holds exactly (`Number.MAX_SAFE_INTEGER`).
pub const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonicalError {
    /// A number with a fraction or an exponent.
    Fraction(String),
    /// An integer a double cannot hold exactly.
    TooBig(String),
}

impl std::fmt::Display for CanonicalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CanonicalError::Fraction(n) => write!(f, "only whole numbers are allowed, but found {n}"),
            CanonicalError::TooBig(n) => {
                write!(f, "number {n} is above 2^53: write such numbers as strings")
            }
        }
    }
}

impl std::error::Error for CanonicalError {}

/// The canonical bytes of `value`: keys sorted by UTF-16 code units, no
/// whitespace, strings escaped as ES6 `JSON.stringify` does.
pub fn canonical_json(value: &Value) -> Result<Vec<u8>, CanonicalError> {
    let mut out = String::new();
    write_value(value, &mut out)?;
    Ok(out.into_bytes())
}

/// BLAKE3 of the canonical bytes, lowercase hex.
pub fn hash_hex(value: &Value) -> Result<String, CanonicalError> {
    let bytes = canonical_json(value)?;
    let hash = blake3::hash(&bytes);
    let mut s = String::with_capacity(64);
    for b in hash.as_bytes() {
        let _ = write!(s, "{b:02x}");
    }
    Ok(s)
}

fn write_value(value: &Value, out: &mut String) -> Result<(), CanonicalError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                if i.unsigned_abs() > MAX_SAFE_INTEGER {
                    return Err(CanonicalError::TooBig(n.to_string()));
                }
                let _ = write!(out, "{i}");
            } else if let Some(u) = n.as_u64() {
                if u > MAX_SAFE_INTEGER {
                    return Err(CanonicalError::TooBig(n.to_string()));
                }
                let _ = write!(out, "{u}");
            } else {
                return Err(CanonicalError::Fraction(n.to_string()));
            }
        }
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|a, b| utf16_cmp(a.0, b.0));
            out.push('{');
            for (i, (k, v)) in entries.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(k, out);
                out.push(':');
                write_value(v, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

/// Key order of JCS: by UTF-16 code units, not by code points.
fn utf16_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn canon(v: &Value) -> String {
        String::from_utf8(canonical_json(v).unwrap()).unwrap()
    }

    #[test]
    fn rfc8785_key_order_is_by_utf16_units() {
        // RFC 8785, section 3.2.3.
        let v: Value = serde_json::from_str(
            r#"{
              "\u20ac": "Euro Sign",
              "\r": "Carriage Return",
              "\ufb33": "Hebrew Letter Dalet With Dagesh",
              "1": "One",
              "\ud83d\ude00": "Emoji: Grinning Face",
              "\u0080": "Control",
              "\u00f6": "Latin Small Letter O With Diaeresis"
            }"#,
        )
        .unwrap();
        let expected = concat!(
            "{\"\\r\":\"Carriage Return\",\"1\":\"One\",\"\u{80}\":\"Control\",",
            "\"\u{f6}\":\"Latin Small Letter O With Diaeresis\",\"\u{20ac}\":\"Euro Sign\",",
            "\"\u{1f600}\":\"Emoji: Grinning Face\",\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}"
        );
        assert_eq!(canon(&v), expected);
    }

    #[test]
    fn rfc8785_string_escapes() {
        // RFC 8785, section 3.2.2, without the floating-point numbers.
        let v: Value = serde_json::from_str(
            r#"{"string": "\u20ac$\u000F\u000aA'\u0042\u0022\u005c\\\"\/", "literals": [null, true, false]}"#,
        )
        .unwrap();
        assert_eq!(canon(&v), r#"{"literals":[null,true,false],"string":"€$\u000f\nA'B\"\\\\\"/"}"#);
        let all = json!("\u{8}\u{c}\n\r\t\u{1}\u{1f}\u{7f}\u{2028}é");
        assert_eq!(canon(&all), "\"\\b\\f\\n\\r\\t\\u0001\\u001f\u{7f}\u{2028}é\"");
    }

    #[test]
    fn nesting_and_whitespace_do_not_matter() {
        let a: Value = serde_json::from_str(r#"{ "b": [1, {"y": 2, "x": -3}], "a": {} }"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"a":{},"b":[1,{"x":-3,"y":2}]}"#).unwrap();
        assert_eq!(canon(&a), r#"{"a":{},"b":[1,{"x":-3,"y":2}]}"#);
        assert_eq!(hash_hex(&a).unwrap(), hash_hex(&b).unwrap());
        assert_eq!(hash_hex(&a).unwrap().len(), 64);
        assert_ne!(hash_hex(&a).unwrap(), hash_hex(&json!({"a": {}})).unwrap());
    }

    #[test]
    fn only_safe_integers() {
        let safe = json!([0, -1, 9007199254740991_u64, -9007199254740991_i64]);
        assert_eq!(canon(&safe), "[0,-1,9007199254740991,-9007199254740991]");
        assert!(matches!(canonical_json(&json!(9007199254740992_u64)), Err(CanonicalError::TooBig(_))));
        assert!(matches!(canonical_json(&json!(-9007199254740992_i64)), Err(CanonicalError::TooBig(_))));
        assert!(matches!(canonical_json(&json!(u64::MAX)), Err(CanonicalError::TooBig(_))));
        let float: Value = serde_json::from_str("[1.0]").unwrap();
        assert!(matches!(canonical_json(&float), Err(CanonicalError::Fraction(_))));
        let exp: Value = serde_json::from_str("1e30").unwrap();
        assert!(matches!(canonical_json(&exp), Err(CanonicalError::Fraction(_))));
    }
}
