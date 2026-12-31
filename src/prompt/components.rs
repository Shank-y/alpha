//! Real composed page widgets with explicit local data and event contracts.
//! No network, inferred dataset, external form destination or arbitrary script.
use super::{
    blocks, emit,
    intent::{Element, Plan},
    Token,
};
use crate::Diagnostic;
use serde_json::{json, Value};
use std::collections::BTreeSet;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Component {
    Navigation {
        labels: Vec<String>,
    },
    Search {
        name: String,
        items: Vec<String>,
    },
    Timer {
        name: String,
        seconds: u32,
    },
    Form {
        name: String,
        fields: Vec<String>,
        email: Option<usize>,
    },
    Select {
        name: String,
        options: Vec<String>,
        initial: String,
    },
    Echo {
        name: String,
        prefix: String,
    },
    Reveal {
        button: String,
        message: String,
        toggle: bool,
        initial: bool,
    },
    Shopping {
        task_list: bool,
    },
    Sidebar {
        labels: Vec<String>,
    },
    Records(super::records::Kind),
    TextRecords(super::text_records::Kind),
    GenericRecords(super::generic_records::Spec),
    Attendance {
        names: Vec<String>,
        completed: bool,
    },
    Flashcard {
        front: String,
        back: String,
        button: String,
    },
    Quiz {
        question: String,
        options: Vec<String>,
        correct: usize,
        success: String,
        retry: String,
    },
    NumericCalc(super::calculator_roles::Spec),
    OrderCalc,
    ReorderCheck,
    DiscountCheck,
    Goal {
        name: String,
        initial: i64,
        button: String,
        threshold: i64,
        message: String,
    },
}
fn bad(line: usize, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(line, msg)
}
fn key(ts: &[Token], i: usize) -> String {
    ts.get(i)
        .filter(|t| !t.quoted)
        .map(Token::key)
        .unwrap_or_default()
}
fn strip(mut ts: &[Token]) -> &[Token] {
    while !ts.is_empty()
        && [
            "a", "an", "the", "with", "called", "named", "labelled", "labeled", "menu", "links",
        ]
        .contains(&key(ts, 0).as_str())
    {
        ts = &ts[1..];
    }
    ts
}
fn name(ts: &[Token], fallback: &str, line: usize) -> Result<String, Diagnostic> {
    let ts = strip(ts);
    if ts.iter().any(|t| {
        (!t.quoted
            && [
                "on",
                "external",
                "website",
                "fetch",
                "send",
                "from",
                "url",
                "that",
                "with",
                "automatically",
            ]
            .contains(&t.key().as_str()))
            || t.text.contains("://")
    }) {
        return Err(bad(
            line,
            "Specify a component label, not an external action or destination",
        ));
    }
    let label = if ts.is_empty() {
        fallback.into()
    } else {
        ts.iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    };
    if label.len() > 128 || label.is_empty() || label.chars().any(char::is_control) {
        return Err(bad(line, "Use a short nonempty label"));
    }
    Ok(label)
}
fn distinct(values: &[String], limit: usize, line: usize) -> Result<(), Diagnostic> {
    if values.is_empty()
        || values.len() > limit
        || values.iter().any(|v| v.is_empty() || v.len() > 128)
    {
        return Err(bad(line, format!("Supply 1–{limit} nonempty labels")));
    }
    let mut seen = BTreeSet::new();
    if !values.iter().all(|v| seen.insert(v.to_lowercase())) {
        return Err(bad(line, "Component labels must be distinct"));
    }
    Ok(())
}
pub fn starts(tokens: &[Token]) -> bool {
    let ts = strip(tokens);
    match key(ts, 0).as_str() {
        "navigation"
        | "timer"
        | "form"
        | "dropdown"
        | "drop-down"
        | "echo-input"
        | "email-form"
        | "local-reveal"
        | "local-toggle"
        | "shopping-list"
        | "task-list"
        | "goal-counter"
        | "sidebar-menu"
        | "generic-records"
        | "inventory-records"
        | "expense-records"
        | "expense-records-descending"
        | "expense-records-export"
        | "attendance-list"
        | "checklist-count"
        | "local-flashcard"
        | "local-quiz"
        | "numeric-calculator"
        | "order-calculator"
        | "reorder-check"
        | "discount-check"
        | "customer-records"
        | "support-records" => true,
        "search" => key(ts, 1) == "box",
        "contact" => key(ts, 1) == "form",
        _ => false,
    }
}
/// Distinguish a descriptive custom component creation from an exact
/// catalog request such as "create navigation bar" or "create search box".
pub fn explicit_creation(tokens: &[Token]) -> bool {
    let ts = strip(tokens);
    match key(ts, 0).as_str() {
        "dropdown" | "drop-down" | "echo-input" | "email-form" => ts.len() > 1,
        "navigation" => ts.len() > 2 && ["links", "with", "menu"].contains(&key(ts, 1).as_str()),
        "search" => key(ts, 1) == "box" && ts.len() > 2,
        "timer" => ts.len() > 1 && ts.iter().any(|t| !t.quoted && t.key() == "every"),
        "form" | "contact" => ts
            .iter()
            .any(|t| !t.quoted && ["inputs", "fields", "input"].contains(&t.key().as_str())),
        _ => false,
    }
}
pub fn parse(tokens: &[Token], line: usize) -> Result<Option<Component>, Diagnostic> {
    let ts = strip(tokens);
    if !starts(ts) {
        return Ok(None);
    }
    Ok(Some(match key(ts, 0).as_str() {
        "numeric-calculator" if ts.len() == 2 && ts[1].quoted => {
            Component::NumericCalc(super::calculator_roles::Spec::decode(&ts[1].text, line)?)
        }
        "generic-records" if ts.len() == 2 && ts[1].quoted => {
            Component::GenericRecords(super::generic_records::Spec::decode(&ts[1].text, line)?)
        }
        "dropdown" | "drop-down" => {
            let rest = strip(&ts[1..]);
            let marker = rest
                .iter()
                .position(|t| !t.quoted && ["with", "options"].contains(&t.key().as_str()))
                .ok_or_else(|| {
                    bad(
                        line,
                        "Specify the dropdown name, options and starting selection",
                    )
                })?;
            let label = name(&rest[..marker], "Selection", line)?;
            let start = (marker + 1..rest.len())
                .find(|i| {
                    !rest[*i].quoted
                        && ["start", "starting", "initial"].contains(&rest[*i].key().as_str())
                })
                .ok_or_else(|| bad(line, "Specify the initial dropdown selection"))?;
            let mut values = strip(&rest[marker + 1..start]);
            if key(values, 0) == "options" {
                values = &values[1..];
            }
            if values.iter().any(|t| {
                !t.quoted
                    && [
                        "send",
                        "upload",
                        "fetch",
                        "submit",
                        "run",
                        "when",
                        "then",
                        "automatically",
                        "external",
                        "api",
                    ]
                    .contains(&t.key().as_str())
            }) {
                return Err(bad(line, "Specify only literal dropdown options"));
            }
            let mut values = values.to_vec();
            if let Some(last) = values.last_mut() {
                if !last.quoted {
                    last.text = last.text.trim_end_matches(['.', ',']).to_owned();
                }
            }
            let options = blocks::entries(&values, line)?;
            distinct(&options, 24, line)?;
            let mut initial = &rest[start + 1..];
            if ["on", "at", "is", "value"].contains(&key(initial, 0).as_str()) {
                initial = &initial[1..];
            }
            let mut initial = initial.to_vec();
            if let Some(last) = initial.last_mut() {
                if !last.quoted {
                    last.text = last.text.trim_end_matches(['.', '!', '?']).to_owned();
                }
            }
            let initial = name(&initial, "", line)?;
            if !options.contains(&initial) {
                return Err(bad(
                    line,
                    "Initial selection must be one of the supplied options",
                ));
            }
            Component::Select {
                name: label,
                options,
                initial,
            }
        }
        "attendance-list" | "checklist-count" => {
            let names = blocks::entries(strip(&ts[1..]), line)?;
            distinct(&names, 24, line)?;
            if names.iter().any(|n| n.contains("://")) {
                return Err(bad(line, "Attendance requires literal local names"));
            }
            Component::Attendance {
                names,
                completed: key(ts, 0) == "checklist-count",
            }
        }
        "local-flashcard" if ts.len() == 4 && ts[1..].iter().all(|t| t.quoted) => {
            let front = ts[1].text.clone();
            let back = ts[2].text.clone();
            if front == back
                || [&front, &back].iter().any(|v| {
                    v.trim().is_empty() || v.len() > 512 || v.chars().any(char::is_control)
                })
            {
                return Err(bad(line, "Provide two distinct literal card sides"));
            }
            Component::Flashcard {
                front,
                back,
                button: name(&ts[3..4], "", line)?,
            }
        }
        "local-quiz" if (7..=17).contains(&ts.len()) && ts[1..].iter().all(|t| t.quoted) => {
            let question = ts[1].text.clone();
            let success = ts[3].text.clone();
            let retry = ts[4].text.clone();
            let options = ts[5..].iter().map(|t| t.text.clone()).collect::<Vec<_>>();
            distinct(&options, 12, line)?;
            let correct = options
                .iter()
                .position(|v| v == &ts[2].text)
                .ok_or_else(|| bad(line, "Correct option must be declared"))?;
            if success == retry
                || [&question, &success, &retry].iter().any(|v| {
                    v.trim().is_empty() || v.len() > 512 || v.chars().any(char::is_control)
                })
                || options
                    .iter()
                    .any(|v| v.chars().any(char::is_control) || v.trim().is_empty())
            {
                return Err(bad(
                    line,
                    "Provide one question and distinct literal feedback",
                ));
            }
            Component::Quiz {
                question,
                options,
                correct,
                success,
                retry,
            }
        }
        "order-calculator" if ts.len() == 1 => Component::OrderCalc,
        "reorder-check" if ts.len() == 1 => Component::ReorderCheck,
        "discount-check" if ts.len() == 1 => Component::DiscountCheck,
        "customer-records" if ts.len() == 1 => {
            Component::TextRecords(super::text_records::Kind::Customer)
        }
        "support-records" if ts.len() == 1 => {
            Component::TextRecords(super::text_records::Kind::Support)
        }
        "inventory-records" if ts.len() == 1 => Component::Records(super::records::Kind::Inventory),
        "expense-records" if ts.len() == 1 => Component::Records(super::records::Kind::Expense),
        "expense-records-export" if ts.len() == 1 => {
            Component::Records(super::records::Kind::ExpenseExport)
        }
        "expense-records-descending" if ts.len() == 1 => {
            Component::Records(super::records::Kind::ExpenseDescending)
        }
        "sidebar-menu" => {
            let labels = blocks::entries(strip(&ts[1..]), line)?;
            distinct(&labels, 12, line)?;
            if labels.iter().any(|l| l.contains("://")) {
                return Err(bad(
                    line,
                    "Sidebar routes are internal labels, not external destinations",
                ));
            }
            Component::Sidebar { labels }
        }
        "goal-counter" => {
            if ts.len() != 10
                || key(ts, 2) != "starting"
                || key(ts, 4) != "button"
                || key(ts, 6) != "threshold"
                || key(ts, 8) != "message"
            {
                return Err(bad(line,"Specify a named goal counter, start value, button, threshold and literal message"));
            }
            let initial = blocks::whole(&key(ts, 3))
                .ok_or_else(|| bad(line, "Supply a whole counter start"))?;
            let threshold =
                blocks::whole(&key(ts, 7)).ok_or_else(|| bad(line, "Supply a whole threshold"))?;
            if !(-1_000_000..=1_000_000).contains(&initial)
                || !(1..=50).contains(&threshold.saturating_sub(initial))
            {
                return Err(bad(line, "Goal must be 1–50 increments above the start"));
            }
            Component::Goal {
                name: name(&ts[1..2], "", line)?,
                initial,
                button: name(&ts[5..6], "", line)?,
                threshold,
                message: name(&ts[9..10], "", line)?,
            }
        }
        "local-reveal" | "local-toggle" => {
            let toggle = key(ts, 0) == "local-toggle";
            if (toggle && ts.len() != 4)
                || (!toggle && ts.len() != 3)
                || !ts[1].quoted
                || !ts[2].quoted
            {
                return Err(bad(
                    line,
                    "Supply exact quoted button and message, and initial state for a toggle",
                ));
            }
            let initial = if toggle {
                match key(ts, 3).as_str() {
                    "hidden" => false,
                    "visible" => true,
                    _ => return Err(bad(line, "Toggle starts hidden or visible")),
                }
            } else {
                false
            };
            let button = name(&ts[1..2], "", line)?;
            let message = ts[2].text.clone();
            if message.trim().is_empty()
                || message.len() > 512
                || message.chars().any(char::is_control)
            {
                return Err(bad(line, "Supply nonempty short literal reveal text"));
            }
            Component::Reveal {
                button,
                message,
                toggle,
                initial,
            }
        }
        "shopping-list" if ts.len() == 1 => Component::Shopping { task_list: false },
        "task-list" if ts.len() == 1 => Component::Shopping { task_list: true },
        "email-form" => Component::Form {
            name: name(&ts[1..], "Contact form", line)?,
            fields: vec!["Email".into()],
            email: Some(0),
        },
        "echo-input" => {
            let marker = ts.iter().position(|t| !t.quoted && t.key() == "prefix");
            let (label, prefix) = if let Some(i) = marker {
                if i + 2 != ts.len() || !ts[i + 1].quoted {
                    return Err(bad(line, "Specify a literal display prefix in quotes"));
                }
                (name(&ts[1..i], "", line)?, ts[i + 1].text.clone())
            } else {
                (name(&ts[1..], "", line)?, String::new())
            };
            if prefix.len() > 128 || prefix.chars().any(char::is_control) {
                return Err(bad(line, "Display prefix must be short literal text"));
            }
            Component::Echo {
                name: label,
                prefix,
            }
        }
        "navigation" => {
            let labels = blocks::entries(strip(&ts[1..]), line)?;
            distinct(&labels, 8, line)?;
            if labels.iter().any(|v| v.contains("://")) {
                return Err(bad(
                    line,
                    "Navigation labels create internal routes, not external URLs",
                ));
            }
            Component::Navigation { labels }
        }
        "search" => {
            let mut rest = &ts[2..];
            if rest.len() >= 3
                && key(rest, rest.len() - 3) == "on"
                && key(rest, rest.len() - 2) == "the"
                && key(rest, rest.len() - 1) == "page"
            {
                rest = &rest[..rest.len() - 3];
            }
            let marker = rest.iter().position(|t| {
                !t.quoted && ["among", "in", "items", "values"].contains(&t.key().as_str())
            });
            if let Some(i) = marker {
                if rest[i + 1..].iter().any(|t| {
                    !t.quoted
                        && ([
                            "external", "website", "internet", "online", "database", "api",
                            "fetch", "url",
                        ]
                        .contains(&t.key().as_str())
                            || t.text.contains("://"))
                }) {
                    return Err(bad(line,"Search requires supplied values or the current page content, not an external data source"));
                }
            }
            let (label, items) = if let Some(i) = marker {
                (
                    name(&rest[..i], "Search", line)?,
                    blocks::entries(strip(&rest[i + 1..]), line)?,
                )
            } else {
                (name(rest, "Search", line)?, Vec::new())
            };
            Component::Search { name: label, items }
        }
        "timer" => {
            let rest = &ts[1..];
            let every = rest.iter().position(|t| !t.quoted && t.key() == "every");
            let (label, seconds) = if let Some(i) = every {
                let label_tokens = &rest[..i];
                let label = if label_tokens
                    .iter()
                    .map(Token::key)
                    .collect::<Vec<_>>()
                    .join(" ")
                    == "that counts"
                {
                    "Timer".into()
                } else {
                    name(label_tokens, "Timer", line)?
                };
                let amount = &rest[i + 1..];
                let seconds = if amount.len() == 1
                    && ["second", "seconds"].contains(&key(amount, 0).as_str())
                {
                    1
                } else if amount.len() == 2
                    && ["second", "seconds"].contains(&key(amount, 1).as_str())
                {
                    blocks::whole(&key(amount, 0))
                        .ok_or_else(|| bad(line, "Timer interval requires whole seconds"))?
                } else {
                    return Err(bad(line, "Specify an interval in seconds"));
                };
                if !(1..=60).contains(&seconds) {
                    return Err(bad(line, "Timer interval must be 1–60 seconds"));
                }
                (label, seconds as u32)
            } else {
                (name(rest, "Timer", line)?, 1)
            };
            Component::Timer {
                name: label,
                seconds,
            }
        }
        "form" | "contact" => {
            let contact = key(ts, 0) == "contact";
            let start = if contact { 2 } else { 1 };
            let rest = &ts[start..];
            let marker = rest
                .iter()
                .position(|t| {
                    !t.quoted && ["inputs", "fields", "input"].contains(&t.key().as_str())
                })
                .ok_or_else(|| bad(line, "Name the form's text inputs or fields"))?;
            let mut label_tokens = &rest[..marker];
            // A stated field count is a constraint, not part of the form title.
            // Never silently interpret "two fields both named Email" as one field.
            let expected = label_tokens
                .last()
                .and_then(|t| (!t.quoted).then(|| blocks::whole(&t.key())).flatten());
            if expected.is_some() {
                label_tokens = &label_tokens[..label_tokens.len() - 1];
            }
            if label_tokens
                .last()
                .is_some_and(|t| !t.quoted && t.key() == "with")
            {
                label_tokens = &label_tokens[..label_tokens.len() - 1];
            }
            let label = name(
                label_tokens,
                if contact { "Contact form" } else { "Form" },
                line,
            )?;
            let mut fields = &rest[marker + 1..];
            let mut validated_email = None;
            if let Some(j) = fields
                .iter()
                .position(|t| !t.quoted && t.key() == "validate-email")
            {
                if fields.len() != j + 2 || !fields[j + 1].quoted {
                    return Err(bad(line, "Specify one declared email field name in quotes"));
                }
                validated_email = Some(fields[j + 1].text.clone());
                fields = &fields[..j];
            }
            // Explicitly allow the conventional submit button suffix.
            let suffixes = [
                &["and", "a", "submit", "button"][..],
                &["and", "submit", "button"][..],
                &["submit", "button"][..],
            ];
            for suffix in suffixes {
                if fields.len() >= suffix.len()
                    && fields[fields.len() - suffix.len()..]
                        .iter()
                        .zip(suffix)
                        .all(|(t, w)| !t.quoted && t.key() == *w)
                {
                    fields = &fields[..fields.len() - suffix.len()];
                    break;
                }
            }
            if fields.iter().any(|t| {
                !t.quoted
                    && ["external", "send", "upload", "webhook", "api", "optional"]
                        .contains(&t.key().as_str())
            }) {
                return Err(bad(line,"Use named required local fields; external submission and optional-field rules are unsupported"));
            }
            if fields
                .iter()
                .any(|t| !t.quoted && ["both", "all"].contains(&t.key().as_str()))
            {
                return Err(bad(line, "Provide a distinct name for every form field"));
            }
            // A terminal period/question/exclamation outside quotation
            // marks is sentence punctuation, not part of a field name.
            let mut field_tokens = strip(fields).to_vec();
            if let Some(last) = field_tokens.last_mut() {
                if !last.quoted {
                    last.text = last.text.trim_end_matches(['.', '?', '!']).to_owned();
                }
            }
            let fields = blocks::entries(&field_tokens, line)?;
            distinct(&fields, 8, line)?;
            if expected.is_some_and(|count| count != fields.len() as i64) {
                return Err(bad(
                    line,
                    "Requested form field count does not match the distinct names supplied",
                ));
            }
            if fields.iter().any(|x| x.contains("://")) {
                return Err(bad(
                    line,
                    "Forms only submit locally; no external destination",
                ));
            }
            let email = if let Some(target) = validated_email {
                Some(
                    fields
                        .iter()
                        .position(|f| f.eq_ignore_ascii_case(&target))
                        .ok_or_else(|| {
                            bad(
                                line,
                                "Email validation target must be a declared form field",
                            )
                        })?,
                )
            } else {
                None
            };
            Component::Form {
                name: label,
                fields,
                email,
            }
        }
        _ => return Ok(None),
    }))
}
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
impl Component {
    pub fn canonical(&self) -> String {
        let list = |v: &[String]| {
            v.iter()
                .map(|s| quoted(s))
                .collect::<Vec<_>>()
                .join(" and ")
        };
        match self {
            Self::Navigation { labels } => format!("navigation links {}", list(labels)),
            Self::Search { name, items } => format!(
                "search box {}{}",
                quoted(name),
                if items.is_empty() {
                    String::new()
                } else {
                    format!(" among {}", list(items))
                }
            ),
            Self::Timer { name, seconds } => {
                format!("timer {} every {seconds} seconds", quoted(name))
            }
            Self::Form {
                name,
                fields,
                email,
            } => {
                if let Some(n) = email {
                    if fields.len() == 1 && fields[0] == "Email" {
                        format!("email-form {}", quoted(name))
                    } else {
                        format!(
                            "form {} fields {} validate-email {}",
                            quoted(name),
                            list(fields),
                            quoted(&fields[*n])
                        )
                    }
                } else {
                    format!("form {} fields {}", quoted(name), list(fields))
                }
            }
            Self::Select {
                name,
                options,
                initial,
            } => format!(
                "dropdown {} options {} starting {}",
                quoted(name),
                list(options),
                quoted(initial)
            ),
            Self::Echo { name, prefix } => {
                if prefix.is_empty() {
                    format!("echo-input {}", quoted(name))
                } else {
                    format!("echo-input {} prefix {}", quoted(name), quoted(prefix))
                }
            }
            Self::Reveal {
                button,
                message,
                toggle,
                initial,
            } => {
                if *toggle {
                    format!(
                        "local-toggle {} {} {}",
                        quoted(button),
                        quoted(message),
                        if *initial { "visible" } else { "hidden" }
                    )
                } else {
                    format!("local-reveal {} {}", quoted(button), quoted(message))
                }
            }
            Self::Shopping { task_list } => if *task_list {
                "task-list"
            } else {
                "shopping-list"
            }
            .into(),
            Self::Records(kind) => kind.canonical().into(),
            Self::TextRecords(kind) => kind.canonical().into(),
            Self::GenericRecords(spec) => format!("generic-records {}", quoted(&spec.canonical())),
            Self::Attendance { names, completed } => format!(
                "{} {}",
                if *completed {
                    "checklist-count"
                } else {
                    "attendance-list"
                },
                list(names)
            ),
            Self::Flashcard {
                front,
                back,
                button,
            } => format!(
                "local-flashcard {} {} {}",
                quoted(front),
                quoted(back),
                quoted(button)
            ),
            Self::Quiz {
                question,
                options,
                correct,
                success,
                retry,
            } => format!(
                "local-quiz {} {} {} {} {}",
                quoted(question),
                quoted(&options[*correct]),
                quoted(success),
                quoted(retry),
                options
                    .iter()
                    .map(|s| quoted(s))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            Self::NumericCalc(spec) => format!("numeric-calculator {}", quoted(&spec.canonical())),
            Self::OrderCalc => "order-calculator".into(),
            Self::ReorderCheck => "reorder-check".into(),
            Self::DiscountCheck => "discount-check".into(),
            Self::Sidebar { labels } => format!("sidebar-menu {}", list(labels)),
            Self::Goal {
                name,
                initial,
                button,
                threshold,
                message,
            } => format!(
                "goal-counter {} starting {initial} button {} threshold {threshold} message {}",
                quoted(name),
                quoted(button),
                quoted(message)
            ),
        }
    }
}
fn items(plan: &Plan, provided: &[String]) -> Vec<String> {
    if !provided.is_empty() {
        return provided.to_vec();
    }
    let mut result = Vec::new();
    for e in &plan.elements {
        let candidates = match &e.element {
            Element::Heading { text, .. } | Element::Paragraph(text) => vec![text.clone()],
            Element::Block(blocks::Block::Card(title)) => vec![title.clone()],
            Element::Block(blocks::Block::Table { rows, .. }) => {
                rows.iter().map(|r| r.join(" | ")).collect()
            }
            _ => vec![],
        };
        for text in candidates {
            if !result.contains(&text) && result.len() < 24 {
                result.push(text);
            }
        }
    }
    result
}
fn route(n: usize) -> String {
    format!("nav-page-{n}")
}
fn link_key(i: usize, n: usize) -> String {
    format!("nav-{i}-{n}")
}
fn search_key(i: usize) -> String {
    format!("search-{i}")
}
fn timer_key(i: usize) -> String {
    format!("timer-{i}")
}
fn form_key(i: usize) -> String {
    format!("form-{i}")
}
fn form_input_key(i: usize, n: usize) -> String {
    format!("form-{i}-field-{n}")
}
fn search_state(i: usize) -> String {
    format!("search{i}")
}
fn timer_state(i: usize) -> String {
    format!("timer{i}")
}
fn form_field(i: usize, n: usize) -> String {
    format!("form{i}field{n}")
}
fn form_message(i: usize) -> String {
    format!("form{i}message")
}
fn form_submitted(i: usize) -> String {
    format!("form{i}submitted")
}
fn event_action(i: usize, suffix: &str) -> String {
    format!("component-{i}-{suffix}")
}
fn components(plan: &Plan) -> impl Iterator<Item = (usize, usize, &Component)> {
    plan.elements
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match &e.element {
            Element::Component(c) => Some((i, e.line, c)),
            _ => None,
        })
}
pub fn initial(plan: &Plan, mut init: Value) -> Result<Value, Diagnostic> {
    let state = init
        .as_object_mut()
        .ok_or_else(|| bad(1, "Invalid page state"))?;
    let mut nav = false;
    let mut count = 0;
    for (i, line, c) in components(plan) {
        count += 1;
        if count > 16 {
            return Err(bad(line, "At most 16 complex page components"));
        }
        match c {
            Component::Navigation { .. } => {
                if nav {
                    return Err(bad(line, "A page can have one navigation component"));
                }
                nav = true;
                state.insert("route".into(), json!(route(0)));
                state.insert("route_params".into(), json!({}));
            }
            Component::Search { .. } => {
                state.insert(search_state(i), json!(""));
            }
            Component::Timer { .. } => {
                state.insert(timer_state(i), json!(0));
            }
            Component::Attendance { names, .. } => {
                for n in 0..names.len() {
                    state.insert(format!("attendance{i}field{n}"), json!(false));
                }
            }
            Component::Flashcard { .. } => {
                state.insert(format!("flash{i}back"), json!(false));
            }
            Component::Quiz { .. } => {
                state.insert(format!("quiz{i}choice"), json!(-1));
            }
            Component::ReorderCheck | Component::DiscountCheck => {
                state.insert(format!("formula{i}first"), json!(""));
                state.insert(format!("formula{i}second"), json!(""));
            }
            Component::NumericCalc(spec) => {
                for (key, value) in super::calculator_roles::initial(i, spec) {
                    state.insert(key, value);
                }
            }
            Component::OrderCalc => {
                state.insert(format!("order{i}qty"), json!(""));
                state.insert(format!("order{i}price"), json!(""));
            }
            Component::GenericRecords(spec) => {
                for (key, value) in super::generic_records::initial(i, spec) {
                    state.insert(key, value);
                }
            }
            Component::TextRecords(kind) => {
                for (key, value) in super::text_records::initial(i, *kind) {
                    state.insert(key, value);
                }
            }
            Component::Records(kind) => {
                for (key, value) in super::records::initial(i, *kind) {
                    state.insert(key, value);
                }
            }
            Component::Sidebar { labels } => {
                state.insert(format!("sidebar{i}selected"), json!(labels[0]));
            }
            Component::Goal { initial, .. } => {
                state.insert(format!("goal{i}value"), json!(initial));
            }
            Component::Reveal { initial, .. } => {
                state.insert(format!("reveal{i}shown"), json!(initial));
            }
            Component::Shopping { .. } => {
                state.insert(format!("shopping{i}items"), json!([]));
                state.insert(format!("shopping{i}draft"), json!(""));
                state.insert(format!("shopping{i}next"), json!(1));
                state.insert(format!("shopping{i}message"), json!("Add an item"));
            }
            Component::Select { initial, .. } => {
                state.insert(format!("selection{i}"), json!(initial));
            }
            Component::Echo { .. } => {
                state.insert(format!("echo{i}"), json!(""));
            }
            Component::Form { fields, .. } => {
                for n in 0..fields.len() {
                    state.insert(form_field(i, n), json!(""));
                }
                state.insert(form_message(i), json!("Complete the form"));
                state.insert(form_submitted(i), json!(false));
            }
        }
    }
    Ok(init)
}
pub fn helpers(plan: &Plan) -> Result<String, Diagnostic> {
    let mut result = String::new();
    if components(plan).any(|(_, _, c)| matches!(c, Component::NumericCalc(_))) {
        result.push_str(super::calculator_roles::HELPERS);
        for (i, _, c) in components(plan) {
            if let Component::NumericCalc(spec) = c {
                result.push_str(&super::calculator_roles::helper(i, spec));
            }
        }
    }
    if let Some((_, _, Component::Navigation { labels })) =
        components(plan).find(|(_, _, c)| matches!(c, Component::Navigation { .. }))
    {
        let routes = (0..labels.len()).map(route).collect::<Vec<_>>();
        result.push_str(&format!("Function APP_ROUTES returns List\n    Return {}\n\nFunction NAV_TITLE with route as Text returns Text\n    Choose route\n",emit::literal(&json!(routes))?));
        for (i, label) in labels.iter().enumerate() {
            result.push_str(&format!(
                "        When {}\n            Return {}\n",
                emit::quote(&route(i))?,
                emit::quote(label)?
            ));
        }
        result.push_str("        Otherwise\n            Fail \"Unknown route\"\n\n");
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::Search { .. })) {
        result.push_str(
            r#"Function SEARCH_NODES with query as Text, items as List returns List
    If length(items) is 0
        Return [{"kind":"status","text":"No searchable content"}]
    Let results is []
    For each item in items
        If contains(lowercase(item),lowercase(query))
            Set results to append(results,{"kind":"text","text":item})
    If length(results) is 0
        Return [{"kind":"status","text":"No matching content"}]
    Return results

"#,
        );
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::GenericRecords(_))) {
        result.push_str(super::generic_records::HELPERS);
        for (i, _, c) in components(plan) {
            if let Component::GenericRecords(spec) = c {
                result.push_str(&super::generic_records::view_helper(i, spec)?);
            }
        }
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::TextRecords(_))) {
        result.push_str(super::text_records::HELPERS);
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::Attendance { .. })) {
        result.push_str(
            r#"Function PRESENT_COUNT with values as List returns Text
    Let count is 0
    For each value in values
        If value
            Set count to count plus 1
    Return text(count)

"#,
        );
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::OrderCalc)) {
        result.push_str(r#"Function ORDER_TOTAL with qty as Text, price as Text returns Text
    If length(regex_find("^[0-9]{1,6}$",trim(qty))) is 0 or length(regex_find("^[0-9]{1,6}(\\.[0-9]{1,2})?$",trim(price))) is 0
        Return "Enter valid quantity and unit price"
    Let cents is integer(decimal_op("mul",trim(price),"100",0))
    Let value is integer(trim(qty)) times cents
    Return "Total: " plus RECORD_AMOUNT(value,true)

"#);
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::ReorderCheck)) {
        result.push_str(r#"Function REORDER_STATUS with qty as Text,threshold as Text returns Text
    If length(regex_find("^[0-9]{1,6}$",trim(qty))) is 0 or length(regex_find("^[0-9]{1,6}$",trim(threshold))) is 0
        Return "Enter valid quantity and threshold"
    If integer(trim(qty)) is below integer(trim(threshold))
        Return "Reorder"
    Return "Stock sufficient"

"#);
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::DiscountCheck)) {
        result.push_str(r#"Function DISCOUNT_TOTAL with price as Text,rate as Text returns Text
    If length(regex_find("^[0-9]{1,6}(\\.[0-9]{1,2})?$",trim(price))) is 0 or length(regex_find("^[0-9]{1,3}(\\.[0-9]{1,2})?$",trim(rate))) is 0
        Return "Enter a valid price and discount percent"
    Let cents is integer(decimal_op("mul",trim(price),"100",0))
    Let basis is integer(decimal_op("mul",trim(rate),"100",0))
    If basis is above 10000
        Return "Discount must be 0–100 percent"
    Let numerator is cents times (10000 minus basis)
    If numerator modulo 10000 is not 0
        Return "Result requires rounding; specify precision"
    Return "Final price: " plus RECORD_AMOUNT(integer(numerator / 10000),true)

"#);
    }
    if components(plan).any(|(_, _, c)| {
        matches!(
            c,
            Component::Records(_)
                | Component::GenericRecords(_)
                | Component::OrderCalc
                | Component::DiscountCheck
        )
    }) {
        result.push_str(super::records::HELPERS);
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::Goal { .. })) {
        result.push_str("Function GOAL_STATUS with value as Integer, threshold as Integer, message as Text returns Text\n    If value is at least threshold\n        Return message\n    Return \"\"\n\n");
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::Flashcard { .. })) {
        result.push_str(
            r#"Function FLASH_SIDE with flipped as Boolean, front as Text, back as Text returns Text
    If flipped
        Return back
    Return front

"#,
        );
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::Quiz { .. })) {
        result.push_str(r#"Function QUIZ_FEEDBACK with selected as Integer, correct as Integer, success as Text, retry as Text returns List
    If selected is below 0
        Return []
    If selected is correct
        Return [{"kind":"status","text":success}]
    Return [{"kind":"status","text":retry}]

"#);
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::Reveal { .. })) {
        result.push_str(
            r#"Function REVEAL_NODES with shown as Boolean, message as Text returns List
    If shown
        Return [{"kind":"status","text":message}]
    Return []

"#,
        );
    }
    if components(plan).any(|(_, _, c)| matches!(c, Component::Shopping { .. })) {
        result.push_str(r#"Function SHOPPING_NODES with items as List, prefix as Text, action as Text returns List
    Let rows is []
    For each item in items
        Set rows to append(rows,{"kind":"row","children":[{"kind":"text","text":item.title},{"kind":"button","key":prefix plus text(item.id),"label":"Remove","accessible_label":"Remove " plus item.title,"action":action,"payload":item.id}]})
    Return rows

"#);
    }
    Ok(result)
}
pub fn expression(plan: &Plan, index: usize, c: &Component) -> Result<String, Diagnostic> {
    let q = emit::quote;
    match c {
        Component::NumericCalc(spec) => super::calculator_roles::expression(index,spec),
        Component::Navigation { labels } => {
            let links=labels.iter().enumerate().map(|(n,label)|emit::literal(&json!({"kind":"link","key":link_key(index,n),"label":label,"route":route(n)}))).collect::<Result<Vec<_>,_>>()?;
            Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"row\",\"children\":[{}]}},{{\"kind\":\"heading\",\"level\":2,\"text\":NAV_TITLE(state.route)}}]}}",links.join(",")))
        }
        Component::Search {
            name,
            items: provided,
        } => {
            let items = items(plan, provided);
            Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"input\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.{}}},{{\"kind\":\"section\",\"children\":SEARCH_NODES(state.{},{})}}]}}",q(&search_key(index))?,q(name)?,q(&event_action(index,"search"))?,search_state(index),search_state(index),emit::literal(&json!(items))?))
        }
        Component::Timer { name, seconds } => {
            let timer = emit::literal(
                &json!({"kind":"timer","key":timer_key(index),"action":event_action(index,"tick"),"interval_ms":seconds*1000,"repeat":true}),
            )?;
            Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"status\",\"text\":{} plus text(state.{})}},{timer}]}}",q(&format!("{name}: "))?,timer_state(index)))
        }
        Component::Attendance{names,completed}=>{
            let mut children=Vec::new();
            for (n,label) in names.iter().enumerate(){
                children.push(format!("{{\"kind\":\"checkbox\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.attendance{index}field{n}}}",q(&format!("attendance-{index}-{n}"))?,q(label)?,q(&event_action(index,&format!("attendance-{n}")))?));
            }
            let values=(0..names.len()).map(|n|format!("state.attendance{index}field{n}")).collect::<Vec<_>>().join(",");
            children.push(format!("{{\"kind\":\"status\",\"text\":{} plus PRESENT_COUNT([{values}])}}",q(if *completed {"Completed: "} else {"Present: "})?));
            Ok(format!("{{\"kind\":\"section\",\"children\":[{}]}}",children.join(",")))
        }
        Component::Flashcard{front,back,button}=>{
            let control=emit::literal(&json!({"kind":"button","key":format!("flash-{index}"),"label":button,"action":event_action(index,"flip")}))?;
            Ok(format!(r#"{{"kind":"section","children":[{{"kind":"status","text":FLASH_SIDE(state.flash{index}back,{},{})}},{control}]}}"#,q(front)?,q(back)?))
        }
        Component::Quiz{question,options,correct,success,retry}=>{
            let mut children=vec![emit::literal(&json!({"kind":"heading","level":2,"text":question}))?];
            for (n,label) in options.iter().enumerate(){
                children.push(emit::literal(&json!({"kind":"button","key":format!("quiz-{index}-{n}"),"label":label,"action":event_action(index,&format!("choice-{n}"))}))?);
            }
            children.push(format!(r#"{{"kind":"section","children":QUIZ_FEEDBACK(state.quiz{index}choice,{correct},{},{})}}"#,q(success)?,q(retry)?));
            Ok(format!(r#"{{"kind":"section","children":[{}]}}"#,children.join(",")))
        }
        Component::ReorderCheck|Component::DiscountCheck=>{
            let (first,second,function)=if matches!(c,Component::ReorderCheck){("Quantity","Reorder threshold","REORDER_STATUS")}else{("Price","Discount percent","DISCOUNT_TOTAL")};
            Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"input\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.formula{index}first}},{{\"kind\":\"input\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.formula{index}second}},{{\"kind\":\"status\",\"text\":{function}(state.formula{index}first,state.formula{index}second)}}]}}",q(&format!("formula-{index}-first"))?,q(first)?,q(&event_action(index,"formula-first"))?,q(&format!("formula-{index}-second"))?,q(second)?,q(&event_action(index,"formula-second"))?))
        }
        Component::OrderCalc=>Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"input\",\"key\":{},\"label\":\"Quantity\",\"action\":{},\"value\":state.order{index}qty}},{{\"kind\":\"input\",\"key\":{},\"label\":\"Unit price\",\"action\":{},\"value\":state.order{index}price}},{{\"kind\":\"status\",\"text\":ORDER_TOTAL(state.order{index}qty,state.order{index}price)}}]}}",q(&format!("order-{index}-qty"))?,q(&event_action(index,"order-qty"))?,q(&format!("order-{index}-price"))?,q(&event_action(index,"order-price"))?)),
        Component::GenericRecords(_)=>Ok(super::generic_records::expression(index)),
        Component::TextRecords(kind)=>super::text_records::expression(index,*kind),
        Component::Records(kind)=>super::records::expression(index,*kind),
        Component::Sidebar{labels}=>{
            let buttons=labels.iter().enumerate().map(|(n,label)|json!({"kind":"button","key":format!("sidebar-{index}-{n}"),"label":label,"action":event_action(index,"sidebar"),"payload":label})).collect::<Vec<_>>();
            Ok(format!("{{\"kind\":\"row\",\"style\":{{\"gap\":12,\"direction\":\"row\",\"compact\":{{\"direction\":\"column\"}}}},\"children\":[{{\"kind\":\"column\",\"children\":{}}},{{\"kind\":\"section\",\"children\":[{{\"kind\":\"heading\",\"text\":state.sidebar{index}selected}}]}}]}}",emit::literal(&json!(buttons))?))
        }
        Component::Goal{name,button,threshold,message,..}=>Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"status\",\"text\":{} plus text(state.goal{index}value)}},{{\"kind\":\"button\",\"key\":{},\"label\":{},\"action\":{}}},{{\"kind\":\"status\",\"text\":GOAL_STATUS(state.goal{index}value,{threshold},{})}}]}}",q(&format!("{name}: "))?,q(&format!("goal-{index}-add"))?,q(button)?,q(&event_action(index,"goal"))?,q(message)?)),
        Component::Reveal{button,message,toggle,..}=>{
            let expanded=if *toggle {format!(",\"expanded\":state.reveal{index}shown")}else{String::new()};
            Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"button\",\"key\":{},\"label\":{},\"action\":{}{expanded}}},{{\"kind\":\"section\",\"children\":REVEAL_NODES(state.reveal{index}shown,{})}}]}}",q(&format!("reveal-{index}"))?,q(button)?,q(&event_action(index,"reveal"))?,q(message)?))},
        Component::Shopping{task_list}=>{
            let title=if *task_list {"Task list"}else{"Shopping list"};
            Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"heading\",\"text\":\"{title}\"}},{{\"kind\":\"input\",\"key\":{},\"label\":\"New task\",\"action\":{},\"value\":state.shopping{index}draft}},{{\"kind\":\"button\",\"key\":{},\"label\":\"Add task\",\"action\":{}}},{{\"kind\":\"section\",\"children\":SHOPPING_NODES(state.shopping{index}items,{},{})}},{{\"kind\":\"status\",\"text\":state.shopping{index}message}}]}}",q(&format!("shopping-{index}-draft"))?,q(&event_action(index,"edit"))?,q(&format!("shopping-{index}-add"))?,q(&event_action(index,"add"))?,q(&format!("shopping-{index}-remove-"))?,q(&event_action(index,"remove"))?))
        }
        Component::Select{name,options,..}=>{
            let options=options.iter().map(|v|json!({"label":v,"value":v})).collect::<Vec<_>>();
            Ok(format!("{{\"kind\":\"select\",\"key\":{},\"label\":{},\"action\":{},\"options\":{},\"value\":state.selection{index}}}",q(&format!("selection-{index}"))?,q(name)?,q(&event_action(index,"select"))?,emit::literal(&json!(options))?))
        }
        Component::Echo{name,prefix}=>Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"input\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.echo{index}}},{{\"kind\":\"status\",\"text\":{} plus state.echo{index}}}]}}",q(&format!("echo-{index}"))?,q(name)?,q(&event_action(index,"echo"))?,q(prefix)?)),
        Component::Form { name, fields, email } => {
            let mut children = Vec::new();
            for (n, label) in fields.iter().enumerate() {
                children.push(format!("{{\"kind\":\"input\",\"key\":{},\"label\":{},\"action\":{},\"input_type\":{},\"required\":true,\"value\":state.{}}}",q(&form_input_key(index,n))?,q(label)?,q(&event_action(index,&format!("field-{n}")))?,q(if *email==Some(n){"email"}else{"text"})?,form_field(index,n)));
            }
            children.push(emit::literal(&json!({"kind":"submit","key":format!("{}-submit",form_key(index)),"label":"Submit"}))?);
            children.push(format!(
                "{{\"kind\":\"status\",\"text\":state.{}}}",
                form_message(index)
            ));
            Ok(format!(
                "{{\"kind\":\"form\",\"key\":{},\"label\":{},\"action\":{},\"children\":[{}]}}",
                q(&form_key(index))?,
                q(name)?,
                q(&event_action(index, "submit"))?,
                children.join(",")
            ))
        }
    }
}
fn case(action: &str, body: &str) -> Result<String, Diagnostic> {
    Ok(format!(
        "        When {}\n            {body}\n",
        emit::quote(action)?
    ))
}
pub fn action_cases(plan: &Plan) -> Result<Vec<String>, Diagnostic> {
    let mut cases = Vec::new();
    for (i, _, c) in components(plan) {
        match c{
            Component::Navigation{..}=>cases.push(case("route","Set state.route to event.value\n            Set state.route_params to event.params")?),
            Component::Search{..}=>cases.push(case(&event_action(i,"search"),&format!("Set state.{} to event.value",search_state(i)))?),
            Component::Timer{seconds,..}=>cases.push(case(&event_action(i,"tick"),&format!("Set state.{0} to state.{0} plus {seconds}",timer_state(i)))?),
            Component::Attendance{names,..}=>{
                for n in 0..names.len(){cases.push(case(&event_action(i,&format!("attendance-{n}")),&format!("Set state.attendance{i}field{n} to event.value"))?);}
            }
            Component::Flashcard{..}=>cases.push(case(&event_action(i,"flip"),&format!("Set state.flash{i}back to not state.flash{i}back"))?),
            Component::Quiz{options,..}=>{for n in 0..options.len(){cases.push(case(&event_action(i,&format!("choice-{n}")),&format!("Set state.quiz{i}choice to {n}"))?);}}
            Component::ReorderCheck|Component::DiscountCheck=>{
                cases.push(case(&event_action(i,"formula-first"),&format!("Set state.formula{i}first to event.value"))?);
                cases.push(case(&event_action(i,"formula-second"),&format!("Set state.formula{i}second to event.value"))?);
            }
            Component::NumericCalc(spec)=>{for n in 0..spec.fields.len(){cases.push(case(&super::calculator_roles::control_key(i,n),&format!("Set state.{} to event.value",super::calculator_roles::state_key(i,n)))?);}}
            Component::OrderCalc=>{
                cases.push(case(&event_action(i,"order-qty"),&format!("Set state.order{i}qty to event.value"))?);
                cases.push(case(&event_action(i,"order-price"),&format!("Set state.order{i}price to event.value"))?);
            }
            Component::GenericRecords(spec)=>{for (action,body) in super::generic_records::actions(i,spec)?{cases.push(case(&action,&body)?);}}
            Component::TextRecords(kind)=>{for (action,body) in super::text_records::actions(i,*kind)?{cases.push(case(&action,&body)?);}}
            Component::Records(kind)=>{for (action,body) in super::records::actions(i,*kind)?{cases.push(case(&action,&body)?);}}
            Component::Sidebar{..}=>cases.push(case(&event_action(i,"sidebar"),&format!("Set state.sidebar{i}selected to event.value"))?),
            Component::Goal{..}=>cases.push(case(&event_action(i,"goal"),&format!("Set state.goal{i}value to state.goal{i}value plus 1"))?),
            Component::Reveal{toggle,..}=>{
                let value=if *toggle {format!("not state.reveal{i}shown")}else{"true".to_owned()};
                cases.push(case(&event_action(i,"reveal"),&format!("Set state.reveal{i}shown to {value}"))?)
            },
            Component::Shopping{..}=>{
                cases.push(case(&event_action(i,"edit"),&format!("Set state.shopping{i}draft to event.value"))?);
                cases.push(case(&event_action(i,"add"),&format!("If length(trim(state.shopping{i}draft)) is 0 or length(trim(state.shopping{i}draft)) is above 120\n                Set state.shopping{i}message to \"Enter 1–120 characters\"\n            Else\n                If length(state.shopping{i}items) is at least 100\n                    Set state.shopping{i}message to \"List limit reached\"\n                Else\n                    Set state.shopping{i}items to append(state.shopping{i}items,{{\"id\":state.shopping{i}next,\"title\":trim(state.shopping{i}draft)}})\n                    Set state.shopping{i}next to state.shopping{i}next plus 1\n                    Set state.shopping{i}draft to \"\"\n                    Set state.shopping{i}message to \"Added\""))?);
                cases.push(case(&event_action(i,"remove"),&format!("Let remaining is []\n            For each item in state.shopping{i}items\n                If item.id is not event.value\n                    Set remaining to append(remaining,item)\n            Set state.shopping{i}items to remaining\n            Set state.shopping{i}message to \"Removed\""))?);
            }
            Component::Select{..}=>cases.push(case(&event_action(i,"select"),&format!("Set state.selection{i} to event.value"))?),
            Component::Echo{..}=>cases.push(case(&event_action(i,"echo"),&format!("Set state.echo{i} to event.value"))?),
            Component::Form{fields,email,..}=>{
                for n in 0..fields.len(){
                    cases.push(case(&event_action(i,&format!("field-{n}")),&format!("Set state.{} to event.value\n            Set state.{} to false\n            Set state.{} to \"Complete the form\"",form_field(i,n),form_submitted(i),form_message(i)))?);
                }
                let condition=(0..fields.len()).map(|n|format!("trim(state.{}) is \"\"",form_field(i,n))).collect::<Vec<_>>().join(" or ");
                let success=format!("Set state.{} to true\n                Set state.{} to \"Submitted locally\"",form_submitted(i),form_message(i));
                let body=if let Some(email_index)=email {
                    // Concrete format check in the same offline VM. This
                    // validates conservative ASCII email syntax, not delivery.
                    let pattern=emit::quote(r"^[A-Za-z0-9_+\-]+(\.[A-Za-z0-9_+\-]+)*@[A-Za-z0-9]([A-Za-z0-9\-]*[A-Za-z0-9])?(\.[A-Za-z0-9]([A-Za-z0-9\-]*[A-Za-z0-9])?)+$")?;
                    format!("If {condition}\n                Set state.{} to false\n                Set state.{} to \"Please complete all fields\"\n            Else\n                If length(regex_find({pattern},trim(state.{}))) is 0\n                    Set state.{} to false\n                    Set state.{} to \"Enter a valid email format\"\n                Else\n                    Set state.{} to true\n                    Set state.{} to \"Submitted locally\"",form_submitted(i),form_message(i),form_field(i,*email_index),form_submitted(i),form_message(i),form_submitted(i),form_message(i))
                }else{format!("If {condition}\n                Set state.{} to false\n                Set state.{} to \"Please complete all fields\"\n            Else\n                {success}",form_submitted(i),form_message(i))};
                cases.push(case(&event_action(i,"submit"),&body)?);
            }
        }
    }
    Ok(cases)
}
/// Check normalized nodes against typed contracts and independently computed
/// expected state; not merely successful code compilation.
pub fn verify(plan: &Plan, state: &Value, response: &Value) -> Result<(), Diagnostic> {
    for (i, line, c) in components(plan) {
        let view = &response["view"]["children"][i];
        let fail = || {
            bad(
                line,
                "Component verification failed: rendered view does not match resolved intent",
            )
        };
        match c {
            Component::Navigation { labels } => {
                if view["kind"] != "section"
                    || view["children"][0]["kind"] != "row"
                    || view["children"][0]["children"]
                        .as_array()
                        .map_or(0, Vec::len)
                        != labels.len()
                {
                    return Err(fail());
                }
                for (n, label) in labels.iter().enumerate() {
                    let node = &view["children"][0]["children"][n];
                    if node["kind"] != "link"
                        || node["label"] != *label
                        || node["route"] != route(n)
                        || node["key"] != link_key(i, n)
                    {
                        return Err(fail());
                    }
                }
                let selected = (0..labels.len())
                    .find(|n| state["route"] == route(*n))
                    .ok_or_else(fail)?;
                if response["route"] != state["route"]
                    || view["children"][1]["text"] != labels[selected]
                {
                    return Err(fail());
                }
            }
            Component::Search {
                name,
                items: provided,
            } => {
                let input = &view["children"][0];
                let data = items(plan, provided);
                let query = state[search_state(i)]
                    .as_str()
                    .ok_or_else(fail)?
                    .to_lowercase();
                let actual = view["children"][1]["children"]
                    .as_array()
                    .ok_or_else(fail)?;
                let matches = data
                    .iter()
                    .filter(|x| x.to_lowercase().contains(&query))
                    .collect::<Vec<_>>();
                if input["kind"] != "input"
                    || input["key"] != search_key(i)
                    || input["label"] != *name
                    || input["value"] != state[search_state(i)]
                {
                    return Err(fail());
                }
                if matches.is_empty() {
                    let message = if data.is_empty() {
                        "No searchable content"
                    } else {
                        "No matching content"
                    };
                    if actual.len() != 1
                        || actual[0]["kind"] != "status"
                        || actual[0]["text"] != message
                    {
                        return Err(fail());
                    }
                } else if actual.len() != matches.len()
                    || actual
                        .iter()
                        .zip(matches)
                        .any(|(a, b)| a["kind"] != "text" || a["text"] != *b)
                {
                    return Err(fail());
                }
            }
            Component::Timer { name, seconds } => {
                let elapsed = state[timer_state(i)].as_i64().ok_or_else(fail)?;
                let timer = &view["children"][1];
                if view["children"][0]["text"] != format!("{name}: {elapsed}")
                    || timer["kind"] != "timer"
                    || timer["key"] != timer_key(i)
                    || timer["interval_ms"] != seconds * 1000
                    || timer["repeat"] != true
                {
                    return Err(fail());
                }
            }
            Component::Attendance { names, completed } => {
                let children = view["children"].as_array().ok_or_else(fail)?;
                if view["kind"] != "section" || children.len() != names.len() + 1 {
                    return Err(fail());
                }
                let mut count = 0;
                for (n, label) in names.iter().enumerate() {
                    let value = state[format!("attendance{i}field{n}")]
                        .as_bool()
                        .ok_or_else(fail)?;
                    count += usize::from(value);
                    if children[n]["kind"] != "checkbox"
                        || children[n]["label"] != *label
                        || children[n]["value"] != json!(value)
                    {
                        return Err(fail());
                    }
                }
                if children[names.len()]["text"]
                    != format!(
                        "{}: {count}",
                        if *completed { "Completed" } else { "Present" }
                    )
                {
                    return Err(fail());
                }
            }
            Component::Flashcard {
                front,
                back,
                button,
            } => {
                let flipped = state[format!("flash{i}back")].as_bool().ok_or_else(fail)?;
                let children = view["children"].as_array().ok_or_else(fail)?;
                if view["kind"] != "section"
                    || children.len() != 2
                    || children[0]["kind"] != "status"
                    || children[0]["text"] != *if flipped { back } else { front }
                    || children[1]["kind"] != "button"
                    || children[1]["label"] != *button
                    || children[1]["key"] != format!("flash-{i}")
                {
                    return Err(fail());
                }
            }
            Component::Quiz {
                question,
                options,
                correct,
                success,
                retry,
            } => {
                let selected = state[format!("quiz{i}choice")].as_i64().ok_or_else(fail)?;
                let children = view["children"].as_array().ok_or_else(fail)?;
                if view["kind"] != "section"
                    || children.len() != options.len() + 2
                    || children[0]["text"] != *question
                    || children[0]["kind"] != "heading"
                    || selected < -1
                    || selected >= options.len() as i64
                {
                    return Err(fail());
                }
                for (n, opt) in options.iter().enumerate() {
                    let node = &children[n + 1];
                    if node["kind"] != "button"
                        || node["label"] != *opt
                        || node["key"] != format!("quiz-{i}-{n}")
                    {
                        return Err(fail());
                    }
                }
                let messages = children[options.len() + 1]["children"]
                    .as_array()
                    .ok_or_else(fail)?;
                if selected < 0 {
                    if !messages.is_empty() {
                        return Err(fail());
                    }
                } else if messages.len() != 1
                    || messages[0]["kind"] != "status"
                    || messages[0]["text"]
                        != *if selected as usize == *correct {
                            success
                        } else {
                            retry
                        }
                {
                    return Err(fail());
                }
            }
            Component::ReorderCheck | Component::DiscountCheck => {
                let first = state[format!("formula{i}first")]
                    .as_str()
                    .ok_or_else(fail)?;
                let second = state[format!("formula{i}second")]
                    .as_str()
                    .ok_or_else(fail)?;
                let (label1, label2, expected) = if matches!(c, Component::ReorderCheck) {
                    (
                        "Quantity",
                        "Reorder threshold",
                        super::records::reorder_status(first, second),
                    )
                } else {
                    (
                        "Price",
                        "Discount percent",
                        super::records::discount_total(first, second),
                    )
                };
                if view["children"][0]["label"] != label1
                    || view["children"][0]["value"] != first
                    || view["children"][1]["label"] != label2
                    || view["children"][1]["value"] != second
                    || view["children"][2]["text"] != expected
                {
                    return Err(fail());
                }
            }
            Component::NumericCalc(spec) => {
                super::calculator_roles::verify(i, spec, state, view, line)?
            }
            Component::OrderCalc => {
                let qty = state[format!("order{i}qty")].as_str().ok_or_else(fail)?;
                let price = state[format!("order{i}price")].as_str().ok_or_else(fail)?;
                let expected = super::records::order_total(qty, price);
                if view["children"][0]["label"] != "Quantity"
                    || view["children"][0]["value"] != qty
                    || view["children"][1]["label"] != "Unit price"
                    || view["children"][1]["value"] != price
                    || view["children"][2]["text"] != expected
                {
                    return Err(fail());
                }
            }
            Component::TextRecords(kind) => {
                super::text_records::verify(i, *kind, state, view, line)?
            }
            Component::Records(kind) => super::records::verify(i, *kind, state, view, line)?,
            Component::GenericRecords(spec) => {
                super::generic_records::verify(i, spec, state, view, line)?
            }
            Component::Sidebar { labels } => {
                let buttons = view["children"][0]["children"]
                    .as_array()
                    .ok_or_else(fail)?;
                let current = state[format!("sidebar{i}selected")]
                    .as_str()
                    .ok_or_else(fail)?;
                if view["kind"] != "row"
                    || view["children"][0]["kind"] != "column"
                    || view["children"][1]["kind"] != "section"
                    || view["children"][1]["children"][0]["text"] != current
                    || buttons.len() != labels.len()
                {
                    return Err(fail());
                }
                for (n, (button, label)) in buttons.iter().zip(labels).enumerate() {
                    if button["kind"] != "button"
                        || button["label"] != *label
                        || button["key"] != format!("sidebar-{i}-{n}")
                    {
                        return Err(fail());
                    }
                }
            }
            Component::Goal {
                name,
                button,
                threshold,
                message,
                ..
            } => {
                let current = state[format!("goal{i}value")].as_i64().ok_or_else(fail)?;
                if view["kind"] != "section"
                    || view["children"][0]["text"] != format!("{name}: {current}")
                    || view["children"][1]["kind"] != "button"
                    || view["children"][1]["label"] != *button
                    || view["children"][1]["key"] != format!("goal-{i}-add")
                    || view["children"][2]["text"]
                        != if current >= *threshold {
                            message.as_str()
                        } else {
                            ""
                        }
                {
                    return Err(fail());
                }
            }
            Component::Reveal {
                button,
                message,
                toggle,
                ..
            } => {
                let shown = state[format!("reveal{i}shown")]
                    .as_bool()
                    .ok_or_else(fail)?;
                let children = view["children"][1]["children"]
                    .as_array()
                    .ok_or_else(fail)?;
                if view["kind"] != "section"
                    || view["children"][0]["kind"] != "button"
                    || view["children"][0]["label"] != *button
                    || view["children"][0]["key"] != format!("reveal-{i}")
                    || (*toggle && view["children"][0]["expanded"] != json!(shown))
                    || (!*toggle && view["children"][0].get("expanded").is_some())
                    || children.len() != usize::from(shown)
                    || (shown
                        && (children[0]["kind"] != "status" || children[0]["text"] != *message))
                {
                    return Err(fail());
                }
            }
            Component::Shopping { task_list } => {
                let title = if *task_list {
                    "Task list"
                } else {
                    "Shopping list"
                };
                let rows = view["children"][3]["children"]
                    .as_array()
                    .ok_or_else(fail)?;
                let items = state[format!("shopping{i}items")]
                    .as_array()
                    .ok_or_else(fail)?;
                if view["kind"] != "section"
                    || view["children"][0]["text"] != title
                    || view["children"][1]["kind"] != "input"
                    || view["children"][1]["key"] != format!("shopping-{i}-draft")
                    || view["children"][1]["value"] != state[format!("shopping{i}draft")]
                    || view["children"][2]["kind"] != "button"
                    || view["children"][2]["key"] != format!("shopping-{i}-add")
                    || view["children"][4]["text"] != state[format!("shopping{i}message")]
                    || rows.len() != items.len()
                {
                    return Err(fail());
                }
                for (row, item) in rows.iter().zip(items) {
                    if row["children"][0]["text"] != item["title"]
                        || row["children"][1]["kind"] != "button"
                        || row["children"][1]["key"]
                            != format!("shopping-{i}-remove-{}", item["id"])
                    {
                        return Err(fail());
                    }
                }
            }
            Component::Select { name, options, .. } => {
                let wanted = options
                    .iter()
                    .map(|v| json!({"label":v,"value":v}))
                    .collect::<Vec<_>>();
                if view["kind"] != "select"
                    || view["label"] != *name
                    || view["key"] != format!("selection-{i}")
                    || view["options"] != json!(wanted)
                    || view["value"] != state[format!("selection{i}")]
                {
                    return Err(fail());
                }
            }
            Component::Echo { name, prefix } => {
                let input = &view["children"][0];
                if input["kind"] != "input"
                    || input["label"] != *name
                    || input["key"] != format!("echo-{i}")
                    || input["value"] != state[format!("echo{i}")]
                    || view["children"][1]["kind"] != "status"
                    || view["children"][1]["text"]
                        != format!(
                            "{}{}",
                            prefix,
                            state[format!("echo{i}")].as_str().ok_or_else(fail)?
                        )
                {
                    return Err(fail());
                }
            }
            Component::Form {
                name,
                fields,
                email,
            } => {
                if view["kind"] != "form"
                    || view["key"] != form_key(i)
                    || view["label"] != *name
                    || view["children"].as_array().map_or(0, Vec::len) != fields.len() + 2
                {
                    return Err(fail());
                }
                for (n, label) in fields.iter().enumerate() {
                    let field = &view["children"][n];
                    if field["kind"] != "input"
                        || field["label"] != *label
                        || field["key"] != form_input_key(i, n)
                        || field["required"] != true
                        || field["input_type"] != if *email == Some(n) { "email" } else { "text" }
                        || field["value"] != state[form_field(i, n)]
                    {
                        return Err(fail());
                    }
                }
                if view["children"][fields.len()]["kind"] != "submit"
                    || view["children"][fields.len()]["label"] != "Submit"
                    || view["children"][fields.len() + 1]["text"] != state[form_message(i)]
                {
                    return Err(fail());
                }
            }
        }
    }
    Ok(())
}
#[cfg(feature = "browser")]
pub fn verify_behavior(
    plan: &Plan,
    program: &crate::core::ir::Program,
    init: &Value,
) -> Result<Vec<Value>, Diagnostic> {
    use crate::app::App;
    let compare = |app: &App, expected: &Value, line: usize| -> Result<(), Diagnostic> {
        let state: Value = serde_json::from_str(&app.snapshot())
            .map_err(|_| bad(line, "Invalid component state"))?;
        if &state != expected {
            return Err(bad(line,format!("Component event changed unexpected state: expected {expected}, observed {state}")));
        }
        verify(plan, expected, &app.response())
    };
    let mut evidence = Vec::new();
    for (i, line, c) in components(plan) {
        let mut app = App::new(program.clone())?;
        let mut expected = init.clone();
        compare(&app, &expected, line)?;
        let requirement = match c {
            Component::Navigation { labels } => {
                for n in (0..labels.len()).rev() {
                    app.dispatch(&link_key(i, n), Value::Null)?;
                    expected["route"] = json!(route(n));
                    expected["route_params"] = json!({});
                    compare(&app, &expected, line)?;
                }
                "Navigation routes resolve to the selected page"
            }
            Component::Search {
                items: provided, ..
            } => {
                let data = items(plan, provided);
                let sample = data.first().map(|s| s.to_uppercase()).unwrap_or_default();
                for sample in [sample, "__no_match_zz__".into()] {
                    app.dispatch(&search_key(i), json!(sample))?;
                    expected[search_state(i)] = json!(sample);
                    compare(&app, &expected, line)?;
                }
                "Local search filters supplied page content and handles no match"
            }
            Component::Timer { seconds, .. } => {
                for tick in 1..=2 {
                    app.dispatch(&timer_key(i), Value::Null)?;
                    expected[timer_state(i)] = json!(tick * seconds);
                    compare(&app, &expected, line)?;
                }
                "Timer tick advances elapsed seconds"
            }
            Component::Attendance { names, completed } => {
                for n in 0..names.len() {
                    app.dispatch(&format!("attendance-{i}-{n}"), json!(true))?;
                    expected[format!("attendance{i}field{n}")] = json!(true);
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&format!("attendance-{i}-0"), json!(false))?;
                expected[format!("attendance{i}field0")] = json!(false);
                compare(&app, &expected, line)?;
                if *completed {
                    "Checklist toggles independent tasks and recomputes completion count"
                } else {
                    "Attendance toggles independent people and recomputes total present"
                }
            }
            Component::Flashcard { .. } => {
                for flipped in [true, false, true] {
                    app.dispatch(&format!("flash-{i}"), Value::Null)?;
                    expected[format!("flash{i}back")] = json!(flipped);
                    compare(&app, &expected, line)?;
                }
                "Flashcard reversibly presents exactly one literal side"
            }
            Component::Quiz { options, .. } => {
                for n in (0..options.len()).chain(0..1) {
                    app.dispatch(&format!("quiz-{i}-{n}"), Value::Null)?;
                    expected[format!("quiz{i}choice")] = json!(n);
                    compare(&app, &expected, line)?;
                }
                "Quiz accepts declared choices and replaces feedback based on explicit answer"
            }
            Component::ReorderCheck | Component::DiscountCheck => {
                let samples = if matches!(c, Component::ReorderCheck) {
                    [
                        ("first", "4"),
                        ("second", "5"),
                        ("first", "6"),
                        ("first", "bad"),
                        ("first", "0"),
                    ]
                } else {
                    [
                        ("first", "200"),
                        ("second", "15"),
                        ("first", "0.01"),
                        ("second", "50"),
                        ("second", "105"),
                    ]
                };
                for (suffix, value) in samples {
                    app.dispatch(&format!("formula-{i}-{suffix}"), json!(value))?;
                    expected[format!("formula{i}{suffix}")] = json!(value);
                    compare(&app, &expected, line)?;
                }
                "Local derived formula recalculates from validated exact inputs without mutating other state"
            }
            Component::NumericCalc(spec) => {
                for (n, value) in [
                    (0, "4.5"),
                    (1, "2"),
                    (0, "8"),
                    (1, "0"),
                    (0, "bad"),
                    (0, "3"),
                    (1, "3"),
                ] {
                    if n >= spec.fields.len() {
                        continue;
                    }
                    app.dispatch(&super::calculator_roles::control_key(i, n), json!(value))?;
                    expected[super::calculator_roles::state_key(i, n)] = json!(value);
                    compare(&app, &expected, line)?;
                }
                "Editable numeric operands recalculate the named result and recover after invalid inputs"
            }
            Component::OrderCalc => {
                for (suffix, value) in [
                    ("qty", "4"),
                    ("price", "12.5"),
                    ("qty", "3"),
                    ("price", "0.01"),
                    ("qty", "bad"),
                ] {
                    app.dispatch(&format!("order-{i}-{suffix}"), json!(value))?;
                    expected[format!("order{i}{suffix}")] = json!(value);
                    compare(&app, &expected, line)?;
                }
                "Order total uses exact integer quantity and cent-priced input"
            }
            Component::GenericRecords(spec) => {
                use super::generic_records::{default, draft, field, key, Kind};
                let sample = |n: usize, f: &super::generic_records::Field| match &f.kind {
                    Kind::Text => format!("Sample {n}"),
                    Kind::Email => format!("sample{n}@example.org"),
                    Kind::Date => format!("2027-01-{n:02}"),
                    Kind::Checkbox => {
                        if n.is_multiple_of(2) {
                            "No".into()
                        } else {
                            "Yes".into()
                        }
                    }
                    Kind::OptionalText => {
                        if n.is_multiple_of(2) {
                            String::new()
                        } else {
                            format!("Sample {n}")
                        }
                    }
                    Kind::OptionalEmail => {
                        if n.is_multiple_of(2) {
                            String::new()
                        } else {
                            format!("sample{n}@example.org")
                        }
                    }
                    Kind::OptionalDate => {
                        if n.is_multiple_of(2) {
                            String::new()
                        } else {
                            format!("2027-01-{n:02}")
                        }
                    }
                    Kind::Whole => n.to_string(),
                    Kind::Money => format!("0.{n}"),
                    Kind::Choices(opts) => opts[n % opts.len()].clone(),
                };
                let samples = (1..=2)
                    .map(|n| spec.fields.iter().map(|f| sample(n, f)).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                for (n, values) in samples.iter().enumerate() {
                    for (j, value) in values.iter().enumerate() {
                        app.dispatch(
                            &key(i, &draft(j)),
                            if spec.fields[j].kind == Kind::Checkbox {
                                json!(value == "Yes")
                            } else {
                                json!(value)
                            },
                        )?;
                        expected[field(i, &draft(j))] = json!(value);
                        compare(&app, &expected, line)?;
                    }
                    app.dispatch(&key(i, "add"), Value::Null)?;
                    expected[field(i, "rows")]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"id":n+1,"values":values}));
                    expected[field(i, "next")] = json!(n + 2);
                    expected[field(i, "message")] = json!("Added");
                    for (j, f) in spec.fields.iter().enumerate() {
                        expected[field(i, &draft(j))] = json!(default(f));
                    }
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&key(i, "edit-1"), Value::Null)?;
                expected[field(i, "editing")] = json!(1);
                expected[field(i, "message")] = json!("Editing");
                for (j, value) in samples[0].iter().enumerate() {
                    expected[field(i, &draft(j))] = json!(value);
                }
                compare(&app, &expected, line)?;
                if let Some(j) = spec.fields.iter().position(|f| {
                    matches!(
                        f.kind,
                        Kind::Text | Kind::Email | Kind::Date | Kind::Whole | Kind::Money
                    )
                }) {
                    app.dispatch(&key(i, &draft(j)), json!(""))?;
                    expected[field(i, &draft(j))] = json!("");
                    compare(&app, &expected, line)?;
                    app.dispatch(&key(i, "add"), Value::Null)?;
                    expected[field(i, "message")] = json!("Enter valid field values");
                    compare(&app, &expected, line)?;
                } else {
                    if app
                        .dispatch(&key(i, &draft(0)), json!("invalid-choice-zz"))
                        .is_ok()
                    {
                        return Err(bad(line, "Undeclared choice accepted"));
                    }
                    compare(&app, &expected, line)?;
                }
                let revised = spec.fields.iter().map(|f| sample(3, f)).collect::<Vec<_>>();
                for (j, value) in revised.iter().enumerate() {
                    app.dispatch(
                        &key(i, &draft(j)),
                        if spec.fields[j].kind == Kind::Checkbox {
                            json!(value == "Yes")
                        } else {
                            json!(value)
                        },
                    )?;
                    expected[field(i, &draft(j))] = json!(value);
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&key(i, "add"), Value::Null)?;
                expected[field(i, "rows")][0]["values"] = json!(revised);
                expected[field(i, "editing")] = json!(0);
                expected[field(i, "message")] = json!("Saved");
                for (j, f) in spec.fields.iter().enumerate() {
                    expected[field(i, &draft(j))] = json!(default(f));
                }
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "edit-2"), Value::Null)?;
                expected[field(i, "editing")] = json!(2);
                expected[field(i, "message")] = json!("Editing");
                for (j, value) in samples[1].iter().enumerate() {
                    expected[field(i, &draft(j))] = json!(value);
                }
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "cancel"), Value::Null)?;
                expected[field(i, "editing")] = json!(0);
                expected[field(i, "message")] = json!("Cancelled");
                for (j, f) in spec.fields.iter().enumerate() {
                    expected[field(i, &draft(j))] = json!(default(f));
                }
                compare(&app, &expected, line)?;
                if let Some(j) = spec.search {
                    for query in [
                        revised[j].to_uppercase(),
                        "__no_matching_record__".into(),
                        "".into(),
                    ] {
                        app.dispatch(&key(i, "query"), json!(query))?;
                        expected[field(i, "query")] = json!(query);
                        compare(&app, &expected, line)?;
                    }
                }
                if let Some(options) = super::generic_records::sort_options(spec) {
                    for option in options {
                        app.dispatch(&key(i, "sort"), json!(option))?;
                        expected[field(i, "sort")] = json!(option);
                        compare(&app, &expected, line)?;
                    }
                }
                if let Some(options) = spec.filter_options() {
                    for option in options.iter().skip(1).chain(options.iter().take(1)) {
                        app.dispatch(&key(i, "filter"), json!(option))?;
                        expected[field(i, "filter")] = json!(option);
                        compare(&app, &expected, line)?;
                    }
                    if app
                        .dispatch(&key(i, "filter"), json!("__invalid_filter__"))
                        .is_ok()
                    {
                        return Err(bad(line, "Undeclared filter value accepted"));
                    }
                    compare(&app, &expected, line)?;
                }
                if spec.range.is_some() {
                    for (suffix, value) in [
                        ("rangefrom", "2027-01-02"),
                        ("rangeto", "2027-01-01"),
                        ("rangefrom", "2027-01-01"),
                        ("rangeto", "2027-01-03"),
                        ("rangefrom", ""),
                        ("rangeto", ""),
                    ] {
                        app.dispatch(&key(i, suffix), json!(value))?;
                        expected[field(i, suffix)] = json!(value);
                        compare(&app, &expected, line)?;
                    }
                }
                app.dispatch(&key(i, "remove-1"), Value::Null)?;
                expected[field(i, "rows")].as_array_mut().unwrap().remove(0);
                expected[field(i, "message")] = json!("Removed");
                compare(&app, &expected, line)?;
                "Generic records validate committed field types, edit/cancel by stable ID, filter and remove with exact state and totals"
            }
            Component::TextRecords(kind) => {
                let (_, _, _, support) = kind.schema();
                use super::text_records::{field, key};
                let samples = if support {
                    [("Login", "Can't sign in"), ("Report", "Missing total")]
                } else {
                    [("Ada", "ada@example.org"), ("Ben", "ben@example.org")]
                };
                for (n, (first, second)) in samples.iter().enumerate() {
                    app.dispatch(&key(i, "first"), json!(first))?;
                    expected[field(i, "first")] = json!(first);
                    compare(&app, &expected, line)?;
                    app.dispatch(&key(i, "second"), json!(second))?;
                    expected[field(i, "second")] = json!(second);
                    compare(&app, &expected, line)?;
                    if support {
                        let status = if n == 0 { "Open" } else { "Closed" };
                        app.dispatch(&key(i, "status"), json!(status))?;
                        expected[field(i, "status")] = json!(status);
                        compare(&app, &expected, line)?;
                    }
                    app.dispatch(&key(i, "add"), Value::Null)?;
                    let status = expected[field(i, "status")].clone();
                    expected[field(i, "rows")]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"id":n+1,"first":first,"second":second,"status":status}));
                    expected[field(i, "first")] = json!("");
                    expected[field(i, "second")] = json!("");
                    expected[field(i, "next")] = json!(n + 2);
                    expected[field(i, "message")] = json!("Added");
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&key(i, "edit-1"), Value::Null)?;
                expected[field(i, "editing")] = json!(1);
                expected[field(i, "first")] = json!(samples[0].0);
                expected[field(i, "second")] = json!(samples[0].1);
                expected[field(i, "status")] = json!(if support { "Open" } else { "" });
                expected[field(i, "message")] = json!("Editing");
                compare(&app, &expected, line)?;
                // Invalid draft cannot replace the committed row.
                let invalid = if support { "" } else { "broken@" };
                app.dispatch(&key(i, "second"), json!(invalid))?;
                expected[field(i, "second")] = json!(invalid);
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "add"), Value::Null)?;
                expected[field(i, "message")] = json!(if support {
                    "Enter an issue description"
                } else {
                    "Enter a valid email format"
                });
                compare(&app, &expected, line)?;
                let revised = if support {
                    "Resolved"
                } else {
                    "new@example.org"
                };
                app.dispatch(&key(i, "second"), json!(revised))?;
                expected[field(i, "second")] = json!(revised);
                if support {
                    app.dispatch(&key(i, "status"), json!("Closed"))?;
                    expected[field(i, "status")] = json!("Closed");
                }
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "add"), Value::Null)?;
                expected[field(i, "rows")][0]["second"] = json!(revised);
                if support {
                    expected[field(i, "rows")][0]["status"] = json!("Closed");
                }
                expected[field(i, "editing")] = json!(0);
                expected[field(i, "first")] = json!("");
                expected[field(i, "second")] = json!("");
                expected[field(i, "message")] = json!("Saved");
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "edit-2"), Value::Null)?;
                expected[field(i, "editing")] = json!(2);
                expected[field(i, "first")] = json!(samples[1].0);
                expected[field(i, "second")] = json!(samples[1].1);
                expected[field(i, "status")] = json!(if support { "Closed" } else { "" });
                expected[field(i, "message")] = json!("Editing");
                app.dispatch(&key(i, "first"), json!("Unsaved"))?;
                expected[field(i, "first")] = json!("Unsaved");
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "cancel"), Value::Null)?;
                expected[field(i, "editing")] = json!(0);
                expected[field(i, "first")] = json!("");
                expected[field(i, "second")] = json!("");
                expected[field(i, "status")] = json!(if support { "Open" } else { "" });
                expected[field(i, "message")] = json!("Cancelled");
                compare(&app, &expected, line)?;
                {
                    let query = if support { "login" } else { "ada" };
                    app.dispatch(&key(i, "query"), json!(query))?;
                    expected[field(i, "query")] = json!(query);
                    compare(&app, &expected, line)?;
                    app.dispatch(&key(i, "query"), json!(""))?;
                    expected[field(i, "query")] = json!("");
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&key(i, "remove-1"), Value::Null)?;
                expected[field(i, "rows")].as_array_mut().unwrap().remove(0);
                expected[field(i, "message")] = json!("Removed");
                compare(&app, &expected, line)?;
                "Local text records add, validate edits, cancel draft, filter and remove only the selected record"
            }
            Component::Records(kind) => {
                let (_, _, _, _, money) = kind.schema();
                use super::records::{field, key};
                app.dispatch(&key(i, "add"), Value::Null)?;
                expected[field(i, "message")] = json!("Enter a record name");
                compare(&app, &expected, line)?;
                let samples = if money {
                    [("Transport", "12.50", 1250), ("Labour", "7.25", 725)]
                } else {
                    [("Rice", "3", 3), ("Potato", "4", 4)]
                };
                let mut total = 0;
                for (n, (label, num, amount)) in samples.iter().enumerate() {
                    app.dispatch(&key(i, "label"), json!(label))?;
                    expected[field(i, "label")] = json!(label);
                    compare(&app, &expected, line)?;
                    app.dispatch(&key(i, "num"), json!(num))?;
                    expected[field(i, "num")] = json!(num);
                    compare(&app, &expected, line)?;
                    app.dispatch(&key(i, "add"), Value::Null)?;
                    expected[field(i, "label")] = json!("");
                    expected[field(i, "num")] = json!("");
                    expected[field(i, "rows")]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"id":n+1,"label":label,"amount":amount}));
                    total += amount;
                    expected[field(i, "total")] = json!(total);
                    expected[field(i, "next")] = json!(n + 2);
                    expected[field(i, "message")] = json!("Added");
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&key(i, "edit-1"), Value::Null)?;
                expected[field(i, "editing")] = json!(1);
                expected[field(i, "label")] = json!(samples[0].0);
                expected[field(i, "num")] = json!(if money { "12.5" } else { "3" });
                expected[field(i, "message")] = json!("Editing");
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "num"), json!("-1"))?;
                expected[field(i, "num")] = json!("-1");
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "add"), Value::Null)?;
                expected[field(i, "message")] = json!("Enter a nonnegative amount in range");
                compare(&app, &expected, line)?;
                let (new_text, new_amount) = if money { ("10.75", 1075) } else { ("8", 8) };
                app.dispatch(&key(i, "num"), json!(new_text))?;
                expected[field(i, "num")] = json!(new_text);
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "add"), Value::Null)?;
                expected[field(i, "rows")][0]["amount"] = json!(new_amount);
                expected[field(i, "total")] = json!(new_amount + samples[1].2);
                expected[field(i, "editing")] = json!(0);
                expected[field(i, "label")] = json!("");
                expected[field(i, "num")] = json!("");
                expected[field(i, "message")] = json!("Saved");
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "edit-2"), Value::Null)?;
                expected[field(i, "editing")] = json!(2);
                expected[field(i, "label")] = json!(samples[1].0);
                expected[field(i, "num")] = json!(samples[1].1);
                expected[field(i, "message")] = json!("Editing");
                app.dispatch(&key(i, "num"), json!("99"))?;
                expected[field(i, "num")] = json!("99");
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "cancel"), Value::Null)?;
                expected[field(i, "editing")] = json!(0);
                expected[field(i, "label")] = json!("");
                expected[field(i, "num")] = json!("");
                expected[field(i, "message")] = json!("Cancelled");
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "query"), json!(samples[1].0))?;
                expected[field(i, "query")] = json!(samples[1].0);
                compare(&app, &expected, line)?;
                app.dispatch(&key(i, "query"), json!(""))?;
                expected[field(i, "query")] = json!("");
                compare(&app, &expected, line)?;
                for mode in [
                    "Name A–Z",
                    "Amount ascending",
                    "Amount descending",
                    "Insertion",
                ] {
                    app.dispatch(&key(i, "sort"), json!(mode))?;
                    expected[field(i, "sort")] = json!(mode);
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&key(i, "remove-1"), Value::Null)?;
                expected[field(i, "rows")].as_array_mut().unwrap().remove(0);
                expected[field(i, "total")] = json!(samples[1].2);
                expected[field(i, "message")] = json!("Removed");
                compare(&app, &expected, line)?;
                "Local record collection adds, validates edits, cancels drafts, filters/sorts and reconciles exact totals"
            }
            Component::Sidebar { labels } => {
                for (n, label) in labels.iter().enumerate() {
                    app.dispatch(&format!("sidebar-{i}-{n}"), Value::Null)?;
                    expected[format!("sidebar{i}selected")] = json!(label);
                    compare(&app, &expected, line)?;
                }
                "Sidebar selection changes only its separate content heading"
            }
            Component::Goal {
                initial, threshold, ..
            } => {
                for value in initial + 1..=threshold + 1 {
                    app.dispatch(&format!("goal-{i}-add"), Value::Null)?;
                    expected[format!("goal{i}value")] = json!(value);
                    compare(&app, &expected, line)?;
                }
                "Goal counter reveals message only at the declared threshold"
            }
            Component::Reveal {
                toggle, initial, ..
            } => {
                let mut shown = *initial;
                for _ in 0..if *toggle { 4 } else { 2 } {
                    app.dispatch(&format!("reveal-{i}"), Value::Null)?;
                    shown = if *toggle { !shown } else { true };
                    expected[format!("reveal{i}shown")] = json!(shown);
                    compare(&app, &expected, line)?;
                }
                if *toggle {
                    "Named toggle alternates exact literal visibility and expanded state"
                } else {
                    "Initially absent literal message is revealed by the named control, idempotently"
                }
            }
            Component::Shopping { .. } => {
                app.dispatch(&format!("shopping-{i}-add"), Value::Null)?;
                expected[format!("shopping{i}message")] = json!("Enter 1–120 characters");
                compare(&app, &expected, line)?;
                for (n, item) in ["Milk", "Rice"].into_iter().enumerate() {
                    app.dispatch(&format!("shopping-{i}-draft"), json!(item))?;
                    expected[format!("shopping{i}draft")] = json!(item);
                    compare(&app, &expected, line)?;
                    app.dispatch(&format!("shopping-{i}-add"), Value::Null)?;
                    expected[format!("shopping{i}draft")] = json!("");
                    expected[format!("shopping{i}message")] = json!("Added");
                    expected[format!("shopping{i}items")]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"id":n+1,"title":item}));
                    expected[format!("shopping{i}next")] = json!(n + 2);
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&format!("shopping-{i}-remove-1"), Value::Null)?;
                expected[format!("shopping{i}items")] = json!([{"id":2,"title":"Rice"}]);
                expected[format!("shopping{i}message")] = json!("Removed");
                compare(&app, &expected, line)?;
                "Local list adds explicit entries, removes selected item, preserves other entries"
            }
            Component::Select { options, .. } => {
                for value in options {
                    app.dispatch(&format!("selection-{i}"), json!(value))?;
                    expected[format!("selection{i}")] = json!(value);
                    compare(&app, &expected, line)?;
                }
                let mut invalid = "__invalid_alpha_selection__".to_string();
                while options.contains(&invalid) {
                    invalid.push('_');
                }
                if app
                    .dispatch(&format!("selection-{i}"), json!(invalid))
                    .is_ok()
                {
                    return Err(bad(line, "Dropdown accepted an undeclared value"));
                }
                compare(&app, &expected, line)?;
                "Dropdown selects only declared values"
            }
            Component::Echo { .. } => {
                for value in ["Example 1", "<b>literal</b>", ""] {
                    app.dispatch(&format!("echo-{i}"), json!(value))?;
                    expected[format!("echo{i}")] = json!(value);
                    compare(&app, &expected, line)?;
                }
                "Immediate text display mirrors exact typed input"
            }
            Component::Form { fields, email, .. } => {
                app.dispatch(&form_key(i), Value::Null)?;
                expected[form_message(i)] = json!("Please complete all fields");
                expected[form_submitted(i)] = json!(false);
                compare(&app, &expected, line)?;
                for n in 0..fields.len() {
                    let sample = if *email == Some(n) {
                        "person+tag@example.org".into()
                    } else {
                        format!("Example {n}")
                    };
                    app.dispatch(&form_input_key(i, n), json!(sample))?;
                    expected[form_field(i, n)] = json!(sample);
                    expected[form_message(i)] = json!("Complete the form");
                    expected[form_submitted(i)] = json!(false);
                    compare(&app, &expected, line)?;
                }
                if let Some(n) = email {
                    for invalid in ["name", "person@", "@example.org", "a@b", "a..b@example.org"] {
                        app.dispatch(&form_input_key(i, *n), json!(invalid))?;
                        expected[form_field(i, *n)] = json!(invalid);
                        expected[form_message(i)] = json!("Complete the form");
                        compare(&app, &expected, line)?;
                        app.dispatch(&form_key(i), Value::Null)?;
                        expected[form_message(i)] = json!("Enter a valid email format");
                        compare(&app, &expected, line)?;
                    }
                    let valid = "person+tag@example.org";
                    app.dispatch(&form_input_key(i, *n), json!(valid))?;
                    expected[form_field(i, *n)] = json!(valid);
                    expected[form_message(i)] = json!("Complete the form");
                    compare(&app, &expected, line)?;
                }
                app.dispatch(&form_key(i), Value::Null)?;
                expected[form_message(i)] = json!("Submitted locally");
                expected[form_submitted(i)] = json!(true);
                compare(&app, &expected, line)?;
                "Multi-field form validates missing values and commits locally"
            }
        };
        evidence.push(json!({"requirement":requirement,"expected":"matching isolated transition","observed":"matching isolated transition","status":"verified"}));
    }
    Ok(evidence)
}
