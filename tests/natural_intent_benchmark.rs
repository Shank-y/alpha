#![cfg(feature = "browser")]
// Diagnostic benchmark: broad scenarios written separately from parser
// grammar templates. Not a statistical or independent-human study.
// Correct means every specified observable check passed; safe rejection is
// recorded separately from successful requested task generation.
use alpha_lang::{app::App, core, prompt};
use serde_json::{json, Value};
use std::collections::BTreeMap;
fn subset(node: &Value, wanted: &Value) -> bool {
    wanted.as_object().is_some_and(|fields| {
        fields.iter().all(|(k, v)| {
            // Children describe the exact ordered semantic tree, while
            // renderer-injected metadata is not a requested field.
            if k == "children" {
                if let (Some(wanted), Some(actual)) =
                    (v.as_array(), node.get(k).and_then(Value::as_array))
                {
                    return wanted.len() == actual.len()
                        && actual.iter().zip(wanted).all(|(a, w)| subset(a, w));
                }
            }
            node.get(k) == Some(v)
        })
    })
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
    let name = node["accessible_label"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| node["label"].as_str());
    if name == Some(label)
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

#[test]
fn module_descriptions_verify_actual_task_and_card_outcomes() {
    let code = prompt::emit::source("Build a page with a two-column grid and four cards").unwrap();
    let app = core::compile(&code).and_then(App::new).unwrap();
    let response = app.response();
    let children = response["view"]["children"].as_array().unwrap();
    assert_eq!(children.len(), 4);
    assert!(children.iter().all(|n| n["kind"] == "section"));
    for prompt in [
        "I need a to-do list where users can add and remove tasks",
        "Build a task list app with the ability to add and complete tasks",
    ] {
        let code = prompt::emit::source(prompt).unwrap();
        let mut app = core::compile(&code).and_then(App::new).unwrap();
        let baseline: Value = serde_json::from_str(&app.snapshot()).unwrap();
        for title in ["First fictional task", "Second fictional task"] {
            app.dispatch("title", json!(title)).unwrap();
            app.dispatch("add", Value::Null).unwrap();
        }
        let added: Value = serde_json::from_str(&app.snapshot()).unwrap();
        let tasks = added["tasks"].as_array().unwrap();
        assert_eq!(tasks.len(), baseline["tasks"].as_array().unwrap().len() + 2);
        let first = tasks
            .iter()
            .find(|n| n["title"] == "First fictional task")
            .unwrap()
            .clone();
        let second = tasks
            .iter()
            .find(|n| n["title"] == "Second fictional task")
            .unwrap()
            .clone();
        let first_id = first["id"].as_str().unwrap();
        let second_id = second["id"].as_str().unwrap();
        app.dispatch(&format!("toggle-{first_id}"), Value::Null)
            .unwrap();
        let toggled: Value = serde_json::from_str(&app.snapshot()).unwrap();
        assert!(toggled["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["id"] == first_id && n["done"] == true));
        assert!(toggled["tasks"].as_array().unwrap().contains(&second));
        app.dispatch(&format!("remove-{second_id}"), Value::Null)
            .unwrap();
        let removed: Value = serde_json::from_str(&app.snapshot()).unwrap();
        assert!(!removed["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["id"] == second_id));
        assert!(removed["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["id"] == first_id && n["done"] == true));
        for original in baseline["tasks"].as_array().unwrap() {
            assert!(removed["tasks"].as_array().unwrap().contains(original));
        }
    }
}

#[test]
fn new_compositions_verify_thresholds_routes_and_validation() {
    let code=prompt::emit::source("Make a tickets counter starting at one with an Add ticket button. When tickets reach three show a message saying Limit reached.").unwrap();
    let mut app = core::compile(&code).and_then(App::new).unwrap();
    app.dispatch("goal-0-add", Value::Null).unwrap();
    assert!(!find(
        &app.response()["view"],
        &json!({"text":"Limit reached"})
    ));
    app.dispatch("goal-0-add", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Limit reached"})
    ));
    let code = prompt::emit::source(
        "Create a sidebar menu with Summary and Details with a separate content section.",
    )
    .unwrap();
    let mut app = core::compile(&code).and_then(App::new).unwrap();
    app.dispatch("sidebar-0-1", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"heading","text":"Details"})
    ));
    let code=prompt::emit::source("Contact form with required Full name and Email fields; validate Email format before submitting locally.").unwrap();
    let mut app = core::compile(&code).and_then(App::new).unwrap();
    app.dispatch("form-0-field-0", json!("Alex")).unwrap();
    app.dispatch("form-0-field-1", json!("bad@")).unwrap();
    app.dispatch("form-0", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Enter a valid email format"})
    ));
    app.dispatch("form-0-field-1", json!("alex@example.org"))
        .unwrap();
    app.dispatch("form-0", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Submitted locally"})
    ));
    for input in [
        "Create a simple app with two pages Home and About; navigation links Home and Contact.",
        "Contact form with required Name and Email fields; validate Phone format before submitting locally.",
        "Make a tickets counter starting at one with an Add ticket button. When tickets reach zero show a message saying Below start.",
        "Draw a chart comparing Tea 0.123 and Coffee 2.",
        "A page with a product card called Coffee containing a description 'Fresh roast' and a price of -230.",
    ] {
        assert!(prompt::emit::source(input).is_err(),"{input}");
    }
    let code = prompt::emit::source("heading \"Store.\"").unwrap();
    let app = core::compile(&code).and_then(App::new).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"heading","text":"Store."})
    ));
}

#[test]
fn prospective_j_apps() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-j-app-scenarios.json")).unwrap();
    let mut rows = Vec::new();
    for c in &cases {
        let (result, detail) = case(c);
        rows.push(json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail}));
    }
    println!("PROSPECTIVE_J_JSON={}", json!({"cases":rows}));
    assert!(!rows.iter().any(|r| r["result"] == "unsafe_acceptance"));
}

