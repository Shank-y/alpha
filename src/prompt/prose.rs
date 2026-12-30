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
fn consume(c: &Clause) -> Result<Option<Vec<Clause>>, Diagnostic> {
    let line = c.line;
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
