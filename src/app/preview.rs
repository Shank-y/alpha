//! Explicit local development preview. Source and Wasm are caller-selected;
//! reload is loopback-only. Never publishes an app or grants external host I/O.
use crate::{core, package};
use axum::{
    extract::State,
    http::{header, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
struct Preview {
    source: PathBuf,
    wasm: Vec<u8>,
}
fn read(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take((limit + 1) as u64).read_to_end(&mut bytes))
        .map_err(|_| "preview input unavailable")?;
    if bytes.len() > limit {
        return Err("preview input exceeds limit".into());
    }
    Ok(bytes)
}
const RELOAD: &str = r#"<script>(async()=>{let previous=ALPHA_INITIAL_REVISION;setInterval(async()=>{try{const r=await fetch("/__alpha_revision",{cache:"no-store"});const v=await r.text();if(previous!==null&&v!==previous)location.reload();previous=v;}catch(_){}},800)})()</script>"#;
fn escaped(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
async fn revision(State(p): State<Arc<Preview>>) -> impl IntoResponse {
    let revision = read(&p.source, 1_048_576)
        .map(|s| package::sha256(&s))
        .unwrap_or_else(|_| "missing".into());
    ([(header::CACHE_CONTROL, "no-store")], revision)
}
async fn index(State(p): State<Arc<Preview>>) -> impl IntoResponse {
    let source = read(&p.source, 1_048_576);
    let revision = source
        .as_ref()
        .map(|s| package::sha256(s))
        .unwrap_or_else(|_| "missing".into());
    let reload = RELOAD.replace(
        "ALPHA_INITIAL_REVISION",
        &serde_json::to_string(&revision).unwrap(),
    );
    let build = (|| -> Result<String, String> {
        let source = source?;
        let program = core::compile(
            std::str::from_utf8(&source).map_err(|_| "preview source must be UTF-8")?,
        )
        .map_err(|d| d.to_string())?;
        super::bundle::build(program, &p.wasm, false).map_err(|d| d.to_string())
    })();
    let html=match build{
        Ok(html)=>html.replacen("script-src","connect-src 'self'; script-src",1).replace("</body>",&format!("{reload}</body>")),
        Err(e)=>format!("<!doctype html><meta charset=utf-8><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; connect-src 'self'; script-src 'unsafe-inline'\"><h1>Alpha preview error</h1><pre>{}</pre>{reload}",escaped(&e)),
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
}
pub async fn serve(source: &Path, wasm: &Path, bind: std::net::SocketAddr) -> Result<(), String> {
    if !bind.ip().is_loopback() {
        return Err("preview is loopback-only".into());
    }
    let p = Arc::new(Preview {
        source: source.canonicalize().map_err(|_| "source unavailable")?,
        wasm: read(wasm, 4_194_304)?,
    });
    let router = Router::new()
        .route("/", get(index))
        .route("/__alpha_revision", get(revision))
        .with_state(p);
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|_| "preview bind failed")?;
    eprintln!(
        "Alpha preview listening on {}",
        listener
            .local_addr()
            .map_err(|_| "preview address unavailable")?
    );
    axum::serve(listener, router)
        .await
        .map_err(|_| "preview failed".into())
}
