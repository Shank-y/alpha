//! Explicit context-bound page refinement. This layer never reads behavioral
//! history, guesses an object from a pronoun, or expands host permissions.
use super::intent::{self, Element, LocatedElement, Plan, Target};
use crate::Diagnostic;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub instruction: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    Ready {
        prompt: String,
    },
    Clarify {
        question: String,
        choices: Vec<Choice>,
    },
}
fn bad(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, message)
}
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
/// Serialize the resolved typed page rather than appending conflicting
/// instructions to the old prose. Text is always quoted and escaped.
fn canonical(plan: &Plan) -> String {
    let mut lines = plan
        .glossary
        .iter()
        .map(|(alias, target)| format!("alias {} means {target}", quoted(alias)))
        .collect::<Vec<_>>();
    lines.push("create page".into());
    for item in &plan.elements {
        lines.push(match &item.element {
            Element::Heading { level: 1, text } => format!("heading {}", quoted(text)),
            Element::Heading { text, .. } => format!("subheading {}", quoted(text)),
            Element::Paragraph(text) => format!("paragraph {}", quoted(text)),
            Element::Spacer(px) => format!("space {px} px"),
            Element::Interactive(widget) => widget.canonical(),
            Element::Block(block) => block.canonical(),
            Element::Component(component) => component.canonical(),
        });
    }
    let style = &plan.style;
    for (key, value) in [
        ("background", &style.background),
        ("text color", &style.color),
        ("align", &style.align),
        ("theme", &style.theme),
    ] {
        if let Some(value) = value {
            lines.push(format!("{key} {value}"));
        }
    }
    for (name, value) in &style.properties {
        if let Some(text) = super::properties::by_name(name).and_then(|p| p.canonical(value)) {
            lines.push(format!("{name} {text}"));
        }
    }
    lines.join("\n")
}
fn same_kind(old: &Element, new: &Element) -> bool {
    match (old, new) {
        (Element::Heading { level: a, .. }, Element::Heading { level: b, .. }) => a == b,
        (Element::Paragraph(_), Element::Paragraph(_))
        | (Element::Spacer(_), Element::Spacer(_)) => true,
        _ => false,
    }
}
fn kind_label(element: &Element) -> &'static str {
    match element {
        Element::Heading { level: 1, .. } => "heading",
        Element::Heading { .. } => "subheading",
        Element::Paragraph(_) => "paragraph",
        Element::Spacer(_) => "spacer",
        Element::Interactive(_) => "interactive component",
        Element::Block(_) => "content block",
        Element::Component(_) => "composite component",
    }
}
/// Refine exactly one existing page. The page source is supplied explicitly
/// by Studio; no persistent cross-session memory or automatic preference
/// inference is involved. Unsupported instructions never partially apply.
pub fn resolve(previous: &str, instruction: &str) -> Result<Resolution, Diagnostic> {
    let mut prior = intent::plan(previous)?;
    if !matches!(prior.target, Target::Page) {
        return Err(bad(
            "Refinement currently supports custom pages, not standalone modules.",
        ));
    }
    super::interactive::pin_targets(&mut prior)?;
    let clauses = super::lex(instruction)?;
    if clauses.iter().any(super::terminology::declaration) {
        return Err(bad(
            "Add or edit project terminology in the main instructions editor.",
        ));
    }
    // A color without an object is genuinely ambiguous. Offer the two
    // typed, supported alternatives only if the supplied color is valid.
    if clauses.len() == 1 {
        let ts = intent::natural_prefix(intent::skip_prefix(&clauses[0].tokens));
        let keys = ts.iter().map(super::Token::key).collect::<Vec<_>>();
        let mut i = 0;
        if keys
            .get(i)
            .is_some_and(|x| ["make", "turn", "change", "set"].contains(&x.as_str()))
            && keys.get(i + 1).is_some_and(|x| x == "it")
        {
            i += 2;
            if keys.get(i).is_some_and(|x| x == "to") {
                i += 1;
            }
            if i < ts.len() && ts[i..].iter().all(|t| !t.quoted) {
                let color = ts[i..]
                    .iter()
                    .map(|t| t.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                if let Ok(candidate) = intent::plan(&format!("background {color}")) {
                    if let Some(value) = candidate.style.background {
                        return Ok(Resolution::Clarify {
                            question: "Which part should change color?".into(),
                            choices: vec![
                                Choice {
                                    label: "Page background".into(),
                                    instruction: format!("background {value}"),
                                },
                                Choice {
                                    label: "Page text".into(),
                                    instruction: format!("text color {value}"),
                                },
                            ],
                        });
                    }
                }
            }
        }
    }

    // Use the same bounded intent planner for known explicit properties.
    // Allow conventional edit verbs for content, preserving quoted literals.
    let trimmed = instruction.trim();
    let normalized = if clauses.len() == 1 {
        let ts = intent::natural_prefix(intent::skip_prefix(&clauses[0].tokens));
        let keys = ts.iter().map(super::Token::key).collect::<Vec<_>>();
        let mut i = 0;
        if keys.get(i).is_some_and(|x| {
            ["change", "replace", "update", "edit", "rename"].contains(&x.as_str())
        }) {
            i += 1;
            if keys.get(i).is_some_and(|x| x == "the") {
                i += 1;
            }
            if keys.get(i).is_some_and(|x| {
                [
                    "heading",
                    "title",
                    "subheading",
                    "paragraph",
                    "text",
                    "space",
                    "gap",
                    "spacing",
                ]
                .contains(&x.as_str())
            }) {
                Some(
                    ts[i..]
                        .iter()
                        .map(|t| {
                            if t.quoted {
                                quoted(&t.text)
                            } else {
                                t.text.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };
    // Reject explicit creation or module requests in refinement mode. A page
    // is edited only through recognized operations, never silently replaced.
    if clauses.iter().any(|c| {
        let ts = intent::natural_prefix(intent::skip_prefix(&c.tokens));
        let verb = ts.first().filter(|t| !t.quoted).map(super::Token::key);
        if verb.as_deref().is_some_and(|x| {
            [
                "create",
                "build",
                "compose",
                "combine",
                "configure",
                "module",
                "modules",
            ]
            .contains(&x)
        }) {
            return true;
        }
        // "make the background" is a style edit; "make a page" is not.
        let mut rest = ts.iter().skip(1);
        let mut target = rest.next().filter(|t| !t.quoted).map(super::Token::key);
        if target
            .as_deref()
            .is_some_and(|x| ["a", "an", "the", "new"].contains(&x))
        {
            target = rest.next().filter(|t| !t.quoted).map(super::Token::key);
        }
        verb.as_deref() == Some("make")
            && target.as_deref().is_some_and(|x| {
                ["page", "website", "site", "webpage", "web", "landing"].contains(&x)
            })
    }) {
        return Err(bad(
            "Build a new application in the main instructions editor.",
        ));
    }
    let edit =
        intent::plan_with_glossary(normalized.as_deref().unwrap_or(trimmed), &prior.glossary)?;
    if !matches!(edit.target, Target::Page) || !edit.config.is_empty() {
        return Err(bad(
            "Refinement cannot replace this page with another application.",
        ));
    }

    // Do not guess whether mixed content/style requests should append or
    // replace repeated content. All styles can be edited in one request;
    // a content revision is atomic and explicit.
    if edit.elements.len() > 1
        || (!edit.elements.is_empty() && edit.style != super::intent::Style::default())
    {
        return Err(bad(
            "Refine one content element at a time, or edit the full page instructions.",
        ));
    }
    // A plain explicit style replaces its old value. Every other value
    // remains untouched. Conflicting edits within a request were rejected
    // by the intent planner.
    macro_rules! style {
        ($field:ident) => {
            if edit.style.$field.is_some() {
                prior.style.$field = edit.style.$field;
            }
        };
    }
    style!(background);
    style!(color);
    style!(align);
    style!(theme);
    prior.style.properties.extend(edit.style.properties);
    let append = clauses.len() == 1
        && intent::natural_prefix(intent::skip_prefix(&clauses[0].tokens))
            .first()
            .is_some_and(|t| !t.quoted && t.key() == "add");
    for LocatedElement { element, .. } in edit.elements {
        if let Element::Interactive(widget) = &element {
            let choices = super::interactive::target_choices(&prior, widget);
            if append && !choices.is_empty() {
                return Ok(Resolution::Clarify {
                    question: "Which existing component should this act on?".into(),
                    choices: choices
                        .into_iter()
                        .map(|(label, w)| Choice {
                            label,
                            instruction: format!("add {}", w.canonical()),
                        })
                        .collect(),
                });
            }
        }
        if matches!(
            element,
            Element::Interactive(_) | Element::Block(_) | Element::Component(_)
        ) && !append
        {
            return Err(bad("Say add to append an interactive component, or edit its exact instruction in the main editor."));
        }
        let matches = prior
            .elements
            .iter()
            .enumerate()
            .filter_map(|(i, e)| same_kind(&e.element, &element).then_some(i))
            .collect::<Vec<_>>();
        if append || matches.is_empty() {
            prior.elements.push(LocatedElement { line: 1, element });
        } else if matches.len() == 1 {
            prior.elements[matches[0]].element = element;
        } else {
            return Err(bad(format!("Multiple {} elements exist. Edit the exact one in the main page instructions, or say 'add' to append another.",kind_label(&element))));
        }
    }
    super::interactive::pin_targets(&mut prior)?;
    let prompt = canonical(&prior);
    // A round-trip proves literal serialization and resulting constraints.
    let rebuilt = intent::plan(&prompt)?;
    if rebuilt.glossary != prior.glossary
        || rebuilt.style != prior.style
        || rebuilt
            .elements
            .iter()
            .map(|x| &x.element)
            .ne(prior.elements.iter().map(|x| &x.element))
    {
        return Err(bad(
            "Refined page could not be represented without changing its intent.",
        ));
    }
    Ok(Resolution::Ready { prompt })
}
