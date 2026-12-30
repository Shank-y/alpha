//! Explicit, scoped project terminology. A user-approved alias maps a phrase
//! to one supported intent command. It cannot execute code, substitute
//! literal text, alter permissions, or become an inferred user trait.
use super::{intent, properties, Clause, Token};
use crate::Diagnostic;
use std::collections::BTreeMap;
pub type Glossary = BTreeMap<String, String>;
pub const MAX_ALIASES: usize = 16;

pub fn targets() -> Vec<&'static str> {
    let mut values = vec![
        "heading",
        "subheading",
        "paragraph",
        "space",
        "background",
        "text color",
        "align",
        "theme",
        "counter",
        "text input",
        "display input",
        "button",
    ];
    values.extend(properties::PAGE_PROPERTIES.iter().map(|p| p.name));
    values
}
fn error(line: usize, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(line, message)
}
fn key(tokens: &[Token], i: usize) -> String {
    tokens
        .get(i)
        .filter(|t| !t.quoted)
        .map(Token::key)
        .unwrap_or_default()
}
pub fn declaration(clause: &Clause) -> bool {
    let tokens = &clause.tokens;
    key(tokens, 0) == "alias"
        || (key(tokens, 0) == "when" && key(tokens, 1) == "i" && key(tokens, 2) == "say")
}
fn valid_phrase(phrase: &str) -> bool {
    let words: Vec<_> = phrase.split_whitespace().collect();
    if words.is_empty()
        || words.len() > 4
        || phrase.len() > 48
        || !words
            .iter()
            .all(|w| w.bytes().all(|c| c.is_ascii_alphabetic() || c == b'-'))
    {
        return false;
    }
    let first = words[0];
    // Explicit aliases must not shadow known commands, connectors, values,
    // component types or color literals. Scope expansion to a distinct term.
    const RESERVED: &[&str] = &[
        "alias",
        "when",
        "i",
        "please",
        "create",
        "build",
        "make",
        "set",
        "change",
        "add",
        "use",
        "turn",
        "then",
        "and",
        "with",
        "next",
        "afterwards",
        "also",
        "a",
        "an",
        "the",
        "it",
        "its",
        "page",
        "site",
        "website",
        "webpage",
        "module",
        "modules",
        "compose",
        "combine",
        "configure",
        "heading",
        "title",
        "subheading",
        "sub",
        "paragraph",
        "text",
        "space",
        "spacing",
        "gap",
        "background",
        "bg",
        "color",
        "colour",
        "align",
        "alignment",
        "left",
        "right",
        "center",
        "centre",
        "dark",
        "light",
        "theme",
        "counter",
        "button",
        "input",
        "display",
        "show",
        "form",
        "label",
        "image",
        "link",
        "table",
        "list",
        "font",
        "layout",
        "padding",
        "radius",
        "justify",
        "wrap",
        "direction",
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "yes",
        "no",
        "on",
        "off",
        "vertical",
        "horizontal",
        "bold",
        "normal",
        "regular",
    ];
    if RESERVED.contains(&first) {
        return false;
    }
    let tokens = words
        .iter()
        .map(|w| Token {
            text: (*w).into(),
            quoted: false,
        })
        .collect::<Vec<_>>();
    properties::prefix(&tokens).is_none()
        && intent::parse_color(&tokens, 1).is_err()
        && !super::blocks::starts(&tokens)
        && !super::interactive::starts(&tokens)
        && !super::components::starts(&tokens)
}
fn read_definition(c: &Clause) -> Result<(String, String), Diagnostic> {
    let ts = &c.tokens;
    let index = if key(ts, 0) == "alias" { 1 } else { 3 };
    let phrase = ts.get(index).filter(|t| t.quoted).ok_or_else(|| {
        error(
            c.line,
            "Quote the project term, e.g. alias \"canvas tone\" means background",
        )
    })?;
    let phrase = phrase
        .text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    if !valid_phrase(&phrase) {
        return Err(error(c.line,"Use a distinct term of 1–4 words; existing commands and color words cannot be redefined"));
    }
    let mut i = index + 1;
    if ts.get(i).is_some_and(|t| !t.quoted && t.text == ",") {
        i += 1;
    }
    if key(ts, i) == "i" {
        i += 1;
    }
    if !["means", "mean"].contains(&key(ts, i).as_str()) {
        return Err(error(
            c.line,
            "State which supported command the term means",
        ));
    }
    let target = ts[i + 1..]
        .iter()
        .map(|t| {
            if t.quoted {
                t.text.to_ascii_lowercase()
            } else {
                t.key()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    if !targets().contains(&target.as_str()) {
        return Err(error(c.line,"A project term must map to a supported page command, not a program or arbitrary action"));
    }
    Ok((phrase, target))
}
pub(super) fn expand(
    clauses: Vec<Clause>,
    inherited: &Glossary,
) -> Result<(Vec<Clause>, Glossary), Diagnostic> {
    let mut glossary = inherited.clone();
    let mut instructions = Vec::new();
    for c in clauses {
        if declaration(&c) {
            let (phrase, target) = read_definition(&c)?;
            if glossary.get(&phrase).is_some_and(|old| old != &target) {
                return Err(error(
                    c.line,
                    "This term already has a different meaning; remove or edit its declaration",
                ));
            }
            glossary.insert(phrase, target);
            if glossary.len() > MAX_ALIASES {
                return Err(error(c.line, "At most 16 explicit project terms"));
            }
        } else {
            instructions.push(c);
        }
    }
    if instructions.is_empty() {
        return Err(error(1, "Add an instruction using the project terminology"));
    }
    // Longest match wins unless two terms would have the same exact key
    // (prevented above). Only a clause's command position may be rewritten.
    for c in &mut instructions {
        let mut start = 0;
        while [
            "please", "set", "change", "make", "use", "add", "turn", "the", "a", "an",
        ]
        .contains(&key(&c.tokens, start).as_str())
        {
            start += 1;
        }
        let match_phrase = glossary
            .iter()
            .filter_map(|(alias, target)| {
                let parts = alias.split_whitespace().collect::<Vec<_>>();
                let tail = c.tokens.get(start..)?;
                (tail.len() >= parts.len()
                    && tail
                        .iter()
                        .zip(&parts)
                        .all(|(t, w)| !t.quoted && t.key() == *w))
                .then_some((target, parts.len()))
            })
            .max_by_key(|(_, n)| *n);
        if let Some((target, n)) = match_phrase {
            let replacement = target.split_whitespace().map(|s| Token {
                text: s.into(),
                quoted: false,
            });
            c.tokens.splice(start..start + n, replacement);
        }
    }
    Ok((instructions, glossary))
}
