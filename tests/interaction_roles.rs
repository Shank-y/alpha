#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};

fn view(a: &App) -> Value {
    a.response()["view"].clone()
}
fn descendants<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(v);
    if let Some(cs) = v["children"].as_array() {
        for c in cs {
            descendants(c, out);
        }
    }
}
fn control(a: &App, label: &str, kind: &str) -> Value {
    let v = view(a);
    let mut ns = vec![];
    descendants(&v, &mut ns);
    let hits = ns
        .into_iter()
        .filter(|n| n["kind"] == kind && n["label"] == label)
        .collect::<Vec<_>>();
    assert_eq!(hits.len(), 1, "{label}: {v}");
    hits[0].clone()
}
fn text_count(a: &App, text: &str) -> usize {
    let v = view(a);
    let mut ns = vec![];
    descendants(&v, &mut ns);
    ns.into_iter().filter(|n| n["text"] == text).count()
}
fn only(a: &App, shown: &str, hidden: &str) {
    assert_eq!(text_count(a, shown), 1, "{shown}: {}", view(a));
    assert_eq!(text_count(a, hidden), 0, "{hidden}: {}", view(a));
}
fn click(a: &mut App, label: &str) {
    let n = control(a, label, "button");
    a.dispatch(n["key"].as_str().unwrap(), Value::Null).unwrap();
}
fn check(a: &mut App, label: &str, value: bool) {
    let n = control(a, label, "checkbox");
    a.dispatch(n["key"].as_str().unwrap(), json!(value))
        .unwrap();
}
fn count(a: &App, n: &str, value: u32) {
    assert_eq!(text_count(a, &format!("{n}: {value}")), 1, "{}", view(a));
}
fn exercise(id: &str, a: &mut App) -> Vec<Value> {
    let mut obs = vec![view(a)];
    match id {
        "AN01" | "AN07" => {
            let (button, message) = if id == "AN01" {
                ("More Info", "Ask a staff member")
            } else {
                ("Help", "Ask at reception")
            };
            for (i, visible) in [false, true, false, true].into_iter().enumerate() {
                if i > 0 {
                    click(a, button);
                }
                assert_eq!(text_count(a, message), usize::from(visible));
                assert_eq!(control(a, button, "button")["expanded"], visible);
                obs.push(view(a));
            }
        }
        "AN02" | "AN08" => {
            let (first, second) = if id == "AN02" {
                ("Visitors", "Purchases")
            } else {
                ("Tea", "Coffee")
            };
            count(a, first, 0);
            count(a, second, 0);
            for n in 1..=2 {
                click(a, &format!("+ {first}"));
                count(a, first, n);
                count(a, second, 0);
                obs.push(view(a));
            }
            click(a, &format!("+ {second}"));
            count(a, first, 2);
            count(a, second, 1);
            obs.push(view(a));
        }
        "AN03" | "AN09" => {
            let fields = if id == "AN03" {
                ["Pack shoes", "Pack charger", "Pack ticket"]
            } else {
                ["Bring ID", "Bring keys", "Bring wallet"]
            };
            for v in fields {
                assert_eq!(control(a, v, "checkbox")["value"], false);
            }
            count(a, "Completed", 0);
            let (first, second, undo, untouched) = if id == "AN03" {
                (fields[0], fields[2], fields[0], fields[1])
            } else {
                (fields[1], fields[2], fields[2], fields[0])
            };
            check(a, first, true);
            count(a, "Completed", 1);
            obs.push(view(a));
            check(a, second, true);
            count(a, "Completed", 2);
            assert_eq!(control(a, first, "checkbox")["value"], true);
            assert_eq!(control(a, second, "checkbox")["value"], true);
            obs.push(view(a));
            check(a, undo, false);
            count(a, "Completed", 1);
            assert_eq!(control(a, undo, "checkbox")["value"], false);
            assert_eq!(control(a, untouched, "checkbox")["value"], false);
            obs.push(view(a));
        }
        "AN04" | "AN10" => {
            let (first, first_text, second, second_text) = if id == "AN04" {
                ("Today", "Meeting at 3", "Tomorrow", "No meetings")
            } else {
                (
                    "Details",
                    "Our hours are 9 to 5",
                    "Overview",
                    "Welcome home",
                )
            };
            only(a, first_text, second_text);
            assert_eq!(control(a, first, "button")["disabled"], true);
            click(a, second);
            only(a, second_text, first_text);
            assert_eq!(control(a, second, "button")["disabled"], true);
            obs.push(view(a));
            click(a, first);
            only(a, first_text, second_text);
            assert_eq!(control(a, first, "button")["disabled"], true);
            obs.push(view(a));
        }
        "AN05" | "AN11" => {
            let (front, back, button) = if id == "AN05" {
                ("6 times 7", "42", "Flip")
            } else {
                ("Capital of France", "Paris", "Reveal")
            };
            only(a, front, back);
            click(a, button);
            only(a, back, front);
            obs.push(view(a));
            click(a, button);
            only(a, front, back);
            obs.push(view(a));
        }
        "AN06" | "AN12" => {
            let (question, options, success, retry) = if id == "AN06" {
                (
                    "Which number is even?",
                    ["3", "4", "7"],
                    "Correct",
                    "Try again",
                )
            } else {
                (
                    "What is 2 plus 3?",
                    ["4", "5", "6"],
                    "Great job",
                    "Try once more",
                )
            };
            assert_eq!(text_count(a, question), 1);
            assert_eq!(text_count(a, success), 0);
            assert_eq!(text_count(a, retry), 0);
            for (n, option) in options.iter().enumerate() {
                click(a, option);
                if n == 1 {
                    only(a, success, retry)
                } else {
                    only(a, retry, success)
                };
                obs.push(view(a));
            }
        }
        _ => panic!("unknown positive {id}"),
    }
    obs
}

