//! An allowlisted, typed style language. No arbitrary CSS strings, selectors,
//! external URLs, or executable style content cross the browser boundary.
use super::{bad, mapping, text};
use crate::{core::value::Value, Diagnostic};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
fn choice(v: &Value, allowed: &[&str]) -> Result<String, Diagnostic> {
    let s = text(v)?;
    if allowed.contains(&s) {
        Ok(s.into())
    } else {
        Err(bad("unsupported style option"))
    }
}
fn integer(v: &Value, min: i64, max: i64) -> Result<i64, Diagnostic> {
    match v {
        Value::Integer(n) if (*n >= min && *n <= max) => Ok(*n),
        _ => Err(bad("style integer outside allowed range")),
    }
}
fn px(v: &Value, min: i64, max: i64) -> Result<String, Diagnostic> {
    Ok(format!("{}px", integer(v, min, max)?))
}
fn color(v: &Value) -> Result<String, Diagnostic> {
    let s = text(v)?;
    if s == "transparent"
        || (s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
    {
        Ok(s.to_ascii_lowercase())
    } else {
        Err(bad("style color must be #RRGGBB or transparent"))
    }
}
fn dimension(v: &Value) -> Result<String, Diagnostic> {
    if let Value::Text(_) = v {
        choice(v, &["auto", "100%", "fit-content"])
    } else {
        px(v, 0, 4096)
    }
}
fn normalize(v: &Value) -> Result<BTreeMap<String, String>, Diagnostic> {
    let m = mapping(v)?;
    if m.len() > 40 {
        return Err(bad("style property limit"));
    }
    let mut out = BTreeMap::new();
    for (key, value) in m {
        let (prop, css) = match key.as_ref() {
            "background" => ("background-color", color(value)?),
            "color" => ("color", color(value)?),
            "border_color" => ("border-color", color(value)?),
            "border_width" => ("border-width", px(value, 0, 16)?),
            "border_style" => ("border-style", choice(value, &["solid", "dashed", "none"])?),
            "radius" => ("border-radius", px(value, 0, 256)?),
            "gap" => ("gap", px(value, 0, 128)?),
            "padding" => ("padding", px(value, 0, 256)?),
            "margin" => ("margin", px(value, 0, 256)?),
            "margin_inline" => ("margin-inline", choice(value, &["auto"])?),
            "width" => ("width", dimension(value)?),
            "height" => ("height", dimension(value)?),
            "min_width" => ("min-width", dimension(value)?),
            "max_width" => ("max-width", dimension(value)?),
            "min_height" => (
                "min-height",
                if matches!(value, Value::Text(s) if s.as_ref() == "100vh") {
                    "100vh".into()
                } else {
                    dimension(value)?
                },
            ),
            "max_height" => ("max-height", dimension(value)?),
            "display" => (
                "display",
                choice(value, &["flex", "grid", "block", "inline-flex", "none"])?,
            ),
            "direction" => (
                "flex-direction",
                choice(value, &["row", "column", "row-reverse", "column-reverse"])?,
            ),
            "wrap" => ("flex-wrap", choice(value, &["wrap", "nowrap"])?),
            "align" => (
                "align-items",
                choice(value, &["start", "center", "end", "stretch", "baseline"])?,
            ),
            "justify" => (
                "justify-content",
                choice(
                    value,
                    &[
                        "start",
                        "center",
                        "end",
                        "space-between",
                        "space-around",
                        "space-evenly",
                    ],
                )?,
            ),
            "text_align" => (
                "text-align",
                choice(value, &["left", "center", "right", "start", "end"])?,
            ),
            "columns" => (
                "grid-template-columns",
                format!("repeat({},minmax(0,1fr))", integer(value, 1, 12)?),
            ),
            "font_size" => ("font-size", px(value, 10, 96)?),
            "font_weight" => ("font-weight", integer(value, 100, 900)?.to_string()),
            "font_family" => (
                "font-family",
                choice(value, &["system-ui", "sans-serif", "serif", "monospace"])?,
            ),
            "shadow" => (
                "box-shadow",
                match text(value)? {
                    "none" => "none",
                    "soft" => "0 4px 12px #00000018",
                    "medium" => "0 10px 28px #00000024",
                    "strong" => "0 16px 40px #00000033",
                    _ => return Err(bad("unknown shadow token")),
                }
                .into(),
            ),
            "opacity" => (
                "opacity",
                format!("{:.2}", integer(value, 0, 100)? as f64 / 100.0),
            ),
            "aspect_ratio" => (
                "aspect-ratio",
                choice(value, &["1/1", "4/3", "16/9", "3/2"])?,
            ),
            "transition_ms" => (
                "transition-duration",
                format!("{}ms", integer(value, 0, 2000)?),
            ),
            "animation" => (
                "animation-name",
                match text(value)? {
                    "none" => "none",
                    "fade" => "alpha-fade",
                    "slide" => "alpha-slide",
                    "pulse" => "alpha-pulse",
                    _ => return Err(bad("unknown animation token")),
                }
                .into(),
            ),
            "animation_ms" => (
                "animation-duration",
                format!("{}ms", integer(value, 0, 3000)?),
            ),
            "overflow" => ("overflow", choice(value, &["visible", "hidden", "auto"])?),
            _ => return Err(bad(format!("unknown style property {key}"))),
        };
        out.insert(prop.into(), css);
    }
    Ok(out)
}
fn luminance(s: &str) -> Option<f64> {
    if s.len() != 7 || !s.starts_with('#') {
        return None;
    }
    let rgb = (1..7)
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16).ok().map(|v| {
                let c = f64::from(v) / 255.0;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2])
}
fn contrast(style: &BTreeMap<String, String>) -> Result<(), Diagnostic> {
    let colors = style
        .get("color")
        .and_then(|s| luminance(s))
        .zip(style.get("background-color").and_then(|s| luminance(s)));
    if let Some((a, b)) = colors {
        if (a.max(b) + 0.05) / (a.min(b) + 0.05) < 4.5 {
            return Err(bad("explicit foreground/background contrast below 4.5:1"));
        }
    }
    Ok(())
}
pub(super) fn checked(v: &Value) -> Result<Json, Diagnostic> {
    let m = mapping(v)?;
    let base = Value::map(
        m.iter()
            .filter(|(k, _)| !matches!(k.as_ref(), "compact" | "wide"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    let base = normalize(&base)?;
    contrast(&base)?;
    let mut result = json!({"base":base});
    for variant in ["compact", "wide"] {
        if let Some(v) = m.get(variant) {
            let normalized = normalize(v)?;
            let mut combined = base.clone();
            combined.extend(normalized.clone());
            contrast(&combined)?;
            result[variant] = json!(normalized);
        }
    }
    Ok(result)
}