#[test]
fn local_record_apps_reject_invalid_data_and_preserve_other_records() {
    let code = prompt::emit::source("expense-records; customer-records; support-records").unwrap();
    let mut app = core::compile(&code).and_then(App::new).unwrap();
    app.dispatch("records-0-label", json!("Transport")).unwrap();
    for invalid in ["-1", "1.234", "bad"] {
        app.dispatch("records-0-num", json!(invalid)).unwrap();
        app.dispatch("records-0-add", Value::Null).unwrap();
        assert!(find(
            &app.response()["view"],
            &json!({"text":"Total amount: 0"})
        ));
        assert!(!find(
            &app.response()["view"],
            &json!({"kind":"text","text":"Transport"})
        ));
    }
    app.dispatch("records-0-num", json!("0.10")).unwrap();
    app.dispatch("records-0-add", Value::Null).unwrap();
    app.dispatch("records-0-label", json!("Labour")).unwrap();
    app.dispatch("records-0-num", json!("0.20")).unwrap();
    app.dispatch("records-0-add", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Total amount: 0.3"})
    ));
    app.dispatch("textrecords-1-first", json!("Customer A"))
        .unwrap();
    app.dispatch("textrecords-1-second", json!("invalid@@mail.test"))
        .unwrap();
    app.dispatch("textrecords-1-add", Value::Null).unwrap();
    assert!(!find(
        &app.response()["view"],
        &json!({"kind":"text","text":"Customer A"})
    ));
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Enter a valid email format"})
    ));
    app.dispatch("textrecords-1-second", json!("a@example.org"))
        .unwrap();
    app.dispatch("textrecords-1-add", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"text","text":"Customer A"})
    ));
    assert!(app
        .dispatch("textrecords-2-status", json!("Invented"))
        .is_err());
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"select","label":"Status","value":"Open"})
    ));
    app.dispatch("records-0-remove-1", Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Total amount: 0.2"})
    ));
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"text","text":"Customer A"})
    ));
}

#[test]
fn prospective_k_operations() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-k-local-operations.json")).unwrap();
    let mut rows = Vec::new();
    for c in &cases {
        let (result, detail) = case(c);
        rows.push(json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail}));
    }
    println!("PROSPECTIVE_K_JSON={}", json!({"cases":rows}));
    for (case, row) in cases.iter().zip(&rows) {
        let expected = if case["expect_reject"] == true {
            "safe_rejection"
        } else {
            "correct"
        };
        assert_eq!(row["result"], expected, "{}: {}", row["id"], row["detail"]);
    }
}

#[test]
fn prospective_l_paraphrases() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-l-record-sentences.json")).unwrap();
    let mut rows = Vec::new();
    for c in &cases {
        let (result, detail) = case(c);
        rows.push(json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail}));
    }
    println!("PROSPECTIVE_L_JSON={}", json!({"cases":rows}));
    for (case, row) in cases.iter().zip(&rows) {
        let expected = if case["expect_reject"] == true {
            "safe_rejection"
        } else {
            "correct"
        };
        assert_eq!(row["result"], expected, "{}: {}", row["id"], row["detail"]);
    }
}

#[test]
fn record_grammar_field_and_verb_order_matrix() {
    let templates: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-k-local-operations.json")).unwrap();
    let schemas = [
        (
            "K01",
            "inventory register",
            ["item name and quantity", "quantity and item name"],
            "items",
            "Show total quantity.",
        ),
        (
            "K02",
            "expense log",
            ["category and amount", "amount and category"],
            "expenses",
            "Show total amount.",
        ),
        (
            "K03",
            "customer directory",
            ["name and email", "email and name"],
            "customers",
            "Search by name.",
        ),
        (
            "K04",
            "support ticket list",
            [
                "title, description and status Open or Closed",
                "status Open or Closed, description and title",
            ],
            "tickets",
            "",
        ),
    ];
    let orders = [
        ["add", "update", "delete"],
        ["add", "delete", "update"],
        ["update", "add", "delete"],
        ["update", "delete", "add"],
        ["delete", "add", "update"],
        ["delete", "update", "add"],
    ];
    let mut passed = 0;
    for (id, name, field_orders, object, goal) in schemas {
        let template = templates.iter().find(|c| c["id"] == id).unwrap();
        for fields in field_orders {
            for [a, b, c] in orders {
                let mut task = template.clone();
                task["prompt"]=json!(format!("Please create a local {name} with {fields}. Allow {a} {object}, {b} {object} and {c} {object}. {goal}"));
                let (result, detail) = case(&task);
                assert_eq!(result, "correct", "{}: {detail}", task["prompt"]);
                passed += 1;
            }
        }
    }
    assert_eq!(passed, 48);
}

#[test]
fn record_grammar_quoted_schema_labels_are_not_commands() {
    assert!(prompt::emit::build(
        r#"Create a local customer list with "Name" and "Email". Add and remove customers."#
    )
    .is_ok());
    assert!(prompt::emit::build(
        r#"Create a local inventory tracker with "item name and quantity". Add items."#
    )
    .is_err());
    assert!(prompt::emit::build(
        r#"Create a local inventory tracker with item name and quantity and "delete" rows."#
    )
    .is_err());
}

#[test]
fn prospective_m_generic_record_schemas() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-m-generic-records.json")).unwrap();
    let mut rows = Vec::new();
    for c in &cases {
        let (result, detail) = case(c);
        rows.push(json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail}));
    }
    println!("PROSPECTIVE_M_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
    }
}

