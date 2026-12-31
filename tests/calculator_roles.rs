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
    println!("AL_FIRST_OBSERVATIONS={}", json!({"rows":rows}));
}
