use alpha_lang::{core, modules};
use serde_json::json;

#[test]
fn all_168_canonical_modules_and_200_origins_have_checked_implementations() {
    let result = modules::check().unwrap();
    assert_eq!(result["total"], 168);
    assert_eq!(result["ready"], 168);
    assert_eq!(result["planned"], 0);
    assert_eq!(
        result["permissioned_host_templates_checked_with_fixtures"],
        21
    );
}
#[test]
fn alias_config_and_composition_are_checked() {
    let a = modules::inspect("four-operation-calculator").unwrap();
    assert_eq!(a["id"], "MODULE.CALCULATOR");
    assert_eq!(
        modules::inspect("temperature-converter").unwrap()["id"],
        "MODULE.UNIT_CONVERTER"
    );
    assert!(modules::inspect("unknown-module").is_err());
    let src = modules::generate(
        "calculator",
        &json!({"a":8.5,"b":2.0,"operation":"multiply"}),
        Some("Configured calculator"),
        "dark",
        true,
    )
    .unwrap();
    assert!(src.contains("Configured calculator"));
    assert!(src.contains("MOD_CALCULATOR"));
    assert!(src.contains("#142B38"));
    core::compile(&src).unwrap();
    assert!(
        modules::generate("calculator", &json!({"unknown":"no"}), None, "light", true).is_err()
    );
    assert!(modules::generate(
        "calculator",
        &json!({"a":"not-number"}),
        None,
        "light",
        true
    )
    .is_err());
    let composition=modules::compose(&json!({"title":"Two modules","modules":[{"id":"calculator","config":{"a":8.0,"b":2.0,"operation":"multiply"}},{"id":"hero-section","config":{"title":"Welcome"}}]})).unwrap();
    assert!(composition.contains("MOD_CALCULATOR") && composition.contains("MOD_HERO_SECTION"));
    assert!(modules::compose(&json!({"modules":[{"id":"api-client"}]})).is_err());
    assert!(modules::generate("api-client", &json!({}), None, "light", true).is_err());
}
#[test]
fn ai_discovery_points_to_reusable_module() {
    let c = alpha_lang::ai::Catalog::new().unwrap();
    let info = c.inspect("MODULE.CALCULATOR").unwrap();
    assert!(info.contains("alpha module create calculator"));
    assert!(c
        .search("calculator", 8)
        .unwrap()
        .contains("MODULE.CALCULATOR"));
    assert!(c.browse("MODULE", 0, 20).unwrap().contains("MODULE.GROUP"));
}
#[test]
fn bundle_creation_is_non_overwriting() {
    let p = std::env::temp_dir().join(format!("alpha-module-bundle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    modules::create("login", &p, &json!({}), None, "light", false).unwrap();
    assert!(p.join("server.alpha").is_file() && p.join("client.api.json").is_file());
    let original = std::fs::read_to_string(p.join("server.alpha")).unwrap();
    assert!(modules::create("login", &p, &json!({}), None, "light", false).is_err());
    assert_eq!(
        std::fs::read_to_string(p.join("server.alpha")).unwrap(),
        original
    );
    std::fs::remove_dir_all(p).unwrap();
}

#[cfg(feature = "host")]
#[test]
fn actual_permissioned_module_formats_and_excel() {
    let p = std::env::temp_dir().join(format!("alpha-module-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir(&p).unwrap();
    std::fs::write(p.join("policy.json"),r#"{"formats":true,"files":[{"alias":"report","path":"report.xlsx","mode":"create"},{"alias":"read-note","path":"note.txt","mode":"read"}]}"#).unwrap();
    std::fs::write(p.join("note.txt"), "Real fixture note").unwrap();
    let mut host = alpha_lang::host_runtime::HostRuntime::load(&p.join("policy.json")).unwrap();
    let run = |id: &str, host: &mut alpha_lang::host_runtime::HostRuntime| {
        let source = modules::generate(id, &json!({}), None, "light", false).unwrap();
        core::execute_with_host(
            &core::compile(&source).unwrap(),
            &[],
            core::Limits::default(),
            host,
        )
        .unwrap()
        .output
    };
    assert!(run("csv-import", &mut host).contains("A"));
    assert!(run("csv-export", &mut host).contains("sku,qty"));
    assert!(run("file-manager", &mut host).contains("Real fixture note"));
    run("excel-report", &mut host);
    assert!(std::fs::read(p.join("report.xlsx"))
        .unwrap()
        .starts_with(b"PK"));
    let excel = modules::generate("excel-report", &json!({}), None, "light", false).unwrap();
    assert!(core::execute_with_host(
        &core::compile(&excel).unwrap(),
        &[],
        core::Limits::default(),
        &mut host
    )
    .is_err());
    std::fs::remove_dir_all(p).unwrap();
}

#[cfg(feature = "server")]
#[test]
fn generated_projects_run_real_tests_and_inventory_bundle_is_complete() {
    let root = std::env::temp_dir().join(format!("alpha-module-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    let scaffold = root.join("tests");
    modules::create("test-scaffold", &scaffold, &json!({}), None, "light", false).unwrap();
    let alpha = env!("CARGO_BIN_EXE_alpha");
    for command in ["lock", "test"] {
        let out = std::process::Command::new(alpha)
            .args(["project", command, "alpha.project"])
            .current_dir(&scaffold)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let inventory = root.join("inventory");
    modules::create(
        "mini-inventory",
        &inventory,
        &json!({}),
        None,
        "light",
        false,
    )
    .unwrap();
    for file in [
        "client.alpha",
        "server.alpha",
        "client.api.json",
        "server.json",
        "host.json",
        "seed.alpha",
    ] {
        assert!(inventory.join(file).is_file());
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn json_roundtrip_keeps_decimal_capable_module_fields() {
    let generated = modules::generate(
        "calculator",
        &json!({"a":12,"b":3,"operation":"divide"}),
        None,
        "light",
        true,
    )
    .unwrap();
    assert!(generated.contains("Set data[\"a\"] to number(field_a)"));
    assert!(generated.contains("Set data[\"b\"] to number(field_b)"));
    assert!(generated.contains("Assert dots_a is at most 1"));
    core::compile(&generated).unwrap();
}
