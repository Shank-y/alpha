use alpha_lang::core::{self, bytecode, model::Document, Limits};
fn run(s: &str) -> Result<String, alpha_lang::Diagnostic> {
    core::run(s, &[], Limits::default()).map(|r| r.output)
}
#[test]
fn fixed_decimal_dates_binary_and_unicode() {
    let source = r#"Show decimal_op("add","0.1","0.2",2)
Show decimal_op("div","1","8",2)
Show decimal_op("div","3","8",2)
Show decimal_op("compare","123.45","123.450",0)
Show date_op("add_days","2024-02-28",1)
Show date_op("days_between","2024-02-28","2024-03-01")
Show date_op("unix_seconds","1970-01-01T05:30:00+05:30",nothing)
Show date_op("rfc3339",0,nothing)
Show bytes_decode(binary_pack("u16le",258),"hex")
Show binary_read(binary_pack("i32be",-123),0,"i32be")
Show bytes_decode(bytes_encode("🧪","utf8"),"utf8")
Show bitwise("and",7,3)
Show length(graphemes("👩‍💻"))
Show regex_find("([0-9]+)","a123")[0].groups[0]
Show regex_replace("([0-9]+)","a123","[$1]")"#;
    let expected="0.30\n0.12\n0.38\n0\n2024-02-29\n2\n0\n1970-01-01T00:00:00+00:00\n0201\n-123\n🧪\n3\n1\n123\na[123]\n";
    assert_eq!(run(source).unwrap(), expected);
    let model = Document::from_source(source).unwrap();
    let p = Document::from_compact(&model.compact())
        .unwrap()
        .compile()
        .unwrap();
    assert_eq!(
        core::execute(&p, &[], Limits::default()).unwrap().output,
        expected
    );
    let portable = bytecode::decode(&bytecode::encode(&p).unwrap()).unwrap();
    assert_eq!(
        core::execute(&portable, &[], Limits::default())
            .unwrap()
            .output,
        expected
    );
}
#[test]
fn data_errors_are_checked() {
    for source in [
        r#"Show decimal_op("div","1","0",2)"#,
        r#"Show decimal_op("add","1e5","1",2)"#,
        r#"Show date_op("add_days","2023-02-29",1)"#,
        r#"Show bytes_encode([256],"list")"#,
        r#"Show bytes_decode({"bytes":[255]},"utf8")"#,
        r#"Show binary_read({"bytes":[1]},0,"i16be")"#,
        r#"Show binary_pack("u16be",-1)"#,
        r#"Show bitwise("shl",1,64)"#,
        r#"Show regex_find("(","abc")"#,
        r#"Show regex_find("(a)\\1","aa")"#,
    ] {
        assert!(run(source).is_err(), "{source}");
    }
}

#[test]
fn numeric_and_table_kernels() {
    let s = r#"Let a is tensor_create([2,2],[1,2,3,4])
Let b is tensor_create([2,2],[5,6,7,8])
Assert tensor_op("matmul",a,b).data is [19,22,43,50]
Assert tensor_op("transpose",a,nothing).data is [1,3,2,4]
Assert tensor_op("dot",tensor_create([2],[2,3]),tensor_create([2],[4,5])) is 23
Let solution is tensor_op("solve",tensor_create([2,2],[2,1,1,1]),tensor_create([2],[5,3])).data
Assert abs(solution[0]-2) is below 0.000001
Assert abs(solution[1]-1) is below 0.000001
Assert stats("median",[3,1,2,4],nothing) is 2.5
Assert stats("mean",[1,2,3],nothing) is 2
Assert stats("variance",[1,2,3],nothing) is 1
Assert stats("rolling_mean",[1,2,3,4],2) is [1.5,2.5,3.5]
Let regression is stats("linear_regression",[1,2,3],[2,4,6])
Assert regression.slope is 2
Assert abs(regression.r2 - 1) is below 0.000001
Assert stats("sample",[1,2,3,4],{"seed":7,"count":2}) is stats("sample",[1,2,3,4],{"seed":7,"count":2})
Assert table_op("group_sum",[{"sku":"rice","qty":2},{"sku":"rice","qty":3}],{"group":"sku","field":"qty"}).rice is 5
Assert length(table_op("join",[{"id":1},{"id":2}],{"right":[{"id":2,"qty":3}],"left_key":"id","right_key":"id"})) is 1
Show bar_chart(["<script>"],[2],"A & B")"#;
    let result = run(s).unwrap();
    assert!(
        result.contains("&lt;script&gt;")
            && result.contains("A &amp; B")
            && !result.contains("<script>")
    );
    for s in [
        r#"Show tensor_create([2,2],[1,2])"#,
        r#"Show tensor_op("solve",tensor_create([2,2],[1,2,2,4]),tensor_create([2],[1,2]))"#,
        r#"Show stats("mean",[9007199254740993],nothing)"#,
        r#"Show stats("variance",[1],nothing)"#,
        r#"Show stats("sample",[1],{"seed":1,"count":2})"#,
    ] {
        assert!(run(s).is_err(), "{s}");
    }
}
#[test]
fn callback_data_flow() {
    assert_eq!(
        run(r#"Import "std/flow"
Function twice with x as Integer returns Integer
    Return x times 2
Function positive with x as Integer returns Boolean
    Return x above 0
Function add_values with a as Integer,b as Integer returns Integer
    Return a plus b
Show flow_map([1,2],function_ref("twice"))
Show flow_filter([-1,2],function_ref("positive"))
Show flow_reduce([1,2,3],0,function_ref("add_values"))
Show flow_slice([1,2,3],1,2)"#)
        .unwrap(),
        "[2, 4]\n[2]\n6\n[2, 3]\n"
    );
}
