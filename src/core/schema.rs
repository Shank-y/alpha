//! Bounded, deterministic value contracts. Schemas are data, never executable code.
use super::value::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug)]
enum Schema {
    Primitive(String),
    List(Box<Schema>),
    Map(Box<Schema>),
    Record(BTreeMap<Arc<str>, Schema>, BTreeSet<Arc<str>>),
    Union(Vec<Schema>),
    Enum(Vec<Value>),
}
fn parse(v: &Value, depth: usize, nodes: &mut usize) -> Result<Schema, String> {
    *nodes += 1;
    if depth > 16 || *nodes > 256 {
        return Err("schema exceeds depth or node limit".into());
    }
    if let Value::Text(t) = v {
        let ty = t.to_ascii_uppercase();
        return match ty.as_str() {
            "ANY" | "INTEGER" | "NUMBER" | "TEXT" | "BOOLEAN" | "LIST" | "MAP" | "NOTHING" => {
                Ok(Schema::Primitive(ty))
            }
            _ => Err(format!("unknown schema type {t}")),
        };
    }
    let Value::Map(m) = v else {
        return Err("schema must be a type name or schema map".into());
    };
    if let Some(x) = m.get("record") {
        if m.keys()
            .any(|k| !matches!(k.as_ref(), "record" | "optional"))
        {
            return Err("unknown record schema property".into());
        }
        let Value::Map(fields) = x else {
            return Err("record fields must be a map".into());
        };
        let mut required = BTreeMap::new();
        for (key, sub) in fields.iter() {
            required.insert(key.clone(), parse(sub, depth + 1, nodes)?);
        }
        let mut optional = BTreeSet::new();
        if let Some(items) = m.get("optional") {
            let Value::List(items) = items else {
                return Err("optional must be a list of field names".into());
            };
            for field in items.iter() {
                let Value::Text(field) = field else {
                    return Err("optional field must be TEXT".into());
                };
                if !required.contains_key(field) || !optional.insert(field.clone()) {
                    return Err("unknown or duplicate optional field".into());
                }
            }
        }
        return Ok(Schema::Record(required, optional));
    }
    if m.len() != 1 {
        return Err("schema must have exactly one kind".into());
    }
    let (kind, child) = m.iter().next().ok_or("empty schema")?;
    match kind.as_ref() {
        "list" => Ok(Schema::List(Box::new(parse(child, depth + 1, nodes)?))),
        "map" => Ok(Schema::Map(Box::new(parse(child, depth + 1, nodes)?))),
        "union" => {
            let Value::List(alts) = child else {
                return Err("union requires LIST".into());
            };
            if !(1..=8).contains(&alts.len()) {
                return Err("union requires 1 to 8 alternatives".into());
            }
            Ok(Schema::Union(
                alts.iter()
                    .map(|a| parse(a, depth + 1, nodes))
                    .collect::<Result<_, _>>()?,
            ))
        }
        "enum" => {
            let Value::List(alts) = child else {
                return Err("enum requires LIST".into());
            };
            if !(1..=64).contains(&alts.len())
                || alts
                    .iter()
                    .any(|a| matches!(a, Value::Map(_) | Value::List(_)))
            {
                return Err("enum requires 1 to 64 scalar values".into());
            }
            Ok(Schema::Enum(alts.to_vec()))
        }
        _ => Err(format!("unknown schema kind {kind}")),
    }
}
// Limit evaluation independently of VM steps. VM also charges each visit.
fn check(
    v: &Value,
    s: &Schema,
    visits: &mut usize,
    charge: &mut impl FnMut() -> Result<(), String>,
) -> Result<Option<String>, String> {
    *visits += 1;
    if *visits > 65_536 {
        return Err("schema validation work limit exceeded".into());
    }
    charge()?;
    let mismatch = |msg: &str| Ok(Some(msg.to_string()));
    match s {
        Schema::Primitive(t) => {
            let actual = v.type_name();
            if t == "ANY" || t == actual || (t == "NUMBER" && actual == "INTEGER") {
                Ok(None)
            } else {
                mismatch(&format!("expected {t}, got {actual}"))
            }
        }
        Schema::List(item) => {
            let Value::List(values) = v else {
                return mismatch("expected LIST");
            };
            for (i, value) in values.iter().enumerate() {
                if let Some(error) = check(value, item, visits, charge)? {
                    return mismatch(&format!("[{i}]: {error}"));
                }
            }
            Ok(None)
        }
        Schema::Map(item) => {
            let Value::Map(values) = v else {
                return mismatch("expected MAP");
            };
            for (key, value) in values.iter() {
                if let Some(error) = check(value, item, visits, charge)? {
                    return mismatch(&format!("[{key:?}]: {error}"));
                }
            }
            Ok(None)
        }
        Schema::Record(fields, optional) => {
            let Value::Map(values) = v else {
                return mismatch("expected record MAP");
            };
            for (key, sub) in fields {
                match values.get(key) {
                    Some(value) => {
                        if let Some(error) = check(value, sub, visits, charge)? {
                            return mismatch(&format!("field {key:?}: {error}"));
                        }
                    }
                    None if optional.contains(key) => {}
                    None => return mismatch(&format!("missing required field {key:?}")),
                }
            }
            for key in values.keys() {
                charge()?;
                if !fields.contains_key(key) {
                    return mismatch(&format!("unexpected field {key:?}"));
                }
            }
            Ok(None)
        }
        Schema::Union(alts) => {
            for alt in alts {
                if check(v, alt, visits, charge)?.is_none() {
                    return Ok(None);
                }
            }
            mismatch("no union alternative matched")
        }
        Schema::Enum(alts) => {
            for alt in alts {
                charge()?;
                if super::vm::equal(v, alt) {
                    return Ok(None);
                }
            }
            mismatch("value is not an enum alternative")
        }
    }
}
pub(super) fn validate(
    v: &Value,
    schema: &Value,
    mut charge: impl FnMut() -> Result<(), String>,
) -> Result<Option<String>, String> {
    let mut nodes = 0;
    let s = parse(schema, 0, &mut nodes)?;
    let mut visits = 0;
    check(v, &s, &mut visits, &mut charge)
}
pub(super) fn result(value: Value, error: Option<String>) -> Value {
    let mut m = BTreeMap::new();
    m.insert(Arc::from("ok"), Value::Boolean(error.is_none()));
    m.insert(
        Arc::from("value"),
        if error.is_none() {
            value
        } else {
            Value::Nothing
        },
    );
    m.insert(
        Arc::from("error"),
        error.map_or(Value::Nothing, Value::text),
    );
    Value::map(m)
}
