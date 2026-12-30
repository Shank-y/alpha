//! Deterministic, bounded 2D motion/collision primitives. No hardware/game
//! engine privileges; the caller supplies state and explicit time step.
use super::value::Value;
use std::{collections::BTreeMap, sync::Arc};
type Result<T> = std::result::Result<T, String>;
type Map = BTreeMap<Arc<str>, Value>;
fn mapping(v: &Value) -> Result<&Map> {
    if let Value::Map(m) = v {
        Ok(m)
    } else {
        Err("expected geometry MAP".into())
    }
}
fn field(m: &Map, k: &str) -> Result<f64> {
    number(m.get(k).ok_or_else(|| format!("missing {k}"))?)
}
fn number(v: &Value) -> Result<f64> {
    let n = match v {
        Value::Integer(n) => *n as f64,
        Value::Decimal(n) => *n,
        _ => return Err("expected NUMBER".into()),
    };
    if !n.is_finite() || n.abs() > 1e9 {
        return Err("geometry numeric bound".into());
    }
    Ok(n)
}
enum Shape {
    Rect { x: f64, y: f64, w: f64, h: f64 },
    Circle { x: f64, y: f64, r: f64 },
}
fn shape(v: &Value) -> Result<Shape> {
    let m = mapping(v)?;
    let (x, y) = (field(m, "x")?, field(m, "y")?);
    match m.get("kind") {
        Some(Value::Text(s)) if s.as_ref() == "rect" => {
            let (w, h) = (field(m, "w")?, field(m, "h")?);
            if w <= 0.0 || h <= 0.0 || m.len() != 5 {
                return Err("invalid rectangle".into());
            }
            Ok(Shape::Rect { x, y, w, h })
        }
        Some(Value::Text(s)) if s.as_ref() == "circle" => {
            let r = field(m, "r")?;
            if r <= 0.0 || m.len() != 4 {
                return Err("invalid circle".into());
            }
            Ok(Shape::Circle { x, y, r })
        }
        _ => Err("unknown collision shape".into()),
    }
}
pub(super) fn collide(a: &Value, b: &Value) -> Result<Value> {
    use Shape::*;
    let result = match (shape(a)?, shape(b)?) {
        (
            Rect { x, y, w, h },
            Rect {
                x: x2,
                y: y2,
                w: w2,
                h: h2,
            },
        ) => x <= x2 + w2 && x + w >= x2 && y <= y2 + h2 && y + h >= y2,
        (
            Circle { x, y, r },
            Circle {
                x: x2,
                y: y2,
                r: r2,
            },
        ) => (x - x2).powi(2) + (y - y2).powi(2) <= (r + r2).powi(2),
        (Rect { x, y, w, h }, Circle { x: cx, y: cy, r })
        | (Circle { x: cx, y: cy, r }, Rect { x, y, w, h }) => {
            (cx - cx.clamp(x, x + w)).powi(2) + (cy - cy.clamp(y, y + h)).powi(2) <= r * r
        }
    };
    Ok(Value::Boolean(result))
}
pub(super) fn motion(state: &Value, delta: &Value) -> Result<Value> {
    let m = mapping(state)?;
    if m.keys()
        .any(|k| !matches!(k.as_ref(), "x" | "y" | "vx" | "vy" | "ax" | "ay"))
    {
        return Err("unknown motion field".into());
    }
    let dt = number(delta)?;
    if !(0.0..=1.0).contains(&dt) {
        return Err("delta must be 0–1 seconds".into());
    }
    let ax = m.get("ax").map_or(Ok(0.0), number)?;
    let ay = m.get("ay").map_or(Ok(0.0), number)?;
    let vx = field(m, "vx")? + ax * dt;
    let vy = field(m, "vy")? + ay * dt;
    let x = field(m, "x")? + vx * dt;
    let y = field(m, "y")? + vy * dt;
    let fields = [
        ("x", x),
        ("y", y),
        ("vx", vx),
        ("vy", vy),
        ("ax", ax),
        ("ay", ay),
    ];
    if fields.iter().any(|(_, v)| !v.is_finite() || v.abs() > 1e9) {
        return Err("motion result outside bounds".into());
    }
    Ok(Value::map(
        fields
            .into_iter()
            .map(|(k, v)| (k.into(), Value::Decimal(v)))
            .collect(),
    ))
}
