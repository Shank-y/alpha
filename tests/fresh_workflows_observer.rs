#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};
#[test]
fn observe_frozen_first_prompts() {
    let suite: Value =
        serde_json::from_str(include_str!("../benchmarks/phase-aj-fresh-workflows.json")).unwrap();
    let mut rows = Vec::new();
    for c in suite["cases"].as_array().unwrap() {
        let source = c["prompt"].as_str().unwrap();
        let row = match prompt::emit::build(source) {
            Err(d) => json!({"id":c["id"],"compiled":false,"detail":d.message}),
            Ok(b) => match App::new(b.program) {
                Err(d) => json!({"id":c["id"],"compiled":true,"error":d.message}),
                Ok(app) => {
                    json!({"id":c["id"],"compiled":true,"interactive":b.interactive,"view":app.response()["view"],"verification":b.verification})
                }
            },
        };
        rows.push(row);
    }
    println!("FRESH_AJ_OBSERVATIONS={}", json!({"rows":rows}));
    assert_eq!(rows.len(), 40);
    for row in &rows {
        let id = row["id"].as_str().unwrap();
        if id >= "AJ33" {
            assert_eq!(row["compiled"], false, "{row}");
        }
        if id == "AJ01" {
            let view = &row["view"];
            assert_eq!(row["compiled"], true, "{row}");
            assert!(
                view["children"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|n| n["kind"] == "heading"
                        && n["level"] == 1
                        && n["text"] == "Bright Steps"),
                "{row}"
            );
            assert!(
                has_text(view, "Lessons after school.") || has_text(view, "Lessons after school"),
                "{row}"
            );
            assert_eq!(view["style"]["base"]["background-color"], "#0000ff");
            assert_eq!(view["style"]["base"]["color"], "#ffffff");
        }
        let expected = match id {
            "AJ05" => Some(("9549", None)),
            "AJ06" => Some(("3000", Some("rupees"))),
            "AJ07" => Some(("280", None)),
            "AJ08" => Some(("70", Some("Percent"))),
            _ => None,
        };
        if let Some((result, unit)) = expected {
            assert_eq!(row["compiled"], true, "{row}");
            assert!(has_text(&row["view"], result), "{row}");
            if let Some(unit) = unit {
                assert!(has_text(&row["view"], unit), "{row}");
            }
        }
    }
}
fn has_text(v: &Value, text: &str) -> bool {
    v["text"].as_str() == Some(text)
        || v["children"]
            .as_array()
            .is_some_and(|nodes| nodes.iter().any(|n| has_text(n, text)))
}
