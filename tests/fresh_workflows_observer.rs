#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};
#[test]
fn observe_frozen_first_prompts() {
    let suite: Value = serde_json::from_str(include_str!("../benchmarks/phase-aj-fresh-workflows.json")).unwrap();
    let mut rows = Vec::new();
    for c in suite["cases"].as_array().unwrap() {
        let source = c["prompt"].as_str().unwrap();
        let row = match prompt::emit::build(source) {
            Err(d) => json!({"id":c["id"],"compiled":false,"detail":d.message}),
            Ok(b) => match App::new(b.program) {
                Err(d) => json!({"id":c["id"],"compiled":true,"error":d.message}),
                Ok(app) => json!({"id":c["id"],"compiled":true,"interactive":b.interactive,"view":app.response()["view"],"verification":b.verification}),
            }
        };
        rows.push(row);
    }
    println!("FRESH_AJ_OBSERVATIONS={}", json!({"baseline":"3edd86d0a543d6e843c1728d141030562fc07705","rows":rows}));
    assert_eq!(rows.len(),40);
}
