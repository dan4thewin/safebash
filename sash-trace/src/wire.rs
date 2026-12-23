//! Strict decoding of the checked JSON IR envelope.
//!
//! The document is kept as a JSON value; the printer checks every node's
//! exact field set as it walks. Duplicate keys and non-integer numbers are
//! rejected here, before any interpretation.

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use std::fmt;

pub const IR_VERSION: u64 = 13;

struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct StrictVisitor;
        impl<'de> Visitor<'de> for StrictVisitor {
            type Value = Strict;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON with unique fields and exact integers")
            }
            fn visit_bool<E: Error>(self, v: bool) -> Result<Strict, E> {
                Ok(Strict(Value::Bool(v)))
            }
            fn visit_i64<E: Error>(self, v: i64) -> Result<Strict, E> {
                Ok(Strict(Value::Number(Number::from(v))))
            }
            fn visit_u64<E: Error>(self, v: u64) -> Result<Strict, E> {
                Ok(Strict(Value::Number(Number::from(v))))
            }
            fn visit_f64<E: Error>(self, _: f64) -> Result<Strict, E> {
                Err(E::custom("floating-point or out-of-range JSON number"))
            }
            fn visit_str<E: Error>(self, v: &str) -> Result<Strict, E> {
                Ok(Strict(Value::String(v.to_owned())))
            }
            fn visit_string<E: Error>(self, v: String) -> Result<Strict, E> {
                Ok(Strict(Value::String(v)))
            }
            fn visit_unit<E: Error>(self) -> Result<Strict, E> {
                Ok(Strict(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
                let mut items = Vec::new();
                while let Some(Strict(item)) = seq.next_element()? {
                    items.push(item);
                }
                Ok(Strict(Value::Array(items)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
                let mut fields = Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    if fields.contains_key(&key) {
                        return Err(A::Error::custom(format!("duplicate JSON field {key:?}")));
                    }
                    let Strict(value) = map.next_value()?;
                    fields.insert(key, value);
                }
                Ok(Strict(Value::Object(fields)))
            }
        }
        deserializer.deserialize_any(StrictVisitor)
    }
}

/// Decode and check the envelope. Returns the whole document.
pub fn decode(bytes: &[u8]) -> Result<Value, String> {
    let Strict(doc) = serde_json::from_slice(bytes).map_err(|e| format!("invalid IR: {e}"))?;
    let version = doc
        .get("ir_version")
        .and_then(Value::as_u64)
        .ok_or("invalid IR: missing or non-integer ir_version")?;
    if version != IR_VERSION {
        return Err(format!(
            "unsupported: ir_version {version}; expected {IR_VERSION}"
        ));
    }
    let validation = doc
        .get("validation")
        .and_then(Value::as_object)
        .ok_or("invalid IR: missing validation")?;
    for check in [
        "structure",
        "binding_resolution",
        "types",
        "source_taint",
        "ssa_taint",
    ] {
        match validation.get(check).and_then(Value::as_str) {
            Some("enforced") => {}
            Some(other) => {
                return Err(format!(
                    "unsupported: validation {check} is {other:?}; the augmentor requires checked input"
                ))
            }
            None => return Err(format!("invalid IR: missing validation {check}")),
        }
    }
    Ok(doc)
}
