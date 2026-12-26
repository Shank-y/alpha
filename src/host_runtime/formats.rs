//! Bounded UTF-8 structured data codecs for opt-in hosts.
use super::{list, text, Result, MAX_BYTES, MAX_COLUMNS, MAX_ROWS};
use crate::core::value::Value;
use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::Value as Json;
use std::{
    collections::{BTreeMap, HashSet},
    fmt,
};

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
pub(super) fn parse_json(s: &str) -> Result<Value> {
    if s.len() > MAX_BYTES {
        return Err("JSON exceeds host byte limit".into());
    }
    check_json_integers(s)?;
    serde_json::from_str::<AlphaJson>(s)
        .map(|v| v.0)
        .map_err(|e| format!("invalid JSON: {e}"))
}
fn to_json_value(v: &Value, depth: usize) -> Result<Json> {
    if depth > 64 {
        return Err("JSON depth limit exceeded".into());
    }
    Ok(match v {
        Value::Integer(n) => Json::from(*n),
        Value::Decimal(n) => {
            Json::Number(serde_json::Number::from_f64(*n).ok_or("invalid JSON number")?)
        }
        Value::Boolean(b) => Json::Bool(*b),
        Value::Nothing => Json::Null,
        Value::Text(s) => Json::String(s.to_string()),
        Value::List(xs) => Json::Array(
            xs.iter()
                .map(|v| to_json_value(v, depth + 1))
                .collect::<Result<_>>()?,
        ),
        Value::Map(xs) => Json::Object(
            xs.iter()
                .map(|(k, v)| Ok((k.to_string(), to_json_value(v, depth + 1)?)))
                .collect::<Result<_>>()?,
        ),
    })
}
pub(super) fn to_json(v: &Value) -> Result<Value> {
    let s =
        serde_json::to_string(&to_json_value(v, 0)?).map_err(|_| "JSON serialization failed")?;
    if s.len() > MAX_BYTES {
        return Err("JSON exceeds host byte limit".into());
    }
    Ok(Value::text(s))
}
fn check_columns(xs: &[String]) -> Result<()> {
    let mut seen = HashSet::new();
    if xs.is_empty() || xs.len() > MAX_COLUMNS || xs.iter().any(|x| x.is_empty() || !seen.insert(x))
    {
        return Err("CSV requires unique nonempty column names".into());
    }
    Ok(())
}
pub(super) fn parse_csv(s: &str) -> Result<Value> {
    if s.len() > MAX_BYTES {
        return Err("CSV exceeds host byte limit".into());
    }
    let mut reader = csv::Reader::from_reader(s.as_bytes());
    let columns: Vec<_> = reader
        .headers()
        .map_err(|_| "invalid CSV headers")?
        .iter()
        .map(str::to_owned)
        .collect();
    check_columns(&columns)?;
    let mut rows = Vec::new();
    let mut bytes = 0usize;
    for row in reader.records() {
        if rows.len() >= MAX_ROWS {
            return Err("CSV row limit exceeded".into());
        }
        let row = row.map_err(|_| "CSV row has invalid width or encoding")?;
        for (k, v) in columns.iter().zip(row.iter()) {
            bytes = bytes.saturating_add(k.len()).saturating_add(v.len());
        }
        if bytes > MAX_BYTES {
            return Err("CSV expanded byte limit exceeded".into());
        }
        rows.push(Value::map(
            columns
                .iter()
                .zip(row.iter())
                .map(|(k, v)| (k.as_str().into(), Value::text(v)))
                .collect(),
        ));
    }
    Ok(Value::list(rows))
}
pub(super) fn to_csv(rows: &Value, columns: &Value) -> Result<Value> {
    let rows = list(rows)?;
    if rows.len() > MAX_ROWS {
        return Err("CSV row limit exceeded".into());
    }
    let columns = list(columns)?
        .iter()
        .map(|v| text(v).map(str::to_owned))
        .collect::<Result<Vec<_>>>()?;
    check_columns(&columns)?;
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(&columns).map_err(|_| "CSV write failed")?;
    for row in rows {
        let Value::Map(row) = row else {
            return Err("CSV rows must be maps".into());
        };
        let mut fields = Vec::new();
        for key in &columns {
            let v = row
                .get(key.as_str())
                .ok_or("CSV row is missing a requested column")?;
            fields.push(match v {
                Value::Nothing => String::new(),
                Value::Text(s) => s.to_string(),
                Value::Integer(_) | Value::Boolean(_) | Value::Decimal(_) => v.to_string(),
                _ => return Err("CSV fields must be scalar values".into()),
            });
        }
        w.write_record(fields).map_err(|_| "CSV write failed")?;
        // Flush to bound the encoded buffer, including quoting overhead.
        w.flush().map_err(|_| "CSV write failed")?;
        if w.get_ref().len() > MAX_BYTES {
            return Err("CSV exceeds host byte limit".into());
        }
    }
    let bytes = w.into_inner().map_err(|_| "CSV serialization failed")?;
    if bytes.len() > MAX_BYTES {
        return Err("CSV exceeds host byte limit".into());
    }
    Ok(Value::text(
        String::from_utf8(bytes).map_err(|_| "invalid CSV UTF-8")?,
    ))
}
