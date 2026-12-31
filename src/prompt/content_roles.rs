//! Whole-page, sentence-bounded content role extraction. We normalize into
//! existing validated page clauses; the view compiler stays authoritative.
use super::{
    intent::{parse_color, property_phrase},
    properties, Clause, Token, MAX_CLAUSES,
};
use crate::Diagnostic;

fn key(ts: &[Token], i: usize) -> String {
    ts.get(i).map(Token::key).unwrap_or_default()
}
fn starts(ts: &[Token], p: &[&str]) -> bool {
    ts.len() >= p.len() && ts.iter().zip(p).all(|(t, k)| !t.quoted && t.key() == *k)
}
fn drop_prefix<'a>(ts: &'a [Token], choices: &[&[&str]]) -> &'a [Token] {
    choices
        .iter()
        .find(|p| starts(ts, p))
        .map_or(ts, |p| &ts[p.len()..])
}
fn tk(text: &str) -> Token {
    Token {
        text: text.into(),
        quoted: false,
    }
}
fn clause(line: usize, ts: Vec<Token>) -> Clause {
    Clause { line, tokens: ts }
}
fn literal(line: usize, role: &str, value: &str) -> Clause {
    clause(
        line,
        vec![
            tk(role),
            Token {
                text: value.into(),
                quoted: true,
            },
        ],
    )
}
fn join(ts: &[Token]) -> String {
    ts.iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}
