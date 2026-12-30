//! Typed drawing commands and scene geometry. No raw canvas JS, SVG markup,
//! external URLs, arbitrary shader strings or unbounded asset decoding.
use super::{attr, bad, id, list, mapping, text};
use crate::{core::value::Value, Diagnostic};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
type Map = BTreeMap<Arc<str>, Value>;
fn num(v: &Value, min: f64, max: f64) -> Result<f64, Diagnostic> {
    let n = match v {
        Value::Integer(n) => *n as f64,
        Value::Decimal(n) => *n,
        _ => return Err(bad("drawing coordinate requires NUMBER")),
    };
    if !n.is_finite() || n < min || n > max {
        return Err(bad("drawing coordinate outside bounds"));
    }
    Ok(n)
}
fn n(m: &Map, k: &str, min: f64, max: f64) -> Result<f64, Diagnostic> {
    num(attr(m, k)?, min, max)
}
pub(super) fn dimensions(m: &Map) -> Result<(i64, i64), Diagnostic> {
    let get = |k| match attr(m, k)? {
        Value::Integer(n) if (32..=1920).contains(n) => Ok(*n),
        _ => Err(bad("scene dimensions require 32–1920 pixels")),
    };
    Ok((get("width")?, get("height")?))
}
fn color(v: &Value) -> Result<&str, Diagnostic> {
    let s = text(v)?;
    if s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(bad("drawing color must be #RRGGBB"));
    }
    Ok(s)
}
fn fields(m: &Map, allowed: &[&str]) -> Result<(), Diagnostic> {
    if m.keys().any(|k| !allowed.contains(&k.as_ref())) {
        return Err(bad("unknown drawing property"));
    }
    Ok(())
}
fn assets(m: &Map) -> Result<Json, Diagnostic> {
    let Some(v) = m.get("assets") else {
        return Ok(json!({}));
    };
    let m = mapping(v)?;
    if m.len() > 16 {
        return Err(bad("scene asset count limit"));
    }
    let mut out = serde_json::Map::new();
    let mut size = 0usize;
    for (k, v) in m {
        if !id(k) {
            return Err(bad("invalid scene asset alias"));
        }
        let a = mapping(v)?;
        fields(a, &["mime", "data"])?;
        let mime = text(attr(a, "mime")?)?;
        let data = text(attr(a, "data")?)?;
        if !matches!(
            mime,
            "image/png" | "image/jpeg" | "image/webp" | "image/gif"
        ) || data.len() > 65536
            || !data.len().is_multiple_of(4)
            || data.is_empty()
            || !data
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
            || data.trim_end_matches('=').contains('=')
            || data.len() - data.trim_end_matches('=').len() > 2
        {
            return Err(bad("invalid embedded sprite asset"));
        }
        size += data.len();
        if size > 131072 {
            return Err(bad("scene asset byte limit"));
        }
        out.insert(k.to_string(), json!({"mime":mime,"data":data}));
    }
    Ok(Json::Object(out))
}
pub(super) fn draw(m: &Map) -> Result<Json, Diagnostic> {
    let a = assets(m)?;
    let commands = list(attr(m, "commands")?)?;
    if commands.len() > 512 {
        return Err(bad("drawing command limit"));
    }
    let mut result = Vec::new();
    for v in commands {
        let c = mapping(v)?;
        let kind = text(attr(c, "kind")?)?;
        let coord = |k| n(c, k, -4096.0, 4096.0);
        let size = |k| n(c, k, 0.1, 4096.0);
        let col = || color(attr(c, "color")?);
        let item = match kind {
            "rect" => {
                fields(c, &["kind", "x", "y", "w", "h", "color"])?;
                json!({"kind":kind,"x":coord("x")?,"y":coord("y")?,"w":size("w")?,"h":size("h")?,"color":col()?})
            }
            "circle" => {
                fields(c, &["kind", "x", "y", "r", "color"])?;
                json!({"kind":kind,"x":coord("x")?,"y":coord("y")?,"r":size("r")?,"color":col()?})
            }
            "line" => {
                fields(c, &["kind", "x1", "y1", "x2", "y2", "width", "color"])?;
                json!({"kind":kind,"x1":coord("x1")?,"y1":coord("y1")?,"x2":coord("x2")?,"y2":coord("y2")?,"width":n(c,"width",0.1,32.0)?,"color":col()?})
            }
            "text" => {
                fields(c, &["kind", "x", "y", "text", "size", "color"])?;
                let s = text(attr(c, "text")?)?;
                if s.len() > 256 {
                    return Err(bad("drawing text limit"));
                }
                json!({"kind":kind,"x":coord("x")?,"y":coord("y")?,"text":s,"size":n(c,"size",8.0,96.0)?,"color":col()?})
            }
            "sprite" => {
                fields(c, &["kind", "asset", "x", "y", "w", "h"])?;
                let asset = text(attr(c, "asset")?)?;
                if a.get(asset).is_none() {
                    return Err(bad("unknown sprite asset"));
                }
                json!({"kind":kind,"asset":asset,"x":coord("x")?,"y":coord("y")?,"w":size("w")?,"h":size("h")?})
            }
            _ => return Err(bad("unknown drawing command")),
        };
        result.push(item);
    }
    Ok(json!({"commands":result,"assets":a}))
}
pub(super) fn wireframe(m: &Map) -> Result<Json, Diagnostic> {
    let vs = list(attr(m, "vertices")?)?;
    let es = list(attr(m, "edges")?)?;
    if vs.is_empty() || vs.len() > 512 || es.len() > 1024 {
        return Err(bad("3D wireframe limit"));
    }
    let mut vertices = Vec::new();
    let mut edges = Vec::new();
    for v in vs {
        let xyz = list(v)?;
        if xyz.len() != 3 {
            return Err(bad("vertex needs x,y,z"));
        }
        vertices.push(
            xyz.iter()
                .map(|x| num(x, -1000.0, 1000.0))
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    for e in es {
        let pair = list(e)?;
        if pair.len() != 2 {
            return Err(bad("edge needs two indices"));
        }
        let pair = pair
            .iter()
            .map(|v| match v {
                Value::Integer(n) if *n >= 0 && (*n as usize) < vertices.len() => Ok(*n),
                _ => Err(bad("edge index outside vertices")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        edges.push(pair);
    }
    Ok(
        json!({"vertices":vertices,"edges":edges,"yaw":n(m,"yaw",-360.0,360.0)?,"pitch":n(m,"pitch",-360.0,360.0)?,"scale":n(m,"scale",0.1,200.0)?,"color":color(attr(m,"color")?)?}),
    )
}
pub(super) fn chart(m: &Map) -> Result<Json, Diagnostic> {
    let labels = list(attr(m, "labels")?)?;
    let values = list(attr(m, "values")?)?;
    if labels.is_empty() || labels.len() > 50 || labels.len() != values.len() {
        return Err(bad("chart labels/values mismatch"));
    }
    let mut nums = Vec::new();
    let mut names = BTreeSet::new();
    for (l, v) in labels.iter().zip(values) {
        let l = text(l)?;
        if l.len() > 80 || !names.insert(l) {
            return Err(bad("invalid or duplicate chart label"));
        }
        nums.push(num(v, 0.0, 1e12)?);
    }
    let max = nums.iter().copied().fold(0.0, f64::max).max(1.0);
    let mut commands = Vec::new();
    for (i, (label, v)) in labels.iter().zip(nums).enumerate() {
        let y = 12 + 32 * i;
        commands.push(
            json!({"kind":"text","text":text(label)?,"x":4,"y":y+16,"size":14,"color":"#182435"}),
        );
        commands
            .push(json!({"kind":"rect","x":160,"y":y,"w":300.0*v/max,"h":24,"color":"#187C73"}));
        commands.push(json!({"kind":"text","text":format!("{v:.2}"),"x":470,"y":y+16,"size":14,"color":"#182435"}));
    }
    Ok(json!({"width":600,"height":32*labels.len()+24,"commands":commands,"assets":{}}))
}
