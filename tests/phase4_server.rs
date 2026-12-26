#![cfg(feature = "server")]
use alpha_lang::{core, server::Server};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "alpha-server-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn write(&self, name: &str, data: &Value) -> PathBuf {
        let p = self.0.join(name);
        fs::write(&p, data.to_string()).unwrap();
        p
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const SRC: &str = include_str!("../examples/server/demo.alpha");
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_http_schema_auth_and_denied_host() {
    let tmp = Temp::new();
    let admin = "ALPHA_TEST_ONLY_ADMIN_bogus_000000000000";
    let viewer = "ALPHA_TEST_ONLY_VIEWER_bogus_00000000000";
    std::env::set_var("ALPHA_PHASE4_TEST_ADMIN", admin);
    std::env::set_var("ALPHA_PHASE4_TEST_VIEWER", viewer);
    let config=tmp.write("server.json",&json!({
    "identities":[{"id":"a","role":"admin","bearer_env":"ALPHA_PHASE4_TEST_ADMIN"},{"id":"v","role":"viewer","bearer_env":"ALPHA_PHASE4_TEST_VIEWER"}],
    "routes":[
        {"method":"GET","path":"/hello/:name","handler":"hello"},
        {"method":"POST","path":"/echo","handler":"echo","body_schema":{"record":{"amount":"INTEGER","enabled":"BOOLEAN"}}},
        {"method":"GET","path":"/account","handler":"account","roles":["admin"]},
        {"method":"GET","path":"/denied","handler":"denied_host"},
        {"method":"POST","path":"/upload","handler":"echo","multipart_fields":["data"]}
    ],
    "max_body_bytes":1024,"concurrency":4,
    "sessions":{"ttl_seconds":60,"max_sessions":2},
    "config":{"region":"test"}
 }));
    let srv = Arc::new(Server::load(core::compile(SRC).unwrap(), &config).unwrap());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let running = tokio::spawn(async move {
        axum::serve(listener, srv.router()).await.unwrap();
    });
    tokio::task::spawn_blocking(move || {
        let agent = ureq::AgentBuilder::new()
            .try_proxy_from_env(false)
            .timeout(Duration::from_secs(5))
            .build();
        let call = |method: &str, url: &str, token: Option<&str>, body: Option<&str>| {
            let mut r = agent.request(method, &format!("{base}{url}"));
            if let Some(t) = token {
                r = r.set("Authorization", &format!("Bearer {t}"));
            }
            let answer = if let Some(b) = body {
                r.set("Content-Type", "application/json").send_string(b)
            } else {
                r.call()
            };
            let response = match answer {
                Ok(r) | Err(ureq::Error::Status(_, r)) => r,
                Err(e) => panic!("{e}"),
            };
            let status = response.status();
            assert_eq!(response.header("Cache-Control"), Some("no-store"));
            let text = response.into_string().unwrap();
            assert!(!text.contains(admin) && !text.contains(viewer));
            (status, serde_json::from_str::<Value>(&text).unwrap())
        };
        assert_eq!(
            call("GET", "/hello/Alpha?x=zero", None, None),
            (200, json!({"hello":"Alpha","query":{"x":"zero"}}))
        );
        assert_eq!(
            call(
                "POST",
                "/echo",
                None,
                Some(r#"{"amount":0,"enabled":false}"#)
            ),
            (201, json!({"amount":0,"enabled":false}))
        );
        assert_eq!(
            call(
                "POST",
                "/echo",
                None,
                Some(r#"{"amount":9007199254740993,"enabled":true}"#)
            )
            .1["amount"]
                .as_i64(),
            Some(9007199254740993)
        );
        for body in [
            r#"{"amount":"0","enabled":false}"#,
            r#"{"amount":1,"enabled":false,"extra":"x"}"#,
        ] {
            assert_eq!(call("POST", "/echo", None, Some(body)).0, 422);
        }
        assert_eq!(
            call(
                "POST",
                "/echo",
                None,
                Some(r#"{"amount":1,"amount":2,"enabled":false}"#)
            )
            .0,
            400
        );
        assert_eq!(
            call(
                "POST",
                "/echo",
                None,
                Some(r#"{"amount":9223372036854775808,"enabled":false}"#)
            )
            .0,
            400
        );
        assert_eq!(call("POST", "/echo", None, Some(&"X".repeat(2048))).0, 413);
        assert_eq!(call("GET", "/account", None, None).0, 401);
        assert_eq!(call("GET", "/account", Some(viewer), None).0, 403);
        assert_eq!(
            call("GET", "/account", Some(admin), None),
            (200, json!({"identity":{"id":"a","role":"admin"}}))
        );
        let (status, session)=call("POST","/session",Some(admin),None);
        assert_eq!(status,201);
        let token=session["token"].as_str().unwrap();
        assert_eq!(call("GET","/account",Some(token),None).0,200);
        assert_eq!(call("DELETE","/session",Some(token),None).0,200);
        assert_eq!(call("GET","/account",Some(token),None).0,401);
        let upload=agent.post(&format!("{base}/upload")).set("Content-Type","multipart/form-data; boundary=alpha-test").send_string("--alpha-test\r\nContent-Disposition: form-data; name=\"data\"; filename=\"test.csv\"\r\nContent-Type: text/csv\r\n\r\nhello,world\r\n--alpha-test--\r\n").unwrap();
        let upload:Value=serde_json::from_str(&upload.into_string().unwrap()).unwrap();
        assert_eq!(upload["data"]["filename"],"test.csv");
        assert_eq!(upload["data"]["data_base64"],"aGVsbG8sd29ybGQ=");
        let bad=agent.post(&format!("{base}/upload")).set("Content-Type","multipart/form-data; boundary=alpha-test").send_string("--alpha-test\r\nContent-Disposition: form-data; name=\"data\"; filename=\"../secret.csv\"\r\nContent-Type: text/csv\r\n\r\nabc\r\n--alpha-test--\r\n");
        assert!(matches!(bad,Err(ureq::Error::Status(400,_))));
        assert_eq!(
            call("GET", "/denied", None, None),
            (500, json!({"error":"handler_failed"}))
        );
        assert_eq!(call("GET", "/unknown", None, None).0, 404);
        assert_eq!(call("GET", "/echo", None, None).0, 405);
        assert_eq!(call("GET", "/hello/Alpha?x=1&x=2", None, None).0, 400);
        assert_eq!(
            call("GET", "/health", None, None),
            (200, json!({"ok":true}))
        );
        assert!(
            call("GET", "/metrics", None, None).1["requests"]
                .as_u64()
                .unwrap()
                > 0
        );
    })
    .await
    .unwrap();
    running.abort();
}
#[test]
fn overlapping_and_invalid_routes_are_rejected() {
    let tmp = Temp::new();
    for routes in [
        json!([{"method":"GET","path":"/hello/:x","handler":"hello"},{"method":"GET","path":"/hello/alpha","handler":"hello"}]),
        json!([{"method":"GET","path":"/../bad","handler":"hello"}]),
        json!([{"method":"GET","path":"/health","handler":"hello"}]),
        json!([{"method":"GET","path":"/x","handler":"missing"}]),
        json!([{"method":"GET","path":"/x","handler":"hello","roles":["missing"]}]),
    ] {
        let p = tmp.write("server.json", &json!({"routes":routes}));
        assert!(Server::load(core::compile(SRC).unwrap(), &p).is_err());
    }
}
#[test]
fn cancelled_vm_cannot_start_work() {
    let p = core::compile("Function handler with request as Map returns Map\n    Return request")
        .unwrap();
    let cancelled = AtomicBool::new(true);
    let decision = core::execute_function_controlled(
        &p,
        "handler",
        vec![core::value::Value::map(Default::default())],
        core::Limits::default(),
        &mut core::host::DeniedHost,
        Some(&cancelled),
    );
    assert!(decision.unwrap_err().to_string().contains("cancelled"));
}

#[test]
fn sqlite_migrations_and_atomic_expected_rows() {
    let tmp = Temp::new();
    let db = tmp.0.join("stock.sqlite");
    rusqlite::Connection::open(&db).unwrap();
    let policy=tmp.write("host.json",&json!({
        "migrations":[
          {"alias":"schema-v1","path":"stock.sqlite","statements":["CREATE TABLE stock(sku TEXT PRIMARY KEY,qty INTEGER NOT NULL CHECK(qty>=0))","CREATE TABLE orders(id TEXT PRIMARY KEY,sku TEXT REFERENCES stock(sku),qty INTEGER NOT NULL CHECK(qty>0))"]}
        ],
        "database":[
          {"alias":"seed","path":"stock.sqlite","mode":"execute","sql":"INSERT INTO stock(sku,qty) VALUES (?1,?2)"},
          {"alias":"stock","path":"stock.sqlite","mode":"query","sql":"SELECT qty FROM stock WHERE sku=?1"}
        ],
        "transactions":[
          {"alias":"sale","path":"stock.sqlite","steps":[
            {"mode":"execute","sql":"UPDATE stock SET qty=qty-?1 WHERE sku=?2 AND qty>=?1","expected_rows":1},
            {"mode":"execute","sql":"INSERT INTO orders(id,sku,qty) VALUES(?1,?2,?3)","expected_rows":1}
          ]}
        ]
    }));
    let mut host = alpha_lang::host_runtime::HostRuntime::load(&policy).unwrap();
    assert!(host.migrate("schema-v1").unwrap());
    assert!(!host.migrate("schema-v1").unwrap());
    assert!(host.migrate("unknown").is_err());
    let run = |s: &str, host: &mut alpha_lang::host_runtime::HostRuntime| {
        core::execute_with_host(
            &core::compile(s).unwrap(),
            &[],
            core::Limits::default(),
            host,
        )
    };
    run("Show host_db_execute(\"seed\",[\"rice\",10])", &mut host).unwrap();
    run(
        "Show host_db_transaction(\"sale\",[[3,\"rice\"],[\"one\",\"rice\",3]])",
        &mut host,
    )
    .unwrap();
    assert_eq!(
        run("Show host_db_query(\"stock\",[\"rice\"])[0].qty", &mut host)
            .unwrap()
            .output,
        "7\n"
    );
    assert!(run(
        "Show host_db_transaction(\"sale\",[[3,\"rice\"],[\"one\",\"rice\",3]])",
        &mut host
    )
    .is_err());
    assert!(run(
        "Show host_db_transaction(\"sale\",[[8,\"rice\"],[\"two\",\"rice\",8]])",
        &mut host
    )
    .is_err());
    assert!(run("Show host_db_transaction(\"unknown\",[])", &mut host).is_err());
    assert_eq!(
        run("Show host_db_query(\"stock\",[\"rice\"])[0].qty", &mut host)
            .unwrap()
            .output,
        "7\n"
    );
    // Two simultaneous orders cannot both consume the same seven remaining units.
    let successes = std::thread::scope(|s| {
        let a = s.spawn(|| {
            let mut h = alpha_lang::host_runtime::HostRuntime::load(&policy).unwrap();
            run(
                "Show host_db_transaction(\"sale\",[[5,\"rice\"],[\"A\",\"rice\",5]])",
                &mut h,
            )
            .is_ok()
        });
        let b = s.spawn(|| {
            let mut h = alpha_lang::host_runtime::HostRuntime::load(&policy).unwrap();
            run(
                "Show host_db_transaction(\"sale\",[[5,\"rice\"],[\"B\",\"rice\",5]])",
                &mut h,
            )
            .is_ok()
        });
        usize::from(a.join().unwrap()) + usize::from(b.join().unwrap())
    });
    assert_eq!(successes, 1);
    assert_eq!(
        run("Show host_db_query(\"stock\",[\"rice\"])[0].qty", &mut host)
            .unwrap()
            .output,
        "2\n"
    );
    let changed=tmp.write("changed.json",&json!({"migrations":[{"alias":"schema-v1","path":"stock.sqlite","statements":["CREATE TABLE altered(x INTEGER)"]}]}));
    assert!(alpha_lang::host_runtime::HostRuntime::load(&changed)
        .unwrap()
        .migrate("schema-v1")
        .is_err());
    let rollback=tmp.write("rollback.json",&json!({"migrations":[{"alias":"broken","path":"stock.sqlite","statements":["CREATE TABLE transient(x INTEGER)","CREATE TABLE stock(x INTEGER)"]}]}));
    assert!(alpha_lang::host_runtime::HostRuntime::load(&rollback)
        .unwrap()
        .migrate("broken")
        .is_err());
    let conn = rusqlite::Connection::open(db).unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='transient'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}