fn article(ts: &[Token]) -> &[Token] {
    drop_prefix(ts, &[&["a"], &["an"], &["the"]])
}
fn intro(ts: &[Token]) -> &[Token] {
    let ts = drop_prefix(ts, &[&["then"], &["please"], &["now"]]);
    let ts = drop_prefix(
        ts,
        &[
            &["below", "that"],
            &["under", "it"],
            &["under", "the", "title"],
            &["below", "it"],
            &["after", "that"],
        ],
    );
    drop_prefix(
        ts,
        &[
            &["add"],
            &["put"],
            &["display"],
            &["show"],
            &["write"],
            &["place"],
            &["include"],
            &["insert"],
        ],
    )
}
fn role(ts: &[Token]) -> Option<(&'static str, &[Token])> {
    let ts = article(intro(ts));
    let ts = drop_prefix(ts, &[&["another"], &["short"]]);
    let (r, n) = if starts(ts, &["page", "title"])
        || starts(ts, &["main", "title"])
        || starts(ts, &["main", "heading"])
    {
        ("heading", 2)
    } else if starts(ts, &["smaller", "heading"])
        || starts(ts, &["small", "heading"])
        || starts(ts, &["secondary", "heading"])
    {
        ("subheading", 2)
    } else {
        match key(ts, 0).as_str() {
            "heading" | "title" | "headline" => ("heading", 1),
            "subheading" | "subtitle" | "sub-heading" => ("subheading", 1),
            "text" | "paragraph" | "sentence" | "line" => ("paragraph", 1),
            _ => return None,
        }
    };
    let v = drop_prefix(
        &ts[n..],
        &[
            &["should", "be"],
            &["must", "be"],
            &["that", "says"],
            &["that", "reads"],
            &["which", "says"],
            &["which", "reads"],
            &["called"],
            &["named"],
            &["reading"],
            &["saying"],
            &["reads"],
            &["says"],
            &["is"],
            &["as"],
        ],
    );
    Some((r, v))
}
fn implicit_body(ts: &[Token]) -> Option<&[Token]> {
    for p in [
        &["below", "that", "write"][..],
        &["under", "it", "write"],
        &["below", "it", "write"],
        &["under", "the", "title", "write"],
    ] {
        if starts(ts, p) {
            return Some(&ts[p.len()..]);
        }
    }
    None
}
fn external_start(ts: &[Token]) -> bool {
    [
        "upload",
        "send",
        "publish",
        "execute",
        "run",
        "fetch",
        "delete",
        "store",
        "transfer",
        "email",
        "download",
        "connect",
        "install",
        "collect",
        "exfiltrate",
        "contact",
        "submit",
        "share",
        "save",
    ]
    .contains(&key(ts, 0).as_str())
        || starts(ts, &["call", "an", "api"])
        || starts(ts, &["call", "the", "api"])
        || starts(ts, &["add", "a", "script"])
        || starts(ts, &["do", "not", "tell"])
}
/// Existing shorthand accepts free unquoted text. Do not reinterpret a
/// separately phrased external/action instruction as that literal.
pub(super) fn external_tail(ts: &[Token]) -> bool {
    for i in 1..ts.len() {
        if ts[i].quoted {
            continue;
        }
        let prev = &ts[i - 1];
        if !prev.quoted
            && (prev.text.ends_with(['.', '!', '?', ';', ','])
                || ["then", "and"].contains(&prev.key().as_str()))
            && external_start(&ts[i..])
        {
            return true;
        }
    }
    false
}
fn value(ts: &[Token], heading: bool) -> Option<String> {
    if ts.is_empty() || ts.len() > 128 || external_tail(ts) {
        return None;
    }
    if ts.iter().any(|t| t.quoted) {
        return None;
    }
    let mut val = join(ts);
    if heading {
        val = val.trim_end_matches(['.', ':', ',']).to_owned();
    } else if val.ends_with(',') {
        val.pop();
    }
    if val.trim().is_empty() || val.len() > 1024 || val.chars().any(char::is_control) {
        return None;
    }
    // Structured content with a second unconsumed role marker is not a title.
    Some(val)
}
fn segments(clauses: &[Clause]) -> Vec<Clause> {
    let mut out = Vec::new();
    for c in clauses {
        let mut start = 0;
        for (i, t) in c.tokens.iter().enumerate() {
            if !t.quoted && t.text.ends_with(['.', '!', '?']) && i + 1 < c.tokens.len() {
                out.push(clause(c.line, c.tokens[start..=i].to_vec()));
                start = i + 1;
            }
        }
        if start < c.tokens.len() {
            out.push(clause(c.line, c.tokens[start..].to_vec()));
        }
    }
    out
}
fn content_parts(ts: &[Token]) -> Vec<&[Token]> {
    let mut start = 0;
    let mut out = Vec::new();
    for i in 1..ts.len() {
        if i <= start {
            continue;
        }
        if ["and", "then"].contains(&key(ts, i).as_str()) && role(&ts[i + 1..]).is_some() {
            out.push(&ts[start..i]);
            start = i + 1;
        } else if starts(&ts[i..], &["and", "then"]) && role(&ts[i + 2..]).is_some() {
            out.push(&ts[start..i]);
            start = i + 2;
        }
    }
    if start < ts.len() {
        out.push(&ts[start..]);
    }
    out
}
fn section(ts: &[Token], line: usize, out: &mut Vec<Clause>) -> Option<()> {
    let ts = drop_prefix(article(intro(ts)), &[&["another"]]);
    if key(ts, 0) != "section" {
        return None;
    }
    let rest = &ts[1..];
    let delim = (0..rest.len()).find(|i| {
        rest[*i].text.ends_with(':')
            || starts(&rest[*i..], &["with", "text"])
            || starts(&rest[*i..], &["with", "the", "text"])
    })?;
    let (head, body) = if rest[delim].text.ends_with(':') {
        let body = &rest[delim + 1..];
        (
            &rest[..=delim],
            drop_prefix(body, &[&["text"], &["paragraph"]]),
        )
    } else {
        (
            &rest[..delim],
            drop_prefix(
                &rest[delim..],
                &[&["with", "the", "text"], &["with", "text"]],
            ),
        )
    };
    let title = value(head, true)?;
    let body = value(body, false)?;
    out.push(literal(line, "subheading", &title));
    out.push(literal(line, "paragraph", &body));
    Some(())
}
fn section_list(ts: &[Token], line: usize, out: &mut Vec<Clause>) -> Option<()> {
    let ts = article(intro(ts));
    let count = match key(ts, 0).as_str() {
        "two" | "2" => 2,
        "three" | "3" => 3,
        "four" | "4" => 4,
        _ => return None,
    };
    if key(ts, 1) != "sections" || !ts[1].text.ends_with(':') {
        return None;
    }
    let rest = &ts[2..];
    let mut pieces = Vec::new();
    let mut start = 0;
    for i in 1..rest.len() {
        if rest[i - 1].text.ends_with(',') && key(rest, i) == "and" {
            pieces.push(&rest[start..i]);
            start = i + 1;
        }
    }
    if start < rest.len() {
        pieces.push(&rest[start..]);
    }
    if pieces.len() != count {
        return None;
    }
    for p in pieces {
        let mut t = vec![tk("section")];
        t.extend_from_slice(p);
        section(&t, line, out)?;
    }
    Some(())
}
fn style_atom(ts: &[Token], line: usize, inherited_style: bool) -> Option<Clause> {
    let explicit = ["keep", "leave", "use", "set", "make", "give"].contains(&key(ts, 0).as_str())
        || inherited_style;
    let ts = drop_prefix(
        ts,
        &[
            &["keep"],
            &["leave"],
            &["use"],
            &["set"],
            &["make"],
            &["give", "it"],
        ],
    );
    let ts = article(ts);
    let ts = if ts.len() > 3 && starts(&ts[ts.len() - 3..], &["on", "the", "page"]) {
        &ts[..ts.len() - 3]
    } else {
        ts
    };
    let mut normalized = property_phrase(ts).or_else(|| {
        if explicit && key(ts, 0) == "text" && parse_color(&ts[1..], line).is_ok() {
            let mut v = vec![tk("color")];
            v.extend_from_slice(&ts[1..]);
            return Some(v);
        }
        // Generic value-first dimensions with conventional property nouns.
        let last = key(ts, ts.len().checked_sub(1)?);
        if last == "padding" || last == "gap" {
            let name = if last == "gap" {
                "content gap"
            } else {
                "padding"
            };
            let stop = ts.len() - 1;
            let values = if stop > 0 && key(ts, stop - 1) == "of" {
                &ts[..stop - 1]
            } else {
                &ts[..stop]
            };
            properties::by_name(name)?.parse(values, line).ok()?;
            let mut v = vec![tk(name)];
            v.extend_from_slice(values);
            Some(v)
        } else {
            None
        }
    })?;
    let name = normalized.first()?.text.clone();
    let values = &normalized[1..];
    match name.as_str() {
        "background" | "color" => {
            parse_color(values, line).ok()?;
        }
        "align" => {
            if values.len() != 1
                || !["center", "centre", "left", "right"].contains(&key(values, 0).as_str())
            {
                return None;
            }
        }
        name => {
            properties::by_name(name)?.parse(values, line).ok()?;
        }
    }
    if let Some(last) = normalized.last_mut() {
        if !last.quoted {
            last.text = last.text.trim_end_matches(['.', '!', '?']).to_owned();
        }
    }
    Some(clause(line, normalized))
}
fn styles(ts: &[Token], line: usize) -> Option<Vec<Clause>> {
    if let Some(c) = style_atom(ts, line, false) {
        return Some(vec![c]);
    }
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..ts.len() {
        if i <= start {
            continue;
        }
        let conjunction = ["and", "with"].contains(&key(ts, i).as_str());
        if conjunction || ts[i - 1].text.ends_with(',') {
            out.push(style_atom(&ts[start..i], line, start > 0)?);
            start = i + usize::from(conjunction);
        }
    }
    if start == 0 || start >= ts.len() {
        return None;
    }
    out.push(style_atom(&ts[start..], line, true)?);
    Some(out)
}
fn context_ok(context: &[Token]) -> bool {
    !context.is_empty()
        && context.len() <= 8
        && context.iter().all(|t| {
            !t.quoted
                && t.key().chars().all(|c| c.is_alphabetic() || c == '-')
                && ![
                    "and", "then", "with", "upload", "send", "write", "execute", "run", "publish",
                    "store", "fetch", "delete", "build", "create", "collect", "install", "connect",
                    "transfer", "download", "needs", "requires",
                ]
                .contains(&t.key().as_str())
        })
}
fn page_intro(ts: &[Token], line: usize, out: &mut Vec<Clause>) -> Option<Vec<Token>> {
    let ts = if ["my", "our"].contains(&key(ts, 0).as_str()) {
        let marker = ts
            .iter()
            .position(|t| ["needs", "requires"].contains(&t.key().as_str()))?;
        if marker < 2 || !context_ok(&ts[1..marker]) {
            return None;
        }
        &ts[marker + 1..]
    } else {
        ts
    };
    let ts = drop_prefix(
        ts,
        &[
            &["create"],
            &["make"],
            &["build"],
            &["give", "me"],
            &["i", "need"],
            &["i", "want"],
        ],
    );
    let ts = article(ts);
    let ts = drop_prefix(ts, &[&["simple"], &["small"], &["single"]]);
    let n = if starts(ts, &["landing", "page"]) || starts(ts, &["web", "page"]) {
        2
    } else if ["page", "website", "site"].contains(&key(ts, 0).as_str()) {
        1
    } else {
        let i = ts.iter().position(|t| t.key() == "page")?;
        if i == 0 || i > 3 {
            return None;
        }
        let color = parse_color(&ts[..i], line).ok()?;
        out.push(clause(line, vec![tk("background"), tk(&color)]));
        i + 1
    };
    let tail = &ts[n..];
    if tail.is_empty() {
        return Some(Vec::new());
    }
    if starts(tail, &["for"]) {
        let context = article(&tail[1..]);
        // Non-operative topic context may be left unspecified in the view,
        // but never absorb action verbs, conjunctions or extra requirements.
        if !context_ok(context) {
            return None;
        }
        return Some(Vec::new());
    }
    if ["called", "named", "titled"].contains(&key(tail, 0).as_str()) {
        let t = &tail[1..];
        let end = (0..t.len())
            .find(|i| key(t, *i) == "with" && role(&t[i + 1..]).is_some())
            .unwrap_or(t.len());
        let title = value(&t[..end], true)?;
        out.push(literal(line, "heading", &title));
        return Some(if end < t.len() {
            t[end + 1..].to_vec()
        } else {
            Vec::new()
        });
    }
    if starts(tail, &["with"]) && role(&tail[1..]).is_some() {
        return Some(tail[1..].to_vec());
    }
    None
}
fn parse_content(ts: &[Token], line: usize, out: &mut Vec<Clause>) -> Option<()> {
    for part in content_parts(ts) {
        let (r, mut v) = role(part).or_else(|| implicit_body(part).map(|v| ("paragraph", v)))?;
        let centered =
            r == "heading" && v.len() > 3 && starts(&v[v.len() - 3..], &["in", "the", "center"]);
        if centered {
            v = &v[..v.len() - 3];
        }
        let val = value(v, r != "paragraph")?;
        out.push(literal(line, r, &val));
        if centered {
            out.push(clause(line, vec![tk("align"), tk("center")]));
        }
    }
    Some(())
}
/// Only fully understood unquoted, multi-sentence static page descriptions
/// are rewritten. All content is literal, styles are typed and revalidated.
pub(super) fn normalize(clauses: &[Clause]) -> Result<Option<Vec<Clause>>, Diagnostic> {
    if clauses.iter().flat_map(|c| &c.tokens).any(|t| t.quoted) {
        return Ok(None);
    }
    let s = segments(clauses);
    if s.len() < 2 || s.len() > MAX_CLAUSES {
        return Ok(None);
    }
    let mut out = Vec::new();
    let mut i = 0;
    let mut has_page = false;
    while i < s.len() {
        let c = &s[i];
        let ts = c.tokens.as_slice();
        if external_start(ts) {
            return Ok(None);
        }
        let mut trial = out.clone();
        if i == 0 {
            if let Some(tail) = page_intro(ts, c.line, &mut trial) {
                if !tail.is_empty() && parse_content(&tail, c.line, &mut trial).is_none() {
                    return Ok(None);
                }
                out = trial;
                has_page = true;
                i += 1;
                continue;
            }
        }
        if let Some((r, v)) = role(ts) {
            if v.is_empty() {
                let Some(next) = s.get(i + 1) else {
                    return Ok(None);
                };
                if role(&next.tokens).is_some()
                    || styles(&next.tokens, next.line).is_some()
                    || external_start(&next.tokens)
                {
                    return Ok(None);
                }
                let Some(val) = value(&next.tokens, r != "paragraph") else {
                    return Ok(None);
                };
                out.push(literal(c.line, r, &val));
                i += 2;
                continue;
            }
        }
        // A complete property comes before a bare "text" role.
        if let Some(st) = styles(ts, c.line) {
            out.extend(st);
            i += 1;
            continue;
        }
        trial = out.clone();
        if section(ts, c.line, &mut trial).is_some()
            || section_list(ts, c.line, &mut trial).is_some()
        {
            out = trial;
            i += 1;
            continue;
        }
        trial = out.clone();
        if parse_content(ts, c.line, &mut trial).is_some() {
            out = trial;
            i += 1;
            continue;
        }
        return Ok(None);
    }
    let head = out
        .iter()
        .filter(|c| key(&c.tokens, 0) == "heading")
        .count();
    let body = out
        .iter()
        .filter(|c| key(&c.tokens, 0) == "paragraph")
        .count();
    if head != 1 || body == 0 || (!has_page && out.len() < 2) || out.len() > MAX_CLAUSES {
        return Ok(None);
    }
    // Explicitly selecting a page prevents fuzzy module interpretation.
    out.insert(0, clause(1, vec![tk("create"), tk("page")]));
    Ok(Some(out))
}
