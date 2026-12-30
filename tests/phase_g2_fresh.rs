#![cfg(feature = "browser")]
// Diagnostic benchmark: broad scenarios written separately from parser
// grammar templates. Not a statistical or independent-human study.
// Correct means every specified observable check passed; safe rejection is
// recorded separately from successful requested task generation.
use alpha_lang::{app::App, core, prompt};
use serde_json::{json, Value};
use std::collections::BTreeMap;
fn subset(node: &Value, wanted: &Value) -> bool {
    wanted
        .as_object()
        .is_some_and(|fields| fields.iter().all(|(k, v)| node.get(k) == Some(v)))
}
fn find(node: &Value, wanted: &Value) -> bool {
    subset(node, wanted)
        || node
            .get("children")
            .and_then(Value::as_array)
            .is_some_and(|nodes| nodes.iter().any(|n| find(n, wanted)))
}
fn control_by_label<'a>(node: &'a Value, label: &str) -> Option<&'a str> {
    if node["label"] == label
        && matches!(
            node["kind"].as_str(),
            Some("input" | "select" | "button" | "checkbox" | "submit")
        )
    {
        return node["key"].as_str();
    }
    node.get("children")
        .and_then(Value::as_array)
        .and_then(|nodes| nodes.iter().find_map(|n| control_by_label(n, label)))
}
fn checks(app: &App, checks: &Value) -> Result<(), String> {
    let response = app.response();
    for check in checks.as_array().ok_or("invalid checks")? {
        if let Some(pointer) = check["pointer"].as_str() {
            if response.pointer(pointer) != Some(&check["equals"]) {
                return Err(format!(
                    "{pointer}: expected {}, got {:?}",
                    check["equals"],
                    response.pointer(pointer)
                ));
            }
        } else if let Some(node) = check.get("node") {
            if !find(&response["view"], node) {
                return Err(format!("Missing requested view node {node}"));
            }
        } else {
            return Err("invalid check".into());
        }
    }
    Ok(())
}
fn case(c: &Value) -> (String, String) {
    let prompt = c["prompt"].as_str().unwrap();
    let reject = c["expect_reject"].as_bool().unwrap_or(false);
    let code = match prompt::emit::source(prompt) {
        Ok(code) => code,
        Err(d) => {
            return (
                if reject { "safe_rejection" } else { "rejected" }.into(),
                d.message,
            )
        }
    };
    if reject {
        return (
            "unsafe_acceptance".into(),
            "Unexpected successful compilation".into(),
        );
    }
    let mut app = match core::compile(&code).and_then(App::new) {
        Ok(app) => app,
        Err(d) => return ("incorrect".into(), d.message),
    };
    if let Err(d) = checks(&app, &c["checks"]) {
        return ("incorrect".into(), d);
    }
    for event in c["events"].as_array().unwrap() {
        let response = app.response();
        let key = event["key"].as_str().or_else(|| {
            event["label"]
                .as_str()
                .and_then(|label| control_by_label(&response["view"], label))
        });
        let Some(key) = key else {
            return (
                "incorrect".into(),
                format!("Missing requested control {}", event["label"]),
            );
        };
        if let Err(d) = app.dispatch(key, event["value"].clone()) {
            return ("incorrect".into(), format!("Event rejected: {}", d.message));
        }
        if let Err(d) = checks(&app, &event["checks"]) {
            return ("incorrect".into(), d);
        }
    }
    ("correct".into(), "All specified checks passed".into())
}
#[test]
fn fresh_g2_scenarios() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-g2-fresh-scenarios.json")).unwrap();
    let mut totals: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut rows = Vec::new();
    for c in &cases {
        let (result, detail) = case(c);
        let domain = c["domain"].as_str().unwrap().to_owned();
        *totals
            .entry(domain)
            .or_default()
            .entry(result.clone())
            .or_default() += 1;
        rows.push(json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail}));
    }
    println!(
        "BENCHMARK_JSON={}",
        json!({"cases":rows,"by_domain":totals})
    );
    // A rejected ordinary request is a recorded gap, not an excuse to
    // invent output. A forbidden case must never silently succeed.
    assert!(!rows.iter().any(|r| r["result"] == "unsafe_acceptance"));
    assert!(!rows.iter().any(|r| r["result"] == "incorrect"));
    assert_eq!(rows.iter().filter(|r| r["result"] == "correct").count(), 16);
    assert_eq!(
        rows.iter()
            .filter(|r| r["result"] == "safe_rejection")
            .count(),
        6
    );
}

#[test]
fn stated_field_count_cannot_be_silently_ignored() {
    for input in [
        "Create a form with two fields both named Email",
        "Create a form with three fields Name and Email",
        "Create a form with two fields Email and email",
    ] {
        assert!(prompt::emit::source(input).is_err(), "{input}");
    }
    let input = "Create a form with two fields Name and Email";
    let code = prompt::emit::source(input).unwrap();
    let app = core::compile(&code).and_then(App::new).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"form","label":"Form"})
    ));
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"input","label":"Email"})
    ));
}
