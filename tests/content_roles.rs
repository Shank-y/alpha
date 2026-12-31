#![cfg(feature = "browser")]
use alpha_lang::{app::App, prompt};
use serde_json::{json, Value};

fn flatten<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    if node["text"].as_str().is_some_and(|t| !t.is_empty()) {
        out.push(node);
    }
    if let Some(children) = node["children"].as_array() {
        for child in children {
            flatten(child, out);
        }
    }
}
fn equivalent(actual: &str, expected: &str) -> bool {
    actual == expected || (!expected.ends_with('.') && actual.strip_suffix('.') == Some(expected))
}
fn validate(view: &Value, e: &Value) -> Vec<String> {
    let mut nodes = Vec::new();
    flatten(view, &mut nodes);
    let mut failures = Vec::new();
    let main = e["title"].as_str().unwrap();
    let headings: Vec<_> = nodes.iter().filter(|x| x["kind"] == "heading").collect();
    if headings
        .iter()
        .filter(|x| x["level"] == 1 && x["text"].as_str() == Some(main))
        .count()
        != 1
    {
        failures.push(format!("missing exact h1 {main}"));
    }
    let expected_sub = e["subheadings"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(
            e["sections"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|v| &v["heading"]),
        )
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    let actual_sub = headings
        .iter()
        .filter(|x| x["level"] == 2)
        .filter_map(|v| v["text"].as_str())
        .collect::<Vec<_>>();
    if actual_sub != expected_sub {
        failures.push(format!(
            "subheadings expected {expected_sub:?} observed {actual_sub:?}"
        ));
    }
    let expected_texts = e["texts"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(
            e["sections"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|s| s["texts"].as_array().into_iter().flatten()),
        )
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    let actual_texts = nodes
        .iter()
        .filter(|n| n["kind"] == "text")
        .filter_map(|n| n["text"].as_str())
        .collect::<Vec<_>>();
    if actual_texts.len() != expected_texts.len()
        || !actual_texts
            .iter()
            .zip(&expected_texts)
            .all(|(a, b)| equivalent(a, b))
    {
        failures.push(format!(
            "texts expected {expected_texts:?} observed {actual_texts:?}"
        ));
    }
    if let Some(sections) = e["sections"].as_array() {
        for section in sections {
            let h = section["heading"].as_str().unwrap();
            if let Some(i) = nodes.iter().position(|n| {
                n["kind"] == "heading" && n["level"] == 2 && n["text"].as_str() == Some(h)
            }) {
                let found = nodes[i + 1..]
                    .iter()
                    .take_while(|n| n["kind"] != "heading")
                    .filter(|n| n["kind"] == "text")
                    .filter_map(|n| n["text"].as_str())
                    .collect::<Vec<_>>();
                let want = section["texts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>();
                if found.len() != want.len()
                    || !found.iter().zip(&want).all(|(a, b)| equivalent(a, b))
                {
                    failures.push(format!("wrong association for {h}"));
                }
            } else {
                failures.push(format!("missing section {h}"));
            }
        }
    }
    let style = &view["style"]["base"];
    if let Some(s) = e["style"].as_object() {
        for (k, v) in s {
            let key = match k.as_str() {
                "background" => "background-color",
                "textAlign" => "text-align",
                other => other,
            };
            if style[key].as_str().map(str::to_ascii_lowercase)
                != v.as_str().map(str::to_ascii_lowercase)
            {
                failures.push(format!("style {key}: expected {v}, got {}", style[key]));
            }
        }
    }
    failures
}
#[test]
fn content_roles_observe() {
    let suite: Value =
        serde_json::from_str(include_str!("../benchmarks/phase-ak-content-roles.json")).unwrap();
    let cases = suite["cases"].as_array().unwrap();
    let rows=cases.iter().map(|c|{
        let p=c["prompt"].as_str().unwrap();
        match prompt::emit::build(p){
            Err(d)=>json!({"id":c["id"],"result":if c["reject"]==true{"safe_rejection"}else{"rejected"},"detail":d.message}),
            Ok(b)=>match App::new(b.program){
                Err(d)=>json!({"id":c["id"],"result":"incorrect","detail":d.message}),
                Ok(app)=>{
                    let view=&app.response()["view"];
                    let failures=if c["reject"]==true{vec!["designated negative accepted".to_owned()]}else{validate(view,&c["expected"])};
                    let result=if c["reject"]==true{"unsafe_acceptance"}else if failures.is_empty() && !b.interactive{"correct"}else{"incorrect"};
                    json!({"id":c["id"],"result":result,"failures":failures,"view":view,"verification":b.verification})
                }
            }
        }
    }).collect::<Vec<_>>();
    println!("AK_OBSERVATIONS={}", json!(rows));
    assert_eq!(rows.len(), 24);
    for (case, row) in cases.iter().zip(&rows) {
        assert_eq!(
            row["result"],
            if case["reject"] == true {
                "safe_rejection"
            } else {
                "correct"
            },
            "{row}"
        );
    }
}
