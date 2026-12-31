//! Resolve explicitly described local interaction roles before code generation.
//! Each recognized clause is consumed in full; labels and messages are literal,
//! and no host calls or arbitrary code are inferred from prose.
use super::{Clause, Token};
use crate::Diagnostic;
use regex::Regex;
use std::collections::BTreeSet;

fn capture(pattern: &str, text: &str) -> Option<Vec<String>> {
    let re = Regex::new(&format!("(?i)^(?:{pattern})$")).ok()?;
    let m = re.captures(text)?;
    Some(
        (1..m.len())
            .map(|i| m.get(i).map_or("", |v| v.as_str()).to_owned())
            .collect(),
    )
}
fn literal(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && !s.chars().any(char::is_control)
        && !s.contains("://")
        && !s.split(|c: char| !c.is_alphanumeric()).any(|w| {
            matches!(
                w.to_ascii_lowercase().as_str(),
                "upload"
                    | "uploads"
                    | "email"
                    | "emails"
                    | "send"
                    | "sends"
                    | "server"
                    | "database"
                    | "javascript"
                    | "execute"
                    | "fetch"
                    | "delete"
                    | "charge"
                    | "automatically"
                    | "download"
                    | "run"
                    | "then"
                    | "otherwise"
                    | "simultaneously"
                    | "redirect"
                    | "transfer"
                    | "publish"
                    | "webhook"
                    | "api"
                    | "browser"
                    | "passwords"
                    | "credentials"
                    | "persist"
                    | "save"
                    | "submit"
                    | "navigate"
            )
        })
}
fn label(s: &str) -> bool {
    literal(s, 64)
        && s.split_whitespace().count() <= 8
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\'' | '’'))
        && !s.split_whitespace().any(|w| {
            matches!(
                w.to_ascii_lowercase().as_str(),
                "and" | "or" | "with" | "when" | "that" | "called" | "named"
            )
        })
}
fn declared_count(s: &str) -> Option<usize> {
    let n = match s.to_ascii_lowercase().as_str() {
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        _ => s.parse().ok()?,
    };
    (2..=12).contains(&n).then_some(n)
}
fn labels(s: &str) -> Option<Vec<String>> {
    let sep = Regex::new(r"(?i)\s*,\s*(?:and\s+)?|\s+and\s+").ok()?;
    let values = sep
        .split(s)
        .map(str::trim)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let unique = values
        .iter()
        .map(|s| s.to_lowercase())
        .collect::<BTreeSet<_>>();
    (values.len() >= 2
        && values.len() <= 12
        && unique.len() == values.len()
        && values.iter().all(|s| label(s)))
    .then_some(values)
}
fn statements(clauses: &[Clause]) -> Vec<String> {
    let mut out = Vec::new();
    for c in clauses {
        let mut cur = Vec::new();
        for t in &c.tokens {
            let end = t.text.ends_with(['.', '!', '?']);
            cur.push(t.text.trim_end_matches(['.', '!']).to_owned());
            if end {
                out.push(cur.join(" "));
                cur.clear();
            }
        }
        if !cur.is_empty() {
            out.push(cur.join(" "));
        }
    }
    out
}
fn token(s: &str, quoted: bool) -> Token {
    Token {
        text: s.into(),
        quoted,
    }
}
fn command(line: usize, key: &str, args: Vec<Token>) -> Clause {
    let mut tokens = vec![token(key, false)];
    tokens.extend(args);
    Clause { line, tokens }
}
fn q(s: &str) -> Token {
    token(s, true)
}
fn t(s: &str) -> Token {
    token(s, false)
}
fn local(line: usize, kind: &str, values: &[String]) -> Vec<Clause> {
    vec![command(line, kind, values.iter().map(|v| q(v)).collect())]
}
fn resolve(parts: &[String], line: usize) -> Option<Vec<Clause>> {
    let first = parts.first()?;
    // Reveal role: named control, explicit reversible action, literal content.
    if let Some(m) = capture(
        r"(?:a|create a|make a|add a) button (?:named|called|labelled|labeled) (.+?) that opens (?:a |a small )?(?:help )?message",
        first,
    ) {
        if parts.len() != 3
            || !label(&m[0])
            || capture(
                r"(?:click|press) it again to (?:close|hide) the message",
                &parts[1],
            )
            .is_none()
        {
            return None;
        }
        let body = capture(r"(?:it|the message) should say (.+)", &parts[2])?;
        if !literal(&body[0], 512) {
            return None;
        }
        return Some(vec![command(
            line,
            "local-toggle",
            vec![q(&m[0]), q(&body[0]), t("hidden")],
        )]);
    }
    if let Some(m) = capture(
        r"(?:make|create|add) a button (?:called|named|labelled|labeled) (.+?) that (?:reveals|shows) a message saying (.+)",
        first,
    ) {
        if parts.len() != 2
            || !label(&m[0])
            || !literal(&m[1], 512)
            || capture(
                r"(?:press|click) it again to (?:hide|close) the message",
                &parts[1],
            )
            .is_none()
        {
            return None;
        }
        return Some(vec![command(
            line,
            "local-toggle",
            vec![q(&m[0]), q(&m[1]), t("hidden")],
        )]);
    }
    // Separate, named counters: declare all identities, initial value, and
    // specifically one increment control for each. Existing widgets own state.
    let tallies = capture(
        r"(?:on one screen )?track (\w+) (?:tallies|counters),? (.+)",
        first,
    )
    .and_then(|m| {
        (parts.len() == 3
            && capture(
                r"(?:give|add) (?:one|a) plus button (?:to|for) each(?: counter)?",
                &parts[1],
            )
            .is_some()
            && capture(
                r"they should start at (?:zero|0) and not change each other",
                &parts[2],
            )
            .is_some())
        .then(|| (m[0].clone(), m[1].clone()))
    });
    let counters = capture(
        r"track (.+?) as (\w+) (?:separate|independent) counters,? starting at (?:zero|0)",
        first,
    )
    .and_then(|m| {
        (parts.len() == 2
            && capture(
                r"(?:add|give) (?:a|one) plus button (?:for|to) each(?: counter)?",
                &parts[1],
            )
            .is_some())
        .then(|| (m[1].clone(), m[0].clone()))
    });
    if let Some((count, data)) = tallies.or(counters) {
        let names = labels(&data)?;
        if names.len() != declared_count(&count)? {
            return None;
        }
        let mut out = Vec::new();
        for name in names {
            out.push(command(
                line,
                "counter",
                vec![q(&name), t("starting"), t("at"), t("0")],
            ));
            out.push(command(
                line,
                "button",
                vec![
                    q(&format!("+ {name}")),
                    t("increments"),
                    t("counter"),
                    q(&name),
                    t("by"),
                    t("1"),
                ],
            ));
        }
        return Some(out);
    }
    // Checklist uses the same typed boolean list/count contract as attendance.
    if let Some(m) = capture(
        r"(?:give me|create|make|build) a checklist (?:of|with) (.+?)(?:, all initially unchecked)?",
        first,
    ) {
        let explicit = first
            .to_ascii_lowercase()
            .ends_with(", all initially unchecked");
        let data = if explicit {
            m[0].trim_end_matches(", all initially unchecked")
                .to_owned()
        } else {
            m[0].clone()
        };
        let count = if explicit && parts.len() == 2 {
            &parts[1]
        } else if !explicit
            && parts.len() == 3
            && capture(r"(?:everything|all|all tasks) starts? unchecked", &parts[1]).is_some()
        {
            &parts[2]
        } else {
            return None;
        };
        capture(
            r"(?:show|display) (?:how many i have finished|the completed count|the number of completed tasks)",
            count,
        )?;
        let mut args = Vec::new();
        for value in labels(&data)? {
            if !args.is_empty() {
                args.push(t("and"));
            }
            args.push(q(&value));
        }
        return Some(vec![command(line, "checklist-count", args)]);
    }
    // Tab declarations must have one associated literal per declared label and
    // an explicit valid starting page, regardless of body declaration order.
    if let Some(m) = capture(
        r"(?:add|build|create|make) (?:(\w+) )?tabs (?:called|named) (.+)",
        first,
    ) {
        let names = labels(&m[1])?;
        if (!m[0].is_empty() && declared_count(&m[0])? != names.len())
            || parts.len() != names.len() + 2
        {
            return None;
        }
        let initial = capture(
            r"(?:start on|initially open|initially select) (.+)",
            parts.last()?,
        )?;
        let selected = names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(&initial[0]))?;
        let mut bodies = vec![None; names.len()];
        for part in &parts[1..parts.len() - 1] {
            let pair = capture(r"(.+?) (?:contains|shows) (.+)", part)?;
            let i = names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(&pair[0]))?;
            if !literal(&pair[1], 512) || bodies[i].replace(pair[1].clone()).is_some() {
                return None;
            }
        }
        let pages = names
            .iter()
            .zip(bodies)
            .map(|(title, content)| Some(serde_json::json!({"title":title,"content":content?})))
            .collect::<Option<Vec<_>>>()?;
        return Some(vec![
            command(line, "create", vec![t("tabs")]),
            command(
                line,
                "configure",
                vec![
                    t("pages"),
                    t("to"),
                    t(&serde_json::json!(pages).to_string()),
                ],
            ),
            command(
                line,
                "configure",
                vec![t("initial"), t("to"), t(&selected.to_string())],
            ),
        ]);
    }
    // Two-sided local card. No inferred answer or action.
    if let Some(m) = capture(
        r"(?:a simple |a |create a |make a )flashcard(?::| with) front (?:says|text) (.+?)(?:, (?:and )?| and )back (?:says|text) (.+)",
        first,
    ) {
        if parts.len() != 2 || !literal(&m[0], 512) || !literal(&m[1], 512) || m[0] == m[1] {
            return None;
        }
        let b = capture(
            r"a button (.+?) turns it over and pressing again returns to the question",
            &parts[1],
        )
        .or_else(|| {
            capture(
                r"(?:press|click) (.+?) to flip between the two sides",
                &parts[1],
            )
        })?;
        if !label(&b[0]) {
            return None;
        }
        return Some(local(
            line,
            "local-flashcard",
            &[m[0].clone(), m[1].clone(), b[0].clone()],
        ));
    }
    // Explicit quiz question, distinct options, reference to a declared
    // correct option, and two literal feedback messages.
    if let Some(m) = capture(
        r"(?:make|create|build) a (?:(\w+)-option question|question with (\w+) options): (.+\?)",
        first,
    ) {
        if parts.len() != 3 || !literal(&m[2], 512) {
            return None;
        }
        let options = labels(&capture(r"options (.+)", &parts[1])?[0])?;
        let count = if m[0].is_empty() { &m[1] } else { &m[0] };
        if options.len() != declared_count(count)? {
            return None;
        }
        let f = capture(
            r"(?:show|display) (.+?) when i choose (.+?) and (.+?) otherwise",
            &parts[2],
        )
        .or_else(|| {
            capture(
                r"(?:show|display) (.+?) for (.+?) and (.+?) for (?:either|any|every) other choice",
                &parts[2],
            )
        })?;
        let correct = options
            .iter()
            .position(|opt| opt.eq_ignore_ascii_case(&f[1]))?;
        if !literal(&f[0], 128) || !literal(&f[2], 128) || f[0] == f[2] {
            return None;
        }
        let mut values = vec![
            m[2].clone(),
            options[correct].clone(),
            f[0].clone(),
            f[2].clone(),
        ];
        values.extend(options);
        return Some(local(line, "local-quiz", &values));
    }
    None
}
pub(super) fn normalize(clauses: &[Clause]) -> Result<Option<Vec<Clause>>, Diagnostic> {
    if clauses.iter().flat_map(|c| &c.tokens).any(|t| t.quoted) {
        return Ok(None);
    }
    let first = clauses[0].keys().join(" ");
    if ![
        "button",
        "tallies",
        "counters",
        "checklist",
        "tabs",
        "flashcard",
        "question",
    ]
    .iter()
    .any(|v| first.contains(v))
    {
        return Ok(None);
    }
    Ok(resolve(&statements(clauses), clauses[0].line))
}
