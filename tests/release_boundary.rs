use alpha_lang::core::{self, bytecode, model::Document, Limits};

#[test]
fn portable_truncation_and_mutation_are_safe() {
    let program = core::compile("Let items is [1, 2, 3]\nShow items[1]\n").unwrap();
    let bytes = bytecode::encode(&program).unwrap();
    for end in 0..bytes.len() {
        assert!(
            bytecode::decode(&bytes[..end]).is_err(),
            "accepted truncated file at {end}"
        );
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(bytecode::decode(&trailing).is_err());
    let limits = Limits {
        max_steps: 2_000,
        ..Limits::default()
    };
    for index in 0..bytes.len() {
        for replacement in [0, 0xff, bytes[index] ^ 0x80] {
            let mut candidate = bytes.clone();
            candidate[index] = replacement;
            if let Ok(decoded) = bytecode::decode(&candidate) {
                // Valid mutations can change behavior; termination or a diagnostic is required.
                let _ = core::execute(&decoded, &[], limits);
            }
        }
    }
}

#[test]
fn hostile_nesting_and_malformed_syntax_return_diagnostics() {
    let too_deep = format!("Show {}1{}", "(".repeat(96), ")".repeat(96));
    assert!(core::compile(&too_deep).is_err());
    let too_deep_model = format!("A1 2 \"x\" (1 p {}1{})", "(".repeat(150), ")".repeat(150));
    assert!(Document::from_compact(&too_deep_model).is_err());
    for source in [
        "Show \"unfinished",
        "Show [1, 2}",
        "Show 9223372036854775808",
        "If TRUE\nShow 1",
        "Show 1 +",
        "Let x is {\"a\": 1, \"a\": 2}\nShow x",
    ] {
        if let Ok(program) = core::compile(source) {
            assert!(
                core::execute(&program, &[], Limits::default()).is_err(),
                "{source}"
            );
        }
    }
    let loop_program = core::compile("While TRUE\n    Show 1").unwrap();
    let error = core::execute(
        &loop_program,
        &[],
        Limits {
            max_steps: 500,
            ..Limits::default()
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("budget exhausted"));
}

#[test]
fn legacy_web_and_module_configuration_have_input_bounds() {
    let source = "#".repeat(1_048_577);
    assert!(alpha_lang::parse(&source)
        .unwrap_err()
        .to_string()
        .contains("source exceeds"));
    let path = std::env::temp_dir().join(format!("alpha-beta-config-{}", std::process::id()));
    std::fs::write(&path, " ".repeat(65_537)).unwrap();
    let result = alpha_lang::modules::read_json(&path);
    std::fs::remove_file(&path).unwrap();
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("configuration byte limit"));
}

#[test]
fn large_nonnegative_indexes_are_missing_and_strict_paths_diagnose() {
    let source = include_str!("../examples/performance/portable-index.alpha");
    assert_eq!(
        core::run(source, &[], Limits::default()).unwrap().output,
        "NOTHING NOTHING\n"
    );
    for (source, expected) in [
        ("Show [1][4294967296]", "list index out of bounds"),
        (
            "Show \"a\"[9223372036854775807]",
            "text index out of bounds",
        ),
        ("Show GET([1],-1)", "index must be nonnegative"),
        (
            "Show SLICE([1],4294967297,4294967296)",
            "SLICE start is greater than end",
        ),
    ] {
        let err = core::run(source, &[], Limits::default()).unwrap_err();
        assert!(err.to_string().contains(expected), "{err}");
    }
}

#[cfg(feature = "browser")]
#[test]
fn app_policies_reject_oversized_input() {
    let path = std::env::temp_dir().join(format!("alpha-beta-policy-{}", std::process::id()));
    std::fs::write(&path, " ".repeat(65_537)).unwrap();
    let api = alpha_lang::app::api::ApiPolicy::load(&path).unwrap_err();
    let platform = alpha_lang::app::platform::PlatformPolicy::load(&path).unwrap_err();
    std::fs::remove_file(&path).unwrap();
    assert!(api.to_string().contains("65536 byte input limit"));
    assert!(platform.to_string().contains("65536 byte input limit"));
}

#[test]
fn regex_capture_amplification_is_rejected_before_building_results() {
    let pattern = format!("{}a+{}", "(".repeat(30), ")".repeat(30));
    let source = format!("Show regex_find(\"{pattern}\",\"{}\")", "a".repeat(50_000));
    let err = core::run(&source, &[], Limits::default()).unwrap_err();
    assert!(
        err.to_string().contains("regex capture byte limit"),
        "{err}"
    );
}