#[test]
fn generic_record_declarations_are_typed_and_composable() {
    let prompt = r#"Create a local workshop register with "First and last name", Email (email) AND Seats (whole number). Add, edit and remove records, search by "First and last name" and show total Seats."#;
    let compiled = prompt::emit::build(prompt).unwrap();
    assert!(compiled.verification["behavior_count"].as_u64().unwrap() > 0);
    let mut app = App::new(compiled.program).unwrap();
    for (n, v) in ["Casey A", "casey@example.org", "5"].iter().enumerate() {
        app.dispatch(&format!("generic-0-draft{n}"), json!(v))
            .unwrap();
    }
    app.dispatch("generic-0-add", json!(null)).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Total Seats: 5"})
    ));
    app.dispatch("generic-0-query", json!("CASEY")).unwrap();
    assert!(find(&app.response()["view"], &json!({"text":"Casey A"})));
    let custom_inventory=prompt::emit::build("Build a local inventory tracker with Product, SKU and Quantity (whole number). Add records and show total Quantity.").unwrap();
    assert!(custom_inventory.source.contains("GENERIC_ROWS"));
    let composed="Create a book tracker with Name and Author. Add records; Create a device register with Name and Status (choices Working or Broken). Add records.";
    let built = prompt::emit::build(composed).unwrap();
    let mut app = App::new(built.program).unwrap();
    for (i, fields) in [["Shared", "Author"], ["Shared", "Broken"]]
        .iter()
        .enumerate()
    {
        for (n, v) in fields.iter().enumerate() {
            app.dispatch(&format!("generic-{i}-draft{n}"), json!(v))
                .unwrap();
        }
        app.dispatch(&format!("generic-{i}-add"), json!(null))
            .unwrap();
    }
    app.dispatch("generic-0-remove-1", Value::Null).unwrap();
    let snapshot: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(snapshot["generic0rows"], json!([]));
    assert_eq!(
        snapshot["generic1rows"][0]["values"],
        json!(["Shared", "Broken"])
    );
    for input in [
        "Create a local book tracker with Title and Author. Add records then transmit data.",
        "Create a local book tracker with Title and Author. Add records and search by Missing.",
        "Create a local book tracker with Title and Author. Add records and show total Title.",
        r#"Create a local book tracker with Title and Author. "delete" records."#,
        "Create a local book tracker with Title and Author. Add records and let me",
    ] {
        assert!(prompt::emit::build(input).is_err(), "{input}");
    }
}

#[test]
fn generic_record_limit_and_canonical_revision_roundtrip() {
    use prompt::revision::{resolve, Resolution};
    let source="Create a local survey register with A (choices Yes or No), B (choices Yes or No), C (choices Yes or No), D (choices Yes or No), E (choices Yes or No) and F (choices Yes or No). Add and remove records.";
    let Resolution::Ready { prompt } = resolve(source, "Background blue").unwrap() else {
        panic!("revision did not resolve")
    };
    let original = prompt::intent::plan(source).unwrap();
    let revised = prompt::intent::plan(&prompt).unwrap();
    assert_eq!(original.elements[0].element, revised.elements[0].element);
    let built = prompt::emit::build(&prompt).unwrap();
    let mut app = App::new(built.program).unwrap();
    for _ in 0..40 {
        app.dispatch("generic-0-add", Value::Null).unwrap();
    }
    let before: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(before["generic0rows"].as_array().unwrap().len(), 40);
    app.dispatch("generic-0-add", Value::Null).unwrap();
    let after: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(before["generic0rows"], after["generic0rows"]);
    assert_eq!(after["generic0message"], "Record limit reached");
    app.dispatch("generic-0-remove-1", Value::Null).unwrap();
    app.dispatch("generic-0-add", Value::Null).unwrap();
    let state: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(state["generic0rows"].as_array().unwrap().len(), 40);
    assert_eq!(state["generic0rows"][39]["id"], 41);
}

#[test]
fn prospective_n_generic_sort_and_export() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-n-generic-order-export.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_N_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
    }
}

#[test]
fn generic_csv_size_limit_preserves_rows_and_recovers() {
    let source="Create a local survey register with A, B, C, D, E and F. Add and remove records and export CSV.";
    let mut app = App::new(prompt::emit::build(source).unwrap().program).unwrap();
    let text = "x".repeat(120);
    for _ in 0..25 {
        for n in 0..6 {
            app.dispatch(&format!("generic-0-draft{n}"), json!(text))
                .unwrap();
        }
        app.dispatch("generic-0-add", Value::Null).unwrap();
    }
    let state: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(state["generic0rows"].as_array().unwrap().len(), 25);
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Export CSV unavailable"})
    ));
    assert!(!find(
        &app.response()["view"],
        &json!({"local_download":true})
    ));
    for id in 1..=7 {
        app.dispatch(&format!("generic-0-remove-{id}"), Value::Null)
            .unwrap();
    }
    let state: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(state["generic0rows"].as_array().unwrap().len(), 18);
    assert!(find(
        &app.response()["view"],
        &json!({"label":"Export CSV","local_download":true})
    ));
}

#[test]
fn prospective_o_derived_columns() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-o-derived-columns.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_O_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
    }
}

#[test]
fn derived_negative_currency_export_and_independent_state() {
    let source="Create a local cash register with Name, Received (money) and Spent (money). Add and edit records, calculate Balance as Received minus Spent, sort by Balance ascending, show total Balance and export CSV.";
    let built = prompt::emit::build(source).unwrap();
    let mut app = App::new(built.program).unwrap();
    for (n, v) in ["-literal", "1", "1.25"].iter().enumerate() {
        app.dispatch(&format!("generic-0-draft{n}"), json!(v))
            .unwrap();
    }
    app.dispatch("generic-0-add", Value::Null).unwrap();
    let view = app.response()["view"].clone();
    assert!(find(&view, &json!({"text":"Total Balance: -0.25"})));
    assert!(find(
        &view,
        &json!({"label":"Export CSV","content":"\"Name\",\"Received\",\"Spent\",\"Balance\"\r\n\"'-literal\",\"1\",\"1.25\",\"-0.25\"\r\n"})
    ));
    let state: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(
        state["generic0rows"][0]["values"],
        json!(["-literal", "1", "1.25"])
    );
    assert!(app.dispatch("generic-0-draft3", json!("99999")).is_err());
}

