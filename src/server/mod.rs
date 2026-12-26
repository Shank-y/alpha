//! Bounded, loopback-only HTTP application host. Uses Axum/Hyper for HTTP parsing
//! rather than implementing a custom parser. Alpha handlers receive checked
//! request data and explicit caller-held host capabilities, never secrets.
use crate::{
    core::{
        self,
        host::DeniedHost,
        ir::Program,
        value::{Type, Value},
        Limits,
    },
    host_runtime::{formats, HostRuntime},
};
use axum::{
    body::to_bytes,
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    Router,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
type Result<T> = std::result::Result<T, String>;
fn map(items: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::map(items.into_iter().map(|(k, v)| (Arc::from(k), v)).collect())
}
fn mapping(v: &Value) -> Result<&BTreeMap<Arc<str>, Value>> {
    if let Value::Map(m) = v {
        Ok(m)
    } else {
        Err("expected MAP".into())
    }
}
fn string(v: &Value) -> Result<&str> {
    if let Value::Text(s) = v {
        Ok(s)
    } else {
        Err("expected TEXT".into())
    }
}
fn key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
fn default_limit() -> usize {
    65536
}
fn default_concurrency() -> usize {
    8
}
fn default_timeout() -> u64 {
    5000
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    routes: Vec<RouteConfig>,
    #[serde(default)]
    identities: Vec<IdentityConfig>,
    #[serde(default = "default_limit")]
    max_body_bytes: usize,
    #[serde(default = "default_concurrency")]
    concurrency: usize,
    #[serde(default = "default_timeout")]
    timeout_ms: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IdentityConfig {
    id: String,
    role: String,
    bearer_env: String,
}
struct Identity {
    id: String,
    role: String,
    secret: Vec<u8>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteConfig {
    method: String,
    path: String,
    handler: String,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    body_schema: Option<serde_json::Value>,
    #[serde(default)]
    response_schema: Option<serde_json::Value>,
    #[serde(default)]
    host_policy: Option<PathBuf>,
}
#[derive(Clone)]
enum Segment {
    Literal(String),
    Param(String),
}
struct Route {
    method: Method,
    pattern: Vec<Segment>,
    handler: String,
    roles: BTreeSet<String>,
    body_schema: Option<Value>,
    response_schema: Option<Value>,
    host_policy: Option<PathBuf>,
}
struct Counters {
    requests: AtomicU64,
    failed: AtomicU64,
}
pub struct Server {
    program: Program,
    routes: Vec<Route>,
    identities: Vec<Identity>,
    max_body_bytes: usize,
    timeout: Duration,
    slots: Arc<Semaphore>,
    counters: Counters,
}
fn parse_pattern(path: &str) -> Result<Vec<Segment>> {
    if !path.starts_with('/') || path.len() > 512 {
        return Err("invalid route path".into());
    }
    if path == "/" {
        return Ok(vec![]);
    }
    let mut keys = BTreeSet::new();
    path[1..]
        .split('/')
        .map(|s| {
            if let Some(p) = s.strip_prefix(':') {
                if !key(p) || !keys.insert(p) {
                    return Err("invalid or duplicate route parameter".into());
                }
                Ok(Segment::Param(p.into()))
            } else if key(s) {
                Ok(Segment::Literal(s.into()))
            } else {
                Err("invalid route literal".into())
            }
        })
        .collect()
}
fn overlaps(a: &[Segment], b: &[Segment]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| match (a, b) {
            (Segment::Literal(a), Segment::Literal(b)) => a == b,
            _ => true,
        })
}
fn match_route(pattern: &[Segment], path: &str) -> Option<Value> {
    let items: Vec<&str> = if path == "/" {
        vec![]
    } else {
        path.strip_prefix('/')?.split('/').collect()
    };
    if items.len() != pattern.len() || items.iter().any(|s| !key(s)) {
        return None;
    }
    let mut out = BTreeMap::new();
    for (p, s) in pattern.iter().zip(items) {
        match p {
            Segment::Literal(l) if l != s => return None,
            Segment::Param(k) => {
                out.insert(Arc::from(k.as_str()), Value::text(s));
            }
            _ => {}
        }
    }
    Some(Value::map(out))
}
fn safe_policy(root: &Path, rel: &Path) -> Result<PathBuf> {
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err("host policy path must be relative".into());
    }
    let p = std::fs::canonicalize(root.join(rel)).map_err(|_| "cannot open route host policy")?;
    if !p.starts_with(root) {
        return Err("route host policy escapes config directory".into());
    }
    HostRuntime::load(&p)?;
    Ok(p)
}
fn contract(value: Option<serde_json::Value>) -> Result<Option<Value>> {
    value
        .map(|v| formats::parse_json(&v.to_string()))
        .transpose()
}
impl Server {
    pub fn load(program: Program, config_path: &Path) -> Result<Self> {
        let path =
            std::fs::canonicalize(config_path).map_err(|_| "cannot open server configuration")?;
        let root = path.parent().ok_or("configuration has no parent")?;
        if std::fs::metadata(&path)
            .map_err(|_| "cannot open server configuration")?
            .len()
            > 262144
        {
            return Err("configuration exceeds byte limit".into());
        }
        let cfg: Config = serde_json::from_slice(
            &std::fs::read(&path).map_err(|_| "cannot open server configuration")?,
        )
        .map_err(|_| "invalid server configuration")?;
        if cfg.routes.is_empty()
            || cfg.routes.len() > 128
            || cfg.identities.len() > 64
            || !(1..=32).contains(&cfg.concurrency)
            || !(1..=1_048_576).contains(&cfg.max_body_bytes)
            || !(100..=30_000).contains(&cfg.timeout_ms)
        {
            return Err("server configuration limits invalid".into());
        }
        let mut identities = Vec::new();
        let mut ids = BTreeSet::new();
        let mut roles = BTreeSet::new();
        for i in cfg.identities {
            if !key(&i.id) || !key(&i.role) || !key(&i.bearer_env) || !ids.insert(i.id.clone()) {
                return Err("invalid identity configuration".into());
            }
            let secret = std::env::var(&i.bearer_env)
                .map_err(|_| "configured bearer secret unavailable")?
                .into_bytes();
            if !(32..=256).contains(&secret.len())
                || secret.iter().any(|b| !(33..=126).contains(b))
                || identities.iter().any(|old: &Identity| old.secret == secret)
            {
                return Err("invalid or duplicate configured bearer secret".into());
            }
            roles.insert(i.role.clone());
            identities.push(Identity {
                id: i.id,
                role: i.role,
                secret,
            });
        }
        let mut routes: Vec<Route> = Vec::new();
        for r in cfg.routes {
            let method = Method::from_bytes(r.method.as_bytes()).map_err(|_| "invalid method")?;
            if !matches!(
                method,
                Method::GET | Method::POST | Method::PUT | Method::PATCH | Method::DELETE
            ) {
                return Err("unsupported method".into());
            }
            let pattern = parse_pattern(&r.path)?;
            if r.path == "/health"
                || r.path == "/metrics"
                || routes
                    .iter()
                    .any(|other| other.method == method && overlaps(&other.pattern, &pattern))
            {
                return Err("reserved or overlapping route".into());
            }
            let handler = r.handler.to_ascii_uppercase();
            let f = program
                .functions()
                .iter()
                .find(|f| f.name() == handler)
                .ok_or("unknown handler function")?;
            if handler.starts_with("ALPHA_PRIVATE_")
                || f.parameters() != 1
                || f.slots()[0].ty != Type::Map
                || f.returns() != Type::Map
            {
                return Err("handler requires request MAP and returns MAP".into());
            }
            if r.roles.iter().any(|role| !roles.contains(role)) {
                return Err("unknown configured role".into());
            }
            let host_policy = r.host_policy.map(|p| safe_policy(root, &p)).transpose()?;
            routes.push(Route {
                method,
                pattern,
                handler,
                roles: r.roles.into_iter().collect(),
                body_schema: contract(r.body_schema)?,
                response_schema: contract(r.response_schema)?,
                host_policy,
            });
        }
        Ok(Self {
            program,
            routes,
            identities,
            max_body_bytes: cfg.max_body_bytes,
            timeout: Duration::from_millis(cfg.timeout_ms),
            slots: Arc::new(Semaphore::new(cfg.concurrency)),
            counters: Counters {
                requests: AtomicU64::new(0),
                failed: AtomicU64::new(0),
            },
        })
    }
    pub fn router(self: Arc<Self>) -> Router {
        Router::new().fallback(handle).with_state(self)
    }
    pub async fn serve(self, bind: std::net::SocketAddr) -> Result<()> {
        if !bind.ip().is_loopback() {
            return Err(
                "development server binds loopback only; use a reviewed TLS deployment adapter"
                    .into(),
            );
        }
        let listener = tokio::net::TcpListener::bind(bind)
            .await
            .map_err(|_| "server bind failed")?;
        eprintln!(
            "Alpha server listening on {}",
            listener
                .local_addr()
                .map_err(|_| "server address unavailable")?
        );
        axum::serve(listener, Arc::new(self).router())
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await
            .map_err(|_| "HTTP server failed".into())
    }
}
fn respond(status: StatusCode, body: String, headers: HeaderMap) -> Response {
    let mut response = (status, body).into_response();
    response.headers_mut().extend(headers);
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}
fn error(status: StatusCode, code: &str) -> Response {
    respond(
        status,
        serde_json::json!({"error":code}).to_string(),
        HeaderMap::new(),
    )
}
fn query_values(query: Option<&str>) -> Result<Value> {
    let mut m = BTreeMap::new();
    for (k, v) in url::form_urlencoded::parse(query.unwrap_or("").as_bytes()) {
        if m.len() >= 64
            || !key(&k)
            || v.len() > 2048
            || m.insert(Arc::from(k.as_ref()), Value::text(v.as_ref()))
                .is_some()
        {
            return Err("invalid or repeated query parameter".into());
        }
    }
    Ok(Value::map(m))
}
fn authenticate<'a>(server: &'a Server, headers: &HeaderMap) -> Option<&'a Identity> {
    if headers.get_all(header::AUTHORIZATION).iter().count() != 1 {
        return None;
    }
    let token = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?
        .as_bytes();
    if token.len() > 256 {
        return None;
    }
    // Bounded, constant-time comparison of equal-length credentials.
    server
        .identities
        .iter()
        .find(|i| bool::from(i.secret.as_slice().ct_eq(token)))
}
fn encode_response(v: &Value, schema: Option<&Value>) -> Result<Response> {
    let m = mapping(v)?;
    if m.keys()
        .any(|k| !matches!(k.as_ref(), "status" | "body" | "headers"))
    {
        return Err("unknown response field".into());
    }
    let status = match m.get("status") {
        Some(Value::Integer(n)) if (200..=599).contains(n) => {
            StatusCode::from_u16(*n as u16).map_err(|_| "invalid status")?
        }
        _ => return Err("response status must be INTEGER".into()),
    };
    let body = m.get("body").ok_or("missing response body")?;
    if let Some(contract) = schema {
        core::check_schema(body, contract)?;
    }
    let mut headers = HeaderMap::new();
    if let Some(v) = m.get("headers") {
        for (k, v) in mapping(v)? {
            let header = match k.as_ref() {
                "etag" => header::ETAG,
                "retry-after" => header::RETRY_AFTER,
                _ => return Err("unapproved response header".into()),
            };
            let val = string(v)?;
            if val.len() > 512 {
                return Err("response header too large".into());
            }
            headers.insert(
                header,
                HeaderValue::from_str(val).map_err(|_| "invalid header value")?,
            );
        }
    }
    let encoded = formats::to_json(body)?;
    Ok(respond(status, string(&encoded)?.to_owned(), headers))
}
async fn handle(State(server): State<Arc<Server>>, request: Request) -> Response {
    let response = dispatch(&server, request).await;
    if response.status().is_client_error() || response.status().is_server_error() {
        server.counters.failed.fetch_add(1, Ordering::Relaxed);
    }
    response
}
async fn dispatch(server: &Arc<Server>, request: Request) -> Response {
    let request_id = server.counters.requests.fetch_add(1, Ordering::Relaxed) + 1;
    if request.uri().to_string().len() > 4096 {
        return error(StatusCode::URI_TOO_LONG, "uri_limit");
    }
    if request.method() == Method::GET && request.uri().path() == "/health" {
        return respond(StatusCode::OK, "{\"ok\":true}".into(), HeaderMap::new());
    }
    // Metrics intentionally expose only aggregate counters, no user data.
    if request.method() == Method::GET && request.uri().path() == "/metrics" {
        return respond(StatusCode::OK,serde_json::json!({"requests":request_id,"failed":server.counters.failed.load(Ordering::Relaxed)}).to_string(),HeaderMap::new());
    }
    let Ok(permit) = server.slots.clone().try_acquire_owned() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "busy");
    };
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let Some((index, params)) = server.routes.iter().enumerate().find_map(|(i, r)| {
        if r.method == method {
            match_route(&r.pattern, &path).map(|p| (i, p))
        } else {
            None
        }
    }) else {
        let known = server
            .routes
            .iter()
            .any(|r| match_route(&r.pattern, &path).is_some());
        return if known {
            error(StatusCode::METHOD_NOT_ALLOWED, "method")
        } else {
            error(StatusCode::NOT_FOUND, "not_found")
        };
    };
    let route = &server.routes[index];
    let identity = authenticate(server, request.headers());
    if !route.roles.is_empty() {
        let Some(i) = identity else {
            return error(StatusCode::UNAUTHORIZED, "authentication_required");
        };
        if !route.roles.contains(&i.role) {
            return error(StatusCode::FORBIDDEN, "role_denied");
        }
    }
    let principal = identity
        .map(|i| {
            map([
                ("id", Value::text(i.id.as_str())),
                ("role", Value::text(i.role.as_str())),
            ])
        })
        .unwrap_or(Value::Nothing);
    let query = match query_values(request.uri().query()) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::BAD_REQUEST, "invalid_query"),
    };
    let content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let body = match tokio::time::timeout(
        server.timeout,
        to_bytes(request.into_body(), server.max_body_bytes),
    )
    .await
    {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(_)) => return error(StatusCode::PAYLOAD_TOO_LARGE, "body_limit"),
        Err(_) => return error(StatusCode::REQUEST_TIMEOUT, "body_timeout"),
    };
    let body = if body.is_empty() {
        Value::Nothing
    } else {
        if content_type != "application/json" {
            return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "json_required");
        }
        match std::str::from_utf8(&body)
            .ok()
            .and_then(|s| formats::parse_json(s).ok())
        {
            Some(v) => v,
            None => return error(StatusCode::BAD_REQUEST, "invalid_json"),
        }
    };
    if let Some(schema) = &route.body_schema {
        if core::check_schema(&body, schema).is_err() {
            return error(StatusCode::UNPROCESSABLE_ENTITY, "body_schema");
        }
    }
    let input = map([
        ("method", Value::text(method.as_str())),
        ("path", Value::text(path)),
        ("params", params),
        ("query", query),
        ("body", body),
        ("identity", principal),
        ("request_id", Value::text(request_id.to_string())),
    ]);
    let srv = server.clone();
    struct Cancel(Arc<AtomicBool>);
    impl Drop for Cancel {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    let _guard = Cancel(cancelled.clone());
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let route = &srv.routes[index];
        let limits = Limits {
            max_host_calls: 8,
            max_steps: 250_000,
            ..Limits::default()
        };
        let execution = if let Some(policy) = &route.host_policy {
            let mut host = HostRuntime::load(policy)?;
            core::execute_function_controlled(
                &srv.program,
                &route.handler,
                vec![input],
                limits,
                &mut host,
                Some(&cancelled),
            )
        } else {
            core::execute_function_controlled(
                &srv.program,
                &route.handler,
                vec![input],
                limits,
                &mut DeniedHost,
                Some(&cancelled),
            )
        }
        .map_err(|_| "handler execution failed")?;
        encode_response(&execution.return_value, route.response_schema.as_ref())
    });
    // The permit belongs to the blocking task, so a timed-out operation cannot
    // release capacity early. Existing host I/O retains its own time limits.
    match tokio::time::timeout(server.timeout, task).await {
        Ok(Ok(Ok(response))) => response,
        Ok(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "handler_failed"),
        Err(_) => error(StatusCode::GATEWAY_TIMEOUT, "handler_timeout"),
    }
}
