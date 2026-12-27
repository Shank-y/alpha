//! Bounded, loopback-only HTTP application host. Uses Axum/Hyper for HTTP parsing
//! rather than implementing a custom parser. Alpha handlers receive checked
//! request data and explicit caller-held host capabilities, never secrets.
mod auth;
mod download;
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
pub use auth::password_hash;
use axum::{
    body::to_bytes,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        FromRequest, FromRequestParts, Multipart, Request, State,
    },
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use rand::{rngs::OsRng, RngCore};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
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
    #[serde(default)]
    sessions: Option<SessionConfig>,
    #[serde(default)]
    config: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    audit: bool,
    #[serde(default)]
    client_html: Option<PathBuf>,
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
    #[serde(default)]
    bearer_env: Option<String>,
    #[serde(default)]
    password_hash_env: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionConfig {
    ttl_seconds: u64,
    max_sessions: usize,
    #[serde(default)]
    database: Option<PathBuf>,
    #[serde(default)]
    postgres_url_env: Option<String>,
    #[serde(default)]
    allow_loopback_plaintext: bool,
}
#[derive(Clone)]
struct Principal {
    id: String,
    role: String,
}
struct Session {
    principal: Principal,
    expires: Instant,
}
struct Identity {
    id: String,
    role: String,
    secret: Option<Vec<u8>>,
    password_hash: Option<String>,
    credential: [u8; 32],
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
    #[serde(default)]
    config: Vec<String>,
    #[serde(default)]
    multipart_fields: Vec<String>,
    #[serde(default)]
    idempotent: bool,
    #[serde(default)]
    websocket: bool,
    #[serde(default)]
    download: Option<download::Grant>,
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
    config: Value,
    multipart_fields: BTreeSet<String>,
    idempotent: bool,
    websocket: bool,
    download: Option<download::Grant>,
}
struct Counters {
    requests: AtomicU64,
    failed: AtomicU64,
}
pub struct Server {
    program: Program,
    routes: Vec<Route>,
    identities: Vec<Identity>,
    session_config: Option<SessionConfig>,
    sessions: Mutex<BTreeMap<[u8; 32], Session>>,
    session_store: Option<auth::Store>,
    password_throttle: Mutex<auth::Throttle>,
    dummy_password_hash: Option<String>,
    audit: bool,
    client_html: Option<axum::body::Bytes>,
    idempotency: Mutex<BTreeMap<String, Replay>>,
    max_body_bytes: usize,
    timeout: Duration,
    slots: Arc<Semaphore>,
    counters: Counters,
}
#[derive(Clone)]
struct Encoded {
    status: StatusCode,
    body: String,
    headers: HeaderMap,
    download: Option<(Vec<u8>, download::Grant)>,
}
impl Encoded {
    fn response(self) -> Response {
        if let Some((bytes, grant)) = self.download {
            let mut response = (self.status, bytes).into_response();
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(grant.mime()));
            response.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&format!("attachment; filename=\"{}\"", grant.filename))
                    .expect("validated filename"),
            );
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response.headers_mut().insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            response
        } else {
            respond(self.status, self.body, self.headers)
        }
    }
}
struct Replay {
    fingerprint: [u8; 32],
    outcome: Option<Encoded>,
    finished: bool,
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
        if cfg.sessions.as_ref().is_some_and(|v| {
            !(60..=3600).contains(&v.ttl_seconds) || !(1..=1024).contains(&v.max_sessions)
        }) {
            return Err("invalid session bounds".into());
        }
        if cfg.config.len() > 64
            || cfg.config.iter().any(|(k, v)| {
                !key(k)
                    || !matches!(
                        v,
                        serde_json::Value::String(_)
                            | serde_json::Value::Bool(_)
                            | serde_json::Value::Number(_)
                            | serde_json::Value::Null
                    )
                    || v.to_string().len() > 1024
            })
        {
            return Err("config requires bounded nonsecret scalar aliases".into());
        }
        let client_html = if let Some(rel) = &cfg.client_html {
            if rel.is_absolute()
                || rel.extension().and_then(|v| v.to_str()) != Some("html")
                || rel
                    .components()
                    .any(|c| !matches!(c, std::path::Component::Normal(_)))
            {
                return Err(
                    "client bundle must be an explicitly granted relative HTML file".into(),
                );
            }
            let file =
                std::fs::canonicalize(root.join(rel)).map_err(|_| "client bundle unavailable")?;
            let meta = std::fs::metadata(&file).map_err(|_| "client bundle unavailable")?;
            if !file.starts_with(root) || !meta.is_file() || meta.len() > 5_000_000 {
                return Err("client bundle exceeds grant or size limit".into());
            }
            Some(axum::body::Bytes::from(
                std::fs::read(file).map_err(|_| "client bundle unavailable")?,
            ))
        } else {
            None
        };
        let mut identities = Vec::new();
        let mut ids = BTreeSet::new();
        let mut roles = BTreeSet::new();
        for i in cfg.identities {
            if !key(&i.id) || !key(&i.role) || !ids.insert(i.id.clone()) {
                return Err("invalid identity configuration".into());
            }
            let (secret, password_hash, credential) = match (i.bearer_env, i.password_hash_env) {
                (Some(env), None) if key(&env) => {
                    let secret = std::env::var(&env)
                        .map_err(|_| "configured bearer secret unavailable")?
                        .into_bytes();
                    if !(32..=256).contains(&secret.len())
                        || secret.iter().any(|b| !(33..=126).contains(b))
                        || identities
                            .iter()
                            .any(|old: &Identity| old.secret.as_ref() == Some(&secret))
                    {
                        return Err("invalid or duplicate configured bearer secret".into());
                    }
                    let fingerprint = token_hash(&secret);
                    (Some(secret), None, fingerprint)
                }
                (None, Some(env)) if key(&env) => {
                    let hash =
                        std::env::var(&env).map_err(|_| "configured password hash unavailable")?;
                    auth::validate_hash(&hash)?;
                    let fingerprint = token_hash(hash.as_bytes());
                    (None, Some(hash), fingerprint)
                }
                _ => {
                    return Err(
                        "identity requires exactly one bearer or password hash env alias".into(),
                    )
                }
            };
            roles.insert(i.role.clone());
            identities.push(Identity {
                id: i.id,
                role: i.role,
                secret,
                password_hash,
                credential,
            });
        }
        let dummy_password_hash = if identities.iter().any(|i| i.password_hash.is_some()) {
            if cfg.sessions.is_none() {
                return Err("password identities require sessions".into());
            }
            Some(auth::password_hash(
                "Alpha password dummy verification only",
            )?)
        } else {
            None
        };
        let session_store = if let Some(cfg) = &cfg.sessions {
            match (&cfg.database, &cfg.postgres_url_env) {
                (Some(path), None) if !cfg.allow_loopback_plaintext => {
                    Some(auth::Store::load(root, path)?)
                }
                (None, Some(env)) => {
                    Some(auth::Store::postgres(env, cfg.allow_loopback_plaintext)?)
                }
                (None, None) if !cfg.allow_loopback_plaintext => None,
                _ => return Err("select only one session database".into()),
            }
        } else {
            None
        };
        let mut routes: Vec<Route> = Vec::new();
        for r in cfg.routes {
            let method = Method::from_bytes(r.method.as_bytes()).map_err(|_| "invalid method")?;
            if r.websocket
                && (method != Method::GET || r.idempotent || !r.multipart_fields.is_empty())
            {
                return Err("WebSocket routes require GET without HTTP-only options".into());
            }
            if let Some(grant) = &r.download {
                grant.validate()?;
                if r.websocket || r.idempotent || r.roles.is_empty() || method != Method::POST {
                    return Err(
                        "download requires authenticated POST without replay or WebSocket".into(),
                    );
                }
            }
            if r.idempotent && method == Method::GET {
                return Err("idempotent replay applies to configured mutation routes".into());
            }
            if !matches!(
                method,
                Method::GET | Method::POST | Method::PUT | Method::PATCH | Method::DELETE
            ) {
                return Err("unsupported method".into());
            }
            let pattern = parse_pattern(&r.path)?;
            if (r.path == "/" && client_html.is_some())
                || r.path == "/health"
                || r.path == "/metrics"
                || r.path == "/session"
                || r.path == "/session/password"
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
            let mut route_config = BTreeMap::new();
            for name in &r.config {
                let value = cfg.config.get(name).ok_or("unknown route config alias")?;
                if route_config
                    .insert(
                        Arc::from(name.as_str()),
                        formats::parse_json(&value.to_string())?,
                    )
                    .is_some()
                {
                    return Err("duplicate route config alias".into());
                }
            }
            let multipart_fields = r.multipart_fields.into_iter().collect::<BTreeSet<_>>();
            if multipart_fields.len() > 16 || multipart_fields.iter().any(|name| !key(name)) {
                return Err("invalid multipart field grant".into());
            }
            routes.push(Route {
                method,
                pattern,
                handler,
                roles: r.roles.into_iter().collect(),
                body_schema: contract(r.body_schema)?,
                response_schema: contract(r.response_schema)?,
                host_policy,
                config: Value::map(route_config),
                multipart_fields,
                idempotent: r.idempotent,
                websocket: r.websocket,
                download: r.download,
            });
        }
        Ok(Self {
            program,
            routes,
            identities,
            session_config: cfg.sessions,
            sessions: Mutex::new(BTreeMap::new()),
            session_store,
            password_throttle: Mutex::new(auth::Throttle::default()),
            dummy_password_hash,
            audit: cfg.audit,
            client_html,
            idempotency: Mutex::new(BTreeMap::new()),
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
fn bearer(headers: &HeaderMap) -> Option<&[u8]> {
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
    Some(token)
}
fn static_auth(server: &Server, token: &[u8]) -> Option<Principal> {
    server
        .identities
        .iter()
        .find(|i| {
            i.secret
                .as_ref()
                .is_some_and(|s| bool::from(s.as_slice().ct_eq(token)))
        })
        .map(|i| Principal {
            id: i.id.clone(),
            role: i.role.clone(),
        })
}
fn token_hash(token: &[u8]) -> [u8; 32] {
    Sha256::digest(token).into()
}
fn authenticate_sync(server: &Server, headers: &HeaderMap) -> Option<Principal> {
    let token = bearer(headers)?;
    let key = token_hash(token);
    if let Some(store) = &server.session_store {
        if let Ok(Some((id, credential))) = store.get(&key) {
            return server
                .identities
                .iter()
                .find(|i| i.id == id && bool::from(i.credential.as_slice().ct_eq(&credential)))
                .map(|i| Principal {
                    id: i.id.clone(),
                    role: i.role.clone(),
                });
        }
    } else if let Ok(mut sessions) = server.sessions.lock() {
        if let Some(principal) = auth::memory_get(&mut sessions, &key) {
            return Some(principal);
        }
    }
    static_auth(server, token)
}
async fn authenticate(server: &Arc<Server>, headers: &HeaderMap) -> Option<Principal> {
    let server = server.clone();
    let headers = headers.clone();
    tokio::task::spawn_blocking(move || authenticate_sync(&server, &headers))
        .await
        .ok()
        .flatten()
}
fn new_session(server: &Server, principal: Principal) -> Response {
    let Some(cfg) = &server.session_config else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    let Some(identity) = server.identities.iter().find(|i| i.id == principal.id) else {
        return error(StatusCode::UNAUTHORIZED, "authentication_required");
    };
    let mut bytes = [0u8; 32];
    if OsRng.try_fill_bytes(&mut bytes).is_err() {
        return error(StatusCode::SERVICE_UNAVAILABLE, "entropy_unavailable");
    }
    let generated = format!(
        "alpha_session_{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    );
    let key = token_hash(generated.as_bytes());
    if let Some(store) = &server.session_store {
        match store.put(
            &key,
            &principal,
            &identity.credential,
            cfg.ttl_seconds,
            cfg.max_sessions,
        ) {
            Ok(true) => {}
            Ok(false) => return error(StatusCode::SERVICE_UNAVAILABLE, "session_limit"),
            Err(_) => return error(StatusCode::SERVICE_UNAVAILABLE, "session_unavailable"),
        }
    } else {
        let Ok(mut sessions) = server.sessions.lock() else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "session_unavailable");
        };
        sessions.retain(|_, s| s.expires > Instant::now());
        if sessions.len() >= cfg.max_sessions {
            return error(StatusCode::SERVICE_UNAVAILABLE, "session_limit");
        }
        sessions.insert(
            key,
            Session {
                principal,
                expires: Instant::now() + Duration::from_secs(cfg.ttl_seconds),
            },
        );
    }
    respond(
        StatusCode::CREATED,
        serde_json::json!({"token":generated,"expires_in":cfg.ttl_seconds}).to_string(),
        HeaderMap::new(),
    )
}
fn session_request(server: &Server, request: &Request) -> Response {
    if server.session_config.is_none() {
        return error(StatusCode::NOT_FOUND, "not_found");
    }
    let Some(token) = bearer(request.headers()) else {
        return error(StatusCode::UNAUTHORIZED, "authentication_required");
    };
    if request.method() == Method::DELETE {
        let key = token_hash(token);
        let removed = if let Some(store) = &server.session_store {
            store.revoke(&key)
        } else if let Ok(mut sessions) = server.sessions.lock() {
            sessions.retain(|_, s| s.expires > Instant::now());
            Ok(sessions.remove(&key).is_some())
        } else {
            Err("session unavailable".into())
        };
        return match removed {
            Ok(true) => respond(
                StatusCode::OK,
                "{\"revoked\":true}".into(),
                HeaderMap::new(),
            ),
            Ok(false) => error(StatusCode::UNAUTHORIZED, "session_required"),
            Err(_) => error(StatusCode::SERVICE_UNAVAILABLE, "session_unavailable"),
        };
    }
    if request.method() != Method::POST {
        return error(StatusCode::METHOD_NOT_ALLOWED, "method");
    }
    let Some(principal) = static_auth(server, token) else {
        return error(StatusCode::UNAUTHORIZED, "authentication_required");
    };
    new_session(server, principal)
}
async fn password_session(server: &Arc<Server>, request: Request) -> Response {
    if request.method() != Method::POST {
        return error(StatusCode::METHOD_NOT_ALLOWED, "method");
    }
    let Some(dummy) = server.dummy_password_hash.as_ref() else {
        return error(StatusCode::NOT_FOUND, "not_found");
    };
    if request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        != Some("application/json")
    {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "json_required");
    }
    let Ok(permit) = server.slots.clone().try_acquire_owned() else {
        return error(StatusCode::SERVICE_UNAVAILABLE, "busy");
    };
    let Ok(Ok(data)) =
        tokio::time::timeout(server.timeout, to_bytes(request.into_body(), 2048)).await
    else {
        return error(StatusCode::BAD_REQUEST, "invalid_credentials");
    };
    let Ok(raw) = std::str::from_utf8(&data) else {
        return error(StatusCode::BAD_REQUEST, "invalid_credentials");
    };
    let Ok(value) = formats::parse_json(raw) else {
        return error(StatusCode::BAD_REQUEST, "invalid_credentials");
    };
    let Ok(body) = mapping(&value) else {
        return error(StatusCode::BAD_REQUEST, "invalid_credentials");
    };
    let Some(user) = body.get("user").and_then(|v| string(v).ok()) else {
        return error(StatusCode::BAD_REQUEST, "invalid_credentials");
    };
    let Some(password) = body.get("password").and_then(|v| string(v).ok()) else {
        return error(StatusCode::BAD_REQUEST, "invalid_credentials");
    };
    if body.len() != 2 || !key(user) || !(1..=256).contains(&password.len()) {
        return error(StatusCode::BAD_REQUEST, "invalid_credentials");
    }
    let principal = server
        .identities
        .iter()
        .find(|i| i.id == user && i.password_hash.is_some());
    let allowed = server
        .password_throttle
        .lock()
        .ok()
        .is_some_and(|mut l| l.take(if principal.is_some() { user } else { "" }));
    if !allowed {
        return error(StatusCode::TOO_MANY_REQUESTS, "login_rate_limit");
    }
    let hash = principal
        .and_then(|i| i.password_hash.as_ref())
        .unwrap_or(dummy)
        .clone();
    let selected = principal.map(|i| Principal {
        id: i.id.clone(),
        role: i.role.clone(),
    });
    let password = password.as_bytes().to_vec();
    let ok = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        auth::verify(&hash, &password)
    })
    .await
    .unwrap_or(false);
    if ok {
        if let Some(principal) = selected {
            let srv = server.clone();
            return tokio::task::spawn_blocking(move || new_session(&srv, principal))
                .await
                .unwrap_or_else(|_| error(StatusCode::SERVICE_UNAVAILABLE, "session_unavailable"));
        }
    }
    error(StatusCode::UNAUTHORIZED, "authentication_required")
}
async fn parse_multipart(
    content_type: &str,
    body: axum::body::Bytes,
    fields: &BTreeSet<String>,
) -> Result<Value> {
    if fields.is_empty() {
        return Err("multipart disabled".into());
    }
    let req = Request::builder()
        .header(header::CONTENT_TYPE, content_type)
        .body(axum::body::Body::from(body))
        .map_err(|_| "invalid multipart")?;
    let mut upload = Multipart::from_request(req, &())
        .await
        .map_err(|_| "invalid multipart")?;
    let mut output = BTreeMap::new();
    while let Some(field) = upload
        .next_field()
        .await
        .map_err(|_| "invalid multipart field")?
    {
        let name = field
            .name()
            .ok_or("missing multipart field name")?
            .to_owned();
        if !fields.contains(&name) || output.contains_key(name.as_str()) {
            return Err("unknown or duplicate multipart field".into());
        }
        let filename = field.file_name().map(str::to_owned);
        let mime = field
            .content_type()
            .map(str::to_owned)
            .unwrap_or_else(|| "application/octet-stream".into());
        let bytes = field.bytes().await.map_err(|_| "multipart read failed")?;
        let value = if let Some(filename) = filename {
            if filename.is_empty()
                || filename.len() > 128
                || filename.contains(['/', '\\', '\0'])
                || filename == "."
                || filename == ".."
                || !matches!(
                    mime.as_str(),
                    "text/plain"
                        | "text/csv"
                        | "application/json"
                        | "image/jpeg"
                        | "image/png"
                        | "application/octet-stream"
                        | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                )
            {
                return Err("unsupported upload metadata".into());
            }
            map([
                ("filename", Value::text(filename)),
                ("content_type", Value::text(mime)),
                ("bytes", Value::Integer(bytes.len() as i64)),
                ("data_base64", Value::text(STANDARD.encode(bytes))),
            ])
        } else {
            Value::text(std::str::from_utf8(&bytes).map_err(|_| "multipart text must be UTF-8")?)
        };
        output.insert(Arc::from(name.as_str()), value);
    }
    Ok(Value::map(output))
}
fn encode_response(
    v: &Value,
    schema: Option<&Value>,
    download: Option<&download::Grant>,
) -> Result<Encoded> {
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
    if let Some(grant) = download.filter(|_| status.is_success()) {
        if !headers.is_empty() {
            return Err("download headers are policy-controlled".into());
        }
        return Ok(Encoded {
            status,
            body: String::new(),
            headers,
            download: Some((grant.render(body)?, grant.clone())),
        });
    }
    let encoded = formats::to_json(body)?;
    Ok(Encoded {
        status,
        body: string(&encoded)?.to_owned(),
        headers,
        download: None,
    })
}
async fn handle(State(server): State<Arc<Server>>, request: Request) -> Response {
    let method = request.method().clone();
    let start = Instant::now();
    let response = dispatch(&server, request).await;
    if server.audit {
        eprintln!(
            "{}",
            serde_json::json!({"event":"request","method":method.as_str(),"status":response.status().as_u16(),"elapsed_ms":start.elapsed().as_millis()})
        );
    }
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
    if request.method() == Method::GET && request.uri().path() == "/" {
        if let Some(html) = &server.client_html {
            let mut r = (StatusCode::OK, html.clone()).into_response();
            r.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            r.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            r.headers_mut().insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            return r;
        }
    }
    if request.method() == Method::GET && request.uri().path() == "/health" {
        return respond(StatusCode::OK, "{\"ok\":true}".into(), HeaderMap::new());
    }
    // Metrics intentionally expose only aggregate counters, no user data.
    if request.method() == Method::GET && request.uri().path() == "/metrics" {
        return respond(StatusCode::OK,serde_json::json!({"requests":request_id,"failed":server.counters.failed.load(Ordering::Relaxed)}).to_string(),HeaderMap::new());
    }
    if request.uri().path() == "/session/password" {
        return password_session(server, request).await;
    }
    if request.uri().path() == "/session" {
        let Ok(permit) = server.slots.clone().try_acquire_owned() else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "busy");
        };
        let srv = server.clone();
        return tokio::task::spawn_blocking(move || {
            let _permit = permit;
            session_request(&srv, &request)
        })
        .await
        .unwrap_or_else(|_| error(StatusCode::SERVICE_UNAVAILABLE, "session_unavailable"));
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
    let identity = authenticate(server, request.headers()).await;
    if !route.roles.is_empty() {
        let Some(i) = identity.as_ref() else {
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
    let replay_header = request
        .headers()
        .get("idempotency-key")
        .and_then(|h| h.to_str().ok())
        .map(str::to_owned);
    if route.idempotent
        && (request.headers().get_all("idempotency-key").iter().count() != 1
            || !replay_header.as_deref().is_some_and(key))
    {
        return error(StatusCode::BAD_REQUEST, "idempotency_key_required");
    }
    let query = match query_values(request.uri().query()) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::BAD_REQUEST, "invalid_query"),
    };
    if route.websocket {
        if !allowed_ws_origin(request.headers()) {
            return error(StatusCode::FORBIDDEN, "origin_denied");
        }
        let headers = request.headers().clone();
        let (mut parts, _) = request.into_parts();
        let upgrade = match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
            Ok(v) => v,
            Err(_) => return error(StatusCode::BAD_REQUEST, "websocket_upgrade_required"),
        };
        let srv = server.clone();
        let max = server.max_body_bytes;
        return upgrade
            .max_message_size(max)
            .max_frame_size(max)
            .on_upgrade(move |socket| {
                websocket_loop(
                    socket,
                    srv,
                    index,
                    headers,
                    path,
                    params,
                    query,
                    Arc::new(permit),
                    request_id,
                )
            });
    }
    let full_content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let content_type = full_content_type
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
    } else if content_type == "multipart/form-data" {
        match parse_multipart(&full_content_type, body, &route.multipart_fields).await {
            Ok(v) => v,
            Err(_) => return error(StatusCode::BAD_REQUEST, "invalid_multipart"),
        }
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
    let replay_key = if route.idempotent {
        let who = mapping(&principal)
            .ok()
            .and_then(|m| m.get("id"))
            .and_then(|v| string(v).ok())
            .unwrap_or("anonymous");
        let key = format!("{index}:{who}:{}", replay_header.as_deref().unwrap());
        let fingerprint_input = map([
            ("path", Value::text(path.as_str())),
            ("params", params.clone()),
            ("query", query.clone()),
            ("body", body.clone()),
        ]);
        let digest = match formats::to_json(&fingerprint_input) {
            Ok(Value::Text(s)) => token_hash(s.as_bytes()),
            _ => return error(StatusCode::BAD_REQUEST, "idempotency_fingerprint"),
        };
        let Ok(mut replay) = server.idempotency.lock() else {
            return error(StatusCode::SERVICE_UNAVAILABLE, "idempotency_unavailable");
        };
        if let Some(old) = replay.get(&key) {
            if old.fingerprint != digest {
                return error(StatusCode::CONFLICT, "idempotency_conflict");
            }
            if let Some(saved) = old.outcome.clone() {
                return saved.response();
            }
            return error(
                StatusCode::CONFLICT,
                if old.finished {
                    "idempotency_already_executed"
                } else {
                    "idempotency_in_progress"
                },
            );
        }
        if replay.len() >= 256 {
            return error(StatusCode::SERVICE_UNAVAILABLE, "idempotency_limit");
        }
        replay.insert(
            key.clone(),
            Replay {
                fingerprint: digest,
                outcome: None,
                finished: false,
            },
        );
        Some(key)
    } else {
        None
    };
    let input = map([
        ("method", Value::text(method.as_str())),
        ("path", Value::text(path)),
        ("params", params),
        ("query", query),
        ("body", body),
        ("identity", principal),
        ("request_id", Value::text(request_id.to_string())),
        ("config", route.config.clone()),
    ]);
    match invoke_handler(server, index, input, Arc::new(permit), replay_key).await {
        Ok(response) => response.response(),
        Err((status, code)) => error(status, code),
    }
}
async fn invoke_handler(
    server: &Arc<Server>,
    index: usize,
    input: Value,
    permit: Arc<tokio::sync::OwnedSemaphorePermit>,
    replay_key: Option<String>,
) -> std::result::Result<Encoded, (StatusCode, &'static str)> {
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
        let outcome = (|| -> Result<Encoded> {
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
            encode_response(
                &execution.return_value,
                route.response_schema.as_ref(),
                route.download.as_ref(),
            )
        })();
        if let Some(key) = replay_key {
            if let Ok(mut replay) = srv.idempotency.lock() {
                if let Some(entry) = replay.get_mut(&key) {
                    entry.finished = true;
                    entry.outcome = outcome
                        .as_ref()
                        .ok()
                        .filter(|r| r.body.len() <= 32768)
                        .cloned();
                }
            }
        }
        outcome
    });
    // The permit belongs to the blocking task, so a timed-out operation cannot
    // release capacity early. Existing host I/O retains its own time limits.
    match tokio::time::timeout(server.timeout, task).await {
        Ok(Ok(Ok(response))) => Ok(response),
        Ok(_) => Err((StatusCode::INTERNAL_SERVER_ERROR, "handler_failed")),
        Err(_) => Err((StatusCode::GATEWAY_TIMEOUT, "handler_timeout")),
    }
}