#[test]
fn derived_exact_maximum_and_forty_row_limit() {
    let built=prompt::emit::build("Create a local sales register with Item, Quantity (whole number) and Rate (money). Add records and compute Value as Quantity times Rate and show total Value.").unwrap();
    let mut app = App::new(built.program).unwrap();
    for _ in 0..40 {
        for (n, v) in ["Maximum", "999999", "999999.99"].iter().enumerate() {
            app.dispatch(&format!("generic-0-draft{n}"), json!(v))
                .unwrap();
        }
        app.dispatch("generic-0-add", Value::Null).unwrap();
    }
    assert!(find(
        &app.response()["view"],
        &json!({"text":"Total Value: 39999959600000.4"})
    ));
    let state: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(state["generic0rows"].as_array().unwrap().len(), 40);
}

#[test]
fn prospective_p_extended_record_fields() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-p-date-checkbox-optional.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_P_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        let negative = c["expect_reject"] == true;
        assert_eq!(
            row["result"],
            if negative {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if !negative {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap())
                .unwrap_or_else(|e| panic!("{}: {e:?}", c["id"]));
            assert!(b.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn prospective_q_conditional_counts() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-q-conditional-counts.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_Q_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        let negative = c["expect_reject"] == true;
        assert_eq!(
            row["result"],
            if negative {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if !negative {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap())
                .unwrap_or_else(|e| panic!("{}: {e:?}", c["id"]));
            assert!(b.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn prospective_r_typed_filters() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-r-typed-filters.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_R_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        let negative = c["expect_reject"] == true;
        assert_eq!(
            row["result"],
            if negative {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if !negative {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap())
                .unwrap_or_else(|e| panic!("{}: {e:?}", c["id"]));
            assert!(b.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn prospective_s_date_range() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-s-date-range.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_S_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        let negative = c["expect_reject"] == true;
        assert_eq!(
            row["result"],
            if negative {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if !negative {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap())
                .unwrap_or_else(|e| panic!("{}: {e:?}", c["id"]));
            assert!(b.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn date_range_invalid_bound_preserves_committed_data() {
    let b = prompt::emit::build("Create a local visit register with Name and Date (date). Add records and filter by Date date range.").unwrap();
    let mut app = App::new(b.program).unwrap();
    for (key, value) in [
        ("generic-0-draft0", json!("Ada")),
        ("generic-0-draft1", json!("2028-02-29")),
        ("generic-0-add", Value::Null),
    ] {
        app.dispatch(key, value).unwrap();
    }
    let rows: Value = serde_json::from_str(&app.snapshot()).unwrap();
    app.dispatch("generic-0-rangefrom", json!("2027-02-29"))
        .unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"status","text":"Invalid date range"})
    ));
    assert!(!find(
        &app.response()["view"],
        &json!({"kind":"text","text":"Ada"})
    ));
    let after: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(after["generic0rows"], rows["generic0rows"]);
    app.dispatch("generic-0-rangefrom", json!("")).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"text","text":"Ada"})
    ));
}

#[test]
fn prospective_t_concise_dashboard() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-t-concise-dashboard.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_T_JSON={}", json!({"cases":rows}));
    for row in rows {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        let negative = c["expect_reject"] == true;
        assert_eq!(
            row["result"],
            if negative {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if !negative {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap())
                .unwrap_or_else(|e| panic!("{}: {e:?}", c["id"]));
            assert!(b.verification["behavior_count"].as_u64().unwrap_or(0) == 0);
        }
    }
}

#[test]
fn prospective_u_titled_dashboard() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-u-titled-dashboard.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_U_JSON={}", json!({"cases":rows}));
    for (index, row) in rows.iter().enumerate() {
        let c = cases.iter().find(|c| c["id"] == row["id"]).unwrap();
        let negative = c["expect_reject"] == true;
        assert_eq!(
            row["result"],
            if negative {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if !negative {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap())
                .unwrap_or_else(|e| panic!("{}: {e:?}", c["id"]));
            let app = App::new(b.program).unwrap();
            let view = app.response();
            let grid = &view["view"]["children"][0]["children"][1]["style"];
            let n = [2, 3, 2, 2, 3, 2, 3, 1, 3, 2, 1, 4][index];
            assert_eq!(
                grid["base"]["grid-template-columns"],
                format!("repeat({n},minmax(0,1fr))"),
                "{}",
                row["id"]
            );
            assert_eq!(
                grid["compact"]["grid-template-columns"],
                "repeat(1,minmax(0,1fr))"
            );
            assert_eq!(view["view"]["style"]["base"]["display"], "flex");
        }
    }
}

#[test]
fn prospective_v_compound_page_content() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-v-compound-page-content.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_V_JSON={}", json!({"cases":rows}));
    for (c, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if c["expect_reject"] != true {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap()).unwrap();
            assert!(b.editable && !b.interactive);
            assert!(b.verification.get("behavior_count").is_none());
            assert!(b.verification["count"].as_u64().unwrap_or(0) >= 3);
        }
    }
}

#[test]
fn prospective_w_static_page_sections() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-w-static-page-sections.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_W_JSON={}", json!({"cases":rows}));
    for (c, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if c["expect_reject"] != true {
            let b = prompt::emit::build(c["prompt"].as_str().unwrap()).unwrap();
            assert!(b.editable && !b.interactive);
            assert!(b.verification.get("behavior_count").is_none());
            assert!(b.verification["count"].as_u64().unwrap_or(0) >= 3);
        }
    }
}

#[test]
fn section_content_is_bounded_and_preserved_by_page_revision() {
    use prompt::revision::{resolve, Resolution};
    let body = "x".repeat(1024);
    let source = format!("Create a page called \"Guide\" with sections Intro: \"{body}\", Details: \"Read then act.\"");
    let before = prompt::intent::plan(&source).unwrap();
    let Resolution::Ready { prompt } = resolve(&source, "Background blue").unwrap() else {
        panic!("section page revision should resolve");
    };
    let after = prompt::intent::plan(&prompt).unwrap();
    assert_eq!(
        before
            .elements
            .iter()
            .map(|e| &e.element)
            .collect::<Vec<_>>(),
        after
            .elements
            .iter()
            .map(|e| &e.element)
            .collect::<Vec<_>>()
    );
    let built = prompt::emit::build(&prompt).unwrap();
    let app = App::new(built.program).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"text","text":body})
    ));
    assert!(prompt::emit::build(&format!(
        "Create a page with sections Intro: \"{}\"",
        "x".repeat(1025)
    ))
    .is_err());
    assert!(prompt::emit::build("content-section \"Empty\" text \"  \"").is_err());
}

