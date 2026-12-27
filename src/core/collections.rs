//! Deterministic, immutable collection operations shared by the VM instructions and builtins.
use super::{
    value::Value,
    vm::{equal, integer, Limits},
};
use std::{collections::BTreeMap, sync::Arc};

pub(super) fn text(v: &Value) -> Result<&str, String> {
    if let Value::Text(s) = v {
        Ok(s)
    } else {
        Err(format!("expected TEXT, got {}", v.type_name()))
    }
}
fn position(v: &Value) -> Result<u64, String> {
    u64::try_from(integer(v)?).map_err(|_| "index must be nonnegative".into())
}
pub(super) fn lookup(v: &Value, k: &Value) -> Result<Option<Value>, String> {
    match v {
        Value::List(xs) => Ok(usize::try_from(position(k)?)
            .ok()
            .and_then(|i| xs.get(i).cloned())),
        Value::Text(s) => Ok(usize::try_from(position(k)?)
            .ok()
            .and_then(|i| s.chars().nth(i))
            .map(|c| Value::text(c.to_string()))),
        Value::Map(xs) => Ok(xs.get(text(k)?).cloned()),
        _ => Err("indexing expects LIST, MAP or TEXT".into()),
    }
}
pub(super) fn index(v: &Value, k: &Value) -> Result<Value, String> {
    lookup(v, k)?.ok_or_else(|| match v {
        Value::List(_) => "list index out of bounds".into(),
        Value::Text(_) => "text index out of bounds".into(),
        Value::Map(_) => format!("map key not found: {}", k),
        _ => unreachable!(),
    })
}
pub(super) fn make_map(values: Vec<Value>) -> Result<Value, String> {
    let mut map = BTreeMap::new();
    let mut iter = values.into_iter();
    while let Some(key) = iter.next() {
        let Value::Text(k) = key else {
            return Err("map key must be TEXT".into());
        };
        let value = iter.next().ok_or("map value missing")?;
        if map.insert(k, value).is_some() {
            return Err("duplicate map key".into());
        }
    }
    Ok(Value::map(map))
}
pub(super) fn set_path(
    root: Value,
    path: &[Value],
    replacement: Value,
    limits: &Limits,
) -> Result<Value, String> {
    let Some((key, tail)) = path.split_first() else {
        return Ok(replacement);
    };
    match root {
        Value::List(mut xs) => {
            let i = usize::try_from(position(key)?).map_err(|_| "list index out of bounds")?;
            let old = xs.get(i).ok_or("list index out of bounds")?;
            let new = set_path(old.clone(), tail, replacement, limits)?;
            if let Some(unique) = Arc::get_mut(&mut xs) {
                unique[i] = new;
                Ok(Value::List(xs))
            } else {
                let mut copy = xs.to_vec();
                copy[i] = new;
                Ok(Value::list(copy))
            }
        }
        Value::Map(mut xs) => {
            let k = text(key)?;
            let new = if tail.is_empty() {
                replacement
            } else {
                let old = xs.get(k).ok_or_else(|| format!("map key not found: {k}"))?;
                set_path(old.clone(), tail, replacement, limits)?
            };
            if !xs.contains_key(k) && xs.len() >= limits.max_value_items {
                return Err("map size limit exceeded".into());
            }
            Arc::make_mut(&mut xs).insert(Arc::from(k), new);
            Ok(Value::Map(xs))
        }
        _ => Err("indexed assignment expects LIST or MAP".into()),
    }
}
pub(super) fn contains(collection: &Value, needle: &Value) -> Result<bool, String> {
    match collection {
        Value::List(xs) => Ok(xs.iter().any(|v| equal(v, needle))),
        Value::Map(xs) => Ok(xs.contains_key(text(needle)?)),
        Value::Text(s) => Ok(s.contains(text(needle)?)),
        _ => Err("CONTAINS expects LIST, MAP or TEXT".into()),
    }
}
pub(super) fn remove(collection: &Value, key: &Value) -> Result<Value, String> {
    match collection {
        Value::List(xs) => {
            let i = usize::try_from(position(key)?).map_err(|_| "list index out of bounds")?;
            if i >= xs.len() {
                return Err("list index out of bounds".into());
            }
            let mut xs = xs.to_vec();
            xs.remove(i);
            Ok(Value::list(xs))
        }
        Value::Map(xs) => {
            let mut copy = (**xs).clone();
            copy.remove(text(key)?);
            Ok(Value::map(copy))
        }
        _ => Err("REMOVE expects LIST or MAP".into()),
    }
}
pub(super) fn slice(collection: &Value, start: &Value, end: &Value) -> Result<Value, String> {
    let (start, end) = (position(start)?, position(end)?);
    if start > end {
        return Err("SLICE start is greater than end".into());
    }
    let start = usize::try_from(start).map_err(|_| "slice out of bounds")?;
    let end = usize::try_from(end).map_err(|_| "slice out of bounds")?;
    match collection {
        Value::List(xs) => Ok(Value::list(
            xs.get(start..end).ok_or("slice out of bounds")?.to_vec(),
        )),
        Value::Text(s) => {
            let len = s.chars().count();
            if end > len {
                return Err("slice out of bounds".into());
            }
            Ok(Value::text(
                s.chars().skip(start).take(end - start).collect::<String>(),
            ))
        }
        _ => Err("SLICE expects LIST or TEXT".into()),
    }
}
pub(super) fn span(start: i64, end: i64, step: i64, limits: &Limits) -> Result<Value, String> {
    if step == 0 {
        return Err("SPAN step cannot be zero".into());
    }
    let (start, end, step) = (i128::from(start), i128::from(end), i128::from(step));
    if (step > 0 && end < start) || (step < 0 && end > start) {
        return Ok(Value::list(vec![]));
    }
    let count = (end - start) / step + 1;
    if count >= limits.max_value_items as i128 {
        return Err("SPAN exceeds list size limit".into());
    }
    Ok(Value::list(
        (0..count)
            .map(|i| Value::Integer((start + i * step) as i64))
            .collect(),
    ))
}
pub(super) fn iterable(v: &Value, limits: &Limits) -> Result<Value, String> {
    match v {
        Value::List(_) => Ok(v.clone()),
        Value::Map(xs) => Ok(Value::list(xs.keys().map(Value::text).collect())),
        Value::Text(s) => {
            if s.chars().count() >= limits.max_value_items {
                return Err("text iteration exceeds list size limit".into());
            }
            Ok(Value::list(
                s.chars().map(|c| Value::text(c.to_string())).collect(),
            ))
        }
        _ => Err("FOR EACH expects LIST, MAP or TEXT".into()),
    }
}
