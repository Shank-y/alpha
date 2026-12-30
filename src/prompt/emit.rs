//! Emit checked Alpha source; never execute user input as Rust/JS/HTML.
//! The existing compiler/runtime decides validity and renders a typed view.
use super::{
    intent::{self, Element, Plan},
    selection,
};
use crate::{core, Diagnostic};
use serde_json::{json, Value};

pub(super) fn quote(s: &str) -> Result<String, Diagnostic> {
    if s.len() > 8192
        || s.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
    {
        return Err(Diagnostic::new(
            1,
            "Prompt text exceeds the safe literal boundary",
        ));
    }
    Ok(format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\t', "\\t")
            .replace('\r', "\\r")
    ))
}
pub(super) fn literal(v: &Value) -> Result<String, Diagnostic> {
    Ok(match v {
        Value::String(s) => quote(s)?,
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(xs) => format!(
            "[{}]",
            xs.iter()
                .map(literal)
                .collect::<Result<Vec<_>, _>>()?
                .join(",")
        ),
        Value::Object(xs) => format!(
            "{{{}}}",
            xs.iter()
                .map(|(k, v)| Ok(format!("{}:{}", quote(k)?, literal(v)?)))
                .collect::<Result<Vec<_>, Diagnostic>>()?
                .join(",")
        ),
        Value::Null => "nothing".into(),
    })
}
// Choose a safe readable default when a user changes only one of the two
// colours. The renderer still rejects an explicitly low-contrast pair.
fn luminance(color: &str) -> Option<f64> {
    let hex = color.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| {
        let v = u8::from_str_radix(&hex[i..i + 2], 16).ok()? as f64 / 255.0;
        Some(if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        })
    };
    Some(0.2126 * channel(0)? + 0.7152 * channel(2)? + 0.0722 * channel(4)?)
}
fn readable_pair(other: &str, preferred: &str) -> String {
    let Some(l) = luminance(other) else {
        return preferred.to_owned();
    };
    let contrast = |a: f64, b: f64| (a.max(b) + 0.05) / (a.min(b) + 0.05);
    if luminance(preferred).is_some_and(|p| contrast(l, p) >= 4.5) {
        preferred.to_owned()
    } else if contrast(l, 0.0) >= contrast(l, 1.0) {
        "#000000".into()
    } else {
        "#FFFFFF".into()
    }
}
/// Compile a custom page as a real hostless Core/Wasm app. Spacing is a
/// height-controlled empty section rather than the normal capped flex gap.
fn page(plan: &Plan) -> Result<String, Diagnostic> {
    let mut nodes = Vec::new();
    let mut dashboard_helpers = String::new();
    let mut title = "Alpha page".to_owned();
    let links = super::interactive::link(plan)?;
    for (index, row) in plan.elements.iter().enumerate() {
        let node = match &row.element {
            Element::Heading { level, text } => {
                if *level == 1 && title == "Alpha page" {
                    title = text.clone()
                }
                json!({"kind":"heading","level":level,"text":text,"style":{"margin":0}})
            }
            Element::Paragraph(text) => json!({"kind":"text","text":text,"style":{"margin":0}}),
            Element::Spacer(px) => {
                json!({"kind":"section","children":[],"style":{"height":px,"min_height":px,"margin":0,"padding":0,"gap":0}})
            }
            Element::Block(super::blocks::Block::Calculation(calc)) => {
                nodes.push(format!(
                    "{{\"kind\":\"text\",\"text\":text({})}}",
                    calc.expression()
                ));
                continue;
            }
            Element::Block(super::blocks::Block::DecimalCalculation(expr)) => {
                nodes.push(format!(
                    "{{\"kind\":\"text\",\"text\":{}}}",
                    expr.expression(row.line)?
                ));
                continue;
            }
            Element::Block(block @ super::blocks::Block::MetricDashboard { title: name, .. }) => {
                if title == "Alpha page" {
                    title = name.clone();
                }
                let node = block.node(row.line)?;
                let header = literal(&node["children"][0])?;
                let grid = &node["children"][1];
                let grid_style = literal(&grid["style"])?;
                let section_style = literal(&node["style"])?;
                dashboard_helpers.push_str(&format!(
                    "Function METRIC_DASHBOARD_{index} returns Map\n    Let cards is []\n"
                ));
                for card in grid["children"]
                    .as_array()
                    .ok_or_else(|| Diagnostic::new(row.line, "Invalid metric dashboard cards"))?
                {
                    dashboard_helpers.push_str(&format!(
                        "    Set cards to append(cards,{})\n",
                        literal(card)?
                    ));
                }
                dashboard_helpers.push_str(&format!("    Return {{\"kind\":\"section\",\"style\":{section_style},\"children\":[{header},{{\"kind\":\"column\",\"style\":{grid_style},\"children\":cards}}]}}\n\n"));
                nodes.push(format!("METRIC_DASHBOARD_{index}()"));
                continue;
            }
            Element::Block(block) => block.node(row.line)?,
            Element::Component(component) => {
                nodes.push(super::components::expression(plan, index, component)?);
                continue;
            }
            Element::Interactive(widget) => {
                nodes.push(super::interactive::expression(widget, index, &links)?);
                continue;
            }
        };
        nodes.push(literal(&node)?);
    }
    let (bg, fg) = if plan.style.theme.as_deref() == Some("dark") {
        ("#112233", "#FFFFFF")
    } else {
        ("#FFFFFF", "#182435")
    };
    let mut bg = plan.style.background.clone().unwrap_or_else(|| bg.into());
    let mut fg = plan.style.color.clone().unwrap_or_else(|| fg.into());
    if plan.style.color.is_none() {
        fg = readable_pair(&bg, &fg);
    } else if plan.style.background.is_none() {
        bg = readable_pair(&fg, &bg);
    }
    let min_height = if plan.style.background.is_some() {
        json!("100vh")
    } else {
        json!(320)
    };
    let mut style = json!({"display":"flex","direction":"column","gap":0,"padding":16,"margin":0,"background":bg,"color":fg,"text_align":plan.style.align.as_deref().unwrap_or("left"),"min_height":min_height,"compact":{"padding":12}});
    for (name, value) in &plan.style.properties {
        let spec = super::properties::by_name(name)
            .ok_or_else(|| Diagnostic::new(plan.style_line, "Unknown typed property"))?;
        style[spec.key] = value.clone();
        if spec.key == "columns" {
            style["display"] = json!("grid");
            style["compact"]["columns"] = json!(1);
        }
        // A requested padding is an explicit requirement on phones as well.
        if spec.key == "padding" {
            style["compact"]["padding"] = value.clone();
        }
    }
    // Compose one component per bounded expression. The entire view used
    // to be one huge line and valid multi-widget pages could exceed the
    // core parser's 256-node-per-expression limit. Keep that safety limit;
    // build the list through actual checked append operations instead.
    let mut view_body = String::from("    Let children is []\n");
    for node in nodes {
        view_body.push_str(&format!("    Set children to append(children,{node})\n"));
    }
    let view = format!(
        "{{\"kind\":\"column\",\"style\":{},\"children\":children}}",
        literal(&style)?
    );
    view_body.push_str(&format!("    Return {view}\n"));
    let init = literal(&super::components::initial(plan, links.initial())?)?;
    let update = super::interactive::update_source(plan, &links)?;
    let helper = if plan.elements.iter().any(|e| {
        matches!(
            &e.element,
            Element::Interactive(super::interactive::Widget::Checkbox { .. })
        )
    }) {
        "Function CHECK_STATUS with value as Boolean returns Text\n    If value\n        Return \"Complete\"\n    Return \"Incomplete\"\n\n"
    } else {
        ""
    };
    let composite_helpers = super::components::helpers(plan)?;
    Ok(format!("Program {}\n\n{helper}{composite_helpers}{dashboard_helpers}Function APP_INIT returns Map\n    Return {init}\n\nFunction APP_UPDATE with state as Map,event as Map returns Map\n{update}\nFunction APP_VIEW with state as Map returns Map\n{view_body}",quote(&title)?))
}
/// A single checked program with the evidence actually obtained.
/// Custom pages and explicitly configured tabs have requirement-specific
/// verification. Other module behavior is not declared verified just because
/// initialization succeeds.
pub struct CompiledPrompt {
    pub source: String,
    pub program: core::ir::Program,
    pub verification: Value,
    pub editable: bool,
    pub interactive: bool,
}
pub fn build(input: &str) -> Result<CompiledPrompt, Diagnostic> {
    let plan = intent::plan(input)?;
    let editable = matches!(plan.target, intent::Target::Page);
    let configured_tabs = matches!(&plan.target, intent::Target::Module(name) if name == "tabs")
        && plan.config.contains_key("pages")
        && plan.config.contains_key("initial");
    let interactive = configured_tabs
        || plan
            .elements
            .iter()
            .any(|e| matches!(e.element, Element::Interactive(_) | Element::Component(_)));
    let code = match selection::generate(&plan)? {
        Some(code) => code,
        None => page(&plan)?,
    };
    let program = core::compile(&code).map_err(|d| {
        Diagnostic::new(
            1,
            format!("Generated Alpha source did not validate: {}", d.message),
        )
    })?;
    #[cfg(feature = "browser")]
    let verification = {
        let mut app = crate::app::App::new(program.clone()).map_err(|d| {
            Diagnostic::new(
                plan.style_line,
                format!(
                    "The requested layout or module could not be built: {}",
                    d.message
                ),
            )
        })?;
        if editable {
            let mut report = super::verification::verify_page(&plan, &app.response())?;
            let mut behavior = super::verification::verify_behavior(&plan, &program)?;
            let init =
                super::components::initial(&plan, super::interactive::link(&plan)?.initial())?;
            behavior.extend(super::components::verify_behavior(&plan, &program, &init)?);
            if !behavior.is_empty() {
                let count = behavior.len();
                let checks = report["checks"]
                    .as_array_mut()
                    .expect("verification report");
                checks.extend(behavior);
                report["count"] = json!(checks.len());
                report["behavior_count"] = json!(count);
                report["scope"] = json!("initial view and isolated declared interaction outcomes");
            }
            report
        } else if configured_tabs {
            super::verification::verify_configured_tabs(&plan, &mut app)?
        } else {
            json!({"status":"validated","scope":"module initial view; not full behavior","count":0,"checks":[]})
        }
    };
    #[cfg(not(feature = "browser"))]
    let verification =
        json!({"status":"validated","scope":"compiled source only","count":0,"checks":[]});
    Ok(CompiledPrompt {
        source: code,
        program,
        verification,
        editable,
        interactive,
    })
}
pub fn source(input: &str) -> Result<String, Diagnostic> {
    Ok(build(input)?.source)
}
pub fn compile(input: &str) -> Result<core::ir::Program, Diagnostic> {
    Ok(build(input)?.program)
}
#[cfg(test)]
mod tests {
    use super::*;
    const USER: &str =
        "create A  page\nheading\nalpha works\nthan space 4 cm\nthan alpha is good sub heading";
    #[test]
    fn exact_user_page_emits_real_alpha() {
        let code = source(USER).unwrap();
        assert!(code.contains("Alpha Works"));
        assert!(code.contains("Alpha is good"));
        assert!(code.contains("151"));
        assert_eq!(code, source(USER).unwrap());
        compile(USER).unwrap();
    }
    #[test]
    fn literals_are_inert() {
        let code=source("create page; heading \"<script>alert(1)</script>\"; paragraph \"quotes: \\\"hello\\\" lines\"").unwrap();
        assert!(code.contains("<script>"));
        assert!(code.contains("\\\"hello\\\""));
        core::compile(&code).unwrap();
    }
    #[cfg(feature = "browser")]
    #[test]
    fn app_view_is_exact() {
        let app = crate::app::App::new(compile(USER).unwrap()).unwrap();
        let v = app.response();
        let children = v["view"]["children"].as_array().unwrap();
        assert_eq!(children[0]["text"], "Alpha Works");
        assert_eq!(children[0]["level"], 1);
        assert_eq!(children[1]["style"]["base"]["height"], "151px");
        assert_eq!(children[2]["text"], "Alpha is good");
        assert_eq!(children[2]["level"], 2);
        assert!(!app.storage_allowed());
    }
}
