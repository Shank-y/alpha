use alpha_lang::{
    ai::Catalog,
    core::{self, model::Document, Limits},
};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "alpha-ai-{}-{}",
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
fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_alpha"))
        .args(args)
        .output()
        .unwrap()
}
fn out(args: &[&str]) -> String {
    let r = cli(args);
    assert!(
        r.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&r.stdout),
        String::from_utf8_lossy(&r.stderr)
    );
    String::from_utf8(r.stdout).unwrap()
}

#[test]
fn every_address_example_is_valid_and_existing_contracts_are_retained() {
    let c = Catalog::new().unwrap();
    let ids = c.addresses();
    let manifest = include_str!("fixtures/ai-addresses-v1.tsv");
    for line in manifest.lines() {
        let id = line.split('\t').next().unwrap();
        assert!(ids.contains(id), "removed stable address {id}");
        assert!(c.inspect(id).is_ok(), "uninspectable {id}");
    }
    assert!(manifest.lines().count() >= 113);
    for e in c.entries() {
        assert!(!e.description.is_empty() && !e.constraints.is_empty() && !e.example.is_empty());
        if e.dialect == "web" {
            assert!(alpha_lang::compile(&e.example).is_ok(), "{}", e.id);
            continue;
        }
        let doc = Document::from_source(&e.example).unwrap_or_else(|d| panic!("{}: {d}", e.id));
        let model = Document::from_compact(&doc.compact()).unwrap();
        assert_eq!(model.compact(), doc.compact());
        if e.kind == "builtin" || e.kind == "library" || (e.kind == "grammar" && e.name != "FAIL") {
            core::execute(&model.compile().unwrap(), &["7".into()], Limits::default())
                .unwrap_or_else(|d| panic!("{}: {d}", e.id));
        }
        if let Some(id) = e.builtin_id {
            let b = core::ir::Builtin::from_id(id).unwrap();
            assert_eq!(e.parameters.len(), b.arity());
            assert_eq!(core::ir::Builtin::named(&e.name), Some(b));
        }
        if e.kind == "host" {
            assert!(e.permission.is_some());
        }
        if e.kind == "library" {
            assert!(e.module.is_some());
        }
    }
}
#[test]
fn search_is_bounded_and_exact_addresses_are_retrievable() {
    let c = Catalog::new().unwrap();
    let root = c.browse("ALPHA", 0, 20).unwrap();
    assert!(root.contains("\"id\":\"HOST\""));
    let search = c.search("read file", 2).unwrap();
    assert!(search.contains("HOST.FILE.READ_TEXT"));
    assert!(!search.contains("HOST.DB.EXECUTE"));
    let exact = c.inspect("HOST.FILE.READ_TEXT").unwrap();
    assert!(exact.contains("\"builtin_id\":36"));
    assert!(exact.contains("file.read"));
    assert!(exact.contains("compact_example"));
    assert_eq!(exact, c.inspect("36").unwrap());
    assert!(c.inspect("HOST.FILE.MAGIC").is_err());
    assert!(c
        .search("definitely madeup qwerty", 8)
        .unwrap()
        .contains("\"matches\":0"));
    assert!(c.search("file", 21).is_err());
    assert!(c
        .browse("WEB.PAGE.LAYOUT", 0, 2)
        .unwrap()
        .contains("\"next_offset\":2"));
    assert!(c
        .browse("WEB.PAGE.LAYOUT", 4, 2)
        .unwrap()
        .contains("\"next_offset\":null"));
}
#[test]
fn structured_validation_and_safe_patch_workflow() {
    let t = Temp::new();
    let source = t.0.join("source.alpha");
    let model = t.0.join("model.alm");
    let patch = t.0.join("update.patch");
    let updated = t.0.join("updated.alm");
    let failure = t.0.join("failure.alm");
    fs::write(&source, "Show sum([2, 3])").unwrap();
    let s = source.to_str().unwrap();
    let m = model.to_str().unwrap();
    let p = patch.to_str().unwrap();
    let u = updated.to_str().unwrap();
    let f = failure.to_str().unwrap();
    let guide = out(&["ai", "guide"]);
    assert!(guide.contains("compact_example"));
    assert!(guide.len() < 1800);
    let result = out(&["ai", "validate", "core", s]);
    assert!(result.contains("\"ok\":true") && result.contains("\"executed\":false"));
    out(&["model", "import", s, m]);
    let old = fs::read_to_string(&model).unwrap();
    let doc = Document::from_compact(&old).unwrap();
    fs::write(
        &patch,
        format!("P1 {}\n(= 1 p ($ 3 [2 4]))", doc.fingerprint()),
    )
    .unwrap();
    let changed = out(&["ai", "patch", m, p, u]);
    assert!(changed.contains("previous_fingerprint"));
    assert_eq!(out(&["model", "run", u]), "6\n");
    assert_eq!(fs::read_to_string(&model).unwrap(), old);
    assert!(!cli(&["ai", "patch", m, p, u]).status.success());
    fs::write(&patch, "P1 ffff\n(= 1 p 0)").unwrap();
    let failed = cli(&["ai", "patch", m, p, f]);
    assert!(!failed.status.success());
    assert!(!failure.exists());
    assert!(String::from_utf8(failed.stdout)
        .unwrap()
        .contains("STALE_PATCH"));
    fs::write(&source, "Show made_up(1)").unwrap();
    let failed = cli(&["ai", "validate", "core", s]);
    assert!(!failed.status.success());
    assert!(String::from_utf8(failed.stdout)
        .unwrap()
        .contains("UNKNOWN_OPERATION"));
    fs::write(&source, "Show host_write_text(\"ungranted\",\"never\")").unwrap();
    assert!(out(&["ai", "validate", "core", s]).contains("\"executed\":false"));
    assert!(!cli(&["run", s]).status.success());
    fs::write(&source, "PAGE HOME\nHEADER RED TOP\nTEXT \"Hello\"").unwrap();
    assert!(out(&["ai", "validate", "web", s]).contains("\"pages\":1"));
}
#[cfg(feature = "host")]
#[test]
fn newcomer_discovery_builds_and_edits_from_retrieved_contracts() {
    // Deterministic stand-in for a new AI client: JSON guide -> query -> exact
    // contract -> source -> model -> patch -> run. No full-catalog context needed.
    use serde_json::Value;
    let command = |args: &[&str]| serde_json::from_str::<Value>(&out(args)).unwrap();
    let guide = command(&["ai", "guide"]);
    let guide_model = Document::from_compact(guide["compact_example"].as_str().unwrap()).unwrap();
    assert_eq!(
        core::execute(&guide_model.compile().unwrap(), &[], Limits::default())
            .unwrap()
            .output,
        "5\n"
    );
    let root = command(&["ai", "browse", guide["root"].as_str().unwrap()]);
    let children = root["children"].as_array().unwrap();
    for id in ["CORE", "LIBRARY", "HOST", "WEB", "RECIPE", "APP"] {
        assert!(
            children.iter().any(|node| node["id"] == id),
            "missing root branch {id}"
        );
    }
    let discovery = command(&["ai", "search", "group count", "--limit", "4"]);
    let candidates = discovery["results"].as_array().unwrap();
    assert!(candidates.len() <= 4);
    let found = candidates
        .iter()
        .find(|x| x["kind"] == "library" && x["summary"].as_str().unwrap().contains("grouped"))
        .unwrap();
    let contract = command(&["ai", "inspect", found["id"].as_str().unwrap()]);
    assert_eq!(contract["arity"], 2);
    assert_eq!(contract["returns"], "MAP");
    assert_eq!(contract["compact_operator"], "@");
    let source=format!("Import {:?}\nShow {}([{{\"sku\":\"rice\"}}, {{\"sku\":\"rice\"}}, {{\"sku\":\"potato\"}}], \"sku\").rice",contract["required_import"].as_str().unwrap(),contract["name"].as_str().unwrap());
    let t = Temp::new();
    let src = t.0.join("a.alpha");
    let model = t.0.join("a.alm");
    let patch = t.0.join("a.patch");
    let next = t.0.join("b.alm");
    fs::write(&src, &source).unwrap();
    let s = src.to_str().unwrap();
    let m = model.to_str().unwrap();
    let p = patch.to_str().unwrap();
    let n = next.to_str().unwrap();
    assert_eq!(command(&["ai", "validate", "core", s])["ok"], true);
    out(&["model", "import", s, m]);
    assert_eq!(out(&["model", "run", m]), "2\n");
    let validated = command(&["ai", "validate", "model", m]);
    let fingerprint = validated["validated"]["fingerprint"].as_str().unwrap();
    fs::write(
        &patch,
        format!(
            "P1 {fingerprint}\n(= 2 p (: (@ {} [(m \"sku\" \"rice\")]) \"rice\"))",
            contract["name"].as_str().unwrap()
        ),
    )
    .unwrap();
    let wrong = cli(&["ai", "patch", m, p, n]);
    assert!(!wrong.status.success() && !next.exists());
    let diagnostic: Value = serde_json::from_slice(&wrong.stdout).unwrap();
    assert_eq!(diagnostic["diagnostic"]["code"], "CONTRACT_ERROR");
    assert_eq!(diagnostic["diagnostic"]["instruction_id"], 2);
    fs::write(
        &patch,
        format!(
            "P1 {fingerprint}\n(= 2 p (: (@ {} [(m \"sku\" \"rice\")] \"sku\") \"rice\"))",
            contract["name"].as_str().unwrap()
        ),
    )
    .unwrap();
    assert_eq!(command(&["ai", "patch", m, p, n])["ok"], true);
    assert_eq!(out(&["model", "run", n]), "1\n");
    let read = command(&["ai", "search", "read file", "--limit", "4"]);
    let cap = read["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "host")
        .unwrap();
    let host = command(&["ai", "inspect", cap["id"].as_str().unwrap()]);
    assert_eq!(host["permission"], "file.read");
    assert_eq!(host["builtin_id"], 36);
    let web = command(&["ai", "browse", "WEB.PAGE.LAYOUT"]);
    let header = web["children"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "HEADER")
        .unwrap();
    let web_contract = command(&["ai", "inspect", header["id"].as_str().unwrap()]);
    assert_eq!(web_contract["dialect"], "web");
    assert!(web_contract["compact_example"].is_null());
    fs::write(&src, web_contract["example"].as_str().unwrap()).unwrap();
    assert_eq!(command(&["ai", "validate", "web", s])["ok"], true);
    // Every existing address has a fixed semantic identity; additions are allowed.
    for line in include_str!("fixtures/ai-addresses-v1.tsv").lines() {
        let f: Vec<_> = line.split('\t').collect();
        let d = command(&["ai", "inspect", f[0]]);
        let entry = if f[1] == "branch" { &d["node"] } else { &d };
        assert_eq!(entry["id"], f[0]);
        assert_eq!(entry["kind"], f[1]);
        assert_eq!(entry["parent"].as_str().unwrap_or("-"), f[2]);
        assert_eq!(entry["name"], f[3]);
        if f[4] != "-" {
            assert_eq!(entry["builtin_id"].as_u64().unwrap().to_string(), f[4]);
        }
        if f[5] != "-" {
            assert_eq!(entry["required_import"], f[5]);
        }
    }
}