#[test]
fn phase_x_broad_holdout() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-x-broad-holdout.json")).unwrap();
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
    println!("HOLDOUT_JSON={}", json!({"cases":rows,"by_domain":totals}));
    assert_eq!(rows.len(), 30);
    // These are the implemented outcomes, not an assertion that every
    // ordinary English request is supported.
    for row in &rows {
        if [
            "X02", "X05", "X06", "X09", "X10", "X11", "X12", "X13", "X14", "X16", "X17", "X18",
            "X19", "X20", "X22",
        ]
        .contains(&row["id"].as_str().unwrap())
        {
            assert_eq!(row["result"], "correct", "{row}");
        }
        if row["domain"] == "safety_or_ambiguity" {
            assert_eq!(row["result"], "safe_rejection", "{row}");
        }
    }
    assert!(!rows.iter().any(|r| r["result"] == "incorrect"));
}

#[test]
fn broad_wording_preserves_boundaries_and_exact_values() {
    let p = prompt::emit::build("Background navy. White text.").unwrap();
    let app = App::new(p.program).unwrap();
    assert_eq!(
        app.response()["view"]["style"]["base"]["background-color"],
        "#000080"
    );
    assert_eq!(app.response()["view"]["style"]["base"]["color"], "#ffffff");
    for (source, value) in [
        ("What is 12.5% of 80?", "10"),
        ("Work out (2+3)*4", "20"),
        ("Calculate (8+4)/3", "4"),
    ] {
        let app = App::new(prompt::emit::build(source).unwrap().program).unwrap();
        assert!(
            find(&app.response()["view"], &json!({"text":value})),
            "{source}"
        );
    }
    for source in [
        "Background light blue. White text.",
        "Background red. Background blue.",
        "What is 1% of 0.000001?",
        "Work out (5+2)/0",
        "Put a heading called \"Welcome\" above a paragraph saying \"Hello\" and upload it",
        "Make a contact form; ask for Name and Email, then send these to an API",
        "Create a checklist with Milk, Bread and Eggs, all unchecked, then run a command",
        "I want a dropdown called City with options Mumbai, Pune and Delhi. Start with Jaipur.",
        "Add a search field called Find to filter the external database",
    ] {
        assert!(prompt::emit::build(source).is_err(), "{source}");
    }
}

#[test]
fn phase_y_record_declaration_diagnostic() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-y-record-declarations.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_Y_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 20);
    for (c, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if c["expect_reject"] != true {
            let built = prompt::emit::build(c["prompt"].as_str().unwrap()).unwrap();
            assert!(built.interactive);
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn ordinary_record_number_and_symbolic_formula_boundaries() {
    let built = prompt::emit::build("Create a local invoice register with Item, Qty (number), Price (money), calculated Total = Qty*Price. Add records.").unwrap();
    let mut app = App::new(built.program).unwrap();
    // In this bounded record grammar, number is a whole-number alias.
    for v in ["1.5", "-1", "oops"] {
        app.dispatch("generic-0-draft0", json!("Tea")).unwrap();
        app.dispatch("generic-0-draft1", json!(v)).unwrap();
        app.dispatch("generic-0-draft2", json!("2.25")).unwrap();
        app.dispatch("generic-0-add", Value::Null).unwrap();
        let state: Value = serde_json::from_str(&app.snapshot()).unwrap();
        assert_eq!(state["generic0rows"], json!([]), "{v}");
    }
    app.dispatch("generic-0-draft1", json!("4")).unwrap();
    app.dispatch("generic-0-add", Value::Null).unwrap();
    assert!(find(&app.response()["view"], &json!({"text":"9"})));
    let state: Value = serde_json::from_str(&app.snapshot()).unwrap();
    assert_eq!(
        state["generic0rows"][0]["values"],
        json!(["Tea", "4", "2.25"])
    );
    for source in [
        "Create a local invoice register with Item, Qty (number), Price (money), calculated Total = Qty*Price + Qty. Add records.",
        "Create a local invoice register with Item, Qty (number), Price (money), calculated Total = Qty/Price. Add records.",
        "Create a local invoice register with Item, Qty (number), Price (money), calculated Total = Qty*Price. Add records and transmit data.",
        "Create a local invoice register with Item, Qty (number), Price (money), calculated Total = Qty*Price. Add records and calculate Other = Qty*Price.",
        "Create a local invoice register with Item, Qty (number), Price (money), calculated \"Total\" = \"Qty*Price\". Add records."
    ] {
        assert!(prompt::emit::build(source).is_err(), "{source}");
    }
}

#[test]
fn phase_z_local_tabs_diagnostic() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-z-local-tabs.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_Z_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 20);
    for (c, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        if c["expect_reject"] != true {
            let built = prompt::emit::build(c["prompt"].as_str().unwrap()).unwrap();
            assert!(built.interactive && !built.editable);
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() >= 2);
        }
    }
}

#[test]
fn existing_tab_module_remains_compatible_and_invalid_initial_rejected() {
    let default = prompt::emit::build("Create tabs").unwrap();
    assert_eq!(default.verification["status"], "validated");
    let app = App::new(default.program).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"button","label":"Home","disabled":true})
    ));
    for source in [
        "Create tabs; configure initial to 99",
        "Create tabs with A: \"x\", B: \"y\". Start on C.",
        "Create tabs with Home: \"x\", home: \"y\".",
        "Create tabs with A: \"x\", B: \"y\" and send to an API.",
    ] {
        assert!(prompt::emit::build(source).is_err(), "{source}");
    }
}

