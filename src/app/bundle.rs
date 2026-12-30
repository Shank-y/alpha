//! Build a self-contained HTML document; only the generic DOM adapter is JavaScript.
use crate::{
    app::App,
    core::{bytecode, ir::Program},
    Diagnostic,
};
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i > c.len() {
                '='
            } else {
                ALPHABET[((n >> (18 - i * 6)) & 63) as usize] as char
            });
        }
    }
    out
}
pub fn build(program: Program, wasm: &[u8], storage: bool) -> Result<String, Diagnostic> {
    build_with_api(program, wasm, storage, &super::api::ApiPolicy::default())
}
pub fn build_with_api(
    program: Program,
    wasm: &[u8],
    storage: bool,
    api: &super::api::ApiPolicy,
) -> Result<String, Diagnostic> {
    build_options(
        program,
        wasm,
        storage,
        api,
        false,
        &super::platform::PlatformPolicy::default(),
    )
}
pub fn build_options(
    program: Program,
    wasm: &[u8],
    storage: bool,
    api: &super::api::ApiPolicy,
    ssr: bool,
    platform: &super::platform::PlatformPolicy,
) -> Result<String, Diagnostic> {
    api.validate()?;
    platform.validate()?;
    if storage && api.has_session() {
        return Err(Diagnostic::new(
            1,
            "session API cannot persist browser state",
        ));
    }

    if wasm.len() > 4_194_304 || !wasm.starts_with(b"\0asm\x01\0\0\0") {
        return Err(Diagnostic::new(
            1,
            "expected a version-1 Alpha browser Wasm module",
        ));
    }
    let data = bytecode::encode(&program)?;
    if data.len() > 4_194_304 {
        return Err(Diagnostic::new(
            1,
            "compiled app exceeds browser input limit",
        ));
    }
    let app = App::new(program)?;
    if storage && !app.storage_allowed() {
        return Err(Diagnostic::new(1, "--storage requires APP_VALIDATE"));
    }
    // Program identity isolates persisted versions. This is not a cryptographic boundary.
    let hash = data.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    });
    let (initial, ssr_css) = if ssr {
        super::ssr::render(&app.response()["view"])
    } else {
        (String::new(), String::new())
    };
    let config = serde_json::json!({"api":api,"platform":platform,"storage":if storage{Some(format!("alpha.app.v1.{hash:016x}"))}else{None}});
    let connect = if api.is_empty() {
        ""
    } else {
        "connect-src 'self'; "
    };
    Ok(format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; {connect}script-src 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; img-src data:; media-src data:; base-uri 'none'; form-action 'none'">
<title>Alpha application</title><style>body{{font:16px system-ui;margin:1rem auto;padding:0 1rem;max-width:54rem;color:#182435}}body:has(#alpha-root > .alpha-viewport){{margin:0;padding:0;max-width:none}}body:has(#alpha-root > .alpha-viewport) #alpha-error:empty{{display:none}}.alpha-column,.alpha-section,.alpha-form{{display:flex;flex-direction:column;gap:.5rem}}.alpha-row{{display:flex;flex-wrap:wrap;gap:.5rem}}button,input,select{{font:inherit;padding:.5rem;min-height:2.75rem}}button{{cursor:pointer;min-width:2.75rem}}button:disabled{{cursor:default}}a{{color:#1555a0;text-decoration:underline;display:inline-block;min-height:2.75rem}}a:focus-visible{{outline:3px solid #2563eb;outline-offset:3px}}.alpha-field{{display:flex;flex-direction:column;gap:.25rem}}#alpha-error,.alpha-field-error{{color:#a21b1b}}p,h2{{margin:.25rem 0}}*{{box-sizing:border-box}}button,input,select{{transition-property:background-color,color,box-shadow,opacity}}@keyframes alpha-fade{{from{{opacity:0}}to{{opacity:1}}}}@keyframes alpha-slide{{from{{transform:translateY(8px);opacity:0}}to{{transform:translateY(0);opacity:1}}}}@keyframes alpha-pulse{{0%,100%{{opacity:1}}50%{{opacity:.7}}}}@media(prefers-reduced-motion:reduce){{*{{animation-duration:0ms!important;transition-duration:0ms!important;scroll-behavior:auto!important}}}}img,video,.alpha-scene{{max-width:100%;height:auto}}.alpha-scene{{display:block;touch-action:none}}.alpha-scene:focus-visible{{outline:3px solid #2563eb;outline-offset:3px}}table{{border-collapse:collapse;width:100%}}th,td{{padding:.5rem;text-align:left;border-bottom:1px solid #cbd5e1}}dialog{{border:0;border-radius:12px;max-width:min(90vw,42rem);padding:1.25rem}}dialog::backdrop{{background:#18243588}}button:focus-visible,input:focus-visible,select:focus-visible{{outline:3px solid #2563eb;outline-offset:3px}}</style><style>{ssr_css}</style></head>
<body><main id="alpha-root" aria-label="Alpha application" data-alpha-ready="false">{initial}</main><p id="alpha-error" role="alert"></p>
<script id="alpha-config" type="application/json">{config}</script>
<script id="alpha-program" type="application/octet-stream">{}</script>
<script id="alpha-wasm" type="application/octet-stream">{}</script>
<script>{}</script></body></html>"#,
        base64(&data),
        base64(wasm),
        concat!(include_str!("drawing.js"), "\n", include_str!("browser.js"))
    ))
}
