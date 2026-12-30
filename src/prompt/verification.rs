//! Post-generation verification of the typed user intent against the real
//! normalized initial app view. This is not a second text generator: the
//! actual compiler/runtime output must supply evidence for each requirement.
use super::intent::{Element, Plan, Target};
use crate::Diagnostic;
use serde_json::{json, Value};

pub fn verify_page(plan: &Plan, response: &Value) -> Result<Value, Diagnostic> {
    if !matches!(plan.target, Target::Page) {
        return Err(Diagnostic::new(
            plan.target_line,
            "Page verification requires a custom page",
        ));
    }
    let view = &response["view"];
    let mut evidence = Vec::new();
    let mut check = |line: usize,
                     requirement: String,
                     expected: Value,
                     observed: &Value|
     -> Result<(), Diagnostic> {
        if &expected != observed {
            return Err(Diagnostic::new(line,format!("Intent verification failed: {requirement}; expected {expected}, got {observed}")));
        }
        evidence.push(json!({"requirement":requirement,"expected":expected,"observed":observed,"status":"verified"}));
        Ok(())
    };
    check(
        plan.target_line,
        "Page layout".into(),
        json!("column"),
        &view["kind"],
    )?;
    let nodes = view["children"].as_array().ok_or_else(|| {
        Diagnostic::new(
            plan.target_line,
            "Intent verification failed: missing page content",
        )
    })?;
    check(
        plan.target_line,
        "Content count".into(),
        json!(plan.elements.len()),
        &json!(nodes.len()),
    )?;
    for (index, (wanted, actual)) in plan.elements.iter().zip(nodes).enumerate() {
        let id = index + 1;
        match &wanted.element {
            Element::Heading { level, text } => {
                check(
                    wanted.line,
                    format!("Element {id}: heading"),
                    json!("heading"),
                    &actual["kind"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: heading level"),
                    json!(level),
                    &actual["level"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: heading text"),
                    json!(text),
                    &actual["text"],
                )?;
            }
            Element::Paragraph(text) => {
                check(
                    wanted.line,
                    format!("Element {id}: paragraph"),
                    json!("text"),
                    &actual["kind"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: paragraph text"),
                    json!(text),
                    &actual["text"],
                )?;
            }
            Element::Spacer(px) => {
                check(
                    wanted.line,
                    format!("Element {id}: spacer"),
                    json!("section"),
                    &actual["kind"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: spacer height"),
                    json!(format!("{px}px")),
                    &actual["style"]["base"]["height"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: empty spacer"),
                    json!([]),
                    &actual["children"],
                )?;
            }
        }
    }
    let style = &view["style"]["base"];
    for (label, property, wanted) in [
        (
            "Page background",
            "background-color",
            &plan.style.background,
        ),
        ("Text color", "color", &plan.style.color),
        ("Text alignment", "text-align", &plan.style.align),
    ] {
        if let Some(wanted) = wanted {
            check(
                plan.style_line,
                label.into(),
                json!(wanted.to_ascii_lowercase()),
                &style[property],
            )?;
        }
    }
    for (name, value) in &plan.style.properties {
        let spec = super::properties::by_name(name)
            .ok_or_else(|| Diagnostic::new(plan.style_line, "Unknown property in verification"))?;
        let expected = spec
            .expected_css(value)
            .ok_or_else(|| Diagnostic::new(plan.style_line, "Invalid property contract"))?;
        check(
            plan.style_line,
            format!("Page {name}"),
            json!(expected),
            &style[spec.css],
        )?;
        if spec.key == "padding" {
            check(
                plan.style_line,
                "Compact page padding".into(),
                json!(expected),
                &view["style"]["compact"]["padding"],
            )?;
        }
    }
    if plan.style.background.is_some() {
        check(
            plan.style_line,
            "Full viewport background".into(),
            json!("100vh"),
            &style["min-height"],
        )?;
    }
    // Theme defaults are observable only where neither color was explicitly
    // overridden; explicit values are verified above, never double-counted.
    if let Some(theme) = &plan.style.theme {
        if plan.style.background.is_none() && plan.style.color.is_none() {
            let (bg, fg) = if theme == "dark" {
                ("#112233", "#ffffff")
            } else {
                ("#ffffff", "#182435")
            };
            check(
                plan.style_line,
                "Theme background".into(),
                json!(bg),
                &style["background-color"],
            )?;
            check(
                plan.style_line,
                "Theme text".into(),
                json!(fg),
                &style["color"],
            )?;
        }
    }
    Ok(
        json!({"status":"verified","scope":"normalized initial page view","checks":evidence,"count":evidence.len()}),
    )
}