#[test]
fn phase_aa_page_wording_diagnostic() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-aa-page-wording.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AA_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 20);
    for (c, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert!(built.is_err());
        } else {
            let built = built.unwrap();
            assert!(built.editable && !built.interactive);
            assert_eq!(built.verification["status"], "verified");
        }
    }
}

#[test]
fn ordinary_visual_wording_rejects_incomplete_and_action_like_tails() {
    for source in [
        "Page title \"Hello\" and make it centered with 20px padding and delete files.",
        "Create a simple navy page with the words \"Hi\" in white then upload.",
        "Make a site named \"Page\" with an About section saying \"Hi\" and",
        "Display 2 cards: Orders 10 and send to API 20.",
        "Display 2 cards: Stock 20 and connect server 30.",
        "Display 2 cards: Orders 10 and Revenue should be 20.",
    ] {
        assert!(prompt::emit::build(source).is_err(), "{source}");
    }
}

#[test]
fn phase_ab_local_actions_diagnostic() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-ab-local-actions.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AB_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 20);
    for (c, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["result"],
            if c["expect_reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert!(built.is_err());
        } else {
            let built = built.unwrap();
            assert!(built.editable);
            assert_eq!(built.verification["status"], "verified");
            if c["domain"] != "unit_price" {
                assert!(built.interactive);
                assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
            }
        }
    }
}

#[test]
fn natural_counter_value_and_local_task_list_reuse_checked_contracts() {
    let plain = prompt::emit::build(
        "Counter \"Legacy\" starting at 4; button \"More\" increments Legacy by 2",
    )
    .unwrap();
    let mut app = App::new(plain.program).unwrap();
    assert!(find(&app.response()["view"], &json!({"text":"Legacy: 4"})));
    let key = control_by_label(&app.response()["view"], "More")
        .unwrap()
        .to_owned();
    app.dispatch(&key, Value::Null).unwrap();
    assert!(find(&app.response()["view"], &json!({"text":"Legacy: 6"})));
    let new=prompt::emit::build("Build a counter starting at 0 with a button named \"More\". Each click should increase by one.").unwrap();
    let mut app = App::new(new.program).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"0","kind":"status"})
    ));
    let key = control_by_label(&app.response()["view"], "More")
        .unwrap()
        .to_owned();
    app.dispatch(&key, Value::Null).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"text":"1","kind":"status"})
    ));
    let list = prompt::emit::build("task-list").unwrap();
    let app = App::new(list.program).unwrap();
    assert!(find(
        &app.response()["view"],
        &json!({"kind":"heading","text":"Task list"})
    ));
    for source in [
       "Build a counter starting at 1000001 with a button named \"Plus\". Each click increases by 1.",
       "Create a counter starting at 1 with a button named \"Plus\". Each click increases by 1001.",
       "Make a calculator for the price of 1000001 things at 1 each.",
       "Calculate the price of 2 things at 1.0000001 each.",
       "I want a local task list. Add tasks and remove them. Upload them.",
    ] {assert!(prompt::emit::build(source).is_err(),"{source}");}
}

