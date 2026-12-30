//! Create-only offline installable web bundle. No network publication.
use crate::{
    app::{api::ApiPolicy, bundle, platform::PlatformPolicy},
    core::ir::Program,
    package, Diagnostic,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, path::Path};
const WORKER: &str = r#"const prefix="alpha-pwa-"+encodeURIComponent(self.registration.scope)+"-";
const cacheName=prefix+"ALPHA_HASH";
const assets=["./","./index.html","./manifest.webmanifest","./icon-192.png","./icon-512.png"].map(p=>new URL(p,self.registration.scope).href);
self.addEventListener("install",e=>e.waitUntil(caches.open(cacheName).then(c=>c.addAll(assets)).then(()=>self.skipWaiting())));
self.addEventListener("activate",e=>e.waitUntil(caches.keys().then(keys=>Promise.all(keys.filter(k=>k.startsWith(prefix)&&k!==cacheName).map(k=>caches.delete(k)))).then(()=>self.clients.claim())));
self.addEventListener("fetch",e=>{
 if(e.request.method!=="GET")return;
 const u=new URL(e.request.url);
 if(u.origin!==self.location.origin)return;
 if(assets.includes(u.href)){e.respondWith(caches.open(cacheName).then(c=>c.match(u.href)).then(r=>r||fetch(e.request)));}
 else if(e.request.mode==="navigate"&&u.href.startsWith(self.registration.scope)){e.respondWith(fetch(e.request).catch(()=>caches.open(cacheName).then(c=>c.match(new URL("./index.html",self.registration.scope).href))));}
});"#;
pub fn export(
    program: Program,
    wasm: &[u8],
    storage: bool,
    platform: &PlatformPolicy,
    destination: &Path,
) -> Result<(), Diagnostic> {
    let name = program.name().chars().take(48).collect::<String>();
    let html = bundle::build_options(
        program,
        wasm,
        storage,
        &ApiPolicy::default(),
        true,
        platform,
    )?;
    let html=html.replacen("script-src","worker-src 'self'; manifest-src 'self'; script-src 'self'",1).replace("img-src data:;","img-src data: 'self';").replace("</head>","<link rel=\"manifest\" href=\"./manifest.webmanifest\"></head>").replace("</body>","<script>if('serviceWorker' in navigator && location.protocol!=='file:')navigator.serviceWorker.register('./sw.js').catch(()=>{});</script></body>");
    let manifest=serde_json::json!({"name":name,"short_name":"Alpha","start_url":"./","scope":"./","display":"standalone","background_color":"#FFFFFF","theme_color":"#0D625C","icons":[{"src":"icon-192.png","sizes":"192x192","type":"image/png"},{"src":"icon-512.png","sizes":"512x512","type":"image/png"}]}).to_string();
    let worker = WORKER.replace("ALPHA_HASH", &package::sha256(html.as_bytes()));
    fs::create_dir(destination)
        .map_err(|_| Diagnostic::new(1, "PWA output directory must be new"))?;
    let result = (|| {
        for (name, data) in [
            ("index.html", html.into_bytes()),
            ("manifest.webmanifest", manifest.into_bytes()),
            ("sw.js", worker.into_bytes()),
            (
                "icon-192.png",
                STANDARD
                    .decode(include_str!("icons/pwa192.b64"))
                    .map_err(|_| Diagnostic::new(1, "invalid bundled icon"))?,
            ),
            (
                "icon-512.png",
                STANDARD
                    .decode(include_str!("icons/pwa512.b64"))
                    .map_err(|_| Diagnostic::new(1, "invalid bundled icon"))?,
            ),
        ] {
            package::write_new(&destination.join(name), &data)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(destination);
    }
    result
}
