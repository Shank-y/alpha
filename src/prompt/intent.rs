//! Bounded, typed natural-language intent planning.
//! Nothing is executed here; module resolution and code emission are separate.
use super::{command_key, length_px, lex, properties, Clause, Token, MAX_CLAUSES};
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
    Interactive(super::interactive::Widget),
    Block(super::blocks::Block),
    Component(super::components::Component),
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
    pub properties: std::collections::BTreeMap<String, serde_json::Value>,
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
    pub glossary: super::terminology::Glossary,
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
pub(super) fn skip_prefix(mut ts: &[Token]) -> &[Token] {
    while ts.first().is_some_and(|t| {
        [
            "then",
            "and",
            "please",
            "next",
            "afterwards",
            "with",
            "also",
        ]
        .contains(&key(t).as_str())
    }) {
        ts = &ts[1..];
    }
    ts
}
pub(super) fn natural_prefix(mut ts: &[Token]) -> &[Token] {
    for prefix in [
        &["could", "you"][..],
        &["can", "you"][..],
        &["would", "you"][..],
        &["i", "would", "like", "to"][..],
        &["i", "want", "to"][..],
        &["i", "need", "to"][..],
        &["i'd", "like", "to"][..],
        &["i’d", "like", "to"][..],
        &["i", "prefer", "to"][..],
    ] {
        if ts.len() > prefix.len()
            && ts
                .iter()
                .zip(prefix)
                .all(|(t, p)| !t.quoted && t.key() == *p)
        {
            ts = &ts[prefix.len()..];
            break;
        }
    }
    skip_prefix(ts)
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
fn content_prefix(tokens: &[Token]) -> Option<Vec<Token>> {
    let ts = natural_prefix(skip_prefix(tokens));
    let first = ts.first().filter(|t| !t.quoted)?.key();
    let rest = article(&ts[1..]);
    // A create/build request with explicit table/card data describes a
    // custom page component, not a guessed module title.
    if ["create", "build"].contains(&first.as_str()) {
        return (rest.len() > 1
            && (rest
                .first()
                .is_some_and(|t| ["table", "card", "cards", "chart"].contains(&key(t).as_str()))
                || (rest.len() > 2 && key(&rest[0]) == "bar" && key(&rest[1]) == "chart")
                || super::components::explicit_creation(rest)))
        .then(|| rest.to_vec());
    }
    if !["make", "write", "put", "place", "insert", "include"].contains(&first.as_str()) {
        return None;
    }
    let recognized = rest.first().is_some_and(|t| {
        [
            "heading",
            "subheading",
            "sub",
            "paragraph",
            "text",
            "space",
            "gap",
        ]
        .contains(&key(t).as_str())
    }) || super::interactive::starts(rest)
        || super::blocks::starts(rest)
        || (super::components::starts(rest)
            && (first != "make" || super::components::explicit_creation(rest)));
    recognized.then(|| rest.to_vec())
}
fn desire_target(tokens: &[Token]) -> Option<Vec<Token>> {
    let ts = skip_prefix(tokens);
    for prefix in [
        &["i", "want"][..],
        &["i", "need"][..],
        &["i", "would", "like"][..],
        &["i'd", "like"][..],
        &["i’d", "like"][..],
    ] {
        if ts.len() > prefix.len()
            && ts
                .iter()
                .zip(prefix)
                .all(|(t, p)| !t.quoted && t.key() == *p)
        {
            let mut out = vec![Token {
                text: "create".into(),
                quoted: false,
            }];
            out.extend_from_slice(&ts[prefix.len()..]);
            return Some(out);
        }
    }
    None
}
pub(super) fn command_start(ts: &[Token]) -> bool {
    let ts = article(natural_prefix(skip_prefix(ts)));
    if content_prefix(ts).is_some()
        || desire_target(ts).is_some()
        || super::interactive::starts(ts)
        || super::blocks::starts(ts)
        || super::components::starts(ts)
        || property_phrase(ts).is_some()
    {
        return true;
    }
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
    } else if ts.len() >= 2
        && ["sub", "smaller"].contains(&key(&ts[0]).as_str())
        && is(&ts[1], "heading")
    {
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
/// Quoted content is an exact literal, not permission to turn surrounding
/// unparsed instructions into visible text. Freeform unquoted content remains
/// supported; quoted values may have sentence punctuation outside the quote.
fn checked_content(tokens: &[Token], line: usize) -> Result<(), Diagnostic> {
    if !tokens.iter().any(|t| t.quoted) && super::content_roles::external_tail(tokens) {
        return Err(err(line,"An additional action cannot be interpreted as page text. Quote exact literal content or remove the action"));
    }
    if tokens.iter().any(|t| t.quoted)
        && !(tokens.first().is_some_and(|t| t.quoted)
            && tokens[1..].iter().all(|t| {
                !t.quoted
                    && !t.text.is_empty()
                    && t.text.chars().all(|c| matches!(c, '.' | ',' | '!' | '?'))
            }))
    {
        return Err(err(line, "Quoted page text must be an exact literal; describe additional requirements separately"));
    }
    Ok(())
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
        let first = natural_prefix(skip_prefix(&tokens));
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
            if connector == "with"
                && key(&tokens[i - 1]) == "chart"
                && tail.first().is_some_and(|t| key(t) == "labels")
            {
                continue;
            }
            if connector == "with"
                && key(&tokens[i - 1]) == "table"
                && tail.first().is_some_and(|t| {
                    ["columns", "rows", "headers", "headings"].contains(&key(t).as_str())
                })
            {
                continue;
            }
            if connector == "with"
                && key(&tokens[i - 1]) == "grid"
                && (tail
                    .first()
                    .is_some_and(|t| ["column", "columns"].contains(&key(t).as_str()))
                    || tail
                        .get(1)
                        .is_some_and(|t| ["column", "columns"].contains(&key(t).as_str())))
            {
                continue;
            }

            // Explicit "then" is always structural even if the following
            // instruction is unsupported. Never swallow it as heading text.
            // "than" alone can remain literal; it is a typo only in command context.
            let explicit_then = !tokens[i].quoted && tokens[i].key() == "then";
            let previous = &tokens[i - 1];
            // Commas can separate distinct style requirements, but not data
            // rows, quoted text or ordinary lists. Only a valid typed property
            // expression in the next segment qualifies as a new clause.
            if !previous.quoted && previous.text.ends_with(',') && i > start {
                let end = tokens[i..]
                    .iter()
                    .position(|t| !t.quoted && (t.text.ends_with(',') || key(t) == "and"))
                    .map_or(tokens.len(), |n| {
                        i + n + usize::from(tokens[i + n].text.ends_with(','))
                    });
                if end > i && property_phrase(&tokens[i..end]).is_some() {
                    let mut part = tokens[start..i].to_vec();
                    if let Some(last) = part.last_mut() {
                        last.text = last.text.trim_end_matches(',').to_owned();
                    }
                    out.push(Clause { line, tokens: part });
                    start = i;
                }
            }
            if !previous.quoted
                && previous.text.ends_with(['.', '!', '?'])
                && command_start(&tokens[i..])
                && i > start
            {
                let mut part = tokens[start..i].to_vec();
                // Keep punctuation in user text; only property parsing treats it as syntax.
                if let Some(last) = part.last_mut() {
                    if !last.quoted && property_phrase(&tokens[start..i]).is_some() {
                        last.text = last.text.trim_end_matches(['.', '!', '?']).to_owned();
                    }
                }
                out.push(Clause { line, tokens: part });
                start = i;
            }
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
pub(super) fn text_value(ts: &[Token]) -> &[Token] {
    if ts.len() >= 2
        && !ts[0].quoted
        && !ts[1].quoted
        && ["that", "which"].contains(&key(&ts[0]).as_str())
        && ["says", "reads", "is"].contains(&key(&ts[1]).as_str())
    {
        return &ts[2..];
    }
    if ts.first().is_some_and(|t| {
        [
            "is", "as", "called", "named", "to", "of", "saying", "says", "reads", "reading",
        ]
        .contains(&key(t).as_str())
    }) {
        &ts[1..]
    } else {
        ts
    }
}
/// Normalize only recognized property expressions, preserving literal tokens and
/// rejecting unknown instructions rather than silently treating them as text.
pub(super) fn property_phrase(tokens: &[Token]) -> Option<Vec<Token>> {
    if let Some(grid) = super::blocks::grid_phrase(tokens) {
        return Some(grid);
    }

    let mut ts = natural_prefix(skip_prefix(tokens));
    // Accept natural introductory phrasing without consuming arbitrary prose.
    for prefix in [
        &["i", "would", "like"][..],
        &["i", "would", "love"][..],
        &["i'd", "love"][..],
        &["i’d", "love"][..],
        &["i", "want"][..],
        &["i", "need"][..],
        &["i'd", "like"][..],
        &["i’d", "like"][..],
        &["i'd", "prefer"][..],
        &["i’d", "prefer"][..],
        &["i", "prefer"][..],
        &["change"][..],
        &["set"][..],
        &["make"][..],
        &["use"][..],
        &["add"][..],
        &["put"][..],
        &["turn"][..],
        &["give", "me"][..],
        &["give", "the", "page"][..],
        &["let"][..],
    ] {
        if ts.len() >= prefix.len()
            && ts
                .iter()
                .zip(prefix)
                .all(|(t, p)| !t.quoted && t.key() == *p)
        {
            ts = &ts[prefix.len()..];
            break;
        }
    }
    ts = article(ts);
    if ts.first().is_some_and(|t| !t.quoted && t.key() == "its") {
        ts = &ts[1..];
    }
    if ts
        .first()
        .is_some_and(|t| !t.quoted && ["whole", "entire"].contains(&t.key().as_str()))
    {
        ts = &ts[1..];
    }
    // "page background", "page should have a red background"
    if ts
        .first()
        .is_some_and(|t| !t.quoted && ["page", "website", "site"].contains(&t.key().as_str()))
    {
        ts = &ts[1..];
        for prefix in [
            &["should", "have"][..],
            &["should", "be"][..],
            &["with"][..],
            &["has"][..],
            &["have"][..],
        ] {
            if ts.len() >= prefix.len()
                && ts
                    .iter()
                    .zip(prefix)
                    .all(|(t, p)| !t.quoted && t.key() == *p)
            {
                ts = article(&ts[prefix.len()..]);
                break;
            }
        }
    }
    let canonical = |name: &str, values: &[Token]| {
        let mut out = vec![Token {
            text: name.to_owned(),
            quoted: false,
        }];
        out.extend_from_slice(values);
        out
    };
    if ts
        .first()
        .is_some_and(|t| !t.quoted && ["center", "centre"].contains(&t.key().as_str()))
    {
        let tail = ts[1..].iter().map(Token::key).collect::<Vec<_>>().join(" ");
        if [
            "text",
            "all text",
            "all text on the page",
            "text on the page",
            "the text",
        ]
        .contains(&tail.as_str())
        {
            return Some(canonical(
                "align",
                &[Token {
                    text: "center".into(),
                    quoted: false,
                }],
            ));
        }
    }
    let property = |ts: &[Token]| -> Option<(&'static str, usize)> {
        if let Some((spec, n)) = properties::prefix(ts) {
            return Some((spec.name, n));
        }
        let first = ts.first()?;
        if first.quoted {
            return None;
        }
        let second = ts.get(1).filter(|t| !t.quoted).map(Token::key);
        match first.key().as_str() {
            "background" | "bg" => Some((
                "background",
                if matches!(second.as_deref(), Some("color" | "colour")) {
                    2
                } else {
                    1
                },
            )),
            "text" | "font" if matches!(second.as_deref(), Some("color" | "colour")) => {
                Some(("color", 2))
            }
            "color" | "colour" | "lettering" => Some(("color", 1)),
            "font" => Some(("font family", 1)),
            "theme" => Some(("theme", 1)),
            "align" | "alignment" => Some(("align", 1)),
            _ => None,
        }
    };
    if ts
        .first()
        .is_some_and(|t| !t.quoted && ["spacing", "gap"].contains(&t.key().as_str()))
    {
        let mut values = &ts[1..];
        if values.first().is_some_and(|t| is(t, "of")) {
            values = &values[1..];
        }
        if let Some(pos) = values
            .iter()
            .position(|t| !t.quoted && t.key() == "between")
        {
            if values.len() == pos + 2
                && ["items", "elements", "cards"].contains(&key(&values[pos + 1]).as_str())
                && properties::by_name("content gap")
                    .is_some_and(|spec| spec.parse(&values[..pos], 1).is_ok())
            {
                return Some(canonical("content gap", &values[..pos]));
            }
        }
    }
    if let Some((name, n)) = property(ts) {
        let mut values = &ts[n..];
        for prefix in [
            &["needs", "to", "be"][..],
            &["should", "be"][..],
            &["must", "be"][..],
            &["to", "be"][..],
            &["is"][..],
            &["as"][..],
            &["to"][..],
            &["be"][..],
            &["="][..],
            &[":"][..],
        ] {
            if values.len() >= prefix.len()
                && values
                    .iter()
                    .zip(prefix)
                    .all(|(t, p)| !t.quoted && t.key() == *p)
            {
                values = &values[prefix.len()..];
                break;
            }
        }
        return Some(canonical(name, article(values)));
    }
    // Natural value-first assignment: "use navy as the page background".
    if let Some(sep) = ts
        .iter()
        .position(|t| !t.quoted && ["as", "for"].contains(&t.key().as_str()))
    {
        let mut property_tokens = article(&ts[sep + 1..]);
        if property_tokens
            .first()
            .is_some_and(|t| !t.quoted && ["page", "site", "website"].contains(&t.key().as_str()))
        {
            property_tokens = &property_tokens[1..];
        }
        if let Some((name, n)) = property(property_tokens) {
            if n == property_tokens.len() && sep > 0 {
                return Some(canonical(name, &ts[..sep]));
            }
        }
    }
    // Do not reinterpret content-bearing commands as styles.
    if ts.first().is_some_and(|t| {
        [
            "create",
            "heading",
            "subheading",
            "sub",
            "paragraph",
            "text",
            "configure",
            "module",
            "modules",
            "combine",
            "compose",
        ]
        .contains(&key(t).as_str())
    }) {
        return None;
    }
    // A trailing "text" is a foreground color only when its entire
    // preceding value is a valid named/hex color, never a content command.
    if ts.len() >= 2 && is(&ts[ts.len() - 1], "text") && parse_color(&ts[..ts.len() - 1], 1).is_ok()
    {
        return Some(canonical("color", &ts[..ts.len() - 1]));
    }
    // "a red background", "white text color", "dark theme", "center alignment".
    for n in 1..=3 {
        if ts.len() > n {
            let split = ts.len() - n;
            if let Some((name, used)) = property(&ts[split..]) {
                let values = &ts[..split];
                let valid = match name {
                    "background" | "color" => parse_color(values, 1).is_ok(),
                    "theme" => {
                        values.len() == 1 && ["dark", "light"].contains(&key(&values[0]).as_str())
                    }
                    "align" => {
                        values.len() == 1
                            && ["left", "right", "center", "centre"]
                                .contains(&key(&values[0]).as_str())
                    }
                    _ => {
                        properties::by_name(name).is_some_and(|spec| spec.parse(values, 1).is_ok())
                    }
                };
                if used == n && valid {
                    return Some(canonical(name, values));
                }
            }
        }
    }
    None
}
/// Split a series of complete color assignments on sentence punctuation.
/// Quoted content, decimal values and mixed prose are not split by this
/// pass, and conflict checks still run in the normal planner.
fn split_color_sentences(clauses: Vec<Clause>) -> Vec<Clause> {
    let mut out = Vec::new();
    for c in clauses {
        let mut pieces = Vec::new();
        let mut start = 0;
        for (i, token) in c.tokens.iter().enumerate() {
            if !token.quoted && token.text.ends_with(['.', '!', '?']) && i + 1 < c.tokens.len() {
                pieces.push(&c.tokens[start..=i]);
                start = i + 1;
            }
        }
        if start == 0 {
            out.push(c);
            continue;
        }
        pieces.push(&c.tokens[start..]);
        let normalized = pieces
            .into_iter()
            .map(|slice| {
                let p = property_phrase(slice)?;
                let name = p.first().map(key)?;
                if ["background", "color"].contains(&name.as_str())
                    && parse_color(&p[1..], c.line).is_ok()
                {
                    Some(Clause {
                        line: c.line,
                        tokens: p,
                    })
                } else {
                    None
                }
            })
            .collect::<Option<Vec<_>>>();
        if let Some(pieces) = normalized {
            out.extend(pieces);
        } else {
            out.push(c);
        }
    }
    out
}
fn normalize_clauses(clauses: Vec<Clause>) -> Vec<Clause> {
    let mut out: Vec<Clause> = Vec::new();
    for mut clause in clauses {
        if let Some((grid, cards)) = super::blocks::card_grid(&clause.tokens) {
            out.push(Clause {
                line: clause.line,
                tokens: grid,
            });
            clause.tokens = cards;
        }
        // A property label ending a line can consume a value on the next
        // physical line, not an independent command or a semicolon clause.
        if let Some(prev) = out.last_mut() {
            let ts = skip_prefix(&prev.tokens);
            let pending = ts.len() == 1
                && ([
                    "background",
                    "color",
                    "theme",
                    "align",
                    "paragraph",
                    "text",
                    "space",
                    "gap",
                ]
                .contains(&key(&ts[0]).as_str())
                    || properties::by_name(&key(&ts[0])).is_some());
            let values = &clause.tokens;
            let valid = pending
                && match key(&ts[0]).as_str() {
                    "background" | "color" => parse_color(values, clause.line).is_ok(),
                    "theme" => {
                        values.len() == 1 && ["dark", "light"].contains(&key(&values[0]).as_str())
                    }
                    "align" => {
                        values.len() == 1
                            && ["left", "right", "center", "centre"]
                                .contains(&key(&values[0]).as_str())
                    }
                    "space" | "gap" => spacer(values, clause.line).is_ok(),
                    name => properties::by_name(name).map_or_else(
                        || !command_start(values),
                        |spec| spec.parse(values, clause.line).is_ok(),
                    ),
                };
            if valid && clause.line > prev.line {
                prev.tokens.extend(clause.tokens);
                continue;
            }
        }
        if let Some(tokens) = property_phrase(&clause.tokens)
            .or_else(|| content_prefix(&clause.tokens))
            .or_else(|| desire_target(&clause.tokens))
        {
            clause.tokens = tokens;
        }
        out.push(clause);
    }
    out
}
pub(super) fn parse_color(ts: &[Token], line: usize) -> Result<String, Diagnostic> {
    let ts = text_value(ts);
    if ts.is_empty() || ts.len() > 4 {
        return Err(err(line, "Specify one colour name or #RRGGBB"));
    }
    let value = ts
        .iter()
        .map(|t| {
            if t.quoted {
                t.text.to_ascii_lowercase()
            } else {
                t.key()
            }
        })
        .collect::<Vec<_>>()
        .join("")
        .replace(' ', "");
    let color = match value.as_str() {
        "aliceblue" => "#F0F8FF",
        "antiquewhite" => "#FAEBD7",
        "aqua" => "#00FFFF",
        "aquamarine" => "#7FFFD4",
        "azure" => "#F0FFFF",
        "beige" => "#F5F5DC",
        "bisque" => "#FFE4C4",
        "black" => "#000000",
        "blanchedalmond" => "#FFEBCD",
        "blue" => "#0000FF",
        "blueviolet" => "#8A2BE2",
        "brown" => "#A52A2A",
        "burlywood" => "#DEB887",
        "cadetblue" => "#5F9EA0",
        "chartreuse" => "#7FFF00",
        "chocolate" => "#D2691E",
        "coral" => "#FF7F50",
        "cornflowerblue" => "#6495ED",
        "cornsilk" => "#FFF8DC",
        "crimson" => "#DC143C",
        "cyan" => "#00FFFF",
        "darkblue" => "#00008B",
        "darkcyan" => "#008B8B",
        "darkgoldenrod" => "#B8860B",
        "darkgray" => "#A9A9A9",
        "darkgreen" => "#006400",
        "darkgrey" => "#A9A9A9",
        "darkkhaki" => "#BDB76B",
        "darkmagenta" => "#8B008B",
        "darkolivegreen" => "#556B2F",
        "darkorange" => "#FF8C00",
        "darkorchid" => "#9932CC",
        "darkred" => "#8B0000",
        "darksalmon" => "#E9967A",
        "darkseagreen" => "#8FBC8F",
        "darkslateblue" => "#483D8B",
        "darkslategray" => "#2F4F4F",
        "darkslategrey" => "#2F4F4F",
        "darkturquoise" => "#00CED1",
        "darkviolet" => "#9400D3",
        "deeppink" => "#FF1493",
        "deepskyblue" => "#00BFFF",
        "dimgray" => "#696969",
        "dimgrey" => "#696969",
        "dodgerblue" => "#1E90FF",
        "firebrick" => "#B22222",
        "floralwhite" => "#FFFAF0",
        "forestgreen" => "#228B22",
        "fuchsia" => "#FF00FF",
        "gainsboro" => "#DCDCDC",
        "ghostwhite" => "#F8F8FF",
        "gold" => "#FFD700",
        "goldenrod" => "#DAA520",
        "gray" => "#808080",
        "green" => "#008000",
        "greenyellow" => "#ADFF2F",
        "grey" => "#808080",
        "honeydew" => "#F0FFF0",
        "hotpink" => "#FF69B4",
        "indianred" => "#CD5C5C",
        "indigo" => "#4B0082",
        "ivory" => "#FFFFF0",
        "khaki" => "#F0E68C",
        "lavender" => "#E6E6FA",
        "lavenderblush" => "#FFF0F5",
        "lawngreen" => "#7CFC00",
        "lemonchiffon" => "#FFFACD",
        "lightblue" => "#ADD8E6",
        "lightcoral" => "#F08080",
        "lightcyan" => "#E0FFFF",
        "lightgoldenrodyellow" => "#FAFAD2",
        "lightgray" => "#D3D3D3",
        "lightgreen" => "#90EE90",
        "lightgrey" => "#D3D3D3",
        "lightpink" => "#FFB6C1",
        "lightsalmon" => "#FFA07A",
        "lightseagreen" => "#20B2AA",
        "lightskyblue" => "#87CEFA",
        "lightslategray" => "#778899",
        "lightslategrey" => "#778899",
        "lightsteelblue" => "#B0C4DE",
        "lightyellow" => "#FFFFE0",
        "lime" => "#00FF00",
        "limegreen" => "#32CD32",
        "linen" => "#FAF0E6",
        "magenta" => "#FF00FF",
        "maroon" => "#800000",
        "mediumaquamarine" => "#66CDAA",
        "mediumblue" => "#0000CD",
        "mediumorchid" => "#BA55D3",
        "mediumpurple" => "#9370DB",
        "mediumseagreen" => "#3CB371",
        "mediumslateblue" => "#7B68EE",
        "mediumspringgreen" => "#00FA9A",
        "mediumturquoise" => "#48D1CC",
        "mediumvioletred" => "#C71585",
        "midnightblue" => "#191970",
        "mintcream" => "#F5FFFA",
        "mistyrose" => "#FFE4E1",
        "moccasin" => "#FFE4B5",
        "navajowhite" => "#FFDEAD",
        "navy" => "#000080",
        "oldlace" => "#FDF5E6",
        "olive" => "#808000",
        "olivedrab" => "#6B8E23",
        "orange" => "#FFA500",
        "orangered" => "#FF4500",
        "orchid" => "#DA70D6",
        "palegoldenrod" => "#EEE8AA",
        "palegreen" => "#98FB98",
        "paleturquoise" => "#AFEEEE",
        "palevioletred" => "#DB7093",
        "papayawhip" => "#FFEFD5",
        "peachpuff" => "#FFDAB9",
        "peru" => "#CD853F",
        "pink" => "#FFC0CB",
        "plum" => "#DDA0DD",
        "powderblue" => "#B0E0E6",
        "purple" => "#800080",
        "red" => "#FF0000",
        "rosybrown" => "#BC8F8F",
        "royalblue" => "#4169E1",
        "saddlebrown" => "#8B4513",
        "salmon" => "#FA8072",
        "sandybrown" => "#F4A460",
        "seagreen" => "#2E8B57",
        "seashell" => "#FFF5EE",
        "sienna" => "#A0522D",
        "silver" => "#C0C0C0",
        "skyblue" => "#87CEEB",
        "slateblue" => "#6A5ACD",
        "slategray" => "#708090",
        "slategrey" => "#708090",
        "snow" => "#FFFAFA",
        "springgreen" => "#00FF7F",
        "steelblue" => "#4682B4",
        "tan" => "#D2B48C",
        "teal" => "#008080",
        "thistle" => "#D8BFD8",
        "tomato" => "#FF6347",
        "turquoise" => "#40E0D0",
        "violet" => "#EE82EE",
        "wheat" => "#F5DEB3",
        "white" => "#FFFFFF",
        "whitesmoke" => "#F5F5F5",
        "yellow" => "#FFFF00",
        "yellowgreen" => "#9ACD32",
        "rebeccapurple" => "#663399",
        "cream" => "#FFF8E7",
        "transparent" => "transparent",
        v if v.len() == 4
            && v.starts_with('#')
            && v[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            let digits = v[1..].chars().flat_map(|c| [c, c]).collect::<String>();
            return Ok(format!("#{}", digits.to_ascii_uppercase()));
        }
        v if v.len() == 7
            && v.starts_with('#')
            && v[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            return Ok(v.to_ascii_uppercase());
        }
        _ => {
            return Err(err(
                line,
                "Unknown colour; use a named CSS colour or #RRGGBB",
            ))
        }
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
pub(super) fn spacer(ts: &[Token], line: usize) -> Result<u32, Diagnostic> {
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
    plan_with_glossary(input, &super::terminology::Glossary::new())
}
pub(super) fn plan_with_glossary(
    input: &str,
    inherited: &super::terminology::Glossary,
) -> Result<Plan, Diagnostic> {
    let (clauses, glossary) = super::terminology::expand(lex(input)?, inherited)?;
    let clauses = super::interaction_roles::normalize(&clauses)?.unwrap_or(clauses);
    let clauses = super::record_roles::normalize(&clauses)?.unwrap_or(clauses);
    let clauses = super::calculator_roles::normalize(&clauses)?.unwrap_or(clauses);
    let clauses = super::quantity_relations::normalize(&clauses)?.unwrap_or(clauses);
    let clauses = super::content_roles::normalize(&clauses)?.unwrap_or(clauses);
    let mut target = None;
    let mut elements = Vec::new();
    let mut style = Style::default();
    let mut config = serde_json::Map::new();
    let mut selections: Vec<String> = Vec::new();
    let mut pending = None;
    let mut target_line = 1;
    let mut style_line = 1;
    let mut config_lines = std::collections::BTreeMap::new();
    let clauses = normalize_clauses(split_inline(super::prose::normalize(
        split_color_sentences(clauses),
    )?)?);
    // An unquoted colour immediately following "text" in a prompt with an
    // explicit background is a visual assignment. Quote the word to display it.
    let has_background = clauses
        .iter()
        .any(|c| c.tokens.first().is_some_and(|t| is(t, "background")));
    for clause in clauses {
        let line = clause.line;
        let mut ts = natural_prefix(skip_prefix(&clause.tokens));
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
            checked_content(ts, line)?;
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
            // Shorthand "heading Store." ends an instruction; quoted
            // labels and explicit prose ("heading that says Welcome.")
            // preserve supplied punctuation exactly.
            checked_content(v, line)?;
            let mut heading_tokens = v.to_vec();
            if v.len() == ts[n..].len() {
                if let Some(last) = heading_tokens.last_mut() {
                    if !last.quoted && last.text.ends_with('.') && !last.text.ends_with("..") {
                        last.text.pop();
                    }
                }
            }
            elements.push(LocatedElement {
                line,
                element: Element::Heading {
                    level,
                    text: heading_text(&heading_tokens, level),
                },
            });
            continue;
        }
        if let Some((counter, button)) = super::interactive::contextual_counter(ts, line)? {
            if let super::interactive::Widget::Counter { name, .. } = &counter {
                if !elements.iter().any(|e|matches!(&e.element,Element::Interactive(super::interactive::Widget::Counter{name:old,..}) if old.eq_ignore_ascii_case(name))){
                    elements.push(LocatedElement{line,element:Element::Interactive(counter)});
                }
            }
            elements.push(LocatedElement {
                line,
                element: Element::Interactive(button),
            });
            continue;
        }
        if let Some(component) = super::components::parse(ts, line)? {
            elements.push(LocatedElement {
                line,
                element: Element::Component(component),
            });
            continue;
        }
        // A following explicit display request referring to the immediately
        // preceding calculation is already satisfied by that output element.
        let normalized = ts.iter().map(key).collect::<Vec<_>>().join(" ");
        if [
            "display the answer",
            "display the result",
            "show the result",
            "display the result on the page",
            "show the answer",
        ]
        .contains(&normalized.as_str())
            && elements.last().is_some_and(|e| {
                matches!(
                    e.element,
                    Element::Block(
                        super::blocks::Block::Calculation(_)
                            | super::blocks::Block::DecimalCalculation(_)
                    )
                )
            })
        {
            continue;
        }
        if let Some(blocks) = super::blocks::parse(ts, line)? {
            for block in blocks {
                elements.push(LocatedElement {
                    line,
                    element: Element::Block(block),
                });
            }
            if elements.len() > MAX_CLAUSES {
                return Err(err(line, "Too many page elements"));
            }
            continue;
        }
        if let Some(widget) = super::interactive::parse(ts, line)? {
            elements.push(LocatedElement {
                line,
                element: Element::Interactive(widget),
            });
            continue;
        }
        if has_background && is(&ts[0], "text") && ts[1..].iter().all(|t| !t.quoted) {
            if let Ok(color) = parse_color(&ts[1..], line) {
                style_line = line;
                set_once(&mut style.color, color, line, "text colours")?;
                continue;
            }
        }
        if ["paragraph", "text"].contains(&key(&ts[0]).as_str()) {
            let v = text_value(&ts[1..]);
            if v.is_empty() {
                return Err(err(line, "Provide the paragraph text"));
            }
            checked_content(v, line)?;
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
        if let Some(spec) = properties::by_name(&key(&ts[0])) {
            style_line = line;
            let value = spec.parse(&ts[1..], line)?;
            if style
                .properties
                .get(spec.name)
                .is_some_and(|prior| prior != &value)
            {
                return Err(err(line, format!("Conflicting {}; choose one", spec.name)));
            }
            style.properties.insert(spec.name.into(), value);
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
            checked_content(v, line)?;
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
        && style == Style::default()
        && elements
            .iter()
            .all(|e| matches!(e.element, Element::Spacer(_)))
    {
        return Err(err(1, "Add a heading or paragraph to the page"));
    }
    if matches!(target, Target::Module(_)) && !elements.is_empty() {
        return Err(err(elements[0].line,"This module cannot yet be combined with custom page elements; choose a standalone module or page"));
    }
    if style.properties.contains_key("grid columns") && style.properties.contains_key("layout") {
        return Err(err(
            style_line,
            "Choose a grid or a flex layout direction, not both",
        ));
    }
    if style
        .properties
        .get("layout")
        .and_then(|v| v.as_str())
        .is_some_and(|direction| direction.starts_with("row"))
        && elements
            .iter()
            .any(|item| matches!(item.element, Element::Spacer(_)))
    {
        return Err(err(
            style_line,
            "Horizontal layouts use content gap; explicit spacers are vertical.",
        ));
    }
    Ok(Plan {
        target,
        elements,
        style,
        config,
        target_line,
        style_line,
        config_lines,
        glossary,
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
