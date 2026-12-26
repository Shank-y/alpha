//! Shared strict JSON parser for host and browser application boundaries.
use crate::core::value::Value;
use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use std::{collections::BTreeMap, fmt};
type Result<T> = std::result::Result<T, String>;
const MAX_BYTES: usize = 1_048_576;
struct AlphaJson(Value);
impl<'de> Deserialize<'de> for AlphaJson {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = AlphaJson;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an Alpha-compatible JSON value")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> std::result::Result<Self::Value, E> {
                Ok(AlphaJson(Value::Boolean(v)))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(AlphaJson(Value::Integer(v)))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> std::result::Result<Self::Value, E> {
                i64::try_from(v)
                    .map(|n| AlphaJson(Value::Integer(n)))
                    .map_err(|_| E::custom("JSON integer exceeds Alpha i64"))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> std::result::Result<Self::Value, E> {
                if v.is_finite() {
                    Ok(AlphaJson(Value::Decimal(v)))
                } else {
                    Err(E::custom("non-finite JSON number"))
                }
            }
            fn visit_str<E: de::Error>(self, v: &str) -> std::result::Result<Self::Value, E> {
                Ok(AlphaJson(Value::text(v)))
            }
            fn visit_unit<E: de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(AlphaJson(Value::Nothing))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                while let Some(v) = a.next_element::<AlphaJson>()? {
                    if out.len() >= 65_535 {
                        return Err(de::Error::custom("JSON list exceeds host item limit"));
                    }
                    out.push(v.0);
                }
                Ok(AlphaJson(Value::list(out)))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((k, v)) = a.next_entry::<String, AlphaJson>()? {
                    if out.len() >= 65_535 {
                        return Err(de::Error::custom("JSON map exceeds host item limit"));
                    }
                    if out.insert(k.into(), v.0).is_some() {
                        return Err(de::Error::custom("duplicate JSON key"));
                    }
                }
                Ok(AlphaJson(Value::map(out)))
            }
        }
        d.deserialize_any(V)
    }
}
// JSON's number visitor may report very large integer literals as f64. Reject
// integers outside Alpha's i64 domain before decoding, without inspecting quoted text.
fn check_json_integers(s: &str) -> Result<()> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'"' {
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    i += 2;
                } else if b[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
        } else if b[i].is_ascii_digit() || b[i] == b'-' {
            let start = i;
            i += 1;
            while i < b.len()
                && (b[i].is_ascii_digit() || matches!(b[i], b'.' | b'e' | b'E' | b'+' | b'-'))
            {
                i += 1;
            }
            let number = &s[start..i];
            if !number.contains(['.', 'e', 'E']) && number.parse::<i64>().is_err() {
                return Err("JSON integer exceeds Alpha i64 or is malformed".into());
            }
        } else {
            i += 1;
        }
    }
    Ok(())
}
pub(crate) fn parse_json(s: &str) -> Result<Value> {
    if s.len() > MAX_BYTES {
        return Err("JSON exceeds host byte limit".into());
    }
    check_json_integers(s)?;
    serde_json::from_str::<AlphaJson>(s)
        .map(|v| v.0)
        .map_err(|e| format!("invalid JSON: {e}"))
}
