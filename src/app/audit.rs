//! Non-networked, bounded audit of a validated initial application view.
use crate::{
    app::App,
    core::ir::{Callable, Op, Program},
    Diagnostic,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;
fn visit(
    v: &Value,
    labels: &mut BTreeSet<String>,
    warnings: &mut Vec<Value>,
    nodes: &mut usize,
    headings: &mut Vec<u64>,
) {
    *nodes += 1;
    let kind = v["kind"].as_str().unwrap_or("");
    if kind == "heading" {
        headings.push(v["level"].as_u64().unwrap_or(2));
    }
    if matches!(
        kind,
        "button" | "link" | "anchor" | "input" | "checkbox" | "select"
    ) {
        let label = v["accessible_label"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| v["label"].as_str())
            .unwrap_or("");
        if !labels.insert(label.to_owned()) {
            warnings.push(json!({"code":"REPEATED_CONTROL_LABEL","key":v["key"]}));
        }
    }
    if let Some(children) = v["children"].as_array() {
        for c in children {
            visit(c, labels, warnings, nodes, headings);
        }
    }
}
pub fn audit(program: Program) -> Result<Value, Diagnostic> {
    let mut warnings = Vec::new();
    for f in std::iter::once(program.main()).chain(program.functions()) {
        for ins in f.instructions() {
            if let Op::Call(Callable::Builtin(b), _) = ins.op {
                if let Some(sig) = b.host_signature() {
                    warnings.push(json!({"code":"BROWSER_HOST_DENIED","line":ins.line,"permission":sig.permission}));
                }
            }
        }
    }
    let app = App::new(program)?;
    let response = app.response();
    let mut nodes = 0;
    let mut headings = Vec::new();
    let mut labels = BTreeSet::new();
    visit(
        &response["view"],
        &mut labels,
        &mut warnings,
        &mut nodes,
        &mut headings,
    );
    if headings.first() != Some(&1) {
        warnings.push(json!({"code":"FIRST_HEADING_NOT_H1"}));
    }
    if headings.windows(2).any(|w| w[1] > w[0] + 1) {
        warnings.push(json!({"code":"HEADING_LEVEL_SKIP"}));
    }
    Ok(
        json!({"ok":true,"scope":"initial validated view; not a complete accessibility or security audit","nodes":nodes,"heading_levels":headings,"warnings":warnings,"browser_host_access":"denied","external_network":"requires separately approved API manifest","executed":"initial state and view only"}),
    )
}
