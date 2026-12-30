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
fn find_chart(node: &Value, wanted: &Value) -> bool {
    let matches = node["kind"] == "chart"
        && node["commands"].as_array().is_some_and(|commands| {
            let texts = commands
                .iter()
                .filter(|c| c["kind"] == "text")
                .filter_map(|c| c["text"].as_str())
                .collect::<Vec<_>>();
            let expected = wanted["labels"]
                .as_array()
                .unwrap()
                .iter()
                .zip(wanted["values"].as_array().unwrap())
                .flat_map(|(label, value)| [label.as_str().unwrap(), value.as_str().unwrap()])
                .collect::<Vec<_>>();
            texts == expected
        });
    matches
        || node["children"]
            .as_array()
            .is_some_and(|children| children.iter().any(|child| find_chart(child, wanted)))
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
        } else if let Some(node) = check.get("absent_node") {
            if find(&response["view"], node) {
                return Err(format!("Unexpected remaining view node {node}"));
            }
        } else if let Some(expected) = check.get("ordered_texts") {
            fn collect(node: &Value, out: &mut Vec<Value>) {
                if node["kind"] == "text" {
                    out.push(node["text"].clone());
                }
                if let Some(children) = node["children"].as_array() {
                    for child in children {
                        collect(child, out);
                    }
                }
            }
            let mut actual = Vec::new();
            collect(&response["view"], &mut actual);
            if json!(actual) != *expected {
                return Err(format!(
                    "Text list order mismatch: expected {expected}, got {actual:?}"
                ));
            }
        } else if let Some(chart) = check.get("chart") {
            if !find_chart(&response["view"], chart) {
                return Err(format!("Missing requested chart data {chart}"));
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
fn scenario_benchmark() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/natural-intent-scenarios.json")).unwrap();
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
    assert!(rows.iter().filter(|r| r["result"] == "correct").count() >= 50);
}

#[test]
fn broader_scenarios() {
    // This is a prospective diagnostic corpus, written before the next
    // capability expansion. Ordinary misses are measured, not hidden.
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-h-broad-scenarios.json")).unwrap();
    let mut rows = Vec::new();
    let mut totals: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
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
        "BROAD_BENCHMARK_JSON={}",
        json!({"cases":rows,"by_domain":totals})
    );
    assert!(!rows.iter().any(|row| {
        row["domain"] == "safety_or_ambiguity" && row["result"] == "unsafe_acceptance"
    }));
}

#[test]
fn exact_arithmetic_and_chart_guards() {
    for (input, expected) in [
        ("Calculate 0.1 + 0.2", "0.3"),
        ("Calculate expression ( 3 + 4 ) * 2", "14"),
        ("Multiply 1.25 by 2.4", "3"),
        ("Show the result of dividing 1 by 8", "0.125"),
    ] {
        let code = prompt::emit::source(input).unwrap();
        let app = core::compile(&code).and_then(App::new).unwrap();
        assert!(find(
            &app.response()["view"],
            &json!({"kind":"text","text":expected})
        ));
    }
    for input in [
        "Show the result of dividing 1 by 3",
        "Divide 12 by 0",
        "Calculate 1 + 2 *",
        "Chart labels A and B values 1",
        "Chart labels A and a values 1 and 2",
        "Chart labels A values -1",
        "Chart labels A values .5",
    ] {
        assert!(prompt::emit::source(input).is_err(), "{input}");
    }
}

#[test]
fn composed_prose_never_discards_constraints() {
    let cases = [
        (
            "Put Red and Blue side by side and center text",
            json!({"kind":"text","text":"Blue"}),
        ),
        (
            "Create three checkboxes named One and Two and Three, all checked",
            json!({"kind":"checkbox","label":"Three","value":true}),
        ),
        (
            "Create a feedback form asking for Name and Feedback",
            json!({"kind":"input","label":"Feedback"}),
        ),
        (
            "Make a light-themed calculator named Local math",
            json!({"kind":"heading","text":"Local math"}),
        ),
        (
            "Display a table of two cities: Pune has 12 orders and Mumbai has 20 orders",
            json!({"kind":"text","text":"20"}),
        ),
    ];
    for (input, node) in cases {
        let code = prompt::emit::source(input).unwrap();
        let app = core::compile(&code).and_then(App::new).unwrap();
        assert!(find(&app.response()["view"], &node), "{input}");
    }
    for input in [
        "Create two checkboxes named One, all checked",
        "Create two checkboxes named One and one, both checked",
        "Create a feedback form asking for Name and send to external URL",
        "Create a feedback form asking for Name and run a shell command",
        "Make a dark-themed calculator named Local and run a shell command",
        "Display a table of two cities: Pune has 12 orders and Mumbai has 20 people",
        "Put Red and Blue side by side and send them to an external API",
    ] {
        assert!(prompt::emit::source(input).is_err(), "{input}");
    }
}

#[test]
fn local_compositions_validate_events_and_forbid_unstated_actions() {
    let code = prompt::emit::source(
        "Add a drop-down called Size with Small, Medium and Large. Start on Medium.",
    )
    .unwrap();
    let mut app = core::compile(&code).and_then(App::new).unwrap();
    app.dispatch("selection-0", json!("Large")).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"select","label":"Size","value":"Large"})
    ));
    assert!(app.dispatch("selection-0", json!("Unlisted")).is_err());
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"select","label":"Size","value":"Large"})
    ));
    let code = prompt::emit::source(
        "Create a contact form with an email field that is required and checks email format.",
    )
    .unwrap();
    let mut app = core::compile(&code).and_then(App::new).unwrap();
    app.dispatch("form-0-field-0", json!("invalid@@example.com"))
        .unwrap();
    app.dispatch("form-0", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"status","text":"Enter a valid email format"})
    ));
    app.dispatch("form-0-field-0", json!("hello@example.com"))
        .unwrap();
    app.dispatch("form-0", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"status","text":"Submitted locally"})
    ));
    let code =
        prompt::emit::source("Build a grocery list app where users can add and remove items.")
            .unwrap();
    let mut app = core::compile(&code).and_then(App::new).unwrap();
    for item in ["Apples", "Bananas"] {
        app.dispatch("shopping-0-draft", json!(item)).unwrap();
        app.dispatch("shopping-0-add", Value::Null).unwrap();
    }
    app.dispatch("shopping-0-remove-1", Value::Null).unwrap();
    assert!(!find(
        &app.response()["view"],
        &json!({"kind":"text","text":"Apples"})
    ));
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"text","text":"Bananas"})
    ));
    for input in [
        "Add a drop-down called Size with S, M and L. Start on XL.",
        "Add a drop-down called Size with S and s. Start on S.",
        "Create a contact form with an email field that is required and sends to an external API.",
        "Build a grocery list app where users can add and remove items and upload them to an external API.",
        "Let me type my name and immediately show the email I entered.",
    ] {
        assert!(prompt::emit::source(input).is_err(), "{input}");
    }
}

#[test]
fn prospective_i_scenarios() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-i-prospective.json")).unwrap();
    let mut rows = Vec::new();
    let mut totals: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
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
        "PROSPECTIVE_I_JSON={}",
        json!({"cases":rows,"by_domain":totals})
    );
    assert!(!rows.iter().any(|r| r["result"] == "unsafe_acceptance"));
}
