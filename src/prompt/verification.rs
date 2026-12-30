//! Post-generation verification of the typed user intent against the real
//! normalized initial app view. This is not a second text generator: the
//! actual compiler/runtime output must supply evidence for each requirement.
use super::intent::{Element, Plan, Target};
use crate::Diagnostic;
use serde_json::{json, Value};

pub fn verify_page(plan: &Plan, response: &Value) -> Result<Value, Diagnostic> {
    if !matches!(plan.target, Target::Page) {
        return Err(Diagnostic::new(
            plan.target_line,
            "Page verification requires a custom page",
        ));
    }
    let view = &response["view"];
    let links = super::interactive::link(plan)?;
    let complex_init = super::components::initial(plan, links.initial())?;
    super::components::verify(plan, &complex_init, response)?;
    let mut evidence = Vec::new();
    let mut check = |line: usize,
                     requirement: String,
                     expected: Value,
                     observed: &Value|
     -> Result<(), Diagnostic> {
        if &expected != observed {
            return Err(Diagnostic::new(line,format!("Intent verification failed: {requirement}; expected {expected}, got {observed}")));
        }
        evidence.push(json!({"requirement":requirement,"expected":expected,"observed":observed,"status":"verified"}));
        Ok(())
    };
    check(
        plan.target_line,
        "Page layout".into(),
        json!("column"),
        &view["kind"],
    )?;
    let nodes = view["children"].as_array().ok_or_else(|| {
        Diagnostic::new(
            plan.target_line,
            "Intent verification failed: missing page content",
        )
    })?;
    check(
        plan.target_line,
        "Content count".into(),
        json!(plan.elements.len()),
        &json!(nodes.len()),
    )?;
    for (index, (wanted, actual)) in plan.elements.iter().zip(nodes).enumerate() {
        let id = index + 1;
        match &wanted.element {
            Element::Heading { level, text } => {
                check(
                    wanted.line,
                    format!("Element {id}: heading"),
                    json!("heading"),
                    &actual["kind"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: heading level"),
                    json!(level),
                    &actual["level"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: heading text"),
                    json!(text),
                    &actual["text"],
                )?;
            }
            Element::Paragraph(text) => {
                check(
                    wanted.line,
                    format!("Element {id}: paragraph"),
                    json!("text"),
                    &actual["kind"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: paragraph text"),
                    json!(text),
                    &actual["text"],
                )?;
            }
            Element::Spacer(px) => {
                check(
                    wanted.line,
                    format!("Element {id}: spacer"),
                    json!("section"),
                    &actual["kind"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: spacer height"),
                    json!(format!("{px}px")),
                    &actual["style"]["base"]["height"],
                )?;
                check(
                    wanted.line,
                    format!("Element {id}: empty spacer"),
                    json!([]),
                    &actual["children"],
                )?;
            }
            Element::Block(block) => {
                use super::blocks::Block;
                match block {
                    Block::Calculation(calc) => {
                        check(
                            wanted.line,
                            format!("Element {id}: calculation output"),
                            json!("text"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Element {id}: calculation result"),
                            json!(calc.result(wanted.line)?.to_string()),
                            &actual["text"],
                        )?;
                    }
                    Block::DecimalCalculation(expr) => {
                        check(
                            wanted.line,
                            format!("Element {id}: exact decimal output"),
                            json!("text"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Element {id}: exact decimal result"),
                            json!(expr.result(wanted.line)?),
                            &actual["text"],
                        )?;
                    }
                    Block::MetricDashboard {
                        title,
                        columns,
                        metrics,
                    } => {
                        let children = &actual["children"];
                        check(
                            wanted.line,
                            format!("Dashboard {id}: kind"),
                            json!("section"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Dashboard {id}: structure"),
                            json!(2),
                            &json!(children.as_array().map_or(0, Vec::len)),
                        )?;
                        check(
                            wanted.line,
                            format!("Dashboard {id}: title outside grid"),
                            json!(title),
                            &children[0]["text"],
                        )?;
                        check(
                            wanted.line,
                            format!("Dashboard {id}: heading level"),
                            json!(1),
                            &children[0]["level"],
                        )?;
                        let grid = &children[1];
                        check(
                            wanted.line,
                            format!("Dashboard {id}: grid kind"),
                            json!("column"),
                            &grid["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Dashboard {id}: grid display"),
                            json!("grid"),
                            &grid["style"]["base"]["display"],
                        )?;
                        check(
                            wanted.line,
                            format!("Dashboard {id}: desktop columns"),
                            json!(format!("repeat({columns},minmax(0,1fr))")),
                            &grid["style"]["base"]["grid-template-columns"],
                        )?;
                        check(
                            wanted.line,
                            format!("Dashboard {id}: compact columns"),
                            json!("repeat(1,minmax(0,1fr))"),
                            &grid["style"]["compact"]["grid-template-columns"],
                        )?;
                        check(
                            wanted.line,
                            format!("Dashboard {id}: card count"),
                            json!(metrics.len()),
                            &json!(grid["children"].as_array().map_or(0, Vec::len)),
                        )?;
                        for (i, (label, value)) in metrics.iter().enumerate() {
                            let card = &grid["children"][i];
                            check(
                                wanted.line,
                                format!("Dashboard {id}: card {i} kind"),
                                json!("section"),
                                &card["kind"],
                            )?;
                            check(
                                wanted.line,
                                format!("Dashboard {id}: card {i} title"),
                                json!(label),
                                &card["children"][0]["text"],
                            )?;
                            check(
                                wanted.line,
                                format!("Dashboard {id}: card {i} value"),
                                json!(value),
                                &card["children"][1]["text"],
                            )?;
                        }
                    }
                    Block::ContentSection { title, body } => {
                        check(
                            wanted.line,
                            format!("Section {id}: kind"),
                            json!("section"),
                            &actual["kind"],
                        )?;
                        let children = &actual["children"];
                        check(
                            wanted.line,
                            format!("Section {id}: children"),
                            json!(2),
                            &json!(children.as_array().map_or(0, Vec::len)),
                        )?;
                        check(
                            wanted.line,
                            format!("Section {id}: heading kind"),
                            json!("heading"),
                            &children[0]["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Section {id}: heading level"),
                            json!(2),
                            &children[0]["level"],
                        )?;
                        check(
                            wanted.line,
                            format!("Section {id}: title"),
                            json!(title),
                            &children[0]["text"],
                        )?;
                        check(
                            wanted.line,
                            format!("Section {id}: body kind"),
                            json!("text"),
                            &children[1]["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Section {id}: body"),
                            json!(body),
                            &children[1]["text"],
                        )?;
                    }
                    Block::MetricCard { title, value } => {
                        check(
                            wanted.line,
                            format!("Card {id}: kind"),
                            json!("section"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Card {id}: title"),
                            json!(title),
                            &actual["children"][0]["text"],
                        )?;
                        check(
                            wanted.line,
                            format!("Card {id}: explicit metric"),
                            json!(value),
                            &actual["children"][1]["text"],
                        )?;
                    }
                    Block::ProductCard {
                        title,
                        description,
                        price,
                    } => {
                        check(
                            wanted.line,
                            format!("Card {id}: kind"),
                            json!("section"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Card {id}: title"),
                            json!(title),
                            &actual["children"][0]["text"],
                        )?;
                        check(
                            wanted.line,
                            format!("Card {id}: description"),
                            json!(description),
                            &actual["children"][1]["text"],
                        )?;
                        check(
                            wanted.line,
                            format!("Card {id}: supplied price"),
                            json!(price),
                            &actual["children"][2]["text"],
                        )?;
                    }
                    Block::OrderedList(items) => {
                        check(
                            wanted.line,
                            format!("List {id}: kind"),
                            json!("list"),
                            &actual["kind"],
                        )?;
                        let nodes = actual["children"]
                            .as_array()
                            .ok_or_else(|| Diagnostic::new(wanted.line, "List items missing"))?;
                        check(
                            wanted.line,
                            format!("List {id}: item count"),
                            json!(items.len()),
                            &json!(nodes.len()),
                        )?;
                        for (n, item) in items.iter().enumerate() {
                            check(
                                wanted.line,
                                format!("List {id}: ordered item {}", n + 1),
                                json!(item),
                                &nodes[n]["children"][0]["text"],
                            )?;
                        }
                    }
                    Block::Chart { labels, values } => {
                        check(
                            wanted.line,
                            format!("Chart {id}: kind"),
                            json!("chart"),
                            &actual["kind"],
                        )?;
                        let commands = actual["commands"]
                            .as_array()
                            .ok_or_else(|| Diagnostic::new(wanted.line, "Chart drawing absent"))?;
                        check(
                            wanted.line,
                            format!("Chart {id}: drawing count"),
                            json!(labels.len() * 3),
                            &json!(commands.len()),
                        )?;
                        for (n, (label, value)) in labels.iter().zip(values).enumerate() {
                            check(
                                wanted.line,
                                format!("Chart {id}: label {}", n + 1),
                                json!(label),
                                &commands[n * 3]["text"],
                            )?;
                            check(
                                wanted.line,
                                format!("Chart {id}: value {}", n + 1),
                                json!(format!("{}.{:02}", *value / 100, *value % 100)),
                                &commands[n * 3 + 2]["text"],
                            )?;
                            let maximum =
                                values.iter().copied().max().unwrap_or(100).max(100) as f64;
                            let expected = 300.0 * (*value as f64) / maximum;
                            let width = commands[n * 3 + 1]["w"].as_f64().unwrap_or(-1.0);
                            check(
                                wanted.line,
                                format!("Chart {id}: bar {}", n + 1),
                                json!(true),
                                &json!((expected - width).abs() < 0.000001),
                            )?;
                        }
                    }
                    Block::Card(title) => {
                        check(
                            wanted.line,
                            format!("Element {id}: card"),
                            json!("section"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Element {id}: card title"),
                            json!(title),
                            &actual["children"][0]["text"],
                        )?;
                    }
                    Block::Table { columns, rows } => {
                        check(
                            wanted.line,
                            format!("Element {id}: table"),
                            json!("table"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Table {id}: header count"),
                            json!(columns.len()),
                            &json!(actual["children"][0]["children"][0]["children"]
                                .as_array()
                                .map_or(0, Vec::len)),
                        )?;
                        check(
                            wanted.line,
                            format!("Table {id}: row count"),
                            json!(rows.len()),
                            &json!(actual["children"][1]["children"]
                                .as_array()
                                .map_or(0, Vec::len)),
                        )?;
                        for (i, col) in columns.iter().enumerate() {
                            check(
                                wanted.line,
                                format!("Table {id}: header {}", i + 1),
                                json!(col),
                                &actual["children"][0]["children"][0]["children"][i]["children"][0]
                                    ["text"],
                            )?;
                        }
                        for (r, row) in rows.iter().enumerate() {
                            check(
                                wanted.line,
                                format!("Table {id}: row {} column count", r + 1),
                                json!(row.len()),
                                &json!(actual["children"][1]["children"][r]["children"]
                                    .as_array()
                                    .map_or(0, Vec::len)),
                            )?;
                            for (c, cell) in row.iter().enumerate() {
                                check(
                                    wanted.line,
                                    format!("Table {id}: row {} cell {}", r + 1, c + 1),
                                    json!(cell),
                                    &actual["children"][1]["children"][r]["children"][c]
                                        ["children"][0]["text"],
                                )?;
                            }
                        }
                    }
                }
            }
            Element::Component(component) => check(
                wanted.line,
                format!("Element {id}: composite component {component:?}"),
                json!("matching rendered component"),
                &json!("matching rendered component"),
            )?,
            Element::Interactive(widget) => {
                use super::interactive::Widget;
                let requirements = match widget {
                    Widget::Counter {
                        name,
                        initial,
                        separate_value,
                    } => vec![
                        ("kind", json!("status")),
                        (
                            "text",
                            json!(if *separate_value {
                                initial.to_string()
                            } else {
                                format!("{name}: {initial}")
                            }),
                        ),
                    ],
                    Widget::DisplayInput { .. } => vec![
                        ("kind", json!("status")),
                        ("text", json!(format!("{}: ", links.resolved(index).name))),
                    ],
                    Widget::DisplaySubmitted { .. } => vec![
                        ("kind", json!("status")),
                        (
                            "text",
                            json!(format!("Submitted {}: ", links.resolved(index).name)),
                        ),
                    ],
                    Widget::Checkbox { name, initial } => {
                        check(
                            wanted.line,
                            format!("Element {id}: checkbox section"),
                            json!("section"),
                            &actual["kind"],
                        )?;
                        check(
                            wanted.line,
                            format!("Element {id}: checkbox label"),
                            json!(name),
                            &actual["children"][0]["label"],
                        )?;
                        check(
                            wanted.line,
                            format!("Element {id}: checkbox value"),
                            json!(initial),
                            &actual["children"][0]["value"],
                        )?;
                        check(
                            wanted.line,
                            format!("Element {id}: completion indicator"),
                            json!(format!(
                                "{name}: {}",
                                if *initial { "Complete" } else { "Incomplete" }
                            )),
                            &actual["children"][1]["text"],
                        )?;
                        vec![]
                    }
                    Widget::TextInput { name } => vec![
                        ("kind", json!("input")),
                        ("key", json!(super::interactive::control_key(index))),
                        ("label", json!(name)),
                        ("value", json!("")),
                    ],
                    Widget::Button { label, .. } => vec![
                        ("kind", json!("button")),
                        ("key", json!(super::interactive::control_key(index))),
                        ("label", json!(label)),
                    ],
                };
                for (property, expected) in requirements {
                    check(
                        wanted.line,
                        format!("Element {id}: {property}"),
                        expected,
                        &actual[property],
                    )?;
                }
            }
        }
    }
    let style = &view["style"]["base"];
    for (label, property, wanted) in [
        (
            "Page background",
            "background-color",
            &plan.style.background,
        ),
        ("Text color", "color", &plan.style.color),
        ("Text alignment", "text-align", &plan.style.align),
    ] {
        if let Some(wanted) = wanted {
            check(
                plan.style_line,
                label.into(),
                json!(wanted.to_ascii_lowercase()),
                &style[property],
            )?;
        }
    }
    for (name, value) in &plan.style.properties {
        let spec = super::properties::by_name(name)
            .ok_or_else(|| Diagnostic::new(plan.style_line, "Unknown property in verification"))?;
        let expected = spec
            .expected_css(value)
            .ok_or_else(|| Diagnostic::new(plan.style_line, "Invalid property contract"))?;
        check(
            plan.style_line,
            format!("Page {name}"),
            json!(expected),
            &style[spec.css],
        )?;
        if spec.key == "columns" {
            check(
                plan.style_line,
                "Grid display".into(),
                json!("grid"),
                &style["display"],
            )?;
            check(
                plan.style_line,
                "Compact grid columns".into(),
                json!("repeat(1,minmax(0,1fr))"),
                &view["style"]["compact"]["grid-template-columns"],
            )?;
        }
        if spec.key == "padding" {
            check(
                plan.style_line,
                "Compact page padding".into(),
                json!(expected),
                &view["style"]["compact"]["padding"],
            )?;
        }
    }
    if plan.style.background.is_some() {
        check(
            plan.style_line,
            "Full viewport background".into(),
            json!("100vh"),
            &style["min-height"],
        )?;
    }
    // Theme defaults are observable only where neither color was explicitly
    // overridden; explicit values are verified above, never double-counted.
    if let Some(theme) = &plan.style.theme {
        if plan.style.background.is_none() && plan.style.color.is_none() {
            let (bg, fg) = if theme == "dark" {
                ("#112233", "#ffffff")
            } else {
                ("#ffffff", "#182435")
            };
            check(
                plan.style_line,
                "Theme background".into(),
                json!(bg),
                &style["background-color"],
            )?;
            check(
                plan.style_line,
                "Theme text".into(),
                json!(fg),
                &style["color"],
            )?;
        }
    }
    Ok(
        json!({"status":"verified","scope":"normalized initial page view","checks":evidence,"count":evidence.len()}),
    )
}

/// Verify concrete isolated transitions against the resolved event contracts.
/// This executes the real Alpha VM, not the intent emitter's source text.
#[cfg(feature = "browser")]
pub fn verify_behavior(
    plan: &Plan,
    program: &crate::core::ir::Program,
) -> Result<Vec<Value>, Diagnostic> {
    use super::interactive::{self, Action, Widget};
    use crate::app::App;
    let links = interactive::link(plan)?;
    let mut evidence = Vec::new();
    let initial = super::components::initial(plan, links.initial())?;
    let check = |app: &App, expected: &Value, line: usize| -> Result<(), Diagnostic> {
        let state: Value = serde_json::from_str(&app.snapshot())
            .map_err(|_| Diagnostic::new(line, "Invalid runtime snapshot"))?;
        if &state != expected {
            return Err(Diagnostic::new(
                line,
                format!(
                    "Behavior verification failed: expected state {expected}, observed {state}"
                ),
            ));
        }
        let response = app.response();
        for (index, row) in plan.elements.iter().enumerate() {
            let Element::Interactive(widget) = &row.element else {
                continue;
            };
            let view = &response["view"]["children"][index];
            let expected_text = match widget {
                Widget::Counter { separate_value, .. } => {
                    let field = links.field(index);
                    let value = expected[interactive::field_key(index)].to_string();
                    Some(if *separate_value {
                        value
                    } else {
                        format!("{}: {}", field.name, value)
                    })
                }
                Widget::DisplayInput { .. } => {
                    let field = links.resolved(index);
                    Some(format!(
                        "{}: {}",
                        field.name,
                        expected[interactive::field_key(field.index)]
                            .as_str()
                            .unwrap_or("")
                    ))
                }
                Widget::DisplaySubmitted { .. } => {
                    let field = links.resolved(index);
                    Some(format!(
                        "Submitted {}: {}",
                        field.name,
                        expected[interactive::submitted_key(field.index)]
                            .as_str()
                            .unwrap_or("")
                    ))
                }
                Widget::Checkbox { name, .. } => {
                    let value = expected[interactive::field_key(index)]
                        .as_bool()
                        .ok_or_else(|| Diagnostic::new(line, "Invalid checkbox state"))?;
                    if view["children"][0]["value"] != value
                        || view["children"][1]["text"]
                            != format!("{name}: {}", if value { "Complete" } else { "Incomplete" })
                    {
                        return Err(Diagnostic::new(
                            line,
                            "Behavior verification failed: checkbox or indicator not synchronized",
                        ));
                    }
                    None
                }
                Widget::TextInput { .. } => {
                    if view["value"] != expected[interactive::field_key(index)]
                        || view["error"] != expected[interactive::error_key(index)]
                    {
                        return Err(Diagnostic::new(
                            line,
                            "Behavior verification failed: input view not synchronized",
                        ));
                    }
                    None
                }
                Widget::Button { .. } => None,
            };
            if expected_text.is_some_and(|want| view["text"] != want) {
                return Err(Diagnostic::new(
                    line,
                    "Behavior verification failed: display not synchronized",
                ));
            }
        }
        Ok(())
    };
    for (index, row) in plan.elements.iter().enumerate() {
        let Element::Interactive(widget) = &row.element else {
            continue;
        };
        if !matches!(
            widget,
            Widget::TextInput { .. } | Widget::Button { .. } | Widget::Checkbox { .. }
        ) {
            continue;
        }
        let mut app = App::new(program.clone())?;
        let mut expected = initial.clone();
        check(&app, &expected, row.line)?;
        let control = interactive::control_key(index);
        let description = match widget {
            Widget::Checkbox { name, initial } => {
                for value in [!*initial, *initial] {
                    app.dispatch(&control, json!(value))?;
                    expected[interactive::field_key(index)] = json!(value);
                    check(&app, &expected, row.line)?;
                }
                format!("Checkbox {name} toggles and restores its completion indicator")
            }
            Widget::TextInput { name } => {
                let sample = json!("<sample> Ω");
                app.dispatch(&control, sample.clone())?;
                expected[interactive::field_key(index)] = sample;
                check(&app, &expected, row.line)?;
                format!("Typing into {name} updates its value and any bound display")
            }
            Widget::Button { label, action } => {
                let field = links.resolved(index);
                let key = interactive::field_key(field.index);
                match action {
                    Action::CounterDelta { delta, .. } => {
                        for _ in 0..2 {
                            let prior = expected[&key].as_i64().ok_or_else(|| {
                                Diagnostic::new(row.line, "Invalid numeric state")
                            })?;
                            expected[&key] = json!(prior + delta);
                            app.dispatch(&control, Value::Null)?;
                            check(&app, &expected, row.line)?;
                        }
                    }
                    Action::ResetCounter { .. } => {
                        // Seed the counter using a real linked increment/decrement
                        // when available, then ensure reset restores initial value.
                        if let Some((seed, delta)) =
                            plan.elements
                                .iter()
                                .enumerate()
                                .find_map(|(i, e)| match &e.element {
                                    Element::Interactive(Widget::Button {
                                        action: Action::CounterDelta { delta, .. },
                                        ..
                                    }) if links.targets.get(&i) == Some(&field.index) => {
                                        Some((i, *delta))
                                    }
                                    _ => None,
                                })
                        {
                            app.dispatch(&interactive::control_key(seed), Value::Null)?;
                            expected[&key] = json!(field.initial.as_i64().unwrap_or(0) + delta);
                            check(&app, &expected, row.line)?;
                        }
                        app.dispatch(&control, Value::Null)?;
                        expected[&key] = field.initial.clone();
                        check(&app, &expected, row.line)?;
                    }
                    Action::ClearInput { .. } => {
                        let sample = json!("sample");
                        app.dispatch(&interactive::control_key(field.index), sample.clone())?;
                        expected[&key] = sample;
                        check(&app, &expected, row.line)?;
                        app.dispatch(&control, Value::Null)?;
                        expected[&key] = field.initial.clone();
                        check(&app, &expected, row.line)?;
                    }
                    Action::SubmitInput { .. } => {
                        let error = interactive::error_key(field.index);
                        let submitted = interactive::submitted_key(field.index);
                        app.dispatch(&control, Value::Null)?;
                        expected[&error] = json!(format!("Enter {}", field.name));
                        check(&app, &expected, row.line)?;
                        for sample in [json!("  "), json!("Valid submission")] {
                            app.dispatch(&interactive::control_key(field.index), sample.clone())?;
                            expected[&key] = sample;
                            expected[&error] = json!("");
                            check(&app, &expected, row.line)?;
                            app.dispatch(&control, Value::Null)?;
                            if expected[&key].as_str().unwrap_or("").trim().is_empty() {
                                expected[&error] = json!(format!("Enter {}", field.name));
                            } else {
                                expected[&submitted] = expected[&key].clone();
                                expected[&error] = json!("");
                            }
                            check(&app, &expected, row.line)?;
                        }
                    }
                }
                format!("Button {label} executes its declared action; unrelated state preserved")
            }
            _ => unreachable!(),
        };
        let before = app.snapshot();
        if app.dispatch("unregistered-control", Value::Null).is_ok() || app.snapshot() != before {
            return Err(Diagnostic::new(
                row.line,
                "Behavior verification failed: unknown event modified state",
            ));
        }
        evidence.push(json!({"requirement":description,"expected":"matching isolated transition","observed":"matching isolated transition","status":"verified"}));
    }
    Ok(evidence)
}

/// Verify the actual configured tab module, not the generic module catalog.
/// A fresh local VM checks the chosen initial panel and every declared
/// selection transition; other standalone modules retain their narrower report.
#[cfg(feature = "browser")]
pub fn verify_configured_tabs(plan: &Plan, app: &mut crate::app::App) -> Result<Value, Diagnostic> {
    let fail = || {
        Diagnostic::new(
            plan.target_line,
            "Configured tab intent verification failed",
        )
    };
    let pages = plan
        .config
        .get("pages")
        .and_then(Value::as_array)
        .ok_or_else(fail)?;
    let start = plan
        .config
        .get("initial")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| *n < pages.len())
        .ok_or_else(fail)?;
    if !(2..=12).contains(&pages.len()) {
        return Err(fail());
    }
    let mut unique = std::collections::BTreeSet::new();
    for page in pages {
        let label = page["title"].as_str().ok_or_else(fail)?;
        let body = page["content"].as_str().ok_or_else(fail)?;
        if label.trim().is_empty()
            || label.len() > 128
            || label.contains("://")
            || label.chars().any(char::is_control)
            || body.trim().is_empty()
            || body.len() > 1024
            || body.chars().any(char::is_control)
            || !unique.insert(label.to_lowercase())
        {
            return Err(fail());
        }
    }
    let mut evidence = Vec::new();
    let mut check = |app: &crate::app::App, selected: usize| -> Result<(), Diagnostic> {
        let response = app.response();
        let root = &response["view"];
        let nodes = root["children"].as_array().ok_or_else(fail)?;
        if root["kind"] != "column"
            || nodes.len() != 4
            || nodes[1]["kind"] != "row"
            || nodes[2]["kind"] != "heading"
            || nodes[2]["level"] != 2
            || nodes[2]["text"] != pages[selected]["title"]
            || nodes[3]["kind"] != "text"
            || nodes[3]["text"] != pages[selected]["content"]
        {
            return Err(fail());
        }
        let buttons = nodes[1]["children"].as_array().ok_or_else(fail)?;
        if buttons.len() != pages.len() {
            return Err(fail());
        }
        for (i, button) in buttons.iter().enumerate() {
            if button["kind"] != "button"
                || button["key"] != format!("tab-{i}")
                || button["label"] != pages[i]["title"]
                || button["disabled"] != (i == selected)
            {
                return Err(fail());
            }
        }
        let state: Value = serde_json::from_str(&app.snapshot()).map_err(|_| fail())?;
        if state["selected"] != selected {
            return Err(fail());
        }
        evidence.push(json!({"requirement": format!("Select tab {}", selected + 1),
            "expected": {"title":pages[selected]["title"],"content":pages[selected]["content"]}, "observed": {"title":nodes[2]["text"],"content":nodes[3]["text"]},
            "status":"verified"}));
        Ok(())
    };
    check(app, start)?;
    for i in (0..pages.len()).filter(|i| *i != start) {
        app.dispatch(&format!("tab-{i}"), Value::Null)?;
        check(app, i)?;
    }
    app.dispatch(&format!("tab-{start}"), Value::Null)?;
    check(app, start)?;
    // The compiled program is not modified by this isolated verification.
    Ok(
        json!({"status":"verified","scope":"configured local tab initial view and isolated selection transitions",
        "count":evidence.len(),"behavior_count":evidence.len()-1,"checks":evidence}),
    )
}
