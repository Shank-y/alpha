//! Escaped initial-state HTML. Controls are inert until the browser VM
//! activates the same validated view; no embedded application script.
use serde_json::Value;
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn declarations(v: &Value) -> String {
    v.as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| format!("{k}:{s};")))
                .collect::<String>()
        })
        .unwrap_or_default()
}
pub(super) fn render(view: &Value) -> (String, String) {
    fn visit(v: &Value, css: &mut Vec<String>) -> String {
        let kind = s(v, "kind");
        let class = if let Some(style) = v.get("style") {
            let name = format!("alpha-ssr-{}", css.len());
            let selector = format!(".{name}");
            let mut rule = format!("{selector}{{{}}}", declarations(&style["base"]));
            if style.get("compact").is_some() {
                rule.push_str(&format!(
                    "@media(max-width:599px){{{selector}{{{}}}}}",
                    declarations(&style["compact"])
                ));
            }
            if style.get("wide").is_some() {
                rule.push_str(&format!(
                    "@media(min-width:900px){{{selector}{{{}}}}}",
                    declarations(&style["wide"])
                ));
            }
            css.push(rule);
            let viewport = if style["base"]["min-height"] == "100vh" {
                " alpha-viewport"
            } else {
                ""
            };
            format!("alpha-{kind} {name}{viewport}")
        } else {
            format!("alpha-{kind}")
        };
        let children = |css: &mut Vec<String>| {
            v["children"]
                .as_array()
                .map(|a| a.iter().map(|c| visit(c, css)).collect::<String>())
                .unwrap_or_default()
        };
        let attr = format!("class=\"{}\"", esc(&class));
        match kind {
            "heading" => {
                let level = v["level"]
                    .as_u64()
                    .filter(|n| (1..=6).contains(n))
                    .unwrap_or(2);
                format!("<h{level} {attr}>{}</h{level}>", esc(s(v, "text")))
            }
            "text" | "status" => format!("<p {attr}>{}</p>", esc(s(v, "text"))),
            "column" | "row" | "section" | "form" | "list" | "item" | "table" | "table_head"
            | "table_body" | "table_row" | "table_header" | "table_cell" => {
                let tag = match kind {
                    "section" => "section",
                    "list" => "ul",
                    "item" => "li",
                    "table" => "table",
                    "table_head" => "thead",
                    "table_body" => "tbody",
                    "table_row" => "tr",
                    "table_header" => "th",
                    "table_cell" => "td",
                    _ => "div",
                };
                format!("<{tag} {attr}>{}</{tag}>", children(css))
            }
            "button" | "link" | "anchor" | "submit" | "platform" | "local-download" => {
                let expanded = if kind == "button" {
                    v["expanded"]
                        .as_bool()
                        .map(|x| format!(" aria-expanded=\"{x}\""))
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                format!(
                    "<button {attr} disabled type=\"button\"{expanded}>{}</button>",
                    esc(s(v, "label"))
                )
            }
            "input" | "select" | "checkbox" => format!(
                "<div class=\"alpha-field\"><label>{}</label><input disabled value=\"{}\"></div>",
                esc(s(v, "label")),
                esc(s(v, "value"))
            ),
            "image" => format!(
                "<img {attr} alt=\"{}\" src=\"data:{};base64,{}\">",
                esc(s(v, "label")),
                esc(s(v, "mime")),
                esc(s(v, "data"))
            ),
            "canvas" | "svg" | "chart" | "scene3d" => format!(
                "<div {attr} aria-label=\"{}\">Drawing loads with Alpha runtime.</div>",
                esc(s(v, "label"))
            ),
            "audio" | "video" => format!(
                "<p {attr}>{} (loads with Alpha runtime)</p>",
                esc(s(v, "label"))
            ),
            _ => String::new(),
        }
    }
    let mut css = Vec::new();
    let html = visit(view, &mut css);
    (html, css.join("\n"))
}