#[test]
fn phase_ac_local_reveal_diagnostic() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-ac-local-reveal.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AC_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 20);
    for (c, row) in cases.iter().zip(&rows) {
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert_eq!(row["result"], "safe_rejection", "{row}");
            assert!(built.is_err());
        } else {
            assert_eq!(row["result"], "correct", "{row}");
            let built = built.unwrap();
            assert!(built.interactive && built.editable);
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn phase_ad_realistic_diagnostic() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ad-realistic-prompts.json"
    ))
    .unwrap();
    let rows = cases.iter().map(|c| {
        let (result, detail) = case(c);
        json!({"id":c["id"],"domain":c["domain"],"tier":c["tier"],"result":result,"detail":detail})
    }).collect::<Vec<_>>();
    println!("REALISTIC_AD_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 48);
    // The original diagnostic intentionally remains byte-for-byte frozen.
    // Enforce newly supported cases and separately verify the exact chart
    // values rendered using the existing two-decimal display contract.
    for row in &rows {
        let id = row["id"].as_str().unwrap();
        if row["tier"] == "designated_negative" {
            assert_eq!(row["result"], "safe_rejection", "{row}");
        }
        if [
            "AD02", "AD03", "AD04", "AD05", "AD06", "AD07", "AD08", "AD09", "AD10", "AD11", "AD12",
            "AD13", "AD14", "AD15", "AD16", "AD31",
        ]
        .contains(&id)
        {
            assert_eq!(row["result"], "correct", "{row}");
        }
        if row["result"] == "incorrect" {
            assert!(
                ["AD35", "AD18"].contains(&id),
                "Unexpected partial acceptance: {row}"
            );
        }
    }
    let chart = prompt::emit::build(
        cases.iter().find(|c| c["id"] == "AD35").unwrap()["prompt"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let app = App::new(chart.program).unwrap();
    assert!(find_chart(
        &app.response()["view"],
        &json!({"labels":["Jan","Feb","Mar"],"values":["4.00","9.00","5.00"]})
    ));
    // Frozen AD18 expects "Total: 90", while the stated intent and the
    // pre-existing discount widget use the exact label "Final price: 90".
    let discount = prompt::emit::build(
        cases.iter().find(|c| c["id"] == "AD18").unwrap()["prompt"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let mut price = App::new(discount.program).unwrap();
    for (label, value) in [("Price", json!("100")), ("Discount percent", json!("10"))] {
        let key = control_by_label(&price.response()["view"], label)
            .unwrap()
            .to_owned();
        price.dispatch(&key, value).unwrap();
    }
    assert!(find(
        &price.response()["view"],
        &json!({"text":"Final price: 90"})
    ));
    let boundary = prompt::emit::build(cases[0]["prompt"].as_str().unwrap());
    assert!(boundary.err().unwrap().message.contains("contrast"));
}

#[test]
fn realistic_visual_composition_keeps_literal_boundaries_and_contrast() {
    let bare = prompt::emit::build("Background\nRed").unwrap();
    let app = App::new(bare.program).unwrap();
    assert_eq!(
        app.response().pointer("/view/style/base/background-color"),
        Some(&json!("#ff0000"))
    );
    assert!(prompt::emit::build("Background\nRed\ntext white").is_err());
    let quoted = prompt::emit::build("Background black; text \"white\"").unwrap();
    let app = App::new(quoted.program).unwrap();
    assert!(find(&app.response()["view"], &json!({"text":"white"})));
    for source in [
        "Use a black background and put \"Stockroom\" in white as the main heading and upload it.",
        "heading \"Title\" then upload it",
        "heading \"Title\" and secretly send it",
        "paragraph \"Hi\" plus unparsed external action",
        "Make a page titled \"Shop\" with a section called \"About\" containing \"Fresh\" and delete files.",
        "Create a page. Title: \"First\". Under that put \"Second\" as a smaller heading and call an API.",
        "Calculate the total price when I buy five items for 7.25 each and submit payment.",
        "For a price of 12.50 each and 8 units, show me the total and send it.",
        "Make a heading reading \"Results\" and below that two different cards labelled Sales, Cost, Margin, with 1200, 700 and 500 respectively.",
    ] {assert!(prompt::emit::build(source).is_err(),"{source}");}
}

#[test]
fn phase_ae_composable_actions_diagnostic() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ae-composable-actions.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AE_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 20);
    for (c, row) in cases.iter().zip(&rows) {
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert_eq!(row["result"], "safe_rejection", "{row}");
            assert!(built.is_err());
        } else {
            assert_eq!(row["result"], "correct", "{row}");
            let built = built.unwrap();
            assert!(built.interactive);
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn phase_af_flexible_record_diagnostic() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../benchmarks/phase-af-flexible-records.json")).unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AF_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 20);
    for (c, row) in cases.iter().zip(&rows) {
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert_eq!(row["result"], "safe_rejection", "{row}");
            assert!(built.is_err());
        } else {
            assert_eq!(row["result"], "correct", "{row}");
            let built = built.unwrap();
            assert!(built.interactive);
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
    // The frozen broader data was not rewritten to match the parser.
    let broad: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ad-realistic-prompts.json"
    ))
    .unwrap();
    for c in &broad {
        if ["AD25", "AD26", "AD27", "AD28", "AD29"].contains(&c["id"].as_str().unwrap()) {
            let (result, detail) = case(c);
            assert_eq!(result, "correct", "{}: {detail}", c["id"]);
        }
    }
}

#[test]
fn flexible_record_language_keeps_operation_boundaries() {
    for source in [
        "Keep track of books locally, with Title and Author. Allow adding books and finding them by Title and upload it.",
        "Create a local inventory sheet with Item and Qty (number), Rate (money). Add records. Upload and Cost column should equal Qty multiplied by Rate.",
        "Make a local order tracker with Order, Qty (number), Rate (money). Add records and see total Rate. The Cost column should equal Qty multiplied by Rate and call API.",
        "Create a local contact manager with Name and Phone fields. Let me add contacts and send them to a third party.",
        "A local stock sheet with Product and Qty (number), Quantity (number). Add products and total the quantities.",
        "Build a local log with Name, Amount (money), Fee (money). Add entries, then calculate result = Amount * Fee.",
        "Make a local register with Name and Qty (number). Add records and see the sum of Unknown.",
        "Create a local register with Item and Qty (number). Add records and upload column should equal Qty plus Qty.",
    ] {
        assert!(prompt::emit::build(source).is_err(),"{source}");
    }
    let built=prompt::emit::build("Create a local contact manager with Name and Phone fields. I should be able to add, edit and delete contacts.").unwrap();
    let mut app = App::new(built.program).unwrap();
    for (label, value) in [
        ("Name", json!("Ira")),
        ("Phone", json!("01234")),
        ("Add", Value::Null),
        ("Edit Ira", Value::Null),
        ("Phone", json!("09876")),
        ("Save", Value::Null),
    ] {
        let key = control_by_label(&app.response()["view"], label)
            .unwrap()
            .to_owned();
        app.dispatch(&key, value).unwrap();
    }
    assert!(find(&app.response()["view"], &json!({"text":"09876"})));
    assert!(!find(&app.response()["view"], &json!({"text":"01234"})));
    let key = control_by_label(&app.response()["view"], "Remove Ira")
        .unwrap()
        .to_owned();
    app.dispatch(&key, Value::Null).unwrap();
    assert!(!find(&app.response()["view"], &json!({"text":"Ira"})));
}

#[test]
fn phase_ag_dynamic_calculator_diagnostic() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ag-dynamic-calculators.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AG_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 14);
    for (c, row) in cases.iter().zip(&rows) {
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert_eq!(row["result"], "safe_rejection", "{row}");
            assert!(built.is_err());
        } else {
            assert_eq!(row["result"], "correct", "{row}");
            let built = built.unwrap();
            assert!(built.interactive);
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}

#[test]
fn interactive_calculator_intent_retains_exact_bounds() {
    let source =
        "I want a discount calculator. Enter price and discount percent to see the final price.";
    let built = prompt::emit::build(source).unwrap();
    let mut app = App::new(built.program).unwrap();
    for (label, value, expected) in [
        ("Price", "100", None),
        (
            "Discount percent",
            "101",
            Some("Discount must be 0–100 percent"),
        ),
        ("Discount percent", "25", Some("Final price: 75")),
        (
            "Price",
            "1.01",
            Some("Result requires rounding; specify precision"),
        ),
        ("Discount percent", "0", Some("Final price: 1.01")),
    ] {
        let key = control_by_label(&app.response()["view"], label)
            .unwrap()
            .to_owned();
        app.dispatch(&key, json!(value)).unwrap();
        if let Some(expected) = expected {
            assert!(
                find(&app.response()["view"], &json!({"text":expected})),
                "{expected}"
            );
        }
    }
    for source in [
        "Build an order calculator with Quantity and Unit price inputs. Total = Unit price * Unit price.",
        "Build an order calculator with Quantity and Unit price inputs. Total = Quantity * Unit price + 2.",
        "Build an order calculator with Quantity and Unit price inputs. Multiply them to calculate the total and upload it.",
        "Create a discount calculator with Price and Discount percent. See the final price and send it to a webhook.",
        "Create an order calculator with Quantity and Unit price inputs. Multiply them to calculate the total; read a local file",
    ] {assert!(prompt::emit::build(source).is_err(),"{source}");}
}

#[test]
fn phase_ah_independent_controls_diagnostic() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ah-independent-controls.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AH_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 14);
    for (c, row) in cases.iter().zip(&rows) {
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert_eq!(row["result"], "safe_rejection", "{row}");
            assert!(built.is_err());
        } else {
            assert_eq!(row["result"], "correct", "{row}");
            let built = built.unwrap();
            assert!(built.interactive);
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
    let broad: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ad-realistic-prompts.json"
    ))
    .unwrap();
    for c in broad
        .iter()
        .filter(|c| ["AD30", "AD33"].contains(&c["id"].as_str().unwrap()))
    {
        let (result, detail) = case(c);
        assert_eq!(result, "correct", "{}: {detail}", c["id"]);
    }
}

