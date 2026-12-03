use serde::de::{DeserializeOwned, Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Number, Value};
use std::fmt;

macro_rules! record {
    ($name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
        #[serde(deny_unknown_fields)]
        pub(crate) struct $name {
            $(#[serde(deserialize_with = "required")] pub $field: $ty),*
        }
    };
}

macro_rules! tagged {
    ($name:ident { $($variant:ident { $($field:ident: $ty:ty),* $(,)? }),* $(,)? }) => {
        #[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
        #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
        #[allow(clippy::enum_variant_names, reason = "Names mirror the versioned wire tags")]
        pub(crate) enum $name {
            $($variant { $(#[serde(deserialize_with = "required")] $field: $ty),* }),*
        }
    };
}

macro_rules! choices {
    ($name:ident { $($variant:ident),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum $name { $($variant),* }
    };
}

pub(crate) mod ast;
pub(crate) mod facts;

use ast::{Origin, Program};
use facts::Facts;

// deserialize_with makes even nullable fields mandatory in the wire document.
fn required<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer)
}

record!(Document {
    ir_version: u64,
    producer: Producer,
    validation: Validation,
    qualifications: Qualifications,
    capabilities: Capabilities,
    program: Program,
    facts: Facts,
});
record!(Producer {
    name: ProducerName,
    version: String
});
choices!(ProducerName { Sash });
choices!(Enforced { Enforced });
choices!(TaintPolicy { Enforced, Bypassed });
record!(Validation {
    structure: Enforced,
    binding_resolution: Enforced,
    types: Enforced,
    source_taint: TaintPolicy,
    ssa_taint: TaintPolicy,
});
record!(Qualifications {
    command_resolution: CommandResolution,
    regex_dialect: RegexDialect,
    lowering_observations: LoweringTarget,
});
choices!(CommandResolution { ProducerFilesystem });
choices!(RegexDialect { Plan9 });
choices!(LoweringTarget { NativeLinux });
record!(Capabilities {
    signal_plan: UnavailableCapability,
    target_regex_proofs: UnavailableCapability,
});
record!(UnavailableCapability {
    status: Availability
});
choices!(Availability { Unavailable });

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node<K> {
    pub id: Option<u64>,
    pub origin: Origin,
    pub kind: K,
}

impl<'de, K: DeserializeOwned> Deserialize<'de> for Node<K> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Map::<String, Value>::deserialize(deserializer)?;
        let id = fields
            .remove("id")
            .ok_or_else(|| D::Error::missing_field("id"))?;
        let origin = fields
            .remove("origin")
            .ok_or_else(|| D::Error::missing_field("origin"))?;
        Ok(Self {
            id: serde_json::from_value(id).map_err(D::Error::custom)?,
            origin: serde_json::from_value(origin).map_err(D::Error::custom)?,
            kind: serde_json::from_value(Value::Object(fields)).map_err(D::Error::custom)?,
        })
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub(crate) struct NodeFact<T> {
    pub node: u64,
    #[serde(deserialize_with = "required")]
    pub value: T,
}

struct UniqueValue(Value);

impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UniqueVisitor;
        impl<'de> Visitor<'de> for UniqueVisitor {
            type Value = UniqueValue;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("JSON with unique fields and exact 64-bit integers")
            }

            fn visit_bool<E: Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Bool(value)))
            }

            fn visit_i64<E: Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Number(Number::from(value))))
            }

            fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Number(Number::from(value))))
            }

            fn visit_f64<E: Error>(self, _: f64) -> Result<Self::Value, E> {
                Err(E::custom("floating-point or out-of-range JSON number"))
            }

            fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::String(value.to_owned())))
            }

            fn visit_string<E: Error>(self, value: String) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::String(value)))
            }

            fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Null))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(UniqueValue(value)) = seq.next_element()? {
                    values.push(value);
                }
                Ok(UniqueValue(Value::Array(values)))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut fields = Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    if fields.contains_key(&key) {
                        return Err(A::Error::custom(format!("duplicate JSON field {key:?}")));
                    }
                    let UniqueValue(value) = map.next_value()?;
                    fields.insert(key, value);
                }
                Ok(UniqueValue(Value::Object(fields)))
            }
        }
        deserializer.deserialize_any(UniqueVisitor)
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Document, String> {
    let UniqueValue(value) = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    let version = value
        .get("ir_version")
        .and_then(Value::as_u64)
        .ok_or("missing or non-integer ir_version")?;
    if version != 6 {
        return Err(format!("unsupported: ir_version {version}; expected 6"));
    }
    serde_json::from_value(value).map_err(|error| error.to_string())
}
