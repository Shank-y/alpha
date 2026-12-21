use alpha_lang::{
    core::{self, value::Value, Limits},
    semantics::{lookup_word, Keyword},
};
fn run(source: &str) -> core::Execution {
    core::run(source, &[], Limits::default()).unwrap()
}
fn error(source: &str, needle: &str) {
    let err = core::run(source, &[], Limits::default()).unwrap_err();
    assert!(
        err.message.contains(needle),
        "{source}\n{err} (expected {needle})"
    );
    assert!(err.line > 0);
}

#[test]
fn english_and_symbolic_spellings_lower_identically() {
    let a=core::compile("LET total AS NUMBER BE 4 PLUS 2 TIMES 3\nSHOW total\nSET total TO total DIVIDED BY 2\nDISPLAY total").unwrap();
    let b =
        core::compile("NUMBER total = 4+2*3\nPRINT total\nTOTAL = total/2\nPRINT total").unwrap();
    assert_eq!(a, b);
}
#[test]
fn arbitrary_unicode_and_literals_not_keywords() {
    let result=run("PROGRAM \"Name\"\nTEXT name = \"Welcome नमस्ते 世界\"\nPRINT name, \"# IF RED\"\nPRINT \"line\\nnext\"");
    assert_eq!(result.output, "Welcome नमस्ते 世界 # IF RED\nline\nnext\n");
}
#[test]
fn precedence_grouping_and_numeric_types() {
    let r=run("PRINT 2 + 3 * 4\nPRINT (2+3)*4\nPRINT -4 + 6\nPRINT 9 DIVIDED BY 2\nPRINT 14 MODULO 4\nPRINT -9223372036854775808\nRETURN 5");
    assert_eq!(r.output, "14\n20\n2\n4.5\n2\n-9223372036854775808\n");
    assert_eq!(r.return_value, Value::Integer(5));
}
#[test]
fn typed_variables_constants_and_mutation() {
    let r=run("CONSTANT fee AS NUMBER = 2\nINTEGER count BE 4\nADD 3 TO count\nSUBTRACT 1 FROM count\nLET total AS NUMBER = count TIMES 2.5 + fee\nSHOW total\nLET changing = 7\nSET changing TO \"yes\"\nPRINT changing");
    assert_eq!(r.output, "17\nyes\n");
    error(
        "INTEGER count = 2\nSET count TO \"bad\"",
        "COUNT expects INTEGER",
    );
    error("CONSTANT X = 1\nSET X TO 3", "cannot assign to constant");
    error("LET X = 1\nLET x = 2", "duplicate variable");
}
#[test]
fn boolean_comparisons_and_short_circuit() {
    let r=run("PRINT 5 IS ABOVE 3 AND 2 IS BELOW 3\nPRINT 4 IS AT LEAST 4\nPRINT 1 IS AT MOST 2\nPRINT 2 IS NOT EQUAL TO 3\nPRINT NOT 1 IS EQUAL TO 2\nPRINT FALSE AND (1/0 IS 1)\nPRINT TRUE OR (1/0 IS 1)\nPRINT 9007199254740993 IS 9007199254740992.0");
    assert_eq!(
        r.output,
        "TRUE\nTRUE\nTRUE\nTRUE\nTRUE\nFALSE\nTRUE\nFALSE\n"
    );
    error("IF 1\n    PRINT \"bad\"", "expected BOOLEAN");
    error("PRINT TRUE AND 42", "expected BOOLEAN");
}
#[test]
fn condition_chains() {
    let r=run("LET score = 65\nIF score IS ABOVE 90 THEN\n    SHOW \"A\"\nELSE IF score IS GREATER THAN 60\n    SHOW \"B\"\nOTHERWISE\n    SHOW \"C\"");
    assert_eq!(r.output, "B\n");
}
#[test]
fn repeat_while_break_and_continue() {
    let r=run("INTEGER n = 0\nREPEAT 7 TIMES\n    ADD 1 TO n\n    IF n IS 2\n        CONTINUE\n    IF n IS 5\n        BREAK\n    SHOW n\nWHILE n IS BELOW 7\n    ADD 1 TO n\nPRINT n");
    assert_eq!(r.output, "1\n3\n4\n7\n");
    assert_eq!(run("REPEAT 0 TIMES\n    PRINT \"never\"").output, "");
    error("REPEAT -1 TIMES\n    PRINT \"no\"", "nonnegative INTEGER");
    error("BREAK", "inside a loop");
    error("CONTINUE", "inside a loop");
}
#[test]
fn foreach_lists_and_indexing() {
    let r=run("LIST xs = [1, 2, 3, 4]\nINTEGER total = 0\nFOR EACH item IN xs\n    IF item IS 2\n        CONTINUE\n    ADD item TO total\n    IF item IS 3\n        BREAK\nPRINT total, xs[3], \"नमस्ते\"[0]\nSET xs TO APPEND(xs, 9)\nPRINT xs");
    assert_eq!(r.output, "4 4 न\n[1, 2, 3, 4, 9]\n");
    error("PRINT [1, 2][2]", "index out of bounds");
    error("FOR EACH X IN 3\n    PRINT X", "expects LIST");
}
#[test]
fn scope_and_shadowing() {
    let r=run("INTEGER X = 3\nIF TRUE\n    INTEGER X = X + 2\n    PRINT X\n    SET X TO 8\nPRINT X\nREPEAT 2 TIMES\n    LET fresh = 0\n    ADD 1 TO fresh\n    PRINT fresh");
    assert_eq!(r.output, "5\n3\n1\n1\n");
    error(
        "IF TRUE\n    LET HIDDEN = 3\nPRINT HIDDEN",
        "unknown variable HIDDEN",
    );
    error(
        "LET X = 1\nFUNCTION F()\n    RETURN X\nPRINT F()",
        "unknown variable X",
    );
}
#[test]
fn functions_recursion_forward_calls_and_return() {
    let r=run("PRINT CALL factorial WITH 6\nPRINT fib(10)\nFUNCTION factorial WITH n AS INTEGER RETURNS INTEGER\n    IF n IS BELOW 2\n        RETURN 1\n    RETURN n TIMES factorial(n-1)\nFUNCTION fib(n AS INTEGER) RETURNS INTEGER\n    IF n IS BELOW 2\n        RETURN n\n    RETURN fib(n-1)+fib(n-2)");
    assert_eq!(r.output, "720\n55\n");
    error(
        "FUNCTION f(x AS INTEGER) RETURNS INTEGER\n    RETURN x\nPRINT f(\"bad\")",
        "parameter X",
    );
    error(
        "FUNCTION f() RETURNS INTEGER\n    RETURN \"bad\"\nPRINT f()",
        "must return INTEGER",
    );
    error(
        "FUNCTION f() RETURNS INTEGER\n    PRINT 1",
        "must RETURN on all paths",
    );
    error("FUNCTION f(x,x)\n    RETURN x", "duplicate variable");
    error(
        "FUNCTION f()\n    RETURN 1\nFUNCTION F()\n    RETURN 2",
        "duplicate or reserved function",
    );
    error("PRINT F(1)", "unknown function");
    error(
        "FUNCTION f(x)\n    RETURN x\nPRINT f()",
        "expects 1 argument",
    );
}
#[test]
fn mutual_recursion_and_typed_return() {
    let r=run("FUNCTION even(n AS INTEGER) RETURNS BOOLEAN\n    IF n IS 0\n        RETURN TRUE\n    RETURN odd(n-1)\nFUNCTION odd(n AS INTEGER) RETURNS BOOLEAN\n    IF n IS 0\n        RETURN FALSE\n    RETURN even(n-1)\nPRINT even(14), odd(15)");
    assert_eq!(r.output, "TRUE TRUE\n");
}
#[test]
fn general_builtins_and_input() {
    let r=core::run("PRINT UPPERCASE(INPUT()), LOWERCASE(\"Hi\"), LENGTH(\"世界\"), SUM(RANGE(1,5))\nPRINT TEXT(42) + \"!\"\nRETURN INTEGER(INPUT())",&["nAmE".into(),"21".into()],Limits::default()).unwrap();
    assert_eq!(r.output, "NAME hi 2 10\n42!\n");
    assert_eq!(r.return_value, Value::Integer(21));
    assert_eq!(r.inputs_consumed, 2);
    error("PRINT INPUT()", "host-provided value");
    error("PRINT INTEGER(1.5)", "exact signed");
    error("PRINT SUM([1,\"x\"])", "numeric list items");
    error("PRINT NUMBER(\"NaN\")", "non-finite");
}
#[test]
fn numeric_errors_are_not_panics() {
    error("PRINT 1/0", "division by zero");
    error("PRINT 9223372036854775807 + 1", "integer overflow");
    error("PRINT -(-9223372036854775808)", "integer overflow");
    error("PRINT 9223372036854775808", "exceeds signed");
    error("PRINT ABS(-9223372036854775808)", "integer overflow");
    error("PRINT TRUE + 1", "numeric operands");
}
#[test]
fn lists_are_immutable_and_structural_equality() {
    let r=run("LET A = [1, [2, 3]]\nLET B = A\nSET B TO APPEND(B, 4)\nPRINT A, B\nPRINT [1,2.0] IS [1.0,2]\nPRINT [1]+[2]");
    assert_eq!(r.output, "[1, [2, 3]] [1, [2, 3], 4]\nTRUE\n[1, 2]\n");
}
#[test]
fn context_errors_and_indentation() {
    for (s, m) in [
        ("LET X =", "expected an expression"),
        ("IF TRUE\nPRINT 1", "expected indented block"),
        ("LET X = 1\n    PRINT X", "unexpected indentation"),
        ("IF TRUE\n\tPRINT 1", "spaces"),
        ("OTHERWISE\n    PRINT 1", "preceding IF"),
        ("PRINT \"oops", "unterminated"),
        ("PRINT 1.2.3", "invalid numeric literal"),
        ("PRINT 1 2", "unexpected token"),
        ("FLY TO MARS", "unknown or misplaced instruction"),
        ("PRINT [1,2", "closing delimiter"),
        (
            "IF TRUE\n    FUNCTION F()\n        RETURN 1",
            "top-level only",
        ),
        ("PROGRAM \"one\"\nPROGRAM \"two\"", "must appear once"),
    ] {
        error(s, m);
    }
}
#[test]
fn bounded_runtime() {
    let l = Limits {
        max_steps: 100,
        ..Limits::default()
    };
    let e = core::run("WHILE TRUE\n    LET X = 1", &[], l).unwrap_err();
    assert!(e.message.contains("budget exhausted"));
    let l = Limits {
        max_call_depth: 8,
        ..Limits::default()
    };
    let e = core::run("FUNCTION F()\n    RETURN F()\nPRINT F()", &[], l).unwrap_err();
    assert!(e.message.contains("call depth"));
    let l = Limits {
        max_output_bytes: 3,
        ..Limits::default()
    };
    assert!(core::run("PRINT \"long\"", &[], l)
        .unwrap_err()
        .message
        .contains("output size"));
    let l = Limits {
        max_value_items: 16,
        ..Limits::default()
    };
    assert!(core::run("PRINT RANGE(0,100)", &[], l)
        .unwrap_err()
        .message
        .contains("list size"));
    let l = Limits {
        max_text_bytes: 8,
        ..Limits::default()
    };
    assert!(core::run("PRINT \"12345\" + \"67890\"", &[], l)
        .unwrap_err()
        .message
        .contains("text size"));
    let l = Limits {
        max_value_depth: 3,
        ..Limits::default()
    };
    assert!(core::run("PRINT [[[[[1]]]]]", &[], l)
        .unwrap_err()
        .message
        .contains("nesting limit"));
}
#[test]
fn binary_keyword_identity_extends_web_vocabulary() {
    assert!(Keyword::ALL.len() > 90);
    assert_eq!(lookup_word("FUNCTION"), Some(Keyword::Function));
    assert_eq!(lookup_word("photosynthesis"), None);
    assert_eq!(lookup_word("TEXT"), Some(Keyword::Text));
}
#[test]
fn compiled_ir_reusable_with_new_inputs() {
    let p = core::compile("LET X = NUMBER(INPUT())\nRETURN X TIMES 2").unwrap();
    assert_eq!(p.version(), 1);
    let a = core::execute(&p, &["7".into()], Limits::default()).unwrap();
    let b = core::execute(&p, &["21".into()], Limits::default()).unwrap();
    assert_eq!(a.return_value, Value::Integer(14));
    assert_eq!(b.return_value, Value::Integer(42));
}
#[test]
fn examples_run_from_arbitrary_programs() {
    let a = core::run(
        include_str!("../examples/calculator.alpha"),
        &["20".into(), "60".into()],
        Limits::default(),
    )
    .unwrap();
    assert_eq!(a.output, "Discount applied\nTotal: 1080\n");
    let r = run(include_str!("../examples/algorithms.alpha"));
    assert_eq!(r.output,"Prime numbers: [2, 3, 5, 7, 11, 13, 17, 19, 23, 29]\nSum of primes: 129\nFactorial of 6: 720\n");
}

