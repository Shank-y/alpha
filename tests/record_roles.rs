#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};
#[test]
fn observe_frozen_record_roles() {
    let suite: Value =
        serde_json::from_str(include_str!("../benchmarks/phase-am-record-roles.json")).unwrap();
    let mut rows = Vec::new();
    for case in suite["cases"].as_array().unwrap() {
        let source = case["prompt"].as_str().unwrap();
        let mut row = json!({"id":case["id"]});
        match prompt::emit::build(source) {
            Err(d) => {
                row["compiled"] = json!(false);
                row["diagnostic"] = json!(d.message);
            }
            Ok(b) => {
                row["compiled"] = json!(true);
                row["interactive"] = json!(b.interactive);
                match App::new(b.program) {
                    Err(d) => row["error"] = json!(d.message),
                    Ok(app) => {
                        row["initial_view"] = app.response()["view"].clone();
                        row["verification"] = b.verification;
                    }
                }
            }
        }
        rows.push(row);
    }
    assert_eq!(rows.len(), 24);
    println!("AM_FIRST_OBSERVATIONS={}", json!({"rows":rows}));
}
