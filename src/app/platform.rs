use crate::Diagnostic;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformPolicy {
    #[serde(default)]
    mode: String,
    #[serde(default)]
    capabilities: BTreeMap<String, String>,
}
impl PlatformPolicy {
    pub fn load(path: &Path) -> Result<Self, Diagnostic> {
        let bytes =
            std::fs::read(path).map_err(|_| Diagnostic::new(1, "platform policy unavailable"))?;
        if bytes.len() > 65536 {
            return Err(Diagnostic::new(1, "platform policy size limit"));
        }
        let p: Self = serde_json::from_slice(&bytes)
            .map_err(|_| Diagnostic::new(1, "invalid platform policy"))?;
        p.validate()?;
        Ok(p)
    }
    pub(super) fn validate(&self) -> Result<(), Diagnostic> {
        if !matches!(self.mode.as_str(), "" | "simulator" | "desktop" | "mobile")
            || self.capabilities.len() > 16
            || self.capabilities.iter().any(|(k, v)| {
                !super::id(k)
                    || !matches!(
                        v.as_str(),
                        "camera.capture"
                            | "storage.pick_text"
                            | "notification.show"
                            | "dialog.message"
                            | "menu.event"
                    )
            })
        {
            return Err(Diagnostic::new(1, "invalid platform capability grant"));
        }
        if self.mode.is_empty() && !self.capabilities.is_empty() {
            return Err(Diagnostic::new(
                1,
                "platform grants require an explicit mode",
            ));
        }
        Ok(())
    }
    pub(super) fn mode(&self) -> &str {
        &self.mode
    }
}

/// Generate an isolated desktop shell or a mobile project for a platform SDK.
/// Mobile deliberately executes in simulator mode until a native adapter is supplied.
pub fn export(
    kind: &str,
    program: crate::core::ir::Program,
    wasm: &[u8],
    policy: &PlatformPolicy,
    output: &Path,
) -> Result<(), Diagnostic> {
    use crate::{
        app::{api::ApiPolicy, bundle},
        package,
    };
    use std::fs;
    policy.validate()?;
    let desktop = kind == "desktop";
    if (desktop && policy.mode() != "desktop")
        || (!desktop && (kind != "mobile" || policy.mode() != "simulator"))
    {
        return Err(Diagnostic::new(
            1,
            "desktop requires desktop mode; mobile requires simulator mode",
        ));
    }
    let html = bundle::build_options(program, wasm, false, &ApiPolicy::default(), true, policy)?;
    fs::create_dir(output)
        .map_err(|_| Diagnostic::new(1, "platform output directory must be new"))?;
    let result = (|| {
        if desktop {
            let manifest = serde_json::json!({"name":"alpha-desktop-app","version":"0.1.0","private":true,"main":"main.cjs","scripts":{"start":"electron ."},"devDependencies":{"electron":"45.8.2"}});
            let policy = serde_json::to_vec(policy)
                .map_err(|_| Diagnostic::new(1, "invalid desktop policy"))?;
            for (name, bytes) in [
                ("index.html", html.into_bytes()),
                ("main.cjs", include_bytes!("desktop-main.cjs").to_vec()),
                (
                    "preload.cjs",
                    include_bytes!("desktop-preload.cjs").to_vec(),
                ),
                ("platform.json", policy),
                ("package.json", manifest.to_string().into_bytes()),
            ] {
                package::write_new(&output.join(name), &bytes)?;
            }
        } else {
            fs::create_dir(output.join("www"))
                .map_err(|_| Diagnostic::new(1, "mobile web directory unavailable"))?;
            package::write_new(&output.join("www/index.html"), html.as_bytes())?;
            let manifest = serde_json::json!({"name":"alpha-mobile-app","version":"0.1.0","private":true,"dependencies":{"@capacitor/core":"9.2.1","@capacitor/android":"9.2.1","@capacitor/ios":"9.2.1"},"devDependencies":{"@capacitor/cli":"9.2.1"}});
            let config = serde_json::json!({"appId":"org.alpha.prototype","appName":"Alpha Prototype","webDir":"www"});
            package::write_new(
                &output.join("package.json"),
                manifest.to_string().as_bytes(),
            )?;
            package::write_new(
                &output.join("capacitor.config.json"),
                config.to_string().as_bytes(),
            )?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(output);
    }
    result
}