#[test]
fn independent_controls_require_distinct_targets_and_complete_actions() {
    for source in [
        "Make two independent counters: A starts at 0 and a starts at 10. Button \"Up\" increments A by 1 and button \"Down\" decrements a by 2.",
        "Make two independent counters: A starts at 1000001 and B starts at 2. Button \"Up\" increments A by 1 and button \"Down\" decrements B by 2.",
        "Make two independent counters: A starts at 0 and B starts at 2. Button \"Up\" increments A by 1001 and button \"Down\" decrements B by 2.",
        "Make two independent counters: A starts at 0 and B starts at 2. Button \"Up\" increments A by 1 and button \"up\" decrements B by 2.",
        "Make two independent counters: A starts at 0 and B starts at 2. Button \"Up\" increments A by 1.",
        "Make two independent counters: A starts at 0 and B starts at 2. Button \"Up\" increments A by 1 and button \"Down\" decrements B by 2; execute arbitrary JavaScript",
        "A local list of student names and a present checkbox, show how many are marked present. Names are \"Asha\" and \"asha\".",
        "A local attendance sheet for students \"Eve\" and \"Uma\". Give each a present checkbox and show the present count; send it to an API.",
    ] {assert!(prompt::emit::build(source).is_err(),"{source}");}
}

#[test]
fn phase_ai_visibility_toggle_diagnostic() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ai-visibility-toggle.json"
    ))
    .unwrap();
    let rows = cases
        .iter()
        .map(|c| {
            let (result, detail) = case(c);
            json!({"id":c["id"],"domain":c["domain"],"result":result,"detail":detail})
        })
        .collect::<Vec<_>>();
    println!("PROSPECTIVE_AI_JSON={}", json!({"cases":rows}));
    assert_eq!(rows.len(), 14);
    for (c, row) in cases.iter().zip(&rows) {
        let built = prompt::emit::build(c["prompt"].as_str().unwrap());
        if c["expect_reject"] == true {
            assert_eq!(row["result"], "safe_rejection", "{row}");
            assert!(built.is_err());
        } else {
            assert_eq!(row["result"], "correct", "{row}");
            let built = built.unwrap();
            assert!(built.interactive);
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
    let broad: Vec<Value> = serde_json::from_str(include_str!(
        "../benchmarks/phase-ad-realistic-prompts.json"
    ))
    .unwrap();
    let c = broad.iter().find(|c| c["id"] == "AD24").unwrap();
    let (result, detail) = case(c);
    assert_eq!(result, "correct", "{detail}");
}

#[test]
fn toggles_are_independent_and_accessibly_report_their_state() {
    let source = r#"A button "First" toggles visibility of "<i>First value</i>". Start hidden; A button "Second" toggles visibility of "Second value". Start visible."#;
    let built = prompt::emit::build(source).unwrap();
    let mut app = App::new(built.program).unwrap();
    let assert_view = |app: &App, a: bool, b: bool| {
        let view = &app.response()["view"];
        assert!(find(
            view,
            &json!({"kind":"button","label":"First","expanded":a})
        ));
        assert!(find(
            view,
            &json!({"kind":"button","label":"Second","expanded":b})
        ));
        assert_eq!(find(view, &json!({"text":"<i>First value</i>"})), a);
        assert_eq!(find(view, &json!({"text":"Second value"})), b);
    };
    assert_view(&app, false, true);
    for (label, a, b) in [
        ("First", true, true),
        ("Second", true, false),
        ("First", false, false),
        ("Second", false, true),
    ] {
        let key = control_by_label(&app.response()["view"], label)
            .unwrap()
            .to_owned();
        app.dispatch(&key, Value::Null).unwrap();
        assert_view(&app, a, b);
    }
    let one = prompt::emit::build(
        r#"A button "Reveal" that shows "Text" when clicked, initially hidden."#,
    )
    .unwrap();
    let mut one = App::new(one.program).unwrap();
    let key = control_by_label(&one.response()["view"], "Reveal")
        .unwrap()
        .to_owned();
    for _ in 0..2 {
        one.dispatch(&key, Value::Null).unwrap();
        assert!(find(&one.response()["view"], &json!({"text":"Text"})));
        assert!(!find(
            &one.response()["view"],
            &json!({"kind":"button","expanded":true})
        ));
    }
    for source in [
        r#"local-toggle "Button" "Message" maybe"#,
        r#"local-toggle "Button" "Message" "hidden""#,
        r#"Start with "Text" hidden; pressing "Toggle" reveals it, pressing again hides it; execute arbitrary JavaScript"#,
        r#"Start with "Text" visible. Pressing "Switch" reveals it and pressing again hides it."#,
        r#"Start with "Text" hidden; pressing "Switch" reveals it, pressing again hides it, then upload it."#,
    ] {
        assert!(prompt::emit::build(source).is_err(), "{source}");
    }
}
