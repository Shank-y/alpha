#![cfg(feature = "playground")]
use alpha_lang::playground::Playground;
use serde_json::{json, Value};
fn call(p: &Playground, req: Value) -> Value {
    p.reply(req.to_string().as_bytes())
}

#[test]
fn hostless_compiler_model_run_and_diagnostics() {
    let p = Playground::default();
    let source = "Show integer(input()) times 2";
    let v = call(
        &p,
        json!({"action":"run","format":"core","source":source,"inputs":["21"]}),
    );
    assert_eq!(v["result"]["output"], "42\n");
    let model = call(
        &p,
        json!({"action":"convert","format":"core","source":source}),
    );
    assert_eq!(model["ok"], true);
    let v = call(
        &p,
        json!({"action":"run","format":"model","source":model["result"]["source"],"inputs":["8"]}),
    );
    assert_eq!(v["result"]["output"], "16\n");
    let v = call(
        &p,
        json!({"action":"validate","format":"core","source":"Show 1/0"}),
    );
    assert_eq!(v["result"]["executed"], false);
    let v = call(
        &p,
        json!({"action":"run","format":"core","source":"Show 1/0"}),
    );
    assert_eq!(v["ok"], false);
    let bad = call(
        &p,
        json!({"action":"validate","format":"core","source":"Show 1\nShow +"}),
    );
    assert_eq!(bad["diagnostic"]["line"], 2);
    let bad = call(
        &p,
        json!({"action":"run","format":"core","source":"While TRUE\n    Let x is 1"}),
    );
    assert_eq!(bad["ok"], false);
    assert!(bad["diagnostic"]["message"]
        .as_str()
        .unwrap()
        .contains("budget exhausted"));
    let denied = call(
        &p,
        json!({"action":"run","format":"core","source":"Show host_read_text(\"fictional\")"}),
    );
    assert_eq!(denied["ok"], false);
    assert!(denied["diagnostic"]["message"]
        .as_str()
        .unwrap()
        .contains("host call limit"));
    let oversized = call(
        &p,
        json!({"action":"validate","format":"core","source":" ".repeat(262145)}),
    );
    assert_eq!(oversized["ok"], false);
}
#[test]
fn genuine_module_generation_and_app_export_without_permissions() {
    let mut p = Playground::default();
    let modules = call(&p, json!({"action":"module_search","query":"calculator"}));
    assert!(modules["result"]["modules"]
        .to_string()
        .contains("MODULE.CALCULATOR"));
    let info = call(&p, json!({"action":"module_inspect","id":"calculator"}));
    assert_eq!(info["result"]["id"], "MODULE.CALCULATOR");
    let hello = call(
        &p,
        json!({"action":"module_generate","id":"hello-world","config":{"message":"Playground"},"app":false}),
    );
    let run = call(
        &p,
        json!({"action":"run","format":"core","source":hello["result"]["source"]}),
    );
    assert_eq!(run["result"]["output"], "Playground\n");
    let generated = call(
        &p,
        json!({"action":"module_generate","id":"calculator","title":"Playable","theme":"dark","app":true}),
    );
    assert_eq!(generated["ok"], true);
    assert!(
        call(
            &p,
            json!({"action":"app_export","format":"core","source":generated["result"]["source"]})
        )["ok"]
            == false
    );
    p.set_runtime(b"\0asm\x01\0\0\0".to_vec()).unwrap();
    let exported = call(
        &p,
        json!({"action":"app_export","format":"core","source":generated["result"]["source"]}),
    );
    assert_eq!(exported["ok"], true);
    assert_eq!(exported["result"]["host_access"], false);
    assert_eq!(exported["result"]["storage"], false);
    assert!(exported["result"]["html"]
        .as_str()
        .unwrap()
        .contains("alpha-wasm"));
    let bundle = call(
        &p,
        json!({"action":"module_generate","id":"login","app":true}),
    );
    assert_eq!(bundle["ok"], false);
    assert!(p.set_runtime(vec![0, 1, 2]).is_err());
    assert_eq!(
        call(&p, json!({"action":"info"}))["result"]["app_export_available"],
        false
    );
}

