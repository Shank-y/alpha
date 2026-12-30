#![cfg(feature = "browser")]
use alpha_lang::{
    app::App,
    core::{self, bytecode, model::Document},
};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
const GAME: &str = include_str!("../examples/apps/tictactoe.alpha");
const NOTE: &str = include_str!("../examples/apps/notebook.alpha");
fn app(s: &str) -> App {
    App::new(core::compile(s).unwrap()).unwrap()
}
fn state(a: &App) -> Value {
    serde_json::from_str(&a.snapshot()).unwrap()
}
fn win(b: &[String]) -> String {
    for [a, c, d] in [
        [0, 1, 2],
        [3, 4, 5],
        [6, 7, 8],
        [0, 3, 6],
        [1, 4, 7],
        [2, 5, 8],
        [0, 4, 8],
        [2, 4, 6],
    ] {
        if !b[a].is_empty() && b[a] == b[c] && b[a] == b[d] {
            return b[a].clone();
        }
    }
    String::new()
}
fn end(b: &[String]) -> bool {
    !win(b).is_empty() || b.iter().all(|s| !s.is_empty())
}
fn bot(b: &[String]) -> usize {
    for p in ["O", "X"] {
        for i in 0..9 {
            if b[i].is_empty() {
                let mut c = b.to_vec();
                c[i] = p.into();
                if win(&c) == p {
                    return i;
                }
            }
        }
    }
    [4, 0, 2, 6, 8, 1, 3, 5, 7]
        .into_iter()
        .find(|&i| b[i].is_empty())
        .unwrap()
}
#[test]
fn all_reachable_game_states_and_legal_moves() {
    let p = core::compile(GAME).unwrap();
    let mut queue = VecDeque::from([(vec![String::new(); 9], Vec::<usize>::new())]);
    let mut seen = HashSet::new();
    let mut transitions = 0;
    while let Some((b, path)) = queue.pop_front() {
        if !seen.insert(b.clone()) {
            continue;
        }
        let mut a = App::new(p.clone()).unwrap();
        for i in &path {
            a.dispatch(&format!("cell-{i}"), Value::Null).unwrap();
        }
        assert_eq!(state(&a)["board"], json!(b));
        for i in 0..9 {
            let mut next = App::new(p.clone()).unwrap();
            for i in &path {
                next.dispatch(&format!("cell-{i}"), Value::Null).unwrap();
            }
            if !b[i].is_empty() || end(&b) {
                assert!(next.dispatch(&format!("cell-{i}"), Value::Null).is_err());
                assert_eq!(state(&next), state(&a));
            } else {
                let mut c = b.clone();
                c[i] = "X".into();
                if !end(&c) {
                    let j = bot(&c);
                    c[j] = "O".into();
                }
                next.dispatch(&format!("cell-{i}"), Value::Null).unwrap();
                assert_eq!(state(&next)["board"], json!(c));
                let mut path = path.clone();
                path.push(i);
                queue.push_back((c, path));
                transitions += 1;
            }
        }
        a.dispatch("reset", Value::Null).unwrap();
        assert_eq!(state(&a)["board"], json!(vec![""; 9]));
    }
    eprintln!(
        "{} reachable states, {transitions} legal transitions",
        seen.len()
    );
    assert_eq!((seen.len(), transitions), (215, 369));
}
#[test]
fn form_events_state_routes_storage_and_errors() {
    let mut a = app(NOTE);
    a.dispatch("form", Value::Null).unwrap();
    assert_eq!(state(&a)["error"], "Enter a note");
    a.dispatch("name", json!("<script>unsafe</script> 🧪"))
        .unwrap();
    a.dispatch("done", json!(true)).unwrap();
    a.dispatch("category", json!("work")).unwrap();
    a.dispatch("form", Value::Null).unwrap();
    assert_eq!(
        state(&a)["items"][0],
        json!({"name":"<script>unsafe</script> 🧪","done":true,"category":"work"})
    );
    a.dispatch("increment", Value::Null).unwrap();
    assert_eq!(state(&a)["count"].as_i64(), Some(9007199254740993));
    a.dispatch("notes", Value::Null).unwrap();
    assert_eq!(a.response()["route"], "notes");
    assert!(a.response()["view"]
        .to_string()
        .contains("<script>unsafe</script>"));
    let saved = a.snapshot();
    let mut b = app(NOTE);
    b.restore(&saved).unwrap();
    assert_eq!(b.response(), a.response());
    b.route_with_params("home", json!({"tab":"all"})).unwrap();
    assert_eq!(b.response()["params"], json!({"tab":"all"}));
    assert!(b.route_with_params("home", json!({"tab":3})).is_err());
    let before = b.response();
    for (key, value) in [
        ("unknown", Value::Null),
        ("done", json!("true")),
        ("category", json!("invalid")),
        ("increment", json!(1)),
        ("add", Value::Null),
    ] {
        assert!(b.dispatch(key, value).is_err());
        assert_eq!(b.response(), before);
    }
    assert!(b.route("bogus").is_err());
    assert!(b.restore("{}").is_err());
    assert!(b.restore("bad").is_err());
    assert_eq!(b.response(), before);
    let mut max = state(&b);
    max["count"] = json!(i64::MAX);
    b.restore(&max.to_string()).unwrap();
    let before = b.response();
    assert!(b.dispatch("increment", Value::Null).is_err());
    assert_eq!(b.response(), before);
    assert!(app(GAME).restore("{}").is_err());
}
#[test]
fn representations_identical() {
    for source in [GAME, NOTE] {
        let source_program = core::compile(source).unwrap();
        let model = Document::from_source(source).unwrap();
        let compact = Document::from_compact(&model.compact())
            .unwrap()
            .compile()
            .unwrap();
        let portable = bytecode::decode(&bytecode::encode(&source_program).unwrap()).unwrap();
        let expected = App::new(source_program).unwrap().response();
        assert_eq!(App::new(compact).unwrap().response(), expected);
        assert_eq!(App::new(portable).unwrap().response(), expected);
    }
}
#[test]
fn reject_invalid_views_and_denied_host() {
    let root = r#"Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return "#;
    for view in [
        r#"{"kind":"raw","text":"<script>"}"#,
        r#"{"kind":"local-download","key":"csv","label":"Export","filename":"../expenses.csv","content":"a"}"#,
        r#"{"kind":"local-download","key":"csv","label":"Export","filename":"expenses.html","content":"a"}"#,
        r#"{"kind":"form","key":"form","label":"Form","action":"go","children":[{"kind":"local-download","key":"csv","label":"Export","filename":"expenses.csv","content":"a"},{"kind":"submit","key":"submit","label":"Submit"}]}"#,
        r#"{"kind":"column","children":[{"kind":"local-download","key":"csv","label":"Export","filename":"expenses.csv","content":"a"},{"kind":"button","key":"csv","label":"Duplicate","action":"go"}]}"#,
        r#"{"kind":"text","text":"hello","html":"bad"}"#,
        r#"{"kind":"submit","key":"s","label":"Submit"}"#,
        r#"{"kind":"column","children":[{"kind":"button","key":"x","label":"X","action":"x"},{"kind":"button","key":"x","label":"X","action":"x"}]}"#,
        r#"{"kind":"link","key":"x","label":"X","route":"unregistered"}"#,
        r#"{"kind":"input","key":"x","label":"X","action":"x","input_type":"file"}"#,
    ] {
        let source = format!("{root}{view}");
        assert!(App::new(core::compile(&source).unwrap()).is_err(), "{view}");
    }
    let source = format!("{root}{{\"kind\":\"text\",\"text\":HOST_READ_TEXT(\"secret\")}}");
    assert!(App::new(core::compile(&source).unwrap()).is_err());
}
#[test]
fn disabled_form_children_and_duplicate_form_ids() {
    let code = r#"Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Fail "must not run"
Function APP_VIEW with state as Map returns Map
    Return {"kind":"form","key":"form","label":"Form","action":"go","disabled":true,"children":[{"kind":"input","key":"x","label":"X","action":"x"},{"kind":"submit","key":"s","label":"Submit"}]}"#;
    let mut a = app(code);
    assert_eq!(a.response()["view"]["children"][0]["disabled"], true);
    assert!(a.dispatch("form", Value::Null).is_err());
    assert!(a.dispatch("x", json!("input")).is_err());
    let invalid = code.replace("\"key\":\"x\"", "\"key\":\"form\"");
    assert!(App::new(core::compile(&invalid).unwrap()).is_err());
}

#[test]
fn numeric_fields_readonly_and_validation() {
    let source = include_str!("../examples/apps/calculator.alpha");
    let mut a = app(source);
    a.dispatch("bill", json!("bad")).unwrap();
    a.dispatch("calc", Value::Null).unwrap();
    assert_eq!(state(&a)["error"], "Enter nonnegative whole numbers");
    a.dispatch("bill", json!("200")).unwrap();
    a.dispatch("rate", json!("15")).unwrap();
    a.dispatch("calc", Value::Null).unwrap();
    assert_eq!(state(&a)["total"], "230");
    assert_eq!(state(&a)["error"], "");
    let before = a.response();
    assert!(a.dispatch("result", json!("999")).is_err());
    assert_eq!(a.response(), before);
    assert_eq!(before["view"]["children"][2]["readonly"], true);
    assert_eq!(
        before["view"]["children"][1]["children"][0]["input_type"],
        "number"
    );
}
