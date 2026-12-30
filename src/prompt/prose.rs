//! Strict, complete constructions for natural English requests which produce
//! multiple typed clauses. Quoted names remain literal; unsupported tails do
//! not disappear. The normal planner remains responsible for all validation.
use super::{blocks, Clause, Token};
use crate::Diagnostic;
fn k(ts: &[Token], i: usize) -> String {
    ts.get(i)
        .filter(|t| !t.quoted)
        .map(Token::key)
        .unwrap_or_default()
}
fn t(s: &str) -> Token {
    Token {
        text: s.into(),
        quoted: false,
    }
}
fn literal(s: &str) -> Token {
    Token {
        text: s.into(),
        quoted: true,
    }
}
fn clause(line: usize, tokens: Vec<Token>) -> Clause {
    Clause { line, tokens }
}
fn phrase(ts: &[Token]) -> String {
    ts.iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}
fn strip_end(ts: &[Token]) -> Vec<Token> {
    let mut out = ts.to_vec();
    if let Some(last) = out.last_mut() {
        if !last.quoted {
            last.text = last.text.trim_end_matches(['.', '!', '?']).to_owned();
        }
    }
    out
}
fn literal_list(ts: &[Token], line: usize) -> Result<Vec<String>, Diagnostic> {
    if ts.iter().any(|t| {
        !t.quoted
            && [
                "send",
                "run",
                "execute",
                "read",
                "delete",
                "shell",
                "command",
                "upload",
                "fetch",
                "submit",
                "external",
                "api",
                "webhook",
                "optional",
                "required",
                "validate",
                "if",
                "when",
                "then",
                "should",
                "automatically",
                "with",
            ]
            .contains(&t.key().as_str())
    }) || ts.iter().any(|t| t.text.contains("://"))
    {
        return Err(bad(
            line,
            "Specify only literal labels; describe extra behavior separately",
        ));
    }
    blocks::entries(&strip_end(ts), line)
}
fn bad(line: usize, s: &str) -> Diagnostic {
    Diagnostic::new(line, s)
}
fn explicit_create(ts: &[Token]) -> Option<&[Token]> {
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(ts));
    let rest = if ["create", "make", "build", "add", "give"].contains(&k(ts, 0).as_str()) {
        &ts[1..]
    } else if ["i want", "i need"].contains(&format!("{} {}", k(ts, 0), k(ts, 1)).as_str()) {
        &ts[2..]
    } else {
        return None;
    };
    let rest = if k(rest, 0) == "me" { &rest[1..] } else { rest };
    Some(if ["a", "an", "the"].contains(&k(rest, 0).as_str()) {
        &rest[1..]
    } else {
        rest
    })
}
fn words(ts: &[Token]) -> String {
    ts.iter().map(Token::key).collect::<Vec<_>>().join(" ")
}
fn label_one(ts: &[Token], line: usize) -> Result<String, Diagnostic> {
    let labels = literal_list(ts, line)?;
    if labels.len() != 1 {
        return Err(bad(
            line,
            "Provide one literal label; quote names containing separators",
        ));
    }
    Ok(labels[0].clone())
}
fn title_case(s: String) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}
fn starts_at(ts: &[Token], start: usize, phrase: &[&str]) -> bool {
    phrase
        .iter()
        .enumerate()
        .all(|(i, w)| k(ts, start + i) == *w)
}
fn button(line: usize, label: &str, action: &str, target: &str, delta: Option<i64>) -> Clause {
    let mut tokens = vec![t("button"), literal(label), t(action), literal(target)];
    if let Some(n) = delta {
        tokens.extend([t("by"), t(&n.to_string())]);
    }
    clause(line, tokens)
}
fn counter(line: usize, name: &str, initial: i64) -> Clause {
    clause(
        line,
        vec![
            t("counter"),
            literal(name),
            t("starting"),
            t("at"),
            t(&initial.to_string()),
        ],
    )
}
fn local_control(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    // Exact local input echo. The repeated noun must be the same field,
    // which avoids silently choosing the wrong value.
    if starts_at(ts, 0, &["let", "me", "type", "my"]) {
        if let Some(i) =
            (5..ts.len()).find(|i| starts_at(ts, *i, &["and", "immediately", "show", "the"]))
        {
            if ts.len() >= i + 7 && starts_at(ts, ts.len() - 2, &["i", "entered"]) {
                let label = label_one(&ts[4..i], line)?;
                let echoed = label_one(&ts[i + 4..ts.len() - 2], line)?;
                if !label.eq_ignore_ascii_case(&echoed) {
                    return Err(bad(line, "The displayed field must match the input name"));
                }
                return Ok(Some(vec![clause(
                    line,
                    vec![t("echo-input"), literal(&title_case(label))],
                )]));
            }
        }
    }
    // A declared named score/counter and click sentence with a resolved
    // pronoun: the sole named counter is the target, never an inferred other widget.
    if let Some(rest) = explicit_create(ts) {
        if let Some(i) = (1..rest.len()).find(|i| starts_at(rest, *i, &["that", "starts", "at"])) {
            if starts_at(rest, i + 4, &["each", "click", "of", "the", "button"]) {
                let name = title_case(label_one(&rest[..i], line)?);
                let initial = blocks::whole(&k(rest, i + 3))
                    .ok_or_else(|| bad(line, "Supply a whole starting value"))?;
                let mut start = i + 9;
                if ["called", "named", "labelled", "labeled"].contains(&k(rest, start).as_str()) {
                    start += 1;
                }
                let j = (start + 1..rest.len())
                    .find(|j| {
                        starts_at(rest, *j, &["should", "increase", "it", "by"])
                            || starts_at(rest, *j, &["should", "decrease", "it", "by"])
                    })
                    .ok_or_else(|| {
                        bad(line, "Specify what each click does to the named counter")
                    })?;
                if rest.len() != j + 5 {
                    return Err(bad(line, "Describe extra button actions separately"));
                }
                let lbl = label_one(&rest[start..j], line)?;
                let n = blocks::whole(&k(rest, j + 4))
                    .ok_or_else(|| bad(line, "Specify a whole positive increment"))?;
                return Ok(Some(vec![
                    counter(line, &name, initial),
                    button(
                        line,
                        &lbl,
                        if k(rest, j + 1) == "increase" {
                            "increments"
                        } else {
                            "decrements"
                        },
                        &name,
                        Some(n),
                    ),
                ]));
            }
        }
        // Explicit local required-email syntax validation. Never imply
        // contact delivery or verification that a mailbox exists.
        if ["contact", "feedback", "registration"].contains(&k(rest, 0).as_str())
            && starts_at(rest, 1, &["form", "with", "an", "email", "field"])
        {
            let tail = words(&rest[6..]);
            if [
                "that is required and validates email format",
                "that is required and checks email format",
                "that validates email format and is required",
            ]
            .contains(&tail.as_str())
            {
                return Ok(Some(vec![clause(
                    line,
                    vec![
                        t("email-form"),
                        literal(&format!("{} form", title_case(rest[0].text.clone()))),
                    ],
                )]));
            }
        }
        // Explicit stepper, two named controls, direction and starting value.
        let start = if k(rest, 0) == "little" || k(rest, 0) == "simple" {
            1
        } else {
            0
        };
        if starts_at(rest, start, &["stepper", "for"]) {
            let with = (start + 2..rest.len())
                .find(|i| k(rest, *i) == "with")
                .ok_or_else(|| bad(line, "Name the stepper and its buttons"))?;
            let name = title_case(label_one(&rest[start + 2..with], line)?);
            let buttons = (with + 1..rest.len())
                .find(|i| starts_at(rest, *i, &["buttons", "that", "add", "or", "subtract"]))
                .ok_or_else(|| bad(line, "Specify the add and subtract controls explicitly"))?;
            let labels = literal_list(&rest[with + 1..buttons], line)?;
            if labels.len() != 2 || labels[0].eq_ignore_ascii_case(&labels[1]) {
                return Err(bad(line, "Supply two distinct button names"));
            }
            let delta = blocks::whole(&k(rest, buttons + 5))
                .ok_or_else(|| bad(line, "Supply the whole step amount"))?;
            if !starts_at(rest, buttons + 6, &["start", "at"]) || rest.len() != buttons + 9 {
                return Err(bad(line, "Specify the stepper starting value"));
            }
            let initial = blocks::whole(&k(rest, buttons + 8))
                .ok_or_else(|| bad(line, "Supply a whole starting value"))?;
            return Ok(Some(vec![
                counter(line, &name, initial),
                button(line, &labels[0], "increments", &name, Some(delta)),
                button(line, &labels[1], "decrements", &name, Some(delta)),
            ]));
        }
        // A comment box plus a local submit action is an ordinary local
        // text input and a distinct submitted-value display, not an upload.
        if starts_at(rest, 0, &["comment", "box"])
            && ["named", "called", "labelled", "labeled"].contains(&k(rest, 2).as_str())
        {
            if let Some(i) = (4..rest.len()).find(|i| {
                starts_at(
                    rest,
                    *i,
                    &["and", "a", "button", "to", "submit", "it", "locally"],
                )
            }) {
                if rest.len() != i + 7 {
                    return Err(bad(line, "Only local comment submission is available"));
                }
                let name = label_one(&rest[3..i], line)?;
                return Ok(Some(vec![
                    clause(line, vec![t("input"), literal(&name)]),
                    clause(
                        line,
                        vec![t("display"), t("submitted"), t("input"), literal(&name)],
                    ),
                    button(line, "Submit", "submits", &name, None),
                ]));
            }
        }
        // A local list begins empty, with no fabricated groceries.
        let list_start = usize::from(["small", "simple"].contains(&k(rest, 0).as_str()));
        if starts_at(rest, list_start, &["shopping", "list", "app"])
            || starts_at(rest, list_start, &["grocery", "list", "app"])
        {
            let tail = words(&rest[list_start + 3..]);
            if [
                "where i can add and remove grocery items",
                "where users can add and remove grocery items",
                "where i can add and remove items",
                "where users can add and remove items",
                "",
            ]
            .contains(&tail.as_str())
            {
                return Ok(Some(vec![clause(line, vec![t("shopping-list")])]));
            }
        }
        // A dashboard described as named cards is a custom composed page.
        if starts_at(rest, 0, &["dashboard", "with"]) {
            let entries = literal_list(&rest[2..], line)?;
            if entries.len() >= 2
                && entries
                    .iter()
                    .all(|s| s.to_ascii_lowercase().ends_with(" card"))
            {
                let mut out = Vec::new();
                for entry in entries {
                    let s = &entry[..entry.len() - 5];
                    let mut name = s.trim();
                    if let Some(p) = ["a ", "an ", "the "]
                        .into_iter()
                        .find(|p| name.to_ascii_lowercase().starts_with(p))
                    {
                        name = &name[p.len()..];
                    }
                    if name.is_empty() {
                        return Err(bad(line, "Supply each card title"));
                    }
                    out.push(clause(line, vec![t("card"), literal(name)]));
                }
                return Ok(Some(out));
            }
        }
    }
    // Explicit initially checked/unchecked toggle with only on/off behavior.
    let rest = if starts_at(ts, 0, &["have", "a", "switch"]) {
        Some(&ts[2..])
    } else {
        explicit_create(ts)
    };
    if let Some(rest) = rest {
        if k(rest, 0) == "switch"
            && ["labelled", "labeled", "named", "called"].contains(&k(rest, 1).as_str())
        {
            if let Some(i) = (3..rest.len()).find(|i| k(rest, *i) == "normally") {
                let state = k(rest, i + 1);
                let tail = words(&rest[i + 2..]);
                if !["checked", "unchecked"].contains(&state.as_str())
                    || ![
                        "that i can turn on and off",
                        "that users can turn on and off",
                        "",
                    ]
                    .contains(&tail.as_str())
                {
                    return Err(bad(
                        line,
                        "Specify a local on/off toggle and a starting state",
                    ));
                }
                let name = label_one(&rest[2..i], line)?;
                return Ok(Some(vec![clause(
                    line,
                    vec![t("checkbox"), literal(&name), t(&state)],
                )]));
            }
        }
    }
    Ok(None)
}
fn local_layout(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    // Accept an explicitly colored page with a clean/no-extra-decoration
    // default, optional lettering color and edge padding. Require full usage.
    if let Some(rest) = explicit_create(ts) {
        let start = usize::from(k(rest, 0) == "clean");
        if let Some(i) = (start + 1..rest.len()).find(|i| k(rest, *i) == "page") {
            if let Ok(color) = super::intent::parse_color(&rest[start..i], line) {
                let mut out = vec![clause(line, vec![t("background"), t(&color)])];
                let remaining = &rest[i + 1..];
                if remaining.is_empty() {
                    return Ok(Some(out));
                }
                let remaining = if k(remaining, 0) == "with" {
                    &remaining[1..]
                } else {
                    remaining
                };
                if let Some(j) = (1..remaining.len())
                    .find(|j| matches!(k(remaining, *j).as_str(), "lettering" | "text"))
                {
                    let text = super::intent::parse_color(&remaining[..j], line)?;
                    out.push(clause(line, vec![t("color"), t(&text)]));
                    let remaining = &remaining[j + 1..];
                    if remaining.is_empty() {
                        return Ok(Some(out));
                    }
                    let remaining = if k(remaining, 0) == "and" {
                        &remaining[1..]
                    } else {
                        remaining
                    };
                    if let Some(m) =
                        (1..remaining.len()).find(|m| starts_at(remaining, *m, &["of", "space"]))
                    {
                        let tail = words(&remaining[m + 2..]);
                        if ["round the edges", "around the edges", "around the page"]
                            .contains(&tail.as_str())
                        {
                            let px = super::intent::spacer(&remaining[..m], line)?;
                            out.push(clause(line, vec![t("padding"), t(&format!("{px}px"))]));
                            return Ok(Some(out));
                        }
                    }
                    return Err(bad(
                        line,
                        "Specify edge padding or put additional requirements in separate clauses",
                    ));
                }
            }
        }
    }
    // Two text hierarchy roles, no arbitrary semantic inference or discarded
    // trailing content. Quote multiword labels when grammatical markers occur.
    let ts = if k(ts, 0) == "a" || k(ts, 0) == "the" {
        &ts[1..]
    } else {
        ts
    };
    let page = if starts_at(ts, 0, &["page", "with", "the", "words"])
        || starts_at(ts, 0, &["page", "with", "the", "text"])
    {
        Some(&ts[4..])
    } else {
        None
    };
    if let Some(rest) = page {
        if let Some(i) = (1..rest.len()).find(|i| {
            starts_at(rest, *i, &["as", "a", "large", "title"])
                || starts_at(rest, *i, &["as", "a", "main", "title"])
        }) {
            let first = label_one(&rest[..i], line)?;
            let tail = &rest[i + 4..];
            if starts_at(tail, 0, &["and", "underneath", "a", "smaller", "title"])
                || starts_at(tail, 0, &["and", "below", "a", "smaller", "title"])
            {
                let second = label_one(&tail[5..], line)?;
                return Ok(Some(vec![
                    clause(line, vec![t("heading"), literal(&first)]),
                    clause(line, vec![t("subheading"), literal(&second)]),
                ]));
            }
            return Err(bad(
                line,
                "Specify the smaller title or describe extra content separately",
            ));
        }
    }
    Ok(None)
}
fn consume(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
    if let Some(pieces) = local_control(c)? {
        return Ok(Some(pieces));
    }
    if let Some(pieces) = local_layout(c)? {
        return Ok(Some(pieces));
    }
    let ts = super::intent::natural_prefix(super::intent::skip_prefix(&c.tokens));
    // Position a fully supplied list horizontally. The only recognized
    // optional suffix is an explicit text alignment, never an ignored action.
    if ["put", "place", "arrange"].contains(&k(ts, 0).as_str()) {
        if let Some(i) = (1..ts.len())
            .find(|i| k(ts, *i) == "side" && k(ts, *i + 1) == "by" && k(ts, *i + 2) == "side")
        {
            let names = literal_list(&ts[1..i], line)?;
            if names.len() < 2 {
                return Err(bad(line, "Supply at least two text values for the row"));
            }
            let tail = ts[i + 3..]
                .iter()
                .map(Token::key)
                .collect::<Vec<_>>()
                .join(" ");
            let center = [
                "and center the text",
                "and centre the text",
                "and center text",
                "and centre text",
            ]
            .contains(&tail.as_str());
            if !tail.is_empty() && !center {
                return Err(bad(
                    line,
                    "Describe the remaining row requirements in separate instructions",
                ));
            }
            let mut out = vec![clause(line, vec![t("layout"), t("horizontal")])];
            if center {
                out.push(clause(line, vec![t("align"), t("center")]));
            }
            out.extend(
                names
                    .iter()
                    .map(|name| clause(line, vec![t("paragraph"), literal(name)])),
            );
            return Ok(Some(out));
        }
    }
    // A list of facts such as "Ana has 17 points" forms an explicit
    // two-column table only when every row has the same named measure.
    let table_rest = if ["show", "display"].contains(&k(ts, 0).as_str()) {
        let after = &ts[1..];
        Some(if ["a", "the"].contains(&k(after, 0).as_str()) {
            &after[1..]
        } else {
            after
        })
    } else {
        explicit_create(&c.tokens)
    };
    if let Some(rest) = table_rest {
        if k(rest, 0) == "table"
            && k(rest, 1) == "of"
            && rest
                .get(3)
                .is_some_and(|t| !t.quoted && t.text.ends_with(':'))
        {
            let count = blocks::whole(&k(rest, 2))
                .ok_or_else(|| bad(line, "Specify a whole number of table rows"))?;
            let row_title = rest[3].text.trim_end_matches(':');
            let facts = literal_list(&rest[4..], line)?;
            if !(1..=24).contains(&count) || facts.len() != count as usize {
                return Err(bad(
                    line,
                    "Table row count does not match the listed records",
                ));
            }
            let mut rows = Vec::new();
            let mut measure = None::<String>;
            for fact in facts {
                let (label, quantity) = fact
                    .split_once(" has ")
                    .or_else(|| fact.split_once(" have "))
                    .ok_or_else(|| {
                        bad(
                            line,
                            "Provide each record as a name followed by its quantity",
                        )
                    })?;
                let (value, unit) = quantity
                    .split_once(' ')
                    .ok_or_else(|| bad(line, "Provide a numeric value and named measure"))?;
                let n = blocks::whole(value)
                    .ok_or_else(|| bad(line, "Use an explicit whole number for each record"))?;
                if label.is_empty()
                    || label.contains('|')
                    || unit.is_empty()
                    || unit.contains('|')
                    || unit.split_whitespace().count() > 2
                    || measure
                        .as_ref()
                        .is_some_and(|prior| !prior.eq_ignore_ascii_case(unit))
                {
                    return Err(bad(line, "Every row needs a name and the same measure"));
                }
                measure = Some(unit.to_owned());
                rows.push(format!("{label}|{n}"));
            }
            let mut tokens = vec![
                t("table"),
                t("columns"),
                literal(&format!("{row_title}|{}", measure.unwrap())),
                t("rows"),
            ];
            for (i, row) in rows.iter().enumerate() {
                if i > 0 {
                    tokens.push(t("and"));
                }
                tokens.push(literal(row));
            }
            return Ok(Some(vec![clause(line, tokens)]));
        }
    }
    let Some(rest) = explicit_create(&c.tokens) else {
        return Ok(None);
    };
    // Responsive named cards with an explicit wide-screen column count.
    if k(rest, 0) == "cards" && ["for", "titled", "named"].contains(&k(rest, 1).as_str()) {
        if let Some(i) = (2..rest.len())
            .find(|i| k(rest, *i) == "that" && k(rest, *i + 1) == "sit" && k(rest, *i + 2) == "in")
        {
            let count = blocks::whole(&k(rest, i + 3))
                .ok_or_else(|| bad(line, "Supply the whole number of columns"))?;
            let tail = rest[i + 4..]
                .iter()
                .map(Token::key)
                .collect::<Vec<_>>()
                .join(" ");
            if ![
                "columns",
                "columns on a laptop",
                "columns on desktop",
                "columns on wide screens",
            ]
            .contains(&tail.as_str())
            {
                return Err(bad(
                    line,
                    "Supply a desktop column count and explicit card titles",
                ));
            }
            let names = literal_list(&rest[2..i], line)?;
            let mut out = vec![clause(line, vec![t("grid columns"), t(&count.to_string())])];
            out.extend(
                names
                    .iter()
                    .map(|name| clause(line, vec![t("card"), literal(name)])),
            );
            return Ok(Some(out));
        }
    }
    // A themed named module still resolves through the exact catalog. The
    // descriptor and title are explicit rather than part of a fuzzy address.
    if ["dark-themed", "light-themed"].contains(&k(rest, 0).as_str()) {
        let marker = rest
            .iter()
            .position(|t| !t.quoted && ["called", "named", "titled"].contains(&t.key().as_str()));
        if let Some(i) = marker {
            if i <= 1 || i + 1 >= rest.len() {
                return Err(bad(line, "Specify a module and its title"));
            }
            if rest[i + 1..].iter().any(|t| {
                !t.quoted
                    && [
                        "and", "with", "then", "send", "run", "upload", "fetch", "submit",
                    ]
                    .contains(&t.key().as_str())
            }) {
                return Err(bad(
                    line,
                    "Quote the title and specify additional instructions separately",
                ));
            }
            let mut target = vec![t("create")];
            target.extend_from_slice(&rest[1..i]);
            return Ok(Some(vec![
                clause(line, target),
                clause(
                    line,
                    vec![
                        t("theme"),
                        t(if k(rest, 0) == "dark-themed" {
                            "dark"
                        } else {
                            "light"
                        }),
                    ],
                ),
                clause(
                    line,
                    vec![t("heading"), literal(&phrase(&strip_end(&rest[i + 1..])))],
                ),
            ]));
        }
    }
    // Form categories express a local form, not registration, authentication
    // or remote submission. All provided field names must be explicit.
    if ["registration", "feedback", "contact", "survey"].contains(&k(rest, 0).as_str())
        && k(rest, 1) == "form"
        && k(rest, 2) == "asking"
        && k(rest, 3) == "for"
    {
        let fields = literal_list(&rest[4..], line)?;
        let name = format!("{} form", rest[0].text);
        let name = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let mut tokens = vec![t("form"), literal(&name), t("fields")];
        for (i, field) in fields.iter().enumerate() {
            if i > 0 {
                tokens.push(t("and"));
            }
            tokens.push(literal(field));
        }
        return Ok(Some(vec![clause(line, tokens)]));
    }
    // A numbered group of checkboxes with named labels and a shared initial
    // state becomes individual independent controls, not one combined label.
    let rest = if k(rest, 0) == "page" && k(rest, 1) == "with" {
        &rest[2..]
    } else {
        rest
    };
    if k(rest, 1) == "checkboxes"
        && ["named", "called", "labelled", "labeled"].contains(&k(rest, 2).as_str())
    {
        let count =
            blocks::whole(&k(rest, 0)).ok_or_else(|| bad(line, "State a whole checkbox count"))?;
        let mark = rest
            .iter()
            .position(|t| !t.quoted && ["both", "all"].contains(&t.key().as_str()));
        let Some(i) = mark else {
            return Err(bad(
                line,
                "Specify whether all named checkboxes start checked or unchecked",
            ));
        };
        if i < 4
            || rest.len() != i + 2
            || !["checked", "unchecked"].contains(&k(rest, i + 1).as_str())
        {
            return Err(bad(line, "Specify the shared initial checkbox state"));
        }
        let labels = literal_list(&rest[3..i], line)?;
        let unique = labels
            .iter()
            .map(|l| l.to_lowercase())
            .collect::<std::collections::BTreeSet<_>>();
        if !(1..=12).contains(&count)
            || count as usize != labels.len()
            || unique.len() != labels.len()
        {
            return Err(bad(
                line,
                "Checkbox count must match the distinct supplied names",
            ));
        }
        return Ok(Some(
            labels
                .iter()
                .map(|label| {
                    clause(
                        line,
                        vec![t("checkbox"), literal(label), t(&k(rest, i + 1))],
                    )
                })
                .collect(),
        ));
    }
    Ok(None)
}
pub fn normalize(clauses: Vec<Clause>) -> Result<Vec<Clause>, Diagnostic> {
    let mut out = Vec::new();
    for c in clauses {
        if let Some(pieces) = consume(&c)? {
            out.extend(pieces);
        } else {
            out.push(c);
        }
        if out.len() > super::MAX_CLAUSES {
            return Err(bad(1, "Too many composed instructions"));
        }
    }
    Ok(out)
}