#[test]
fn natural_prompt_real_source_and_hostless_export() {
    let mut p = Playground::default();
    let prompt =
        "create A page\nheading\nalpha works\nthan space 4 cm\nthan alpha is good sub heading";
    let converted = call(
        &p,
        json!({"action":"convert","format":"prompt","source":prompt}),
    );
    assert_eq!(converted["ok"], true);
    let code = converted["result"]["source"].as_str().unwrap();
    assert!(code.contains("Alpha Works") && code.contains("151") && code.contains("Alpha is good"));
    assert_eq!(
        call(
            &p,
            json!({"action":"validate","format":"prompt","source":prompt})
        )["ok"],
        true
    );
    p.set_runtime(b"\0asm\x01\0\0\0".to_vec()).unwrap();
    let built = call(
        &p,
        json!({"action":"app_export","format":"prompt","source":prompt}),
    );
    assert_eq!(built["ok"], true);
    assert_eq!(built["result"]["generated_source"], code);
    assert_eq!(built["result"]["host_access"], false);
    assert_eq!(built["result"]["storage"], false);
    assert_eq!(built["result"]["local_downloads"], false);
    assert!(built["result"]["html"]
        .as_str()
        .unwrap()
        .contains("Alpha application"));
    let invalid = call(
        &p,
        json!({"action":"app_export","format":"prompt","source":"create page\nheading hi\nlaunch missiles"}),
    );
    assert_eq!(invalid["ok"], false);
    assert_eq!(invalid["diagnostic"]["line"], 3);
}

#[test]
fn verified_page_refinement_and_clarification_protocol() {
    let mut p = Playground::default();
    p.set_runtime(b"\0asm\x01\0\0\0".to_vec()).unwrap();
    let source = "create page; heading Hello; background navy";
    let built = call(
        &p,
        json!({"action":"app_export","format":"prompt","source":source}),
    );
    assert_eq!(built["result"]["verification"]["status"], "verified");
    assert_eq!(built["result"]["editable"], true);
    let clarify = call(
        &p,
        json!({"action":"app_refine","previous":source,"instruction":"make it red"}),
    );
    assert_eq!(clarify["result"]["status"], "clarify");
    assert!(clarify["result"].get("html").is_none());
    let edited = call(
        &p,
        json!({"action":"app_refine","previous":source,"instruction":clarify["result"]["choices"][0]["instruction"]}),
    );
    assert_eq!(edited["result"]["status"], "ready");
    assert_eq!(edited["result"]["verification"]["status"], "verified");
    assert!(edited["result"]["resolved_prompt"]
        .as_str()
        .unwrap()
        .contains("background #FF0000"));
    assert!(edited["result"]["resolved_prompt"]
        .as_str()
        .unwrap()
        .contains("Hello"));
    assert_eq!(edited["result"]["host_access"], false);
    let rejected = call(
        &p,
        json!({"action":"app_refine","previous":source,"instruction":"run arbitrary JavaScript"}),
    );
    assert_eq!(rejected["ok"], false);
}

#[test]
fn local_csv_download_capability_is_explicit() {
    let mut p = Playground::default();
    p.set_runtime(b"\0asm\x01\0\0\0".to_vec()).unwrap();
    let source = "Create a local expense tracker with category, amount, total, add/remove rows and an Export CSV button.";
    let built = call(
        &p,
        json!({"action":"app_export","format":"prompt","source":source}),
    );
    assert_eq!(built["ok"], true);
    assert_eq!(built["result"]["local_downloads"], true);
    assert_eq!(built["result"]["host_access"], false);
    assert_eq!(built["result"]["storage"], false);
    let ordinary = call(
        &p,
        json!({"action":"app_export","format":"prompt","source":"expense-records"}),
    );
    assert_eq!(ordinary["ok"], true);
    assert_eq!(ordinary["result"]["local_downloads"], false);
    let raw = call(
        &p,
        json!({"action":"app_export","format":"core","source":built["result"]["generated_source"]}),
    );
    assert_eq!(raw["ok"], true);
    assert_eq!(raw["result"]["local_downloads"], false);
}