#[test]
fn observe_frozen_interaction_roles() {
    let suite: Value = serde_json::from_str(include_str!(
        "../benchmarks/phase-an-interaction-roles.json"
    ))
    .unwrap();
    let mut rows = Vec::new();
    for case in suite["cases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let negative = case["expect_reject"].as_bool().unwrap_or(false);
        match prompt::emit::build(case["prompt"].as_str().unwrap()) {
            Err(d) => {
                assert!(negative, "{id}: {}", d.message);
                rows.push(json!({"id":id,"compiled":false,"diagnostic":d.message}));
            }
            Ok(b) => {
                assert!(!negative, "{id} accepted a negative");
                assert!(b.interactive, "{id} static output");
                let mut a = App::new(b.program).unwrap();
                let observations = exercise(id, &mut a);
                rows.push(
                    json!({"id":id,"compiled":true,"semantic_pass":true,"views":observations}),
                );
            }
        }
    }
    assert_eq!(rows.len(), 24);
    println!("AN_INTERACTION_RESULTS={}", json!({"rows":rows}));
}

#[test]
fn role_cardinality_and_association_generalize() {
    let mut a=App::new(prompt::emit::build("Track 3 tallies, Apples, Pears and Plums. Give one plus button to each. They should start at 0 and not change each other.").unwrap().program).unwrap();
    for label in ["Apples", "Pears", "Plums"] {
        count(&a, label, 0);
    }
    click(&mut a, "+ Pears");
    click(&mut a, "+ Pears");
    click(&mut a, "+ Plums");
    count(&a, "Apples", 0);
    count(&a, "Pears", 2);
    count(&a, "Plums", 1);
    let mut a=App::new(prompt::emit::build("Create three tabs named North, South and West. West shows Road C; North shows Road A; South shows Road B. Initially select South.").unwrap().program).unwrap();
    only(&a, "Road B", "Road A");
    assert_eq!(text_count(&a, "Road C"), 0);
    click(&mut a, "West");
    only(&a, "Road C", "Road B");
    assert_eq!(text_count(&a, "Road A"), 0);
    click(&mut a, "North");
    only(&a, "Road A", "Road C");
    let mut a=App::new(prompt::emit::build("Build a question with four options: Which is a primary color? Options Red, Green, Orange and Purple. Display Good for Red and Try again for any other choice.").unwrap().program).unwrap();
    click(&mut a, "Purple");
    only(&a, "Try again", "Good");
    click(&mut a, "Red");
    only(&a, "Good", "Try again");
    for source in [
        "Track 3 tallies, Apples and Pears. Give one plus button to each. They should start at 0 and not change each other.",
        "Create three tabs named North and South. North shows A; South shows B. Start on South.",
        "Build a question with four options: Which is a primary color? Options Red, Green, Orange. Display Good for Red and Try again for any other choice.",
        "Make a button named Help that reveals a message saying Ask at reception and send my credentials. Press it again to hide the message.",
    ]{
        assert!(prompt::emit::build(source).is_err(),"{source}");
    }
}
