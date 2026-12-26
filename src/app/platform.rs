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
