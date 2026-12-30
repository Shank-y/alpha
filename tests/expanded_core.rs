use alpha_lang::core::{
    self, bytecode,
    ir::Builtin,
    model::{Document, CATALOG},
    value::Value,
    Limits,
};

fn run(s: &str) -> core::Execution {
    core::run(s, &[], Limits::default()).unwrap_or_else(|d| panic!("{d}\n{s}"))
}
fn err(s: &str, needle: &str) {
    let e = core::run(s, &[], Limits::default()).unwrap_err();
    assert!(e.message.contains(needle), "{e}: wanted {needle}");
}
fn roundtrip(s: &str) -> core::Execution {
    let normal = run(s);
    let doc = Document::from_source(s).unwrap();
    let compact = Document::from_compact(&doc.compact()).unwrap();
    let english = Document::from_source(&compact.english()).unwrap();
    assert_eq!(doc.compact(), compact.compact());
    assert_eq!(doc.compact(), english.compact());
    let encoded = bytecode::encode(&compact.compile().unwrap()).unwrap();
    let decoded = bytecode::decode(&encoded).unwrap();
    let portable = core::execute(&decoded, &[], Limits::default()).unwrap();
    let human = core::execute(&english.compile().unwrap(), &[], Limits::default()).unwrap();
    assert_eq!(normal.output, portable.output);
    assert_eq!(normal.return_value, portable.return_value);
    assert_eq!(portable, human);
    normal
}
#[test]
fn inventory_ledger_end_to_end() {
    let result = roundtrip(include_str!("../examples/inventory.alpha"));
    assert_eq!(
        result.output,
        "potato 14\nrice 20\nvita 5\nTotal stock: 39\n"
    );
    assert!(matches!(result.return_value, Value::Map(_)));
}
#[test]
fn immutable_maps_nested_updates_and_value_equality() {
    let result = roundtrip(
        r#"Map order is {"items": [{"sku": "rice", "quantity": 2}], "status": "new"}
Let copy is order
Set order.items[0].quantity to 7
Set order["total"] to 35
Show order.items[0].quantity, copy.items[0].quantity
Show order.total, get(copy,"total") or default 0
Show order is copy, {"x": 1, "y": [2]} is {"y": [2.0], "x": 1.0}
Show length(order), keys(order), typeof(order)
Show "status" in order, "rice" in order.items[0].sku
"#,
    );
    assert_eq!(
        result.output,
        "7 2\n35 0\nFALSE TRUE\n3 [\"items\", \"status\", \"total\"] MAP\nTRUE TRUE\n"
    );
}
#[test]
fn maps_case_sensitive_dynamic_keys_and_strict_access() {
    assert_eq!(run("Let keyname is \"Key\"\nLet m is {keyname: 4, \"key\": 2}\nShow m[\"Key\"], m.key\nShow get(m, \"absent\")").output,"4 2\nNOTHING\n");
    err("Show {\"x\":1,\"x\":2}", "duplicate map key");
    err("Show {1:2}", "map key must be TEXT");
    err("Let m is {}\nShow m.missing", "map key not found");
    err("Let m is {}\nSet m.missing.field to 2", "map key not found");
    err(
        "Constant m is {\"x\":1}\nSet m.x to 2",
        "cannot assign to constant",
    );
    err("Let m is [1]\nSet m[1] to 2", "list index out of bounds");
    err("Let m is {}\nShow get(m, 1)", "expected TEXT");
    err(
        "Let m is \"abc\"\nSet m[0] to \"z\"",
        "indexed assignment expects LIST or MAP",
    );
}
#[test]
fn safe_defaults_are_lazy_and_keep_false_zero_empty() {
    assert_eq!(
        roundtrip(
            r#"Show get({}, "missing") or default 9
Show 0 or default 5, false or default true, "" or default "yes"
Show "good" ?? input()
Show nothing ?? nothing ?? 8
Show get([1], 2) ?? 10
Show get("世界", 1)
"#
        )
        .output,
        "9\n0 FALSE \ngood\n8\n10\n界\n"
    );
    err("Show get([], -1)", "nonnegative");
}
#[test]
fn choose_first_match_evaluates_condition_once_and_scopes() {
    let p = r#"Function classify with score returns text
    Choose score
        When 1
            Return "one"
        When 2
            Return "two"
        Otherwise
            Return "other"
Show classify(2), classify(3)
Choose 7
    When 7
        Show "first"
    When 7
        Fail "should not run"
If true show "inline"
Otherwise
    Fail "should not run"
"#;
    assert_eq!(roundtrip(p).output, "two other\nfirst\ninline\n");
    let r = core::run(
        "Choose input()\n    When \"a\"\n        Show \"A\"\n    When \"b\"\n        Show \"B\"",
        &["b".into()],
        Limits::default(),
    )
    .unwrap();
    assert_eq!(r.inputs_consumed, 1);
    assert_eq!(r.output, "B\n");
    err(
        "Choose 1\n    Otherwise\n        Show 1",
        "at least one WHEN",
    );
    err(
        "Choose 1\n    When 1\n        Let hidden is 3\nShow hidden",
        "unknown variable",
    );
}
#[test]
fn stepped_loops_map_keys_unicode_and_break_continue() {
    assert_eq!(
        roundtrip(
            r#"For n from 5 to 1 step -2
    If n is 3 continue
    Show n
For n from 1 to 9 step 3
    If n above 4 break
    Show n
For each c in "世界"
    Show c
For each k in {"z":1,"a":2}
    Show k
Show span(5,1,1), span(9223372036854775807,9223372036854775807,1)
"#
        )
        .output,
        "5\n1\n1\n4\n世\n界\na\nz\n[] [9223372036854775807]\n"
    );
    err(
        "For n from 1 to 5 step 0\n    Show n",
        "step cannot be zero",
    );
    err(
        "Show span(-9223372036854775808,9223372036854775807,1)",
        "size limit",
    );
}
#[test]
fn assertions_and_explicit_failure_diagnostics() {
    assert_eq!(
        roundtrip("Assert true, input()\nShow \"ok\"").output,
        "ok\n"
    );
    err("Assert false", "assertion failed");
    err("Assert false, \"invalid order\"", "invalid order");
    err("Assert 1", "expected BOOLEAN");
    err("Fail 42", "expected TEXT");
    let d = Document::from_compact("A1 9 \"Failure\" (8 z \"bad order\")").unwrap();
    let e = core::execute(&d.compile().unwrap(), &[], Limits::default()).unwrap_err();
    assert_eq!(e.line, 8);
    assert!(e.message.contains("bad order"));
}
#[test]
fn collection_text_and_numeric_operations() {
    assert_eq!(roundtrip(r#"Show remove([1,2,3],1), remove({"a":1,"b":2},"b")
Show merge({"a":1,"b":2},{"a":9}), values({"z":2,"a":1})
Show slice([1,2,3,4],1,3), slice("a世界b",1,3)
Show split("a,b,c",","), join(["one","two"],"-")
Show trim("   hi  "), replace("banana","na","!")
Show reverse("好你"), reverse([1,2,3])
Show sort([3,1,2.0]), sort(["z","a","b"])
Show find([2,4,6],4), find("a世界","界"), find([1],9)
Show floor(2.9), ceil(-2.9), round(-2.5)
Show power(2,10), power(4,-1), quotient(-7,2)
"#).output,"[1, 3] {\"a\": 1}\n{\"a\": 9, \"b\": 2} [1, 2]\n[2, 3] 世界\n[\"a\", \"b\", \"c\"] one-two\nhi ba!!\n你好 [3, 2, 1]\n[1, 2, 3] [\"a\", \"b\", \"z\"]\n1 2 NOTHING\n2 -2 -3\n1024 0.25 -3\n");
    for (s, msg) in [
        ("Show split(\"abc\",\"\")", "separator"),
        ("Show replace(\"abc\",\"\",\"a\")", "search text"),
        ("Show join([1],\",\")", "expected TEXT"),
        ("Show sort([1,\"x\"])", "list of numbers"),
        ("Show power(2,63)", "overflow"),
        ("Show quotient(-9223372036854775808,-1)", "overflow"),
        ("Show slice([1],0,2)", "out of bounds"),
    ] {
        err(s, msg)
    }
}
#[test]
fn model_handles_direct_maps_and_patch_ids() {
    let doc = Document::from_compact(
        r#"A1 8 "Stock"
(1 d STOCK:m (m "rice" 4))
(2 x STOCK ["rice"] 6)
(3 h (: STOCK "rice") [(6 [(4 p "yes")])] [(5 z "bad")])
(6 a (in "rice" STOCK))
(7 p (?? ($ 16 STOCK "other") 0))
"#,
    )
    .unwrap();
    let r = core::execute(&doc.compile().unwrap(), &[], Limits::default()).unwrap();
    assert_eq!(r.output, "yes\n0\n");
    let patched = doc
        .patch(&format!("P1 {} (= 4 p \"updated\")", doc.fingerprint()))
        .unwrap();
    assert_eq!(
        core::execute(&patched.compile().unwrap(), &[], Limits::default())
            .unwrap()
            .output,
        "updated\n0\n"
    );
    let back = Document::from_source(&patched.english()).unwrap();
    assert_eq!(back.compact(), patched.compact());
    assert!(Document::from_compact("A1 2 \"x\" (1 p (m \"bad\"))").is_err());
    assert!(Document::from_compact("A1 2 \"x\" (1 x X [] 2)").is_err());
}
#[test]
fn catalog_ids_and_resource_limits() {
    assert_eq!(CATALOG.len(), 85);
    assert_eq!(
        CATALOG
            .iter()
            .filter(|(b, _, _)| b.host_signature().is_none())
            .count(),
        60
    );
    for (i, (b, n, desc)) in CATALOG.iter().enumerate() {
        assert!(n
            .bytes()
            .chain(desc.bytes())
            .all(|b| (32..=126).contains(&b)));
        assert_eq!(b.id() as usize, i + 1);
        assert_eq!(Builtin::from_id(b.id()), Some(*b));
        assert_eq!(Builtin::named(n), Some(*b));
    }
    let limit = Limits {
        max_value_items: 5,
        max_text_bytes: 24,
        ..Limits::default()
    };
    for s in [
        "Show span(1,100,1)",
        "Show split(\"a,a,a,a,a,a\",\",\")",
        "Show replace(\"aaaa\",\"a\",\"1234567890\")",
    ] {
        assert!(core::run(s, &[], limit).is_err(), "limit bypass: {s}");
    }
}

#[test]
fn multiline_data_and_reserved_field_names() {
    assert_eq!(
        roundtrip(
            r#"Let data is {
    "return": true,
    "items": [
        1,
        2,
        3,
    ],
}
If data.return show data.items[1]
Show sum(
    data.items,
)
"#
        )
        .output,
        "2\n6\n"
    );
    err("Show [1,\n2}", "closing delimiter");
    err("Show {\"a\":\n2", "closing delimiter");
}
#[test]
fn static_annotations_reject_provable_mismatches_and_preserve_dynamic_bindings() {
    for (source, msg) in [
        ("MAP stock is [1,2]", "STOCK expects MAP"),
        ("INTEGER x is 1.0", "X expects INTEGER"),
        ("LET x as text is false", "X expects TEXT"),
        (
            "FUNCTION f with x as map\n    RETURN x\nSHOW f(1)",
            "parameter X",
        ),
        ("FUNCTION f returns map\n    RETURN [1]", "must return MAP"),
        (
            "FUNCTION f returns integer\n    RETURN",
            "must return INTEGER",
        ),
        ("Let x as list is []\nSet x to \"bad\"", "X expects LIST"),
    ] {
        let d = core::compile(source).unwrap_err();
        assert!(d.message.contains(msg), "{d}");
        assert!(d.message.contains("statically known") || source.ends_with("RETURN"));
    }
    assert_eq!(
        roundtrip("Let x is 1\nSet x to \"dynamic\"\nShow x").output,
        "dynamic\n"
    );
    assert_eq!(
        roundtrip("Number n is 2\nInteger x is n\nShow x").output,
        "2\n"
    );
    err("Number n is 2.5\nInteger x is n", "X expects INTEGER");
}
