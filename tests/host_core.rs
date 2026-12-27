use alpha_lang::core::{self, host::Host, ir::Builtin, model::Document, value::Value, Limits};

#[test]
fn default_execution_denies_host_operations_in_every_representation() {
    let source = "Show host_read_text(\"stock\")";
    let model = Document::from_source(source).unwrap();
    assert!(model.compact().contains("($ 36 \"stock\")"));
    let p = Document::from_compact(&model.compact())
        .unwrap()
        .compile()
        .unwrap();
    let p = core::bytecode::decode(&core::bytecode::encode(&p).unwrap()).unwrap();
    assert!(core::execute(&p, &[], Limits::default())
        .unwrap_err()
        .message
        .contains("denied"));
    assert!(core::run(source, &[], Limits::default())
        .unwrap_err()
        .message
        .contains("denied"));
    assert!(core::compile("Show host_read_text(1)")
        .unwrap_err()
        .message
        .contains("TEXT"));
    assert!(core::compile("Show host_db_query(\"x\", 1)")
        .unwrap_err()
        .message
        .contains("LIST"));
}

struct FictionalHost {
    calls: usize,
    wrong: bool,
}
impl Host for FictionalHost {
    fn call(&mut self, op: Builtin, args: &[Value]) -> Result<Value, String> {
        self.calls += 1;
        assert_eq!(op, Builtin::FileRead);
        assert_eq!(args[0], Value::text("stock"));
        Ok(if self.wrong {
            Value::Integer(5)
        } else {
            Value::text("rice")
        })
    }
}
#[test]
fn custom_host_can_be_embedded_but_vm_enforces_signature_and_budget() {
    let p = core::compile("Show host_read_text(\"stock\")").unwrap();
    let mut host = FictionalHost {
        calls: 0,
        wrong: false,
    };
    assert_eq!(
        core::execute_with_host(&p, &[], Limits::default(), &mut host)
            .unwrap()
            .output,
        "rice\n"
    );
    assert_eq!(host.calls, 1);
    let budget = Limits {
        max_host_calls: 0,
        ..Limits::default()
    };
    assert!(core::execute_with_host(&p, &[], budget, &mut host)
        .unwrap_err()
        .message
        .contains("host call limit"));
    assert_eq!(host.calls, 1);
    host.wrong = true;
    assert!(
        core::execute_with_host(&p, &[], Limits::default(), &mut host)
            .unwrap_err()
            .message
            .contains("result type")
    );
}

#[test]
fn every_registered_host_operation_is_denied_without_a_grant() {
    use alpha_lang::core::{ir::CATALOG, value::Type};
    let mut checked = 0;
    for (op, name, _) in CATALOG {
        let Some(signature) = op.host_signature() else {
            continue;
        };
        let args = signature
            .parameters
            .iter()
            .map(|ty| match ty {
                Type::Text => r#""fictional""#,
                Type::Integer | Type::Number => "1",
                Type::List => "[]",
                Type::Map => "{}",
                Type::Boolean => "FALSE",
                Type::Any | Type::Nothing => "NOTHING",
            })
            .collect::<Vec<_>>()
            .join(",");
        let source = format!("Show {name}({args})");
        let model = Document::from_source(&source).unwrap();
        let compact = Document::from_compact(&model.compact())
            .unwrap()
            .compile()
            .unwrap();
        let portable = core::bytecode::decode(&core::bytecode::encode(&compact).unwrap()).unwrap();
        for program in [core::compile(&source).unwrap(), compact, portable] {
            let result = core::execute(&program, &[], Limits::default()).unwrap_err();
            assert!(
                result.message.contains("host capability denied"),
                "{source}: {result}"
            );
            assert!(
                result.message.contains(signature.permission),
                "{source}: {result}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 25);
}
