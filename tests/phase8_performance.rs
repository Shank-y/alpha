use alpha_lang::{
    core::{self, value::Value, Limits},
    performance,
};
#[test]
fn profile_and_parallel_keep_exact_semantics() {
    let program = core::compile(include_str!("../examples/performance/exact.alpha")).unwrap();
    let normal = core::execute(&program, &[], Limits::default()).unwrap();
    let (profiled, p) = core::execute_profiled(&program, &[], Limits::default()).unwrap();
    assert_eq!(normal, profiled);
    assert_eq!(normal.output, "1000 9007199254740993 144\n");
    assert!(p.instructions > 1000 && p.scalar_validations > 1000 && p.peak_call_depth == 2);
    assert_eq!(p.functions.values().sum::<u64>(), p.instructions);
    let jobs = performance::parallel_json(&program, "square", "[[2],[12],[3]]", 3).unwrap();
    assert_eq!(jobs[0]["return"], "4");
    assert_eq!(jobs[1]["return"], "144");
    assert_eq!(jobs[2]["return"], "9");
    assert!(performance::parallel_json(&program, "square", "[[1]]", 9).is_err());
    let host = core::compile(
        "Function denied with x as Integer returns Any\n    Return host_read_text(\"file\")",
    )
    .unwrap();
    assert!(performance::parallel(
        &host,
        "denied",
        vec![vec![Value::Integer(1)]],
        1,
        Limits::default()
    )
    .is_err());
}
#[test]
fn optimized_collection_updates_preserve_aliases_and_bounds() {
    let source = r#"Let original is {"nested":[1,2]}
Let copy is original
Set copy.nested[0] to 9
Assert original.nested[0] is 1
Assert copy.nested[0] is 9
Show 9007199254740993"#;
    let result = core::run(source, &[], Limits::default()).unwrap();
    assert_eq!(result.output, "9007199254740993\n");
    let p = core::compile(source).unwrap();
    assert_eq!(
        core::execute_profiled(&p, &[], Limits::default())
            .unwrap()
            .0,
        result
    );
    let limits = Limits {
        max_steps: result.steps - 1,
        ..Limits::default()
    };
    assert!(core::execute(&p, &[], limits).is_err());
    let limits = Limits {
        max_value_items: 0,
        ..Limits::default()
    };
    assert!(core::run("Show 1", &[], limits).is_err());
}
#[test]
fn embedded_sim_is_bounded_and_never_real_hardware() {
    let p = core::compile(include_str!("../examples/embedded/temperature.alpha")).unwrap();
    let result = performance::embedded_sim(&p, &[24, 34, 29]).unwrap();
    assert_eq!(result["simulated"], true);
    assert_eq!(
        result["indicator_states"],
        serde_json::json!([false, true, false])
    );
    assert!(performance::embedded_sim(&p, &[24]).is_err());
    let denied = core::compile("Show host_read_text(\"outside\")").unwrap();
    assert!(performance::embedded_sim(&denied, &[]).is_err());
    let oversized = core::compile("Show range(0,513)").unwrap();
    assert!(performance::embedded_sim(&oversized, &[]).is_err());
}
#[cfg(feature = "host")]
#[test]
fn exact_process_grants_and_pipeline() {
    use alpha_lang::{
        core::{host::Host, ir::Builtin},
        host_runtime::HostRuntime,
        package,
    };
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };
    let root = std::env::temp_dir().join(format!(
        "alpha-process-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("work")).unwrap();
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_alpha"))
        .canonicalize()
        .unwrap();
    let checksum = package::sha256(&fs::read(&exe).unwrap());
    let policy = serde_json::json!({"processes":[{"alias":"runner","executable":exe,"sha256":checksum,"args":["run","-"],"workdir":"work","timeout_ms":5000}]});
    let policy_path = root.join("policy.json");
    fs::write(&policy_path, policy.to_string()).unwrap();
    let mut host = HostRuntime::load(&policy_path).unwrap();
    let result = host
        .call(
            Builtin::ProcessRun,
            &[Value::text("runner"), Value::text("Show 7")],
        )
        .unwrap();
    let Value::Map(result) = result else {
        panic!("expected map")
    };
    assert_eq!(result.get("stdout"), Some(&Value::text("7\n")));
    assert!(host
        .call(
            Builtin::ProcessRun,
            &[Value::text("unknown"), Value::text("Show 7")]
        )
        .is_err());
    let r = host
        .call(
            Builtin::ProcessPipeline,
            &[
                Value::list(vec![Value::text("runner"), Value::text("runner")]),
                Value::text(r#"Show "Show 42""#),
            ],
        )
        .unwrap();
    let Value::List(r) = r else {
        panic!("expected list")
    };
    assert_eq!(r.len(), 2);
    let Value::Map(last) = &r[1] else {
        panic!("expected map")
    };
    assert_eq!(last.get("stdout"), Some(&Value::text("42\n")));
    assert!(host
        .call(
            Builtin::ProcessPipeline,
            &[
                Value::list(vec![Value::text("runner"), Value::text("bad")]),
                Value::text("Show 7")
            ]
        )
        .is_err());
    let mut invalid = policy;
    invalid["processes"][0]["sha256"] = serde_json::json!("0".repeat(64));
    fs::write(&policy_path, invalid.to_string()).unwrap();
    assert!(HostRuntime::load(&policy_path).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_abi_exact_and_denied() {
    use alpha_lang::core_abi::*;
    let p = core::compile("Show 9007199254740993").unwrap();
    let b = core::bytecode::encode(&p).unwrap();
    alpha_core_reset();
    assert_eq!(alpha_core_abi_version(), 1);
    for byte in (b.len() as u32)
        .to_le_bytes()
        .iter()
        .chain(b.iter())
        .chain(b"[]".iter())
    {
        assert_eq!(alpha_core_push(*byte as u32), 1);
    }
    assert_eq!(alpha_core_execute(), 1);
    let out = (0..alpha_core_output_len())
        .map(|i| alpha_core_output_byte(i) as u8)
        .collect::<Vec<_>>();
    let obj: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(obj["output"], "9007199254740993\n");
    alpha_core_reset();
    assert_eq!(alpha_core_push(256), 0);
    assert_eq!(alpha_core_execute(), 0);
    let p = core::compile(r#"Show host_read_text("secret")"#).unwrap();
    let b = core::bytecode::encode(&p).unwrap();
    for byte in (b.len() as u32)
        .to_le_bytes()
        .iter()
        .chain(b.iter())
        .chain(b"[]".iter())
    {
        assert_eq!(alpha_core_push(*byte as u32), 1);
    }
    assert_eq!(alpha_core_execute(), 0);
}
