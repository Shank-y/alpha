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

#[cfg(feature = "host")]
#[test]
fn safe_file_swap_stream_pages_and_spreadsheet_roundtrip() {
    use alpha_lang::host_runtime::HostRuntime;
    use serde_json::json;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "alpha-phase5-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    fs::write(dir.join("text.txt"), "old").unwrap();
    fs::write(dir.join("rows.csv"), "sku,qty\nrice,2\npotato,3\nvita,4\n").unwrap();
    fs::write(dir.join("log.txt"), "ok\nerror 123\nok\nerror 456\n").unwrap();
    let policy = dir.join("policy.json");
    fs::write(
        &policy,
        json!({"files":[
            {"alias":"replace","path":"text.txt","mode":"replace"},
            {"alias":"rows","path":"rows.csv","mode":"read"},
            {"alias":"log","path":"log.txt","mode":"read"},
            {"alias":"xlsx_out","path":"report.xlsx","mode":"create"},
            {"alias":"xlsx_in","path":"report.xlsx","mode":"read"}
        ]})
        .to_string(),
    )
    .unwrap();
    let mut host = HostRuntime::load(&policy).unwrap();
    let run = |s: &str, h: &mut HostRuntime| {
        core::execute_with_host(&core::compile(s).unwrap(), &[], Limits::default(), h)
    };
    assert_eq!(
        run(
            r#"Show host_replace_text("replace","old","updated")"#,
            &mut host
        )
        .unwrap()
        .output,
        "7\n"
    );
    assert!(run(
        r#"Show host_replace_text("replace","old","bad")"#,
        &mut host
    )
    .is_err());
    assert_eq!(fs::read_to_string(dir.join("text.txt")).unwrap(), "updated");
    assert_eq!(
        run(
            r#"Let p is host_csv_page("rows",0,2)
Show p.next, p.rows[1].sku
Let q is host_csv_page("rows",p.next,2)
Show q.rows[0].sku, q.next"#,
            &mut host
        )
        .unwrap()
        .output,
        "2 potato\nvita NOTHING\n"
    );
    assert_eq!(
        run(
            r#"Let p is host_regex_page("log","error [0-9]+",0,2)
Show p.next, p.rows[0].line, p.rows[0].matches[0]
Let q is host_regex_page("log","error [0-9]+",p.next,2)
Show q.rows[0].line, q.rows[0].matches[0]"#,
            &mut host
        )
        .unwrap()
        .output,
        "2 2 error 123\n4 error 456\n"
    );
    run(r#"Show host_xlsx_write("xlsx_out","Report",[["SKU","Qty","Exact","Literal"],["Rice",2,9007199254740993,"=SUM(1,2)"],["Vita",false,nothing,"hello"]])"#,&mut host).unwrap();
    let read = run(
        r#"Let w is host_xlsx_read("xlsx_in","Report",{"row":0,"col":0,"rows":3,"columns":4})
Assert w.rows[0][0] is "SKU"
Assert w.rows[1][1] is 2
Assert w.rows[1][2] is "9007199254740993"
Assert w.rows[1][3] is "=SUM(1,2)"
Assert w.rows[2][1] is false
Assert w.rows[2][2] is nothing
Show "PASS""#,
        &mut host,
    )
    .unwrap();
    assert_eq!(read.output, "PASS\n");
    assert!(run(r#"Show host_xlsx_write("xlsx_out","Report",[])"#, &mut host).is_err());
    assert!(run(
        r#"Show host_xlsx_read("xlsx_in","Report",{"row":0,"col":0,"rows":5000,"columns":4})"#,
        &mut host
    )
    .is_err());
    assert!(run(
        r#"Show host_xlsx_read("missing","Report",{"row":0,"col":0,"rows":1,"columns":1})"#,
        &mut host
    )
    .is_err());
    // External source formula is returned as literal, not executed or silently cached.
    let mut book = rust_xlsxwriter::Workbook::new();
    book.add_worksheet()
        .write_formula(0, 0, "=SUM(1,2)")
        .unwrap();
    book.save(dir.join("formula.xlsx")).unwrap();
    fs::write(
        &policy,
        json!({"files":[{"alias":"formula","path":"formula.xlsx","mode":"read"}]}).to_string(),
    )
    .unwrap();
    let mut host = HostRuntime::load(&policy).unwrap();
    assert_eq!(run(r#"Show host_xlsx_read("formula","Sheet1",{"row":0,"col":0,"rows":1,"columns":1}).rows[0][0]"#,&mut host).unwrap().output,"=SUM(1,2)\n");
}

#[cfg(feature = "host")]
#[test]
fn workbook_rejects_huge_sheet_coordinate_before_parsing() {
    use std::{
        fs,
        io::Write,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "alpha-xlsx-limits-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let file = fs::File::create(dir.join("oversize.xlsx")).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    zip.start_file(
        "xl/worksheets/sheet1.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(br#"<worksheet><dimension ref="A1:XFD1048576"/></worksheet>"#)
        .unwrap();
    zip.finish().unwrap();
    let policy = dir.join("policy.json");
    fs::write(
        &policy,
        r#"{"files":[{"alias":"bad","path":"oversize.xlsx","mode":"read"}]}"#,
    )
    .unwrap();
    let mut host = alpha_lang::host_runtime::HostRuntime::load(&policy).unwrap();
    let source = r#"Show host_xlsx_read("bad","Sheet1",{"row":0,"col":0,"rows":1,"columns":1})"#;
    let err = core::execute_with_host(
        &core::compile(source).unwrap(),
        &[],
        Limits::default(),
        &mut host,
    )
    .unwrap_err();
    assert!(err.to_string().contains("worksheet coordinate limit"));
    fs::remove_dir_all(dir).unwrap();
}
