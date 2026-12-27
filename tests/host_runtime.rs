#![cfg(feature = "host")]
use alpha_lang::{
    core::{self, model::Document, Limits},
    host_runtime::HostRuntime,
};
use serde_json::{json, Value as Json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "alpha-host-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn policy(&self, p: Json) -> PathBuf {
        let file = self.0.join("policy.json");
        fs::write(&file, p.to_string()).unwrap();
        file
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(source: &str, host: &mut HostRuntime) -> Result<String, alpha_lang::Diagnostic> {
    let p = core::compile(source)?;
    Ok(core::execute_with_host(&p, &[], Limits::default(), host)?.output)
}
fn denied(source: &str, host: &mut HostRuntime, reason: &str) {
    let d = run(source, host).unwrap_err();
    assert!(d.message.contains(reason), "{d}");
}

#[test]
fn files_csv_json_and_write_new_work_without_overwrite() {
    let t = Temp::new();
    fs::write(
        t.0.join("stock.csv"),
        "sku,qty\nrice,12\n\"sweet,potato\",3\n",
    )
    .unwrap();
    let policy=t.policy(json!({"formats":true,"files":[{"alias":"stock","path":"stock.csv","mode":"read"},{"alias":"out","path":"report.json","mode":"create"}]}));
    let source = r#"Import "std/data"
Let rows is host_parse_csv(host_read_text("stock"))
Let report is {"count": length(rows), "second": rows[1].sku}
Show host_parse_json(host_to_json(report)).count
Show host_write_text("out", host_to_json(report))
"#;
    let mut host = HostRuntime::load(&policy).unwrap();
    assert!(run(source, &mut host).unwrap().starts_with("2\n"));
    let report = fs::read_to_string(t.0.join("report.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<Json>(&report).unwrap(),
        json!({"count":2,"second":"sweet,potato"})
    );
    denied(
        "Show host_write_text(\"out\", \"changed\")",
        &mut host,
        "already exists",
    );
    assert_eq!(fs::read_to_string(t.0.join("report.json")).unwrap(), report);
    denied("Show host_read_text(\"out\")", &mut host, "denied");
    denied("Show host_read_text(\"../secret\")", &mut host, "denied");
    let s =
        r#"Show host_parse_csv(host_to_csv([{"sku":"rice, 1","qty":2}], ["sku","qty"]))[0].sku"#;
    assert_eq!(run(s, &mut host).unwrap(), "rice, 1\n");
    denied(
        r#"Show host_parse_json("{\"x\":1,\"x\":2}")"#,
        &mut host,
        "duplicate JSON key",
    );
    denied(r#"Show host_parse_csv("a,a\n1,2")"#, &mut host, "unique");
    denied(
        r#"Show host_parse_json("{not_json}")"#,
        &mut host,
        "invalid JSON",
    );
    let no_formats = t.policy(json!({}));
    let mut h = HostRuntime::load(&no_formats).unwrap();
    denied("Show host_parse_json(\"1\")", &mut h, "denied");
}

#[test]
fn policy_rejects_escape_duplicate_alias_and_unapproved_network() {
    let t = Temp::new();
    for p in [
        json!({"files":[{"alias":"f","path":"../private","mode":"read"}]}),
        json!({"files":[{"alias":"f","path":"a","mode":"read"},{"alias":"f","path":"b","mode":"create"}]}),
        json!({"http":[{"alias":"h","url":"http://example.com/","method":"GET"}]}),
        json!({"http":[{"alias":"h","url":"https://user:secret@example.com/","method":"GET"}]}),
        json!({"database":[{"alias":"q","path":"fixture.db","mode":"query","sql":"ATTACH DATABASE 'outside' AS x"}]}),
        json!({"database":[{"alias":"q","path":"fixture.db","mode":"query","sql":"SELECT 1; DELETE FROM x"}]}),
        json!({"unknown":true}),
    ] {
        assert!(HostRuntime::load(&t.policy(p)).is_err());
    }
    #[cfg(unix)]
    {
        fs::write(t.0.join("regular"), "secret").unwrap();
        std::os::unix::fs::symlink(t.0.join("regular"), t.0.join("link")).unwrap();
        let p = t.policy(json!({"files":[{"alias":"link","path":"link","mode":"read"}]}));
        let mut host = HostRuntime::load(&p).unwrap();
        denied("Show host_read_text(\"link\")", &mut host, "symlinks");
    }
}

#[test]
fn sqlite_named_queries_and_updates_bind_parameters_and_deny_wrong_modes() {
    let t = Temp::new();
    let db = t.0.join("stock.db");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch("CREATE TABLE stock(sku TEXT PRIMARY KEY,qty INTEGER); INSERT INTO stock VALUES ('rice',12),('potato',8);").unwrap();
    drop(conn);
    let p=t.policy(json!({"database":[{"alias":"stock","path":"stock.db","mode":"query","sql":"SELECT sku,qty FROM stock WHERE sku=?1"},{"alias":"update","path":"stock.db","mode":"execute","sql":"UPDATE stock SET qty=?1 WHERE sku=?2"}]}));
    let mut host = HostRuntime::load(&p).unwrap();
    assert_eq!(
        run("Show host_db_query(\"stock\",[\"rice\"])[0].qty", &mut host).unwrap(),
        "12\n"
    );
    assert_eq!(
        run("Show host_db_execute(\"update\",[20,\"rice\"])", &mut host).unwrap(),
        "1\n"
    );
    assert_eq!(
        run("Show host_db_query(\"stock\",[\"rice\"])[0].qty", &mut host).unwrap(),
        "20\n"
    );
    assert_eq!(
        run(
            r#"Show length(host_db_query("stock",["rice' OR 1=1 --"]))"#,
            &mut host
        )
        .unwrap(),
        "0\n"
    );
    denied(
        "Show host_db_query(\"update\",[1,\"rice\"])",
        &mut host,
        "denied",
    );
    denied(
        "Show host_db_execute(\"stock\",[\"rice\"])",
        &mut host,
        "denied",
    );
    denied(
        "Show host_db_query(\"stock\",[])",
        &mut host,
        "parameter count",
    );
    let conn = rusqlite::Connection::open(&db).unwrap();
    assert_eq!(
        conn.query_row("SELECT qty FROM stock WHERE sku='potato'", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        8
    );
}

fn accept(listener: &TcpListener) -> TcpStream {
    let until = Instant::now() + Duration::from_secs(5);
    listener.set_nonblocking(true).unwrap();
    loop {
        match listener.accept() {
            Ok((s, _)) => {
                s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                return s;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until => {
                thread::sleep(Duration::from_millis(10))
            }
            Err(e) => panic!("fixture server accept: {e}"),
        }
    }
}
fn request(s: &mut TcpStream) -> (String, String) {
    let mut r = BufReader::new(s);
    let mut first = String::new();
    r.read_line(&mut first).unwrap();
    let mut len = 0;
    loop {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap();
            }
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).unwrap();
    (first, String::from_utf8(body).unwrap())
}
fn reply(s: &mut TcpStream, status: &str, body: &str) {
    write!(s,"HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
}
#[test]
fn loopback_http_get_post_match_exact_grants_and_redirects_are_not_followed() {
    let t = Temp::new();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let other_addr = other.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let mut s = accept(&server);
        let (first, body) = request(&mut s);
        assert!(first.starts_with("GET /stock "));
        assert!(body.is_empty());
        reply(&mut s, "200 OK", r#"{"qty":12}"#);
        let mut s = accept(&server);
        let (first, body) = request(&mut s);
        assert!(first.starts_with("POST /orders "));
        assert_eq!(
            serde_json::from_str::<Json>(&body).unwrap(),
            json!({"qty":8})
        );
        reply(&mut s, "201 Created", r#"{"accepted":true}"#);
        let mut s = accept(&server);
        let (first, _) = request(&mut s);
        assert!(first.starts_with("GET /redirect "));
        write!(s,"HTTP/1.1 302 Found\r\nLocation: http://{other_addr}/forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    let p=t.policy(json!({"formats":true,"http":[{"alias":"stock","url":format!("http://{addr}/stock"),"method":"GET","allow_loopback_http":true},{"alias":"order","url":format!("http://{addr}/orders"),"method":"POST","allow_loopback_http":true},{"alias":"redirect","url":format!("http://{addr}/redirect"),"method":"GET","allow_loopback_http":true}]}));
    let mut host = HostRuntime::load(&p).unwrap();
    denied("Show host_http_get(\"order\")", &mut host, "denied");
    denied(
        "Show host_http_get(\"http://127.0.0.1/\")",
        &mut host,
        "denied",
    );
    assert_eq!(
        run(
            "Let r is host_http_get(\"stock\")\nShow r.status, host_parse_json(r.body).qty",
            &mut host
        )
        .unwrap(),
        "200 12\n"
    );
    assert_eq!(run("Let r is host_http_post(\"order\",host_to_json({\"qty\":8}))\nShow r.status, host_parse_json(r.body).accepted",&mut host).unwrap(),"201 TRUE\n");
    denied("Show host_http_get(\"redirect\")", &mut host, "redirect");
    worker.join().unwrap();
    other.set_nonblocking(true).unwrap();
    assert!(other.accept().is_err());
}

#[test]
fn cli_source_model_portable_require_caller_policy() {
    let t = Temp::new();
    fs::write(t.0.join("stock.txt"), "rice").unwrap();
    let policy = t.policy(json!({"files":[{"alias":"stock","path":"stock.txt","mode":"read"}]}));
    let src = t.0.join("source.alpha");
    let model = t.0.join("source.alm");
    let bin = t.0.join("source.alc");
    let source = "Show host_read_text(\"stock\")";
    fs::write(&src, source).unwrap();
    let document = Document::from_source(source).unwrap();
    fs::write(&model, document.compact()).unwrap();
    fs::write(
        &bin,
        core::bytecode::encode(&document.compile().unwrap()).unwrap(),
    )
    .unwrap();
    for (args, path) in [
        (vec!["run"], src),
        (vec!["model", "run"], model),
        (vec!["execute"], bin),
    ] {
        let path = path.to_str().unwrap();
        let denied = Command::new(env!("CARGO_BIN_EXE_alpha"))
            .args(&args)
            .arg(path)
            .output()
            .unwrap();
        assert!(!denied.status.success());
        let good = Command::new(env!("CARGO_BIN_EXE_alpha"))
            .args(&args)
            .arg(path)
            .args(["--host-policy", policy.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            good.status.success(),
            "{}",
            String::from_utf8_lossy(&good.stderr)
        );
        assert_eq!(good.stdout, b"rice\n");
    }
}

#[test]
fn oversized_inputs_and_integer_overflow_fail_closed() {
    let t = Temp::new();
    fs::write(t.0.join("large.txt"), vec![b'x'; 1_048_577]).unwrap();
    let p = t.policy(
        json!({"formats":true,"files":[{"alias":"large","path":"large.txt","mode":"read"}]}),
    );
    let mut host = HostRuntime::load(&p).unwrap();
    denied(r#"Show host_read_text("large")"#, &mut host, "byte limit");
    denied(
        r#"Show host_parse_json("18446744073709551616")"#,
        &mut host,
        "exceeds Alpha i64",
    );
    assert_eq!(
        run(r#"Show host_parse_json("9223372036854775807")"#, &mut host).unwrap(),
        "9223372036854775807\n"
    );
    assert_eq!(
        run(
            r#"Show host_parse_json("\"18446744073709551616\"")"#,
            &mut host
        )
        .unwrap(),
        "18446744073709551616\n"
    );
}

#[test]
fn approved_pagination_get_retry_and_versioned_sdk_adapter() {
    let t = Temp::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let mut s = accept(&listener);
        let (line, _) = request(&mut s);
        assert!(line.starts_with("GET /products?cursor=a%26b&limit=50 "));
        reply(&mut s, "503 Service Unavailable", "{}");
        let mut s = accept(&listener);
        let (line, _) = request(&mut s);
        assert!(line.starts_with("GET /products?cursor=a%26b&limit=50 "));
        reply(&mut s, "200 OK", r#"{"next":"c"}"#);
        let mut s = accept(&listener);
        let (line, body) = request(&mut s);
        assert!(line.starts_with("POST /orders "));
        assert_eq!(
            serde_json::from_str::<Json>(&body).unwrap(),
            json!({"qty":2})
        );
        reply(&mut s, "201 Created", r#"{"ok":true}"#);
    });
    let p=t.policy(json!({"http":[
        {"alias":"products","url":format!("http://{addr}/products"),"method":"GET","allow_loopback_http":true,"page_parameter":"cursor","limit_parameter":"limit","retry_get":true},
        {"alias":"orders","url":format!("http://{addr}/orders"),"method":"POST","allow_loopback_http":true}
    ],"sdk":[{"alias":"orders.submit@1","http_alias":"orders","method":"POST"}]}));
    let mut host = HostRuntime::load(&p).unwrap();
    assert_eq!(
        run(
            r#"Show host_http_page("products","a&b",50).status"#,
            &mut host
        )
        .unwrap(),
        "200\n"
    );
    assert_eq!(
        run(
            r#"Show host_extension_call("orders.submit@1",[{"qty":2}]).status"#,
            &mut host
        )
        .unwrap(),
        "201\n"
    );
    denied(
        r#"Show host_http_page("orders","x",50)"#,
        &mut host,
        "denied",
    );
    denied(
        r#"Show host_extension_call("orders.submit@2",[])"#,
        &mut host,
        "denied",
    );
    worker.join().unwrap();
}

#[cfg(unix)]
#[test]
fn file_grant_rechecks_symlink_substitution_at_use_time() {
    use std::os::unix::fs::symlink;
    let t = Temp::new();
    let outside = Temp::new();
    fs::write(outside.0.join("fixture.txt"), "outside").unwrap();
    fs::create_dir(t.0.join("inside")).unwrap();
    fs::write(t.0.join("inside/fixture.txt"), "inside").unwrap();
    let path = t.policy(json!({"files":[{"alias":"source","path":"inside/fixture.txt","mode":"read"},{"alias":"new","path":"inside/new.txt","mode":"create"}]}));
    let mut host = HostRuntime::load(&path).unwrap();
    assert_eq!(
        run(r#"Show host_read_text("source")"#, &mut host).unwrap(),
        "inside\n"
    );
    fs::rename(t.0.join("inside"), t.0.join("old-inside")).unwrap();
    symlink(&outside.0, t.0.join("inside")).unwrap();
    denied(r#"Show host_read_text("source")"#, &mut host, "symlinks");
    denied(
        r#"Show host_write_text("new","unexpected")"#,
        &mut host,
        "symlinks",
    );
    assert!(!outside.0.join("new.txt").exists());
    assert_eq!(
        fs::read_to_string(outside.0.join("fixture.txt")).unwrap(),
        "outside"
    );
}
