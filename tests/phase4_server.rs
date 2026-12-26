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
        {"method":"GET","path":"/denied","handler":"denied_host"}
    ],
    "max_body_bytes":1024,"concurrency":4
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
