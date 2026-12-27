use crate::Diagnostic;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    method: String,
    path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    session: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    download: String,
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApiPolicy {
    endpoints: BTreeMap<String, Endpoint>,
}
impl ApiPolicy {
    pub fn load(path: &Path) -> Result<Self, Diagnostic> {
        let meta =
            std::fs::metadata(path).map_err(|_| Diagnostic::new(1, "cannot open API policy"))?;
        if meta.len() > 65536 {
            return Err(Diagnostic::new(1, "API policy size limit"));
        }
        let data = std::fs::read(path).map_err(|_| Diagnostic::new(1, "cannot open API policy"))?;
        let policy: Self =
            serde_json::from_slice(&data).map_err(|_| Diagnostic::new(1, "invalid API policy"))?;
        policy.validate()?;
        Ok(policy)
    }
    pub(super) fn validate(&self) -> Result<(), Diagnostic> {
        if self.endpoints.len() > 32
            || self.endpoints.iter().any(|(k, e)| {
                !super::id(k)
                    || !matches!(
                        e.method.as_str(),
                        "GET" | "POST" | "PUT" | "PATCH" | "DELETE"
                    )
                    || !matches!(
                        e.session.as_str(),
                        "" | "login" | "password-login" | "authenticated" | "logout"
                    )
                    || (e.session == "login" && (e.method != "POST" || e.path != "/session"))
                    || (e.session == "password-login"
                        && (e.method != "POST" || e.path != "/session/password"))
                    || !matches!(e.download.as_str(), "" | "xlsx" | "pdf" | "csv" | "text")
                    || (!e.download.is_empty()
                        && (e.method != "POST" || e.session != "authenticated"))
                    || (e.session == "logout" && (e.method != "DELETE" || e.path != "/session"))
                    || (e.session == "authenticated"
                        && matches!(e.path.as_str(), "/session" | "/session/password"))
                    || !e.path.starts_with('/')
                    || e.path.len() > 512
                    || e.path[1..].split('/').any(|s| {
                        s.is_empty()
                            || !s
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                    })
            })
        {
            return Err(Diagnostic::new(
                1,
                "API endpoints must be bounded exact same-origin paths and approved methods",
            ));
        }
        Ok(())
    }
    pub(super) fn has_session(&self) -> bool {
        self.endpoints.values().any(|e| !e.session.is_empty())
    }
    pub(super) fn is_empty(&self) -> bool {
        self.endpoints.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_grants_are_exact_and_opt_in() {
        let policy: ApiPolicy = serde_json::from_str(
            r#"{"endpoints":{"login":{"method":"POST","path":"/session","session":"login"},"read":{"method":"GET","path":"/api/stock","session":"authenticated"},"logout":{"method":"DELETE","path":"/session","session":"logout"}}}"#,
        ).unwrap();
        assert!(policy.validate().is_ok());
        assert!(policy.has_session());
        for invalid in [
            r#"{"endpoints":{"a":{"method":"GET","path":"/session","session":"login"}}}"#,
            r#"{"endpoints":{"a":{"method":"POST","path":"/api/stock","session":"login"}}}"#,
            r#"{"endpoints":{"a":{"method":"POST","path":"/session","session":"authenticated"}}}"#,
            r#"{"endpoints":{"a":{"method":"GET","path":"/session","session":"logout"}}}"#,
            r#"{"endpoints":{"a":{"method":"GET","path":"/test","session":"anything"}}}"#,
        ] {
            let invalid: ApiPolicy = serde_json::from_str(invalid).unwrap();
            assert!(invalid.validate().is_err());
        }
        assert!(!ApiPolicy::default().has_session());
    }
}