fn allowed_ws_origin(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let Ok(origin) = origin.to_str() else {
        return false;
    };
    let Ok(u) = url::Url::parse(origin) else {
        return false;
    };
    if !matches!(u.scheme(), "http" | "https")
        || u.path() != "/"
        || u.query().is_some()
        || u.fragment().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return false;
    }
    let Some(h) = headers.get(header::HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    let Some(host) = u.host_str() else {
        return false;
    };
    let authority = if let Some(port) = u.port() {
        format!("{host}:{port}")
    } else {
        host.to_owned()
    };
    authority == h
        && (host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback()))
}
#[allow(clippy::too_many_arguments)]
async fn websocket_loop(
    mut socket: WebSocket,
    server: Arc<Server>,
    index: usize,
    headers: HeaderMap,
    path: String,
    params: Value,
    query: Value,
    permit: Arc<tokio::sync::OwnedSemaphorePermit>,
    request_id: u64,
) {
    let start = Instant::now();
    for i in 0..128 {
        if start.elapsed() > Duration::from_secs(120) {
            break;
        }
        let message = match tokio::time::timeout(Duration::from_secs(30), socket.recv()).await {
            Ok(Some(Ok(m))) => m,
            _ => break,
        };
        let text_message = match message {
            Message::Text(t) => t,
            Message::Ping(v) => {
                if socket.send(Message::Pong(v)).await.is_err() {
                    break;
                }
                continue;
            }
            Message::Close(_) => break,
            Message::Pong(_) => continue,
            _ => break,
        };
        let route = &server.routes[index];
        let identity = authenticate(&server, &headers).await;
        if !route.roles.is_empty()
            && !identity
                .as_ref()
                .is_some_and(|id| route.roles.contains(&id.role))
        {
            let _ = socket
                .send(Message::Text(
                    "{\"status\":401,\"error\":\"authentication_required\"}".into(),
                ))
                .await;
            break;
        }
        let Ok(body) = formats::parse_json(&text_message) else {
            if socket
                .send(Message::Text(
                    "{\"status\":400,\"error\":\"invalid_json\"}".into(),
                ))
                .await
                .is_err()
            {
                break;
            }
            continue;
        };
        if route
            .body_schema
            .as_ref()
            .is_some_and(|schema| core::check_schema(&body, schema).is_err())
        {
            if socket
                .send(Message::Text(
                    "{\"status\":422,\"error\":\"body_schema\"}".into(),
                ))
                .await
                .is_err()
            {
                break;
            }
            continue;
        }
        let principal = identity
            .map(|id| map([("id", Value::text(id.id)), ("role", Value::text(id.role))]))
            .unwrap_or(Value::Nothing);
        let input = map([
            ("method", Value::text("WS")),
            ("path", Value::text(path.as_str())),
            ("params", params.clone()),
            ("query", query.clone()),
            ("body", body),
            ("identity", principal),
            ("request_id", Value::text(format!("{request_id}-{i}"))),
            ("config", route.config.clone()),
        ]);
        let answer = match invoke_handler(&server, index, input, permit.clone(), None).await {
            Ok(r) => format!("{{\"status\":{},\"body\":{}}}", r.status.as_u16(), r.body),
            Err((status, code)) => {
                serde_json::json!({"status":status.as_u16(),"error":code}).to_string()
            }
        };
        if answer.len() > server.max_body_bytes || socket.send(Message::Text(answer)).await.is_err()
        {
            break;
        }
    }
    let _ = socket.send(Message::Close(None)).await;
}
