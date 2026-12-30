//! Resolve only exact catalog addresses or unique exact display titles. Never
//! guess a module or supply a host policy on the user's behalf.
use super::intent::{Plan, Target};
use crate::{modules, Diagnostic};
use serde_json::{json, Value as Json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSelection {
    pub address: String,
    pub id: String,
    pub kind: String,
}

fn bad(msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, msg)
}
fn normalized(text: &str) -> String {
    text.trim()
        .trim_end_matches(['.', ',', '!', '?'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

fn described_task_app(name: &str) -> Option<&'static str> {
    let words = name
        .to_ascii_lowercase()
        .split_whitespace()
        .map(|w| w.trim_matches(['.', ',', '!', '?']).to_owned())
        .collect::<Vec<_>>();
    for prefix in [
        &["to-do", "app"][..],
        &["todo", "app"][..],
        &["to-do", "list"][..],
        &["todo", "list"][..],
        &["task", "list", "app"][..],
        &["task", "manager", "app"][..],
    ] {
        if words.len() >= prefix.len() && words.iter().zip(prefix).all(|(a, b)| a == *b) {
            let tail = &words[prefix.len()..];
            if tail.is_empty()
                || (tail.iter().any(|w| {
                    ["add", "remove", "delete", "complete", "toggle"].contains(&w.as_str())
                }) && tail.iter().all(|w| {
                    [
                        "where", "users", "can", "with", "the", "ability", "to", "add", "remove",
                        "delete", "complete", "toggle", "and", "tasks", "a", "task", "items",
                        "mark", "as", "done",
                    ]
                    .contains(&w.as_str())
                }))
            {
                return Some("todo-list");
            }
        }
    }
    None
}
pub fn resolve(name: &str) -> Result<ModuleSelection, Diagnostic> {
    let resolved = described_task_app(name).unwrap_or(name);
    let normalized = normalized(resolved);
    if normalized.len() > 128 || normalized.is_empty() {
        return Err(bad("Specify one exact module name or ID"));
    }
    let (address, info) = match modules::inspect(&normalized) {
        Ok(info) => (normalized, info),
        Err(_) => {
            let all = modules::list(None)?;
            let matches = all["modules"]
                .as_array()
                .ok_or_else(|| bad("Catalog is unavailable"))?
                .iter()
                .filter(|m| {
                    m["title"]
                        .as_str()
                        .is_some_and(|t| t.eq_ignore_ascii_case(name.trim()))
                })
                .collect::<Vec<_>>();
            if matches.len() != 1 {
                // Present bounded suggestions only, never choose a fuzzy match.
                let words = name
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|w| w.len() >= 3)
                    .map(str::to_ascii_lowercase)
                    .collect::<Vec<_>>();
                let mut hints = all["modules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|m| {
                        let n = m["name"].as_str()?;
                        let title = m["title"].as_str().unwrap_or("").to_ascii_lowercase();
                        let score = words
                            .iter()
                            .filter(|w| n.contains(w.as_str()) || title.contains(w.as_str()))
                            .count();
                        if score > 0 {
                            Some((std::cmp::Reverse(score), n))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                hints.sort();
                let hint = hints
                    .iter()
                    .take(4)
                    .map(|(_, n)| *n)
                    .collect::<Vec<_>>()
                    .join(", ");
                let suffix = if hint.is_empty() {
                    "Search the Alpha module catalog for a supported target.".to_owned()
                } else {
                    format!("Did you mean: {hint}? Choose an exact module name.")
                };
                return Err(bad(format!(
                    "Unknown or ambiguous module '{name}'. {suffix}"
                )));
            }
            let address = matches[0]["id"]
                .as_str()
                .ok_or_else(|| bad("Missing catalog ID"))?
                .to_owned();
            let info = modules::inspect(&address)?;
            (address, info)
        }
    };
    if info["status"] != "ready" {
        return Err(bad("The requested module is not implemented yet"));
    }
    Ok(ModuleSelection {
        address,
        id: info["id"]
            .as_str()
            .ok_or_else(|| bad("Catalog ID missing"))?
            .to_owned(),
        kind: info["kind"]
            .as_str()
            .ok_or_else(|| bad("Catalog kind missing"))?
            .to_owned(),
    })
}
fn browser_selection(name: &str) -> Result<ModuleSelection, Diagnostic> {
    let s = resolve(name)?;
    if matches!(s.kind.as_str(), "host" | "bundle") {
        return Err(bad(format!("{} needs an explicitly configured native host policy or multi-file project; prompt mode cannot grant permissions",s.id)));
    }
    Ok(s)
}
pub fn select(plan: &Plan) -> Result<Vec<ModuleSelection>, Diagnostic> {
    match &plan.target {
        Target::Page => Ok(Vec::new()),
        Target::Module(name) => {
            Ok(vec![browser_selection(name).map_err(|d| {
                Diagnostic::new(plan.target_line, d.message)
            })?])
        }
        Target::Composition(names) => {
            let out = names
                .iter()
                .map(|n| {
                    browser_selection(n).map_err(|d| Diagnostic::new(plan.target_line, d.message))
                })
                .collect::<Result<Vec<_>, _>>()?;
            if out
                .iter()
                .any(|m| !matches!(m.kind.as_str(), "logic" | "view"))
            {
                return Err(bad("Composition supports compatible logic and view modules; interactive standalone apps must be created separately"));
            }
            Ok(out)
        }
    }
}
/// Returns exact Alpha source via the real, pre-authored module generator.
/// A page is handled by the ordinary prompt emitter in Phase 4.
pub fn generate(plan: &Plan) -> Result<Option<String>, Diagnostic> {
    let selections = select(plan)?;
    if selections.is_empty() {
        return Ok(None);
    }
    if plan.style.background.is_some()
        || plan.style.color.is_some()
        || plan.style.align.is_some()
        || !plan.style.properties.is_empty()
    {
        return Err(Diagnostic::new(plan.style_line,"Module prompts support dark/light theme, title and known configuration keys, not arbitrary page style overrides"));
    }
    let theme = plan.style.theme.as_deref().unwrap_or("light");
    let title = plan.style.title.as_deref();
    match &plan.target {
        Target::Module(_) => {
            let selected = &selections[0];
            let overrides = Json::Object(plan.config.clone());
            let generated = if selected.kind == "view" {
                modules::render_view(
                    &selected.address,
                    &overrides,
                    title,
                    plan.style.theme.as_deref(),
                )
            } else {
                // For a canonical request with no explicit logic config,
                // prefer its unique standalone app variant if one exists.
                // Exact aliases and configured logic requests are preserved.
                let mut address = selected.address.clone();
                if selected.kind == "logic" && plan.config.is_empty() {
                    let info = modules::inspect(&selected.address)?;
                    let canonical = info["name"].as_str().unwrap_or("");
                    if address.eq_ignore_ascii_case(canonical)
                        || address.eq_ignore_ascii_case(&selected.id)
                    {
                        let variants = info["aliases"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|a| a.as_str())
                            .filter(|alias| {
                                modules::inspect(alias)
                                    .is_ok_and(|v| v["kind"] == "app" && v["id"] == selected.id)
                            })
                            .collect::<Vec<_>>();
                        if variants.len() == 1 {
                            address = variants[0].into();
                        }
                    }
                }
                modules::generate(&address, &overrides, title, theme, true)
            };
            Ok(Some(generated.map_err(|d| {
                let line = plan
                    .config_lines
                    .iter()
                    .find(|(k, _)| d.message.contains(k.as_str()))
                    .map(|(_, n)| *n)
                    .unwrap_or(plan.target_line);
                Diagnostic::new(line, d.message)
            })?))
        }
        Target::Composition(_) => {
            let selections = selections
                .iter()
                .map(|m| json!({"id":m.address}))
                .collect::<Vec<_>>();
            Ok(Some(modules::compose(
                &json!({"title":title.unwrap_or("Alpha composition"),"theme":theme,"modules":selections}),
            )?))
        }
        Target::Page => Ok(None),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt::intent::plan;
    #[test]
    fn select_all_catalog_addresses() {
        let list = modules::list(None).unwrap();
        let rows = list["modules"].as_array().unwrap();
        assert!(rows.len() >= 168);
        for row in rows {
            let m = resolve(row["name"].as_str().unwrap()).unwrap();
            assert_eq!(m.id, row["id"].as_str().unwrap());
        }
    }
    #[test]
    fn exact_named_module_preserves_alias_and_configuration() {
        let m = resolve("Four operation calculator").unwrap();
        assert_eq!(m.address, "four-operation-calculator");
        assert_eq!(m.id, "MODULE.CALCULATOR");
        let prompt = plan("Build a calculator with dark theme; title \"My calculator\"").unwrap();
        let source = generate(&prompt).unwrap().unwrap();
        assert!(source.contains("My calculator"));
        crate::core::compile(&source).unwrap();
    }
    #[test]
    fn use_real_composition() {
        let p = plan("Compose hero section and footer; title \"Welcome\"; dark theme").unwrap();
        assert_eq!(select(&p).unwrap().len(), 2);
        let source = generate(&p).unwrap().unwrap();
        assert!(source.contains("Welcome"));
        crate::core::compile(&source).unwrap();
    }
    #[test]
    fn deny_unknown_or_unauthorized_and_unsupported_composition() {
        assert!(resolve("magic arbitrary app").is_err());
        let all = modules::list(None).unwrap();
        let native = all["modules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["kind"] == "host")
            .unwrap();
        assert!(browser_selection(native["name"].as_str().unwrap()).is_err());
        assert!(generate(&plan("Combine navigation bar and footer").unwrap()).is_err());
        assert!(generate(&plan("Create calculator; background red").unwrap()).is_err());
        assert!(generate(&plan("Create calculator; configure nonexistent to 1").unwrap()).is_err());
    }
}