#[test]
fn portable_ir_binary_roundtrip_is_deterministic() {
    let source = include_str!("../examples/algorithms.alpha");
    let a = core::compile(source).unwrap();
    let b = core::bytecode::encode(&a).unwrap();
    assert!(b.starts_with(core::bytecode::MAGIC));
    assert_eq!(
        b,
        core::bytecode::encode(&core::compile(source).unwrap()).unwrap()
    );
    let decoded = core::bytecode::decode(&b).unwrap();
    assert_eq!(decoded, a);
    assert_eq!(
        core::execute(&decoded, &[], Limits::default()).unwrap(),
        run(source)
    );
    let mut trailing = b.clone();
    trailing.push(0);
    assert!(core::bytecode::decode(&trailing).is_err());
    for i in 0..b.len() {
        assert!(
            core::bytecode::decode(&b[..i]).is_err(),
            "accepted truncated prefix of length {i}"
        );
    }
}
#[test]
fn decoder_survives_mutated_compiled_files() {
    let p = core::compile("INTEGER X = 4\nREPEAT 4 TIMES\n    ADD 1 TO X\nPRINT X").unwrap();
    let b = core::bytecode::encode(&p).unwrap();
    for i in 0..b.len() {
        let mut changed = b.clone();
        changed[i] ^= 0xff;
        if let Ok(p) = core::bytecode::decode(&changed) {
            let _ = core::execute(
                &p,
                &[],
                Limits {
                    max_steps: 1000,
                    ..Limits::default()
                },
            );
        }
    }
}
#[test]
fn compile_rejects_adversarial_nesting() {
    let deep = format!("PRINT {}1{}", "(".repeat(100), ")".repeat(100));
    assert!(core::compile(&deep)
        .unwrap_err()
        .message
        .contains("nesting"));
    let flat = format!("PRINT {}", vec!["1"; 300].join("+"));
    assert!(core::compile(&flat)
        .unwrap_err()
        .message
        .contains("complex"));
}

#[test]
fn different_host_inputs_compute_not_predefined_outputs() {
    let program=core::compile("FUNCTION GCD(A AS INTEGER, B AS INTEGER) RETURNS INTEGER\n    WHILE B IS NOT 0\n        INTEGER REMAINDER = A MODULO B\n        SET A TO B\n        SET B TO REMAINDER\n    RETURN A\nRETURN GCD(INTEGER(INPUT()), INTEGER(INPUT()))").unwrap();
    let compiled = core::bytecode::decode(&core::bytecode::encode(&program).unwrap()).unwrap();
    let mut seed = 7u32;
    for _ in 0..100 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let a = i64::from(seed % 10_000) + 1;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let b = i64::from(seed % 10_000) + 1;
        let mut x = a;
        let mut y = b;
        while y != 0 {
            let t = x % y;
            x = y;
            y = t;
        }
        let result = core::execute(
            &compiled,
            &[a.to_string(), b.to_string()],
            Limits::default(),
        )
        .unwrap();
        assert_eq!(result.return_value, Value::Integer(x));
    }
}
