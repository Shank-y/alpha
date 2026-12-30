use alpha_lang::{
    core::{self, value::Value, Limits},
    ide,
    package::{self, Package},
    session::Session,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "alpha-tools-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn package_reproducible_pinned_and_create_only() {
    let manifest = std::path::Path::new("examples/project/alpha.project");
    let a = Package::pack(manifest, "stock-example", "1.0.0").unwrap();
    let b = Package::pack(manifest, "stock-example", "1.0.0").unwrap();
    assert_eq!(a, b);
    let pin = package::sha256(&a);
    let p = Package::verify(&a, &pin).unwrap();
    let temp = Temp::new();
    let dest = temp.0.join("installed");
    p.install(&dest).unwrap();
    let proj = alpha_lang::project::Project::open(&dest.join("alpha.project")).unwrap();
    proj.check().unwrap();
    assert_eq!(
        core::execute(&proj.compile().unwrap(), &[], Limits::default())
            .unwrap()
            .output,
        "70\n"
    );
    assert!(p.install(&dest).is_err());
    let mut modified = a.clone();
    let last = modified.len() - 1;
    modified[last] ^= 1;
    assert!(Package::verify(&modified, &pin).is_err());
    assert!(Package::open(&modified).is_err());
    assert!(Package::open(&a[..a.len() - 1]).is_err());
}
#[test]
fn canonical_format_completion_definition_and_lint() {
    let source="Function double with n as Integer returns Integer\n  Return n times 2\nLet item is 3\nShow double(item)";
    let formatted = ide::format_source(source).unwrap();
    assert_eq!(
        core::model::Document::from_source(source)
            .unwrap()
            .compact(),
        core::model::Document::from_source(&formatted)
            .unwrap()
            .compact()
    );
    assert!(ide::complete(source, "dou").unwrap()["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["name"] == "DOUBLE"));
    assert_eq!(
        ide::definition(source, "double").unwrap()["definitions"][0]["line"],
        1
    );
    assert!(
        !ide::complete("Function broken", "HOST_DB").unwrap()["candidates"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        ide::lint(r#"Show host_read_text("never")"#).unwrap()["warnings"][0]["code"],
        "HOST_POLICY_REQUIRED"
    );
}
#[test]
fn isolated_session_and_repl() {
    let src = r#"Function SESSION_INIT returns Map
    Return {"count":0}
Function SESSION_UPDATE with state as Map,event as Map returns Map
    Assert event.amount is at least 0
    Set state.count to state.count plus event.amount
    Return state"#;
    let p = core::compile(src).unwrap();
    let mut a = Session::new(
        p.clone(),
        "SESSION_INIT",
        "SESSION_UPDATE",
        Limits::default(),
    )
    .unwrap();
    let b = Session::new(p, "SESSION_INIT", "SESSION_UPDATE", Limits::default()).unwrap();
    let event = |n| Value::map([("amount".into(), Value::Integer(n))].into_iter().collect());
    a.dispatch(event(3)).unwrap();
    assert_ne!(a.state(), b.state());
    let before = a.state().clone();
    assert!(a.dispatch(event(-1)).is_err());
    assert_eq!(a.state(), &before);
    a.reset();
    assert_eq!(a.state(), b.state());
    let input = b"Let x is 2\nShow x plus 3\n:run\n:reset\nShow 7\n:run\n:quit\n";
    let mut output = Vec::new();
    alpha_lang::repl::run(&input[..], &mut output).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains("5\n") && text.contains("7\n"));
}
#[test]
fn fixed_benchmark_no_ai_calls() {
    let report = alpha_lang::benchmark::run(std::path::Path::new("benchmarks/tasks.json")).unwrap();
    assert_eq!(report["actual_paid_ai_calls"], 0);
    assert_eq!(report["tasks"][0]["source"]["correct"], true);
    assert!(report["tasks"][0]["ai_usage"].is_null());
}

#[test]
fn ai_plan_uses_exact_catalog_ids() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_alpha"))
        .args(["ai", "plan", "interactive stock inventory table"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let candidates = v["candidates"].as_array().unwrap();
    assert!(!candidates.is_empty() && candidates.len() <= 8);
    let catalog = alpha_lang::ai::Catalog::new().unwrap();
    for c in candidates {
        assert!(catalog.inspect(c["id"].as_str().unwrap()).is_ok());
    }
}
#[cfg(feature = "browser")]
#[test]
fn bounded_app_audit_reports_heading_warning() {
    let source = r#"Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return {"kind":"heading","text":"Example"}"#;
    let result = alpha_lang::app::audit::audit(core::compile(source).unwrap()).unwrap();
    assert_eq!(result["warnings"][0]["code"], "FIRST_HEADING_NOT_H1");
    assert_eq!(result["browser_host_access"], "denied");
}
