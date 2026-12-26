use alpha_lang::{
    core::{
        self,
        host::{DeniedHost, ExtensionHost},
        model::Document,
        value::{Type, Value},
        Limits,
    },
    project::Project,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};
fn same(source: &str) -> String {
    let program = core::compile(source).unwrap();
    let original = core::execute(&program, &[], Limits::default()).unwrap();
    let doc = Document::from_source(source).unwrap();
    let restored = Document::from_compact(&doc.compact()).unwrap();
    assert_eq!(doc.compact(), restored.compact());
    assert_eq!(
        doc.compact(),
        Document::from_source(&doc.english()).unwrap().compact()
    );
    let from_model = core::execute(&restored.compile().unwrap(), &[], Limits::default()).unwrap();
    let decoded = core::bytecode::decode(&core::bytecode::encode(&program).unwrap()).unwrap();
    let from_binary = core::execute(&decoded, &[], Limits::default()).unwrap();
    assert_eq!(original.output, from_model.output);
    assert_eq!(original.output, from_binary.output);
    assert_eq!(original.return_value, from_model.return_value);
    assert_eq!(original.return_value, from_binary.return_value);
    original.output
}
#[test]
fn structured_contracts_accept_only_valid_values() {
    let src = r#"
Let schema is {"record":{"sku":"TEXT","qty":"INTEGER","notes":{"union":["TEXT","NOTHING"]},"status":{"enum":["active","closed"]}},"optional":["notes"]}
Let stock is [{"sku":"rice","qty":2,"status":"active"}]
Let checked is require_schema(stock, {"list":schema})
Show checked[0].qty
Show check_schema({"sku":"rice","qty":"2","status":"active"},schema).ok
Show check_schema({"sku":"rice","qty":2,"status":"active","extra":true},schema).ok
Show check_schema({"a":false,"b":true},{"map":"BOOLEAN"}).ok
Show check_schema({"sku":"rice","qty":2,"status":"pending"},schema).ok
Show check_schema({"sku":"rice","qty":2,"status":"closed","notes":nothing},schema).ok
Show result_ok(nothing).ok, result_error("bad").ok
"#;
    assert_eq!(
        same(src),
        "2\nFALSE\nFALSE\nTRUE\nFALSE\nTRUE\nTRUE FALSE\n"
    );
    for source in [
        "Show require_schema(42, \"TEXT\")",
        "Show check_schema([], {\"list\":\"IMAGINARY\"})",
        "Show check_schema({}, {\"record\":{},\"optional\":[\"not_declared\"]})",
    ] {
        assert!(core::run(source, &[], Limits::default()).is_err());
    }
}
#[test]
fn callbacks_defaults_named_arguments_and_explicit_recovery() {
    let src = r#"
Function multiply_values with amount as Integer, factor as Integer default 3 returns Integer
    Return amount times factor
Function inner_test
    Fail "broken"
Function outer_test
    Return inner_test()
Let f is function_ref("multiply_values")
Show multiply_values(5), multiply_values(5,2)
Show invoke(f, [4, 2])
Show invoke_named(f, {"factor":4,"amount":3})
Let failure is try_invoke("outer_test", [])
Show failure.ok, failure.error
Show try_invoke(f, [3,5]).value
"#;
    assert_eq!(same(src), "15 10\n8\n12\nFALSE broken\n15\n");
    assert!(core::compile("Function f with a default 1,b\n    Return a\nShow f()").is_err());
    assert!(
        core::compile("Function f with a as Integer default \"bad\"\n    Return a\nShow f()")
            .is_err()
    );
    assert!(core::run(
        "Show invoke(\"HOST_READ_TEXT\", [\"secret\"])",
        &[],
        Limits::default()
    )
    .is_err());
    assert!(core::run(
        "Function f\n    Return 1 / 0\nShow try_invoke(\"f\", [])",
        &[],
        Limits::default()
    )
    .is_err());
    assert!(core::run(
        "Function f\n    Repeat 999999 times\n        Show 1\nShow try_invoke(\"f\", [])",
        &[],
        Limits {
            max_steps: 100,
            ..Limits::default()
        }
    )
    .is_err());
    assert!(core::run(
        "Function f with x\n    Return x\nShow invoke_named(\"f\", {\"x\":1,\"X\":2})",
        &[],
        Limits::default()
    )
    .is_err());
}
static ID: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "alpha-phase1-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn write(&self, name: &str, content: &str) {
        fs::write(self.0.join(name), content).unwrap();
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn locked_project_links_tests_and_three_formats() {
    let t = Temp::new();
    t.write(
        "alpha.proj",
        "ALPHA_PROJECT 1\nentry main.alpha\nmodule local/math calc.alpha\ntest test.alpha\n",
    );
    t.write("calc.alpha","Import \"std/math\"\nFunction math_twice with x as Integer\n    Return math_clamp(x times 2, 0, 100)\n");
    t.write("main.alpha", "Import \"local/math\"\nShow math_twice(5)\n");
    t.write(
        "test.alpha",
        "Import \"local/math\"\nAssert math_twice(7) is 14\n",
    );
    let p = Project::open(&t.0.join("alpha.proj")).unwrap();
    assert!(p.compile().is_err());
    p.create_lock().unwrap();
    p.check().unwrap();
    assert!(p.create_lock().is_err());
    assert_eq!(p.test().unwrap().len(), 1);
    let comp = p.compile().unwrap();
    let doc = p.document().unwrap();
    assert_eq!(
        core::execute(&comp, &[], Limits::default()).unwrap().output,
        "10\n"
    );
    assert_eq!(
        core::execute(
            &Document::from_compact(&doc.compact())
                .unwrap()
                .compile()
                .unwrap(),
            &[],
            Limits::default()
        )
        .unwrap()
        .output,
        "10\n"
    );
    assert_eq!(
        core::execute(
            &core::bytecode::decode(&core::bytecode::encode(&comp).unwrap()).unwrap(),
            &[],
            Limits::default()
        )
        .unwrap()
        .output,
        "10\n"
    );
    t.write("calc.alpha", "Function math_twice with x\n    Return x\n");
    assert!(Project::open(&t.0.join("alpha.proj"))
        .unwrap()
        .compile()
        .is_err());
}
#[test]
fn project_rejects_cycles_traversal_and_module_side_effects() {
    let t = Temp::new();
    t.write("p", "ALPHA_PROJECT 1\nentry ../outside.alpha\n");
    assert!(Project::open(&t.0.join("p")).is_err());
    t.write(
        "p",
        "ALPHA_PROJECT 1\nentry main.alpha\nmodule local/a a.alpha\n",
    );
    t.write("main.alpha", "Import \"local/a\"\nShow a_f()\n");
    t.write(
        "a.alpha",
        "Import \"local/a\"\nFunction a_f\n    Return 1\n",
    );
    assert!(Project::open(&t.0.join("p"))
        .unwrap()
        .create_lock()
        .is_err());
    t.write("a.alpha", "Function a_f\n    Return 1\nShow 1");
    assert!(Project::open(&t.0.join("p"))
        .unwrap()
        .create_lock()
        .is_err());
}
#[test]
fn extension_grants_are_exact_and_typed() {
    let source = "Show host_extension_call(\"sample.double@1\", [5])";
    let program = core::compile(source).unwrap();
    assert!(core::execute(&program, &[], Limits::default()).is_err());
    let mut denied = DeniedHost;
    let mut host = ExtensionHost::new(&mut denied);
    host.register(
        "sample.double@1",
        vec![Type::Integer],
        Type::Integer,
        |args| {
            if let [Value::Integer(n)] = args {
                Ok(Value::Integer(n * 2))
            } else {
                Err("wrong type".into())
            }
        },
    )
    .unwrap();
    assert_eq!(
        core::execute_with_host(&program, &[], Limits::default(), &mut host)
            .unwrap()
            .output,
        "10\n"
    );
    for s in [
        "Show host_extension_call(\"sample.double@2\", [5])",
        "Show host_extension_call(\"sample.double@1\", [\"5\"])",
        "Show host_extension_call(\"sample.double@1\", [])",
    ] {
        assert!(core::execute_with_host(
            &core::compile(s).unwrap(),
            &[],
            Limits::default(),
            &mut host
        )
        .is_err());
    }
    assert!(host
        .register("sample.double@1", vec![], Type::Any, |_| Ok(Value::Nothing))
        .is_err());
    host.register("sample.invalid@1", vec![], Type::Text, |_| {
        Ok(Value::Integer(1))
    })
    .unwrap();
    assert!(core::execute_with_host(
        &core::compile("Show host_extension_call(\"sample.invalid@1\", [])").unwrap(),
        &[],
        Limits::default(),
        &mut host
    )
    .is_err());
}
#[test]
fn project_private_helpers_are_lexically_hidden() {
    let t = Temp::new();
    t.write(
        "p",
        "ALPHA_PROJECT 1\nentry main.alpha\nmodule local/demo demo.alpha\n",
    );
    t.write("main.alpha", "Import \"local/demo\"\nShow demo_public(4)\n");
    t.write("demo.alpha","Function PRIVATE_twice with x\n    Return x times 2\nFunction demo_public with x\n    Return PRIVATE_twice(x)\n");
    let p = Project::open(&t.0.join("p")).unwrap();
    p.create_lock().unwrap();
    assert_eq!(
        core::execute(&p.compile().unwrap(), &[], Limits::default())
            .unwrap()
            .output,
        "8\n"
    );
    assert_eq!(
        core::execute(
            &p.document().unwrap().compile().unwrap(),
            &[],
            Limits::default()
        )
        .unwrap()
        .output,
        "8\n"
    );
    t.write(
        "main.alpha",
        "Import \"local/demo\"\nShow ALPHA_PRIVATE_DEMO_PRIVATE_TWICE(4)",
    );
    fs::remove_file(t.0.join("p.lock")).unwrap();
    assert!(Project::open(&t.0.join("p"))
        .unwrap()
        .create_lock()
        .is_err());
}
#[test]
fn schemas_infer_broad_types_and_malformed_types_fail() {
    assert!(core::compile("Let x as Integer is require_schema(\"hi\",\"TEXT\")").is_err());
    assert!(core::compile("Let x as Map is require_schema([1],{\"list\":\"INTEGER\"})").is_err());
    assert_eq!(same("Function generic_check with thing, schema\n    Return require_schema(thing, schema)\nShow generic_check([1,2], {\"list\":\"INTEGER\"})"),"[1, 2]\n");
}
