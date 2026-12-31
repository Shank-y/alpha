#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};

fn walk_inputs(v: &Value, out: &mut Vec<(String, String)>) {
    if v["kind"] == "input" {
        if let (Some(label), Some(key)) = (v["label"].as_str(), v["key"].as_str()) {
            out.push((label.to_owned(), key.to_owned()));
        }
    }
    if let Some(children) = v["children"].as_array() {
        for child in children {
            walk_inputs(child, out);
        }
    }
}

fn canonical(label: &str) -> String {
    match label.trim().to_lowercase().as_str() {
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => "km".into(),
        "kg" | "kilogram" | "kilograms" => "kg".into(),
        "m" | "meter" | "meters" | "metre" | "metres" => "m".into(),
        other => other.to_owned(),
    }
}

#[test]
fn observe_frozen_calculator_roles() {
    let suite: Value =
        serde_json::from_str(include_str!("../benchmarks/phase-al-calculator-roles.json")).unwrap();
    let mut rows = Vec::new();
    for case in suite["cases"].as_array().unwrap() {
        let mut row = json!({"id":case["id"]});
        match prompt::emit::build(case["prompt"].as_str().unwrap()) {
            Err(d) => {
                row["compiled"] = json!(false);
                row["detail"] = json!(d.message);
            }
            Ok(b) => {
                row["compiled"] = json!(true);
                row["interactive"] = json!(b.interactive);
                match App::new(b.program) {
                    Err(d) => row["error"] = json!(d.message),
                    Ok(mut app) => {
                        let before = app.response()["view"].clone();
                        let mut controls = Vec::new();
                        walk_inputs(&before, &mut controls);
                        row["initial_view"] = before;
                        row["fields"] = json!(controls);
                        if let (Some(fields), Some(checks)) =
                            (case["fields"].as_array(), case["checks"].as_array())
                        {
                            let keys: Option<Vec<_>> = fields
                                .iter()
                                .map(|label| {
                                    let label = canonical(label.as_str().unwrap());
                                    let mut same = controls
                                        .iter()
                                        .filter(|(name, _)| canonical(name) == label);
                                    let first = same.next()?;
                                    if same.next().is_some() {
                                        None
                                    } else {
                                        Some(first.1.clone())
                                    }
                                })
                                .collect();
                            if let Some(keys) = keys {
                                let mut observations = Vec::new();
                                for check in checks {
                                    let mut events = Vec::new();
                                    for (key, value) in
                                        keys.iter().zip(check["values"].as_array().unwrap())
                                    {
                                        let outcome = match app
                                            .dispatch(key, json!(value.to_string()))
                                        {
                                            Ok(_) => json!({"key":key,"accepted":true}),
                                            Err(d) => {
                                                json!({"key":key,"accepted":false,"detail":d.message})
                                            }
                                        };
                                        events.push(outcome);
                                    }
                                    observations.push(json!({"requested":check,"events":events,"view":app.response()["view"]}));
                                }
                                row["checks"] = json!(observations);
                            }
                        }
                    }
                }
            }
        }
        rows.push(row);
    }
    assert_eq!(rows.len(), 24);
    for (case, row) in suite["cases"].as_array().unwrap().iter().zip(&rows) {
        if case["expect_reject"] == true {
            assert_eq!(row["compiled"], false, "{row}");
            continue;
        }
        assert_eq!(row["compiled"], true, "{row}");
        assert_eq!(row["interactive"], true, "{row}");
        let observed = row["checks"].as_array().expect("editable fields");
        let checks = case["checks"].as_array().unwrap();
        assert_eq!(observed.len(), checks.len());
        for (expected, actual) in checks.iter().zip(observed) {
            assert!(actual["events"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["accepted"] == true));
            let children = actual["view"]["children"][0]["children"]
                .as_array()
                .unwrap();
            assert_eq!(children.len(), case["fields"].as_array().unwrap().len() + 1);
            for (node, value) in children.iter().zip(expected["values"].as_array().unwrap()) {
                assert_eq!(node["value"], value.to_string());
                assert_eq!(node["readonly"], false);
                assert_eq!(node["input_type"], "number");
            }
            let status = children.last().unwrap()["text"].as_str().unwrap();
            let (label, result) = status.split_once(": ").unwrap();
            let expected_label = case["result"].as_str().unwrap();
            assert!(
                label.eq_ignore_ascii_case(expected_label)
                    || label
                        .to_ascii_lowercase()
                        .ends_with(&format!(" {expected_label}")),
                "{status}"
            );
            if expected["invalid"] == true {
                assert_eq!(result, "Enter a positive whole number of people");
            } else {
                assert_eq!(
                    result.parse::<f64>().unwrap(),
                    expected["expected"].as_f64().unwrap(),
                    "{status}"
                );
            }
        }
    }
    println!("AL_FIRST_OBSERVATIONS={}", json!({"rows":rows}));
}

#[test]
fn calculator_precision_and_recovery() {
    let p = prompt::emit::build("Convert kilometres into millimetres as I type.").unwrap();
    let mut a = App::new(p.program).unwrap();
    for (v, expected) in [
        ("999999.999", "millimetres: 999999999000"),
        (
            "1000000",
            "millimetres: Enter valid nonnegative numbers (up to 3 decimal places)",
        ),
        ("0.001", "millimetres: 1000"),
    ] {
        a.dispatch("numeric-0-0", json!(v)).unwrap();
        assert_eq!(
            a.response()["view"]["children"][0]["children"][1]["text"],
            expected
        );
    }
    let p = prompt::emit::build("Let me enter A and B. Calculate Result as A times B.").unwrap();
    let mut a = App::new(p.program).unwrap();
    a.dispatch("numeric-0-0", json!("999999.999")).unwrap();
    a.dispatch("numeric-0-1", json!("999999.999")).unwrap();
    assert_eq!(
        a.response()["view"]["children"][0]["children"][2]["text"],
        "Result: 999999998000.000001"
    );
    let p = prompt::emit::build(
        "Make a bill splitting tool with inputs Total and People. Do not allow zero people.",
    )
    .unwrap();
    let mut a = App::new(p.program).unwrap();
    a.dispatch("numeric-0-0", json!("1")).unwrap();
    for (v, expected) in [
        ("3", "Per person: Result needs more than 6 decimal places"),
        ("1.5", "Per person: Enter a positive whole number of people"),
        ("2", "Per person: 0.5"),
        ("0", "Per person: Enter a positive whole number of people"),
        ("4", "Per person: 0.25"),
    ] {
        a.dispatch("numeric-0-1", json!(v)).unwrap();
        assert_eq!(
            a.response()["view"]["children"][0]["children"][2]["text"],
            expected
        );
    }
}
