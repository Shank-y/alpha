//! Bounded, typed natural-language intent planning.
//! Nothing is executed here; module resolution and code emission are separate.
use super::{command_key, length_px, lex, Clause, Token, MAX_CLAUSES};
use crate::Diagnostic;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Page,
    Module(String),
    Composition(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    Heading { level: u8, text: String },
    Paragraph(String),
    Spacer(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocatedElement {
    pub line: usize,
    pub element: Element,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Style {
    pub background: Option<String>,
    pub color: Option<String>,
    pub align: Option<String>,
    pub theme: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub target: Target,
    pub elements: Vec<LocatedElement>,
    pub style: Style,
    pub config: serde_json::Map<String, serde_json::Value>,
    pub target_line: usize,
    pub style_line: usize,
    pub config_lines: std::collections::BTreeMap<String, usize>,
}

fn err(line: usize, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(line, msg)
}

fn key(t: &Token) -> String {
    if t.quoted {
        String::new()
    } else {
        command_key(t)
    }
}
fn is(t: &Token, k: &str) -> bool {
    !t.quoted && key(t) == k
}
fn words(ts: &[Token]) -> String {
    let mut text = String::new();
    for (i, token) in ts.iter().enumerate() {
        // Sentence punctuation outside a quoted literal is not part of it.
        if i > 0
            && ts[i - 1].quoted
            && !token.quoted
            && token
                .text
                .chars()
                .all(|c| matches!(c, '.' | ',' | '!' | '?'))
        {
            continue;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&token.text);
    }
    text
}
fn skip_prefix(mut ts: &[Token]) -> &[Token] {
    while ts.first().is_some_and(|t| {
        ["then", "and", "please", "next", "afterwards", "with"].contains(&key(t).as_str())
    }) {
        ts = &ts[1..];
    }
    ts
}
fn article(mut ts: &[Token]) -> &[Token] {
    if ts
        .first()
        .is_some_and(|t| ["a", "an", "the"].contains(&key(t).as_str()))
    {
        ts = &ts[1..];
    }
    ts
}
fn command_start(ts: &[Token]) -> bool {
    let ts = article(skip_prefix(ts));
    ts.first().is_some_and(|t| {
        [
            "create",
            "combine",
            "compose",
            "module",
            "modules",
            "configure",
            "heading",
            "subheading",
            "sub",
            "paragraph",
            "text",
            "space",
            "gap",
            "background",
            "color",
            "colour",
            "align",
            "center",
            "centre",
            "left",
            "right",
            "dark",
            "light",
            "theme",
            "set",
            "add",
            "use",
        ]
        .contains(&key(t).as_str())
    })
}
fn sub_prefix(ts: &[Token]) -> Option<(u8, usize)> {
    if ts.first().is_some_and(|t| is(t, "heading")) {
        Some((1, 1))
    } else if ts.first().is_some_and(|t| is(t, "subheading")) {
        Some((2, 1))
    } else if ts.len() >= 2 && is(&ts[0], "sub") && is(&ts[1], "heading") {
        Some((2, 2))
    } else {
        None
    }
}
fn sub_suffix(ts: &[Token]) -> Option<(u8, usize)> {
    if ts.len() >= 2 && is(&ts[ts.len() - 2], "sub") && is(&ts[ts.len() - 1], "heading") {
        Some((2, 2))
    } else if ts.last().is_some_and(|t| is(t, "subheading")) {
        Some((2, 1))
    } else if ts.last().is_some_and(|t| is(t, "heading")) {
        Some((1, 1))
    } else {
        None
    }
}
fn heading_text(ts: &[Token], level: u8) -> String {
    let text = words(ts);
    // For completely lowercase unquoted headings only, convenient UI case.
    // Quoted and mixed-case text remains byte-for-byte user supplied.
    if ts.iter().any(|t| t.quoted) || text.chars().any(char::is_uppercase) {
        return text;
    }
    let cap = |s: &str| {
        let mut chars = s.chars();
        match chars.next() {
            Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    };
    if level == 1 {
        text.split_whitespace()
            .map(cap)
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        cap(&text)
    }
}
fn split_inline(clauses: Vec<Clause>) -> Result<Vec<Clause>, Diagnostic> {
    let mut out = Vec::new();
    for Clause { line, tokens } in clauses {
        let mut start = 0;
        // "create a page heading X" is accepted without a connector, but
        // arbitrary words after a module name remain part of its address.
        let first = skip_prefix(&tokens);
        if first.first().is_some_and(|t| is(t, "create")) {
            let rest = article(&first[1..]);
            let base = tokens.len() - rest.len();
            let page_len = if rest.len() >= 2
                && (is(&rest[0], "web") || is(&rest[0], "landing"))
                && is(&rest[1], "page")
            {
                2
            } else if rest
                .first()
                .is_some_and(|t| ["page", "website", "webpage", "site"].contains(&key(t).as_str()))
            {
                1
            } else {
                0
            };
            if page_len > 0
                && base + page_len < tokens.len()
                && command_start(&tokens[base + page_len..])
                && !["then", "and", "with"].contains(&key(&tokens[base + page_len]).as_str())
            {
                let split = base + page_len;
                out.push(Clause {
                    line,
                    tokens: tokens[..split].to_vec(),
                });
                start = split;
            }
        }
        for i in (start + 1)..tokens.len() {
            let connector = key(&tokens[i]);
            let tail = &tokens[i + 1..];
            // Explicit "then" is always structural even if the following
            // instruction is unsupported. Never swallow it as heading text.
            // "than" alone can remain literal; it is a typo only in command context.
            let explicit_then = !tokens[i].quoted && tokens[i].key() == "then";
            let recognized = command_start(tail)
                || sub_suffix(tail).is_some()
                || tail.iter().take(3).any(|t| is(t, "space") || is(t, "gap"));
            if explicit_then
                || (["then", "and", "with"].contains(&connector.as_str()) && recognized)
            {
                if tail.is_empty() || start == i {
                    return Err(err(line,"Incomplete instruction after connector; describe the next element or quote literal text"));
                }
                let mut part = tokens[start..i].to_vec();
                if let Some(last) = part.last_mut() {
                    if !last.quoted {
                        last.text = last.text.trim_end_matches(',').to_owned();
                    }
                }
                out.push(Clause { line, tokens: part });
                start = i + 1;
            }
        }
        if start < tokens.len() {
            out.push(Clause {
                line,
                tokens: tokens[start..].to_vec(),
            });
        }
        if out.len() > MAX_CLAUSES {
            return Err(err(line, "Too many prompt clauses"));
        }
    }
    Ok(out)
}
fn text_value(ts: &[Token]) -> &[Token] {
    if ts.first().is_some_and(|t| {
        ["is", "as", "called", "named", "to", "of", "saying"].contains(&key(t).as_str())
    }) {
        &ts[1..]
    } else {
        ts
    }
}
fn parse_color(ts: &[Token], line: usize) -> Result<String, Diagnostic> {
    let ts = text_value(ts);
    if ts.len() != 1 {
        return Err(err(line, "Specify one colour name or #RRGGBB"));
    }
    let value = ts[0].text.to_ascii_lowercase();
    let color = match value.as_str() {
        "white" => "#FFFFFF",
        "black" => "#000000",
        "red" => "#C62828",
        "green" => "#166534",
        "blue" => "#1D4ED8",
        "yellow" => "#FACC15",
        "purple" => "#6B21A8",
        "orange" => "#C2410C",
        "gray" | "grey" => "#6B7280",
        "navy" => "#172554",
        "cream" => "#FFF8E7",
        "transparent" => "transparent",
        v if v.len() == 7
            && v.starts_with('#')
            && v[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            return Ok(v.to_ascii_uppercase())
        }
        _ => return Err(err(line, "Unknown colour; use a supported name or #RRGGBB")),
    };
    Ok(color.into())
}
fn set_once(
    slot: &mut Option<String>,
    value: String,
    line: usize,
    what: &str,
) -> Result<(), Diagnostic> {
    if slot.as_ref().is_some_and(|prior| prior != &value) {
        return Err(err(line, format!("Conflicting {what}; choose one")));
    }
    *slot = Some(value);
    Ok(())
}
fn spacer(ts: &[Token], line: usize) -> Result<u32, Diagnostic> {
    let ts = text_value(ts);
    if ts.is_empty() || ts.len() > 2 {
        return Err(err(line, "Specify spacing, for example space 4 cm"));
    }
    let raw = ts[0].text.trim_matches(',').to_ascii_lowercase();
    let (number, unit) = if ts.len() == 2 {
        (raw, ts[1].key())
    } else {
        let i = raw
            .char_indices()
            .find(|(_, c)| c.is_ascii_alphabetic())
            .map(|(i, _)| i)
            .unwrap_or(raw.len());
        (raw[..i].to_owned(), raw[i..].to_owned())
    };
    let n = match number.as_str() {
        "zero" => "0",
        "one" => "1",
        "two" => "2",
        "three" => "3",
        "four" => "4",
        "five" => "5",
        "six" => "6",
        "seven" => "7",
        "eight" => "8",
        "nine" => "9",
        "ten" => "10",
        n => n,
    };
    length_px(n, &unit).map_err(|d| err(line, d.message))
}
/// Parse explicitly supported, bounded prompt instructions into typed intent.
/// Unknown/ambiguous clauses fail with their source line, never silently skip.
pub fn plan(input: &str) -> Result<Plan, Diagnostic> {
    let mut target = None;
    let mut elements = Vec::new();
    let mut style = Style::default();
    let mut config = serde_json::Map::new();
    let mut selections: Vec<String> = Vec::new();
    let mut pending = None;
    let mut target_line = 1;
    let mut style_line = 1;
    let mut config_lines = std::collections::BTreeMap::new();
    for clause in split_inline(lex(input)?)? {
        let line = clause.line;
        let mut ts = skip_prefix(&clause.tokens);
        if ts
            .first()
            .is_some_and(|t| ["add", "set", "use"].contains(&key(t).as_str()))
        {
            ts = &ts[1..];
        }
        ts = article(ts);
        if ts.is_empty() {
            return Err(err(line, "An instruction is missing after the connector"));
        }
        if let Some((level, at)) = pending.take() {
            if command_start(ts) || sub_suffix(ts).is_some() {
                return Err(err(
                    at,
                    "Specify the missing heading text before another instruction",
                ));
            }
            elements.push(LocatedElement {
                line: at,
                element: Element::Heading {
                    level,
                    text: heading_text(ts, level),
                },
            });
            continue;
        }
        if ["combine", "compose", "module", "modules"].contains(&key(&ts[0]).as_str()) {
            if matches!(target, Some(Target::Module(_))) {
                return Err(err(line,"A standalone module cannot be silently combined; create a page of compatible components"));
            }
            let rest = article(&ts[1..]);
            let mut start = 0;
            for i in 0..=rest.len() {
                if i == rest.len() || ["and", "plus"].contains(&key(&rest[i]).as_str()) {
                    let values = article(&rest[start..i]);
                    if values.is_empty() {
                        return Err(err(line, "Name each module explicitly"));
                    }
                    selections.push(words(values));
                    start = i + 1;
                }
            }
            if selections.len() > 24 {
                return Err(err(line, "At most 24 modules can be composed"));
            }
            target = Some(Target::Page);
            target_line = line;
            continue;
        }
        if is(&ts[0], "configure") {
            if ts.len() < 3 {
                return Err(err(line, "Use configure FIELD to VALUE"));
            }
            let name = ts[1].text.to_ascii_lowercase();
            if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || name.is_empty() {
                return Err(err(
                    line,
                    "Configuration keys must be exact catalog field names",
                ));
            }
            let v = text_value(&ts[2..]);
            if v.is_empty() {
                return Err(err(line, "Provide a configuration value"));
            }
            let val = if v.len() == 1 && !v[0].quoted {
                serde_json::from_str(&v[0].text)
                    .unwrap_or_else(|_| serde_json::Value::String(v[0].text.clone()))
            } else {
                serde_json::Value::String(words(v))
            };
            if config.get(&name).is_some_and(|prior| prior != &val) {
                return Err(err(line, "Conflicting module configuration values"));
            }
            config_lines.insert(name.clone(), line);
            config.insert(name, val);
            continue;
        }
        if is(&ts[0], "create") {
            if target.is_some() {
                return Err(err(line, "Describe one application per prompt"));
            }
            let rest = article(&ts[1..]);
            if rest.is_empty() {
                return Err(err(
                    line,
                    "Specify what to create, such as a page or calculator",
                ));
            }
            target_line = line;
            let k = rest.iter().map(key).collect::<Vec<_>>().join(" ");
            if [
                "page",
                "website",
                "web page",
                "webpage",
                "site",
                "landing page",
                "a website",
            ]
            .contains(&k.as_str())
            {
                target = Some(Target::Page);
            } else {
                target = Some(Target::Module(words(rest)));
            }
            continue;
        }
        if (matches!(target, Some(Target::Module(_))) || !selections.is_empty())
            && ["heading", "name"].contains(&key(&ts[0]).as_str())
        {
            let v = text_value(&ts[1..]);
            if v.is_empty() {
                return Err(err(line, "Provide a module title"));
            }
            style_line = line;
            set_once(&mut style.title, words(v), line, "module titles")?;
            continue;
        }
        if let Some((level, n)) = sub_prefix(ts) {
            let v = text_value(&ts[n..]);
            if v.is_empty() {
                pending = Some((level, line));
                continue;
            }
            elements.push(LocatedElement {
                line,
                element: Element::Heading {
                    level,
                    text: heading_text(v, level),
                },
            });
            continue;
        }
        if ["paragraph", "text"].contains(&key(&ts[0]).as_str()) {
            let v = text_value(&ts[1..]);
            if v.is_empty() {
                return Err(err(line, "Provide the paragraph text"));
            }
            elements.push(LocatedElement {
                line,
                element: Element::Paragraph(words(v)),
            });
            continue;
        }
        if ["space", "gap"].contains(&key(&ts[0]).as_str()) {
            elements.push(LocatedElement {
                line,
                element: Element::Spacer(spacer(&ts[1..], line)?),
            });
            continue;
        }
        if ts
            .last()
            .is_some_and(|t| ["space", "gap"].contains(&key(t).as_str()))
            && ts.len() > 1
        {
            elements.push(LocatedElement {
                line,
                element: Element::Spacer(spacer(&ts[..ts.len() - 1], line)?),
            });
            continue;
        }
        if is(&ts[0], "background") {
            style_line = line;
            let rest = if ts
                .get(1)
                .is_some_and(|t| ["color", "colour"].contains(&key(t).as_str()))
            {
                &ts[2..]
            } else {
                &ts[1..]
            };
            set_once(
                &mut style.background,
                parse_color(rest, line)?,
                line,
                "background colours",
            )?;
            continue;
        }
        if ["color", "colour"].contains(&key(&ts[0]).as_str()) {
            style_line = line;
            set_once(
                &mut style.color,
                parse_color(&ts[1..], line)?,
                line,
                "text colours",
            )?;
            continue;
        }
        if ["center", "centre", "left", "right", "align"].contains(&key(&ts[0]).as_str()) {
            style_line = line;
            let rest = if is(&ts[0], "align") {
                text_value(&ts[1..])
            } else {
                ts
            };
            let align = match rest.first().map(key).as_deref() {
                Some("center" | "centre") => "center",
                Some("left") => "left",
                Some("right") => "right",
                _ => return Err(err(line, "Choose left, center, or right alignment")),
            };
            if rest.len() != 1 {
                return Err(err(line, "Specify one alignment"));
            }
            set_once(&mut style.align, align.into(), line, "alignments")?;
            continue;
        }
        if (ts.len() == 2 && is(&ts[1], "theme")) || is(&ts[0], "theme") {
            style_line = line;
            let v = if is(&ts[0], "theme") {
                text_value(&ts[1..])
            } else {
                &ts[..1]
            };
            if v.len() != 1 || !["dark", "light"].contains(&key(&v[0]).as_str()) {
                return Err(err(line, "Choose a dark or light theme"));
            }
            set_once(&mut style.theme, key(&v[0]), line, "themes")?;
            continue;
        }
        if let Some((level, n)) = sub_suffix(ts) {
            let v = &ts[..ts.len() - n];
            if v.is_empty() {
                return Err(err(line, "Provide the heading text"));
            }
            elements.push(LocatedElement {
                line,
                element: Element::Heading {
                    level,
                    text: heading_text(v, level),
                },
            });
            continue;
        }
        return Err(err(line,format!("Unsupported or ambiguous instruction: {}. Try heading, subheading, paragraph, spacing, colour, alignment, or a named module.",words(ts))));
    }
    if let Some((_, line)) = pending {
        return Err(err(line, "Provide the heading text on the next line"));
    }
    let target = if selections.is_empty() {
        target.unwrap_or(Target::Page)
    } else {
        if !elements.is_empty() {
            return Err(err(elements[0].line,"Custom page content with modules is not yet supported; use the composition title or choose a custom page"));
        }
        Target::Composition(selections)
    };
    if !config.is_empty() && !matches!(target, Target::Module(_)) {
        return Err(err(
            1,
            "Configuration fields apply to one explicitly named module",
        ));
    }
    if matches!(target, Target::Page)
        && elements
            .iter()
            .all(|e| matches!(e.element, Element::Spacer(_)))
    {
        return Err(err(1, "Add a heading or paragraph to the page"));
    }
    if matches!(target, Target::Module(_)) && !elements.is_empty() {
        return Err(err(elements[0].line,"This module cannot yet be combined with custom page elements; choose a standalone module or page"));
    }
    Ok(Plan {
        target,
        elements,
        style,
        config,
        target_line,
        style_line,
        config_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn elements(p: &Plan) -> Vec<Element> {
        p.elements.iter().map(|e| e.element.clone()).collect()
    }
    #[test]
    fn exact_five_lines() {
        let p = plan(
            "create A  page\nheading\nalpha works\nthan space 4 cm\nthan alpha is good sub heading",
        )
        .unwrap();
        assert_eq!(p.target, Target::Page);
        assert_eq!(
            elements(&p),
            vec![
                Element::Heading {
                    level: 1,
                    text: "Alpha Works".into()
                },
                Element::Spacer(151),
                Element::Heading {
                    level: 2,
                    text: "Alpha is good".into()
                }
            ]
        );
    }
    #[test]
    fn inline_and_synonyms() {
        let p = plan(
            "Build a website with title alpha works, then gap 4cm and subheading alpha is good",
        )
        .unwrap();
        assert_eq!(
            elements(&p),
            vec![
                Element::Heading {
                    level: 1,
                    text: "Alpha Works".into()
                },
                Element::Spacer(151),
                Element::Heading {
                    level: 2,
                    text: "Alpha is good".into()
                }
            ]
        );
        let p = plan(
            "Make a page; headding \"aLPHA  works\"; spcae 4 cm; sub heading \"alpha is good\"",
        )
        .unwrap();
        assert_eq!(
            elements(&p)[0],
            Element::Heading {
                level: 1,
                text: "aLPHA  works".into()
            }
        );
    }
    #[test]
    fn style_and_module_intents() {
        let p=plan("create a page\nheading Hello\nbackground #112233\ncolour white\ncenter\nparagraph \"Welcome, friend!\"").unwrap();
        assert_eq!(p.style.background.as_deref(), Some("#112233"));
        assert_eq!(p.style.align.as_deref(), Some("center"));
        assert_eq!(p.style.color.as_deref(), Some("#FFFFFF"));
        let m = plan("build a calculator with dark theme; title \"My calculator\"").unwrap();
        assert_eq!(m.target, Target::Module("calculator".into()));
        assert_eq!(m.style.theme.as_deref(), Some("dark"));
        assert_eq!(m.style.title.as_deref(), Some("My calculator"));
    }
    #[test]
    fn unsupported_and_conflicts_fail() {
        for bad in [
            "create a page",
            "heading",
            "create page; space -4 cm",
            "create page; heading Hello; background red; background blue",
            "create page; heading Hello; do something magic",
            "create page; heading Hello; execute code",
            "create calculator; paragraph Hello",
        ] {
            assert!(plan(bad).is_err(), "{bad}");
        }
        assert_eq!(
            plan("create page\nheading hi\nunknown").unwrap_err().line,
            3
        );
    }
}

#[cfg(test)]
mod clarification_tests {
    use super::*;
    #[test]
    fn explicit_then_cannot_hide_an_unsupported_instruction() {
        assert!(plan("create page; heading Hello then add mystery functionality").is_err());
        assert!(plan("create page; heading Hello then unsupported capability").is_err());
        assert!(plan("create page; heading Hello then").is_err());
        let ok = plan("create page; heading \"First then second\"").unwrap();
        assert_eq!(
            ok.elements[0].element,
            Element::Heading {
                level: 1,
                text: "First then second".into()
            }
        );
    }
    #[test]
    fn answer_locations_and_conflicts_are_preserved() {
        let e = plan("create page\nheading X\nbackground red\nbackground blue").unwrap_err();
        assert_eq!(e.line, 4);
        assert!(e.message.contains("Conflicting"));
        let e = plan("create page\nheading\nspace 4 cm").unwrap_err();
        assert_eq!(e.line, 2);
        let p = plan("please\ncreate a calculator\nconfigure invalid to 2");
        assert!(p.is_err());
        let p = plan("build a calculator\nconfigure invalid to 2").unwrap();
        assert_eq!(p.config_lines["invalid"], 2);
        assert_eq!(crate::prompt::selection::generate(&p).unwrap_err().line, 2);
    }
}
