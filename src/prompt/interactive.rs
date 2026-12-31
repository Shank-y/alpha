//! Bounded interactive components and event contracts. No script, arbitrary
//! action name, host operation, or external permission is inferred.
use super::{
    emit,
    intent::{Element, Plan},
    Token,
};
use crate::Diagnostic;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    CounterDelta { target: Option<String>, delta: i64 },
    ResetCounter { target: Option<String> },
    ClearInput { target: Option<String> },
    SubmitInput { target: Option<String> },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Widget {
    Counter {
        name: String,
        initial: i64,
        separate_value: bool,
    },
    TextInput {
        name: String,
    },
    Checkbox {
        name: String,
        initial: bool,
    },
    DisplayInput {
        target: Option<String>,
    },
    DisplaySubmitted {
        target: Option<String>,
    },
    Button {
        label: String,
        action: Action,
    },
}
fn bad(line: usize, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(line, msg)
}
fn named(ts: &[Token]) -> String {
    ts.iter()
        .map(|t| t.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}
fn key(ts: &[Token], i: usize) -> String {
    ts.get(i)
        .filter(|t| !t.quoted)
        .map(Token::key)
        .unwrap_or_default()
}
fn strip_article(mut ts: &[Token]) -> &[Token] {
    while ts.len() > 1
        && ["the", "a", "an", "called", "named", "labelled", "labeled"]
            .contains(&key(ts, 0).as_str())
    {
        ts = &ts[1..];
    }
    ts
}
fn label(ts: &[Token], line: usize, default: Option<&str>) -> Result<String, Diagnostic> {
    let ts = strip_article(ts);
    if ts.iter().any(|t| {
        !t.quoted
            && [
                "that",
                "which",
                "automatically",
                "when",
                "if",
                "tracks",
                "counts",
                "fetches",
                "submits",
            ]
            .contains(&t.key().as_str())
    }) {
        return Err(bad(
            line,
            "Quote the literal component name; describe its supported behavior separately",
        ));
    }
    let name = if ts.is_empty() {
        default.unwrap_or("").to_owned()
    } else {
        named(ts)
    };
    if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
        Err(bad(
            line,
            "Provide a short, nonempty component name or label",
        ))
    } else {
        Ok(name)
    }
}
fn target(ts: &[Token], kind: &str, line: usize) -> Result<Option<String>, Diagnostic> {
    let mut ts = strip_article(ts);
    if key(ts, 0) == kind {
        ts = strip_article(&ts[1..]);
    }
    if ts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(label(ts, line, None)?))
    }
}
pub fn starts(ts: &[Token]) -> bool {
    let ts = strip_article(ts);
    match key(ts, 0).as_str() {
        "counter" | "counter-value" | "button" | "input" | "checkbox" => true,
        "text" => key(ts, 1) == "input",
        "display" | "show" => {
            let rest = strip_article(&ts[1..]);
            key(rest, 0) == "input" || (key(rest, 0) == "submitted" && key(rest, 1) == "input")
        }
        _ => false,
    }
}
fn number(ts: &[Token], line: usize, min: i64, max: i64) -> Result<i64, Diagnostic> {
    if ts.len() != 1 || ts[0].quoted {
        return Err(bad(line, "Provide one whole number"));
    }
    let n = match key(ts, 0).as_str() {
        "zero" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        other => other
            .parse::<i64>()
            .map_err(|_| bad(line, "Provide one whole number"))?,
    };
    if !(min..=max).contains(&n) {
        return Err(bad(
            line,
            format!("Whole number must be between {min} and {max}"),
        ));
    }
    Ok(n)
}
pub fn contextual_counter(
    ts: &[Token],
    line: usize,
) -> Result<Option<(Widget, Widget)>, Diagnostic> {
    if key(ts, 0) != "when" {
        return Ok(None);
    }
    let Some(press) = ts
        .iter()
        .position(|t| !t.quoted && ["press", "click", "tap"].contains(&t.key().as_str()))
    else {
        return Ok(None);
    };
    let subject = ts[1..press]
        .iter()
        .map(Token::key)
        .collect::<Vec<_>>()
        .join(" ");
    if !["i", "you", "user", "the user"].contains(&subject.as_str()) {
        return Ok(None);
    }
    let after = strip_article(&ts[press + 1..]);
    if key(after, 0) != "button" {
        return Ok(None);
    }
    let Some(action) = (2..after.len()).find(|i| {
        ["increase", "increment", "decrease", "decrement"].contains(&key(after, *i).as_str())
    }) else {
        return Ok(None);
    };
    let mut button_tokens = after[1..action].to_vec();
    if let Some(last) = button_tokens.last_mut() {
        if !last.quoted {
            last.text = last.text.trim_end_matches(',').to_owned();
        }
    }
    let button = label(&button_tokens, line, None)?;
    let rest = strip_article(&after[action + 1..]);
    if key(rest, 0) != "count" || key(rest, 1) != "of" {
        return Ok(None);
    }
    let target_tokens = &rest[2..];
    let (name, delta) = if let Some(by) = target_tokens
        .iter()
        .position(|t| !t.quoted && t.key() == "by")
    {
        (
            label(&target_tokens[..by], line, None)?,
            number(&target_tokens[by + 1..], line, 1, 1000)?,
        )
    } else {
        (label(target_tokens, line, None)?, 1)
    };
    let mut chars = name.chars();
    let name = chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or(name);
    let delta = if ["decrease", "decrement"].contains(&key(after, action).as_str()) {
        -delta
    } else {
        delta
    };
    Ok(Some((
        Widget::Counter {
            name: name.clone(),
            initial: 0,
            separate_value: false,
        },
        Widget::Button {
            label: button,
            action: Action::CounterDelta {
                target: Some(name),
                delta,
            },
        },
    )))
}
pub fn parse(ts: &[Token], line: usize) -> Result<Option<Widget>, Diagnostic> {
    let ts = strip_article(ts);
    if !starts(ts) {
        return Ok(None);
    }
    let first = key(ts, 0);
    let widget = match first.as_str() {
        "counter" | "counter-value" => {
            let rest = &ts[1..];
            let start = rest.iter().position(|t| {
                !t.quoted
                    && ["starting", "starts", "start", "initial", "="].contains(&t.key().as_str())
            });
            let (name, initial) = if let Some(i) = start {
                let mut value = &rest[i + 1..];
                if ["at", "from", "value", "is", "of"].contains(&key(value, 0).as_str()) {
                    value = &value[1..];
                }
                (
                    label(&rest[..i], line, Some("Counter"))?,
                    number(value, line, -1_000_000, 1_000_000)?,
                )
            } else {
                (label(rest, line, Some("Counter"))?, 0)
            };
            Widget::Counter {
                name,
                initial,
                separate_value: first == "counter-value",
            }
        }
        "checkbox" => {
            let mut rest = strip_article(&ts[1..]);
            let mut initial = false;
            if rest
                .last()
                .is_some_and(|t| !t.quoted && ["checked", "unchecked"].contains(&t.key().as_str()))
            {
                initial = rest.last().unwrap().key() == "checked";
                rest = &rest[..rest.len() - 1];
            }
            if let Some(i) = rest
                .iter()
                .position(|t| !t.quoted && ["that", "which"].contains(&t.key().as_str()))
            {
                let suffix = rest[i + 1..]
                    .iter()
                    .map(Token::key)
                    .collect::<Vec<_>>()
                    .join(" ");
                if ![
                    "toggles a completion indicator",
                    "toggles completion",
                    "toggles an indicator",
                    "shows completion",
                ]
                .contains(&suffix.as_str())
                {
                    return Err(bad(line,"Checkboxes support a local completion indicator; describe another behavior explicitly"));
                }
                rest = &rest[..i];
            }
            Widget::Checkbox {
                name: label(rest, line, Some("Done"))?,
                initial,
            }
        }
        "input" | "text" => {
            let n = if first == "text" { 2 } else { 1 };
            Widget::TextInput {
                name: label(&ts[n..], line, None)?,
            }
        }
        "display" | "show" => {
            let rest = strip_article(&ts[1..]);
            if key(rest, 0) == "submitted" {
                Widget::DisplaySubmitted {
                    target: target(&rest[1..], "input", line)?,
                }
            } else {
                Widget::DisplayInput {
                    target: target(rest, "input", line)?,
                }
            }
        }
        "button" => {
            let verbs = [
                "increment",
                "increments",
                "increase",
                "increases",
                "decrement",
                "decrements",
                "decrease",
                "decreases",
                "subtract",
                "subtracts",
                "add",
                "adds",
                "reset",
                "resets",
                "clear",
                "clears",
                "submit",
                "submits",
            ];
            let i=(2..ts.len()).find(|i|verbs.contains(&key(ts,*i).as_str())).ok_or_else(||bad(line,"Specify what the button should do: increment, decrement or reset a counter, or clear or submit a text input"))?;
            let mut end = i;
            while end > 1
                && ["that", "which", "will", "to", "should"].contains(&key(ts, end - 1).as_str())
            {
                end -= 1;
            }
            let button_label = label(&ts[1..end], line, None)?;
            let verb = key(ts, i);
            let rest = &ts[i + 1..];
            let action = if ["reset", "resets"].contains(&verb.as_str()) {
                Action::ResetCounter {
                    target: target(rest, "counter", line)?,
                }
            } else if ["clear", "clears"].contains(&verb.as_str()) {
                Action::ClearInput {
                    target: target(rest, "input", line)?,
                }
            } else if ["submit", "submits"].contains(&verb.as_str()) {
                Action::SubmitInput {
                    target: target(rest, "input", line)?,
                }
            } else {
                let split = rest.iter().position(|t| !t.quoted && t.key() == "by");
                let directional =
                    if ["add", "adds", "subtract", "subtracts"].contains(&verb.as_str()) {
                        rest.iter().position(|t| {
                            !t.quoted
                                && t.key()
                                    == if ["add", "adds"].contains(&verb.as_str()) {
                                        "to"
                                    } else {
                                        "from"
                                    }
                        })
                    } else {
                        None
                    };
                let (name, amount) = if let Some(j) = directional {
                    (
                        target(&rest[j + 1..], "counter", line)?,
                        number(&rest[..j], line, 1, 1000)?,
                    )
                } else if let Some(j) = split {
                    (
                        target(&rest[..j], "counter", line)?,
                        number(&rest[j + 1..], line, 1, 1000)?,
                    )
                } else {
                    (target(rest, "counter", line)?, 1)
                };
                let sign = if [
                    "decrement",
                    "decrements",
                    "decrease",
                    "decreases",
                    "subtract",
                    "subtracts",
                ]
                .contains(&verb.as_str())
                {
                    -1
                } else {
                    1
                };
                Action::CounterDelta {
                    target: name,
                    delta: sign * amount,
                }
            };
            Widget::Button {
                label: button_label,
                action,
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(widget))
}
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
/// Return typed, bounded alternatives for an implicit ambiguous target.
/// Explicit names are never altered. The caller asks before any mutation.
pub fn target_choices(plan: &Plan, widget: &Widget) -> Vec<(String, Widget)> {
    let numeric = match widget {
        Widget::DisplayInput { target: None }
        | Widget::DisplaySubmitted { target: None }
        | Widget::Button {
            action: Action::ClearInput { target: None } | Action::SubmitInput { target: None },
            ..
        } => false,
        Widget::Button {
            action:
                Action::CounterDelta { target: None, .. } | Action::ResetCounter { target: None },
            ..
        } => true,
        _ => return Vec::new(),
    };
    let mut choices = Vec::new();
    let mut seen = BTreeSet::new();
    for e in &plan.elements {
        let name = match &e.element {
            Element::Interactive(Widget::Counter { name, .. }) if numeric => name,
            Element::Interactive(Widget::TextInput { name }) if !numeric => name,
            _ => continue,
        };
        if !seen.insert(name.to_lowercase()) {
            return Vec::new();
        }
        let mut resolved = widget.clone();
        match &mut resolved {
            Widget::DisplayInput { target }
            | Widget::DisplaySubmitted { target }
            | Widget::Button {
                action:
                    Action::CounterDelta { target, .. }
                    | Action::ResetCounter { target }
                    | Action::ClearInput { target }
                    | Action::SubmitInput { target },
                ..
            } => *target = Some(name.clone()),
            _ => continue,
        }
        choices.push((name.clone(), resolved));
    }
    if choices.len() > 1 {
        // Limit the quick choices; the Studio still allows free text.
        choices.truncate(5);
        choices
    } else {
        Vec::new()
    }
}
impl Widget {
    pub fn canonical(&self) -> String {
        let target = |name: &Option<String>| {
            name.as_ref()
                .map(|n| format!(" {}", quote(n)))
                .unwrap_or_default()
        };
        match self {
            Self::Counter {
                name,
                initial,
                separate_value,
            } => {
                let command = if *separate_value {
                    "counter-value"
                } else {
                    "counter"
                };
                format!("{command} {} starting at {initial}", quote(name))
            }
            Self::TextInput { name } => format!("text input {}", quote(name)),
            Self::Checkbox { name, initial } => format!(
                "checkbox {} {}",
                quote(name),
                if *initial { "checked" } else { "unchecked" }
            ),
            Self::DisplayInput { target: name } => format!("display input{}", target(name)),
            Self::DisplaySubmitted { target: name } => {
                format!("display submitted input{}", target(name))
            }
            Self::Button { label, action } => match action {
                Action::CounterDelta {
                    target: name,
                    delta,
                } => format!(
                    "button {} {} counter{} by {}",
                    quote(label),
                    if *delta >= 0 {
                        "increments"
                    } else {
                        "decrements"
                    },
                    target(name),
                    delta.abs()
                ),
                Action::ResetCounter { target: name } => {
                    format!("button {} resets counter{}", quote(label), target(name))
                }
                Action::ClearInput { target: name } => {
                    format!("button {} clears input{}", quote(label), target(name))
                }
                Action::SubmitInput { target: name } => {
                    format!("button {} submits input{}", quote(label), target(name))
                }
            },
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub index: usize,
    pub name: String,
    pub initial: Value,
}
#[derive(Debug, Default)]
pub struct Links {
    pub fields: Vec<Field>,
    pub targets: BTreeMap<usize, usize>,
}
pub fn field_key(index: usize) -> String {
    format!("field{index}")
}
pub fn submitted_key(index: usize) -> String {
    format!("submitted{index}")
}
pub fn error_key(index: usize) -> String {
    format!("error{index}")
}
pub fn control_key(index: usize) -> String {
    format!("control-{index}")
}
fn action_key(index: usize) -> String {
    format!("action-{index}")
}
impl Links {
    pub fn field(&self, index: usize) -> &Field {
        self.fields
            .iter()
            .find(|f| f.index == index)
            .expect("validated field")
    }
    pub fn resolved(&self, index: usize) -> &Field {
        self.field(self.targets[&index])
    }
    pub fn initial(&self) -> Value {
        let mut state = serde_json::Map::new();
        state.insert("ready".into(), json!(true));
        for field in &self.fields {
            state.insert(field_key(field.index), field.initial.clone());
            if field.initial.is_string() {
                state.insert(submitted_key(field.index), json!(""));
                state.insert(error_key(field.index), json!(""));
            }
        }
        Value::Object(state)
    }
}
pub fn link(plan: &Plan) -> Result<Links, Diagnostic> {
    let mut links = Links::default();
    let mut names = BTreeSet::new();
    let mut count = 0;
    for (i, row) in plan.elements.iter().enumerate() {
        if let Element::Interactive(widget) = &row.element {
            count += 1;
            if count > 24 {
                return Err(bad(row.line, "At most 24 interactive elements per page"));
            }
            let field = match widget {
                Widget::Counter { name, initial, .. } => Some((name, json!(initial))),
                Widget::TextInput { name } => Some((name, json!(""))),
                Widget::Checkbox { name, initial } => Some((name, json!(initial))),
                _ => None,
            };
            if let Some((name, initial)) = field {
                if !names.insert(name.to_lowercase()) {
                    return Err(bad(row.line, "Interactive names must be unique"));
                }
                links.fields.push(Field {
                    index: i,
                    name: name.clone(),
                    initial,
                });
            }
        }
    }
    for (i, row) in plan.elements.iter().enumerate() {
        let Element::Interactive(widget) = &row.element else {
            continue;
        };
        let (target, numeric) = match widget {
            Widget::DisplayInput { target } | Widget::DisplaySubmitted { target } => {
                (target, false)
            }
            Widget::Button {
                action: Action::CounterDelta { target, .. } | Action::ResetCounter { target },
                ..
            } => (target, true),
            Widget::Button {
                action: Action::ClearInput { target } | Action::SubmitInput { target },
                ..
            } => (target, false),
            _ => continue,
        };
        let candidates = links
            .fields
            .iter()
            .filter(|f| {
                (if numeric {
                    f.initial.is_i64()
                } else {
                    f.initial.is_string()
                }) && target
                    .as_ref()
                    .is_none_or(|name| name.to_lowercase() == f.name.to_lowercase())
            })
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            return Err(bad(
                row.line,
                if candidates.is_empty() {
                    "Action target is missing or has the wrong type; name an existing counter or text input"
                } else {
                    "Multiple action targets match; name the exact counter or text input"
                },
            ));
        }
        links.targets.insert(i, candidates[0].index);
    }
    for (i, row) in plan.elements.iter().enumerate() {
        if matches!(
            &row.element,
            Element::Interactive(Widget::DisplaySubmitted { .. })
        ) {
            let field = links.targets[&i];
            let submit_exists = plan.elements.iter().enumerate().any(|(j, e)| {
                matches!(
                    &e.element,
                    Element::Interactive(Widget::Button {
                        action: Action::SubmitInput { .. },
                        ..
                    })
                ) && links.targets.get(&j) == Some(&field)
            });
            if !submit_exists {
                return Err(bad(
                    row.line,
                    "Submitted display requires a submit button for the same text input",
                ));
            }
        }
    }
    Ok(links)
}
/// Pin implicit targets that were already resolved in an accepted page.
/// Adding another component must not change earlier button semantics.
pub fn pin_targets(plan: &mut Plan) -> Result<(), Diagnostic> {
    let links = link(plan)?;
    for (index, target_index) in &links.targets {
        let field = links.field(*target_index);
        let Element::Interactive(widget) = &mut plan.elements[*index].element else {
            continue;
        };
        let target = match widget {
            Widget::DisplayInput { target }
            | Widget::DisplaySubmitted { target }
            | Widget::Button {
                action:
                    Action::CounterDelta { target, .. }
                    | Action::ResetCounter { target }
                    | Action::ClearInput { target }
                    | Action::SubmitInput { target },
                ..
            } => target,
            _ => continue,
        };
        if target.is_none() {
            *target = Some(field.name.clone());
        }
    }
    Ok(())
}
pub fn expression(widget: &Widget, index: usize, links: &Links) -> Result<String, Diagnostic> {
    let text_view = |field: &Field| {
        let prefix = emit::quote(&format!("{}: ", field.name))?;
        Ok(format!(
            "{{\"kind\":\"status\",\"text\":{prefix} plus text(state.{})}}",
            field_key(field.index)
        ))
    };
    match widget {
        Widget::Counter { separate_value: true, .. } => Ok(format!(
            "{{\"kind\":\"status\",\"text\":text(state.{})}}",
            field_key(links.field(index).index)
        )),
        Widget::Counter { .. } => text_view(links.field(index)),
        Widget::DisplayInput { .. } => text_view(links.resolved(index)),
        Widget::DisplaySubmitted{..}=>{
            let field=links.resolved(index);
            let prefix=emit::quote(&format!("Submitted {}: ",field.name))?;
            Ok(format!("{{\"kind\":\"status\",\"text\":{prefix} plus text(state.{})}}",submitted_key(field.index)))
        },
        Widget::Checkbox{name,..}=>Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"checkbox\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.{}}},{{\"kind\":\"status\",\"text\":{} plus CHECK_STATUS(state.{})}}]}}",emit::quote(&control_key(index))?,emit::quote(name)?,emit::quote(&action_key(index))?,field_key(index),emit::quote(&format!("{name}: "))?,field_key(index))),
        Widget::TextInput { name } => Ok(format!(
            "{{\"kind\":\"input\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.{},\"error\":state.{}}}",
            emit::quote(&control_key(index))?,
            emit::quote(name)?,
            emit::quote(&action_key(index))?,
            field_key(index),
            error_key(index)
        )),
        Widget::Button { label, .. } => emit::literal(
            &json!({"kind":"button","key":control_key(index),"label":label,"action":action_key(index)}),
        ),
    }
}
pub fn update_source(plan: &Plan, links: &Links) -> Result<String, Diagnostic> {
    let mut cases = Vec::new();
    for (i, row) in plan.elements.iter().enumerate() {
        let Element::Interactive(widget) = &row.element else {
            continue;
        };
        let assignment = match widget {
            Widget::Checkbox { .. } => format!("Set state.{} to event.value", field_key(i)),
            Widget::TextInput { .. } => format!(
                "Set state.{} to event.value\n            Set state.{} to \"\"",
                field_key(i),
                error_key(i)
            ),
            Widget::Button { action, .. } => {
                let field = links.resolved(i);
                let key = field_key(field.index);
                match action {
                    Action::CounterDelta { delta, .. } => format!(
                        "Set state.{key} to state.{key} {} {}",
                        if *delta >= 0 { "plus" } else { "minus" },
                        delta.abs()
                    ),
                    Action::ResetCounter { .. } => {
                        format!("Set state.{key} to {}", emit::literal(&field.initial)?)
                    }
                    Action::ClearInput { .. } => format!(
                        "Set state.{key} to \"\"\n            Set state.{} to \"\"",
                        error_key(field.index)
                    ),
                    Action::SubmitInput { .. } => {
                        let error = error_key(field.index);
                        let submitted = submitted_key(field.index);
                        let message = emit::quote(&format!("Enter {}", field.name))?;
                        format!("If trim(state.{key}) is \"\"\n                Set state.{error} to {message}\n            Else\n                Set state.{submitted} to state.{key}\n                Set state.{error} to \"\"")
                    }
                }
            }
            _ => continue,
        };
        cases.push(format!(
            "        When {}\n            {assignment}\n",
            emit::quote(&action_key(i))?
        ));
    }
    cases.extend(super::components::action_cases(plan)?);
    if cases.is_empty() {
        Ok("    Return state\n".into())
    } else {
        Ok(format!("    Choose event.action\n{}        Otherwise\n            Fail \"Unknown action\"\n    Return state\n",cases.join("")))
    }
}
