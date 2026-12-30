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
        {"method":"POST","path":"/upload","handler":"echo","multipart_fields":["data"]},
        {"method":"POST","path":"/once","handler":"echo","idempotent":true}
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
        let once=|key:&str,body:&str|{
            let request=agent.post(&format!("{base}/once")).set("Content-Type","application/json");
            let request=if key.is_empty(){request}else{request.set("Idempotency-Key",key)};
            let response=match request.send_string(body){Ok(r)|Err(ureq::Error::Status(_,r))=>r,Err(e)=>panic!("{e}")};
            (response.status(),response.into_string().unwrap())
        };
        assert_eq!(once("",r#"{"a":1}"#).0,400);
        assert_eq!(once("order-1",r#"{"a":1}"#),once("order-1",r#"{"a":1}"#));
        assert_eq!(once("order-1",r#"{"a":2}"#).0,409);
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

#[cfg(feature = "remote-db")]
#[test]
fn postgres_prepared_pool_real_service_when_configured() {
    let Ok(url) = std::env::var("ALPHA_TEST_POSTGRES_URL") else {
        eprintln!("PostgreSQL integration requires the fictional CI service");
        return;
    };
    let mut fixture = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    fixture.batch_execute("CREATE TABLE IF NOT EXISTS alpha_remote_test(sku TEXT PRIMARY KEY, qty BIGINT NOT NULL CHECK(qty>=0)); DELETE FROM alpha_remote_test;").unwrap();
    let tmp = Temp::new();
    let policy=tmp.write("remote.json",&json!({
        "postgres_pools":[{"alias":"test","url_env":"ALPHA_TEST_POSTGRES_URL","allow_loopback_plaintext":true,"max_connections":2}],
        "postgres":[
            {"alias":"write","pool":"test","mode":"execute","sql":"INSERT INTO alpha_remote_test(sku,qty) VALUES($1,$2)"},
            {"alias":"read","pool":"test","mode":"query","sql":"SELECT sku,qty FROM alpha_remote_test WHERE sku=$1"}
        ]
    }));
    let run = |source: &str| {
        let mut host = alpha_lang::host_runtime::HostRuntime::load(&policy).unwrap();
        core::execute_with_host(
            &core::compile(source).unwrap(),
            &[],
            core::Limits::default(),
            &mut host,
        )
    };
    assert_eq!(
        run(r#"Show host_db_execute("write",["rice",9007199254740993])"#)
            .unwrap()
            .output,
        "1\n"
    );
    assert_eq!(
        run(r#"Show host_db_query("read",["rice"])[0].qty"#)
            .unwrap()
            .output,
        "9007199254740993\n"
    );
    assert_eq!(
        run(r#"Show length(host_db_query("read",["rice' OR '1'='1"]))"#)
            .unwrap()
            .output,
        "0\n"
    );
    assert!(run(r#"Show host_db_execute("write",["bad","not a number"])"#).is_err());
    assert!(run(r#"Show host_db_execute("read",["rice"])"#).is_err());
}

#[test]
fn durable_job_queue_lease_retry_cancel_and_idempotency() {
    let tmp = Temp::new();
    rusqlite::Connection::open(tmp.0.join("jobs.sqlite")).unwrap();
    let policy=tmp.write("queue.json",&json!({"queues":[{"alias":"reports","path":"jobs.sqlite","max_jobs":8,"max_attempts":2,"lease_seconds":30,"retry_delay_seconds":0}]}));
    let mut host = alpha_lang::host_runtime::HostRuntime::load(&policy).unwrap();
    host.init_queue("reports").unwrap();
    let run = |s: &str, h: &mut alpha_lang::host_runtime::HostRuntime| {
        core::execute_with_host(&core::compile(s).unwrap(), &[], core::Limits::default(), h)
            .map(|r| r.return_value)
    };
    assert_eq!(
        run(
            r#"Return host_job_enqueue("reports","job1",{"qty":3}).created"#,
            &mut host
        )
        .unwrap(),
        core::value::Value::Boolean(true)
    );
    assert_eq!(
        run(
            r#"Return host_job_enqueue("reports","job1",{"qty":3}).created"#,
            &mut host
        )
        .unwrap(),
        core::value::Value::Boolean(false)
    );
    assert!(run(
        r#"Return host_job_enqueue("reports","job1",{"qty":4})"#,
        &mut host
    )
    .is_err());
    assert_eq!(
        run(
            r#"Let j is host_job_claim("reports")
Return host_job_retry("reports",j.receipt)"#,
            &mut host
        )
        .unwrap(),
        core::value::Value::Boolean(true)
    );
    // Across host instances, attempts and durable state survive.
    let mut second = alpha_lang::host_runtime::HostRuntime::load(&policy).unwrap();
    assert_eq!(
        run(
            r#"Let j is host_job_claim("reports")
Assert j.attempt is 2
Return host_job_complete("reports",j.receipt)"#,
            &mut second
        )
        .unwrap(),
        core::value::Value::Boolean(true)
    );
    assert_eq!(
        run(r#"Return host_job_claim("reports")"#, &mut host).unwrap(),
        core::value::Value::Nothing
    );
    run(
        r#"Return host_job_enqueue("reports","cancel",nothing)"#,
        &mut host,
    )
    .unwrap();
    assert_eq!(
        run(r#"Return host_job_cancel("reports","cancel")"#, &mut host).unwrap(),
        core::value::Value::Boolean(true)
    );
    assert_eq!(
        run(r#"Return host_job_claim("reports")"#, &mut host).unwrap(),
        core::value::Value::Nothing
    );
    assert!(run(r#"Return host_job_claim("unknown")"#, &mut host).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn websocket_json_messages_same_vm_and_origin_guard() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{client::IntoClientRequest, http::HeaderValue, Message};
    let tmp = Temp::new();
    let policy=tmp.write("ws.json",&json!({"routes":[{"method":"GET","path":"/live","handler":"echo","websocket":true,"body_schema":{"record":{"amount":"INTEGER"}}}]}));
    let server = Arc::new(Server::load(core::compile(SRC).unwrap(), &policy).unwrap());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/live", listener.local_addr().unwrap());
    let running = tokio::spawn(async move {
        axum::serve(listener, server.router()).await.unwrap();
    });
    let mut bad = url.as_str().into_client_request().unwrap();
    bad.headers_mut().insert(
        "origin",
        HeaderValue::from_static("https://untrusted.example"),
    );
    assert!(tokio_tungstenite::connect_async(bad).await.is_err());
    let (mut socket, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    socket
        .send(Message::Text(r#"{"amount":9007199254740993}"#.into()))
        .await
        .unwrap();
    let msg = socket.next().await.unwrap().unwrap().into_text().unwrap();
    let data: Value = serde_json::from_str(&msg).unwrap();
    assert_eq!(data["status"], 201);
    assert_eq!(data["body"]["amount"].as_i64(), Some(9007199254740993));
    socket
        .send(Message::Text(r#"{"amount":"bad"}"#.into()))
        .await
        .unwrap();
    let msg = socket.next().await.unwrap().unwrap().into_text().unwrap();
    assert_eq!(serde_json::from_str::<Value>(&msg).unwrap()["status"], 422);
    socket.close(None).await.unwrap();
    running.abort();
}
#[cfg(feature = "browser")]
#[test]
fn browser_api_responses_exact_and_strict_json() {
    let source = include_str!("../examples/server/client.alpha");
    let mut app = alpha_lang::app::App::new(core::compile(source).unwrap()).unwrap();
    assert!(app
        .dispatch("fetch", json!({"status":200,"body":"{}","error":""}))
        .is_err());
    app.dispatch("load", Value::Null).unwrap();
    app.dispatch(
        "fetch",
        json!({"status":200,"body":"{\"item\":\"Rice\",\"count\":9007199254740993}","error":""}),
    )
    .unwrap();
    assert_eq!(
        app.response()["view"]["children"][3]["text"],
        "Rice: 9007199254740993"
    );
    app.dispatch("load", Value::Null).unwrap();
    app.dispatch(
        "fetch",
        json!({"status":200,"body":"{\"item\":\"Rice\",\"count\":1,\"count\":2}","error":""}),
    )
    .unwrap();
    assert_eq!(
        app.response()["view"]["children"][3]["text"],
        "API unavailable"
    );
}

#[cfg(feature = "remote-db")]
#[test]
fn postgres_stockroom_atomic_updates_and_durable_password_sessions() {
    let Ok(url) = std::env::var("ALPHA_TEST_POSTGRES_URL") else {
        eprintln!("Stockroom cloud fixture requires configured fictional PostgreSQL service");
        return;
    };
    let mut fixture = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    fixture
        .batch_execute(include_str!(
            "../examples/inventory-app/schema-postgres.sql"
        ))
        .unwrap();
    fixture.batch_execute("DELETE FROM stockroom_movements; DELETE FROM stockroom_products; DELETE FROM alpha_sessions_v1;").unwrap();
    let tmp = Temp::new();
    let mut policy: Value =
        serde_json::from_str(include_str!("../examples/inventory-app/host-postgres.json")).unwrap();
    policy["postgres_pools"][0]["url_env"] = json!("ALPHA_TEST_POSTGRES_URL");
    policy["postgres_pools"][0]["allow_loopback_plaintext"] = json!(true);
    let host_path = tmp.write("host-postgres.json", &policy);
    let mut host = alpha_lang::host_runtime::HostRuntime::load(&host_path).unwrap();
    core::execute_with_host(
        &core::compile(include_str!("../examples/inventory-app/seed.alpha")).unwrap(),
        &[],
        core::Limits::default(),
        &mut host,
    )
    .unwrap();
    let password = "fictional cloud manager password";
    std::env::set_var(
        "ALPHA_STOCKROOM_TEST_HASH",
        alpha_lang::server::password_hash(password).unwrap(),
    );
    let cfg=tmp.write("server.json",&json!({
        "identities":[{"id":"manager","role":"admin","password_hash_env":"ALPHA_STOCKROOM_TEST_HASH"}],
        "sessions":{"ttl_seconds":60,"max_sessions":8,"postgres_url_env":"ALPHA_TEST_POSTGRES_URL","allow_loopback_plaintext":true},
        "routes":[
            {"method":"GET","path":"/api/account","handler":"account","roles":["admin"]},
            {"method":"GET","path":"/api/dashboard","handler":"dashboard","roles":["admin"],"host_policy":"host-postgres.json"},
            {"method":"POST","path":"/api/movements","handler":"movement","roles":["admin"],"host_policy":"host-postgres.json","body_schema":{"record":{"ref":"TEXT","sku":"TEXT","delta":"INTEGER"}}},
            {"method":"POST","path":"/api/report","handler":"report","roles":["admin"],"host_policy":"host-postgres.json","download":{"format":"xlsx","filename":"stock-report.xlsx"}}
        ]
    }));
    let source = include_str!("../examples/inventory-app/server.alpha");
    // Real local PostgreSQL service and two independent server instances.
    let server1 = Arc::new(Server::load(core::compile(source).unwrap(), &cfg).unwrap());
    let server2 = Arc::new(Server::load(core::compile(source).unwrap(), &cfg).unwrap());
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (base1, base2) = rt.block_on(async {
        let a = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let b = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let bases = (
            format!("http://{}", a.local_addr().unwrap()),
            format!("http://{}", b.local_addr().unwrap()),
        );
        tokio::spawn(async move { axum::serve(a, server1.router()).await.unwrap() });
        tokio::spawn(async move { axum::serve(b, server2.router()).await.unwrap() });
        bases
    });
    let agent = ureq::AgentBuilder::new()
        .try_proxy_from_env(false)
        .timeout(Duration::from_secs(8))
        .build();
    let response = agent
        .post(&format!("{base1}/session/password"))
        .set("Content-Type", "application/json")
        .send_string(&json!({"user":"manager","password":password}).to_string())
        .unwrap();
    assert_eq!(response.status(), 201);
    let token: Value = serde_json::from_str(&response.into_string().unwrap()).unwrap();
    let bearer = format!("Bearer {}", token["token"].as_str().unwrap());
    assert_eq!(
        agent
            .get(&format!("{base2}/api/account"))
            .set("Authorization", &bearer)
            .call()
            .unwrap()
            .status(),
        200
    );
    let movement = |base: &str, reference: &str, delta: i64| {
        let r = agent
            .post(&format!("{base}/api/movements"))
            .set("Authorization", &bearer)
            .set("Content-Type", "application/json")
            .send_string(&json!({"ref":reference,"sku":"NB-101","delta":delta}).to_string());
        match r {
            Ok(r) | Err(ureq::Error::Status(_, r)) => r.status(),
            Err(e) => panic!("{e}"),
        }
    };
    assert_eq!(movement(&base1, "RECEIVE", 5), 201);
    assert_eq!(movement(&base2, "DISPATCH", -3), 201);
    assert_eq!(movement(&base2, "RECEIVE", 100), 409);
    assert_eq!(movement(&base1, "INSUFFICIENT", -1000), 409);
    // Direct remote transaction exercises rollback of the already-applied update
    // when the second step violates the unique reference.
    let failure=core::execute_with_host(&core::compile(r#"Show host_db_transaction("movement",[[100,"NB-101"],["RECEIVE","NB-101",100,"manager"]])"#).unwrap(),&[],core::Limits::default(),&mut host);
    assert!(failure.is_err());
    assert_eq!(
        fixture
            .query_one("SELECT qty FROM stockroom_products WHERE sku='NB-101'", &[])
            .unwrap()
            .get::<_, i64>(0),
        40
    );
    let file = agent
        .post(&format!("{base2}/api/report"))
        .set("Authorization", &bearer)
        .set("Content-Type", "application/json")
        .send_string("{}")
        .unwrap();
    assert_eq!(
        file.header("Content-Disposition"),
        Some("attachment; filename=\"stock-report.xlsx\"")
    );
    let mut data = Vec::new();
    std::io::Read::read_to_end(&mut file.into_reader(), &mut data).unwrap();
    assert!(data.starts_with(b"PK"));
    assert_eq!(
        agent
            .delete(&format!("{base1}/session"))
            .set("Authorization", &bearer)
            .call()
            .unwrap()
            .status(),
        200
    );
    assert!(matches!(
        agent
            .get(&format!("{base2}/api/account"))
            .set("Authorization", &bearer)
            .call(),
        Err(ureq::Error::Status(401, _))
    ));
    drop(rt);
}
