use alpha_lang::prompt::{
    emit, intent,
    revision::{self, Resolution},
};
#[test]
fn local_component_requirements_and_safety() {
    for bad in [
        "navigation links Home and Home",
        "navigation links Home and https://example.test",
        "navigation links Home; navigation links About",
        "search box Find in external database",
        "search box Find on external website https://example.test",
        "timer every 0 seconds",
        "timer every 61 seconds",
        "form fields Name and name",
        "contact form fields Name and Email and send to API",
        "contact form fields Name and Email optional",
        "contact form fields Name; execute shell",
    ] {
        assert!(emit::build(bad).is_err(), "{bad}");
    }
    let p="navigation links Home and About; search box Find among Apple and Banana; timer Clock every 2 seconds; form \"Contact\" fields Name and Email";
    let before = intent::plan(p).unwrap();
    let Resolution::Ready { prompt } = revision::resolve(p, "background navy").unwrap() else {
        panic!()
    };
    let after = intent::plan(&prompt).unwrap();
    assert_eq!(
        before
            .elements
            .iter()
            .map(|e| &e.element)
            .collect::<Vec<_>>(),
        after
            .elements
            .iter()
            .map(|e| &e.element)
            .collect::<Vec<_>>()
    );
    emit::build(&prompt).unwrap();
}
#[cfg(feature = "browser")]
#[test]
fn behavior_verifier_detects_wrong_timer_event() {
    let source = "timer Clock every 2 seconds";
    let built = emit::build(source).unwrap();
    let plan = intent::plan(source).unwrap();
    let wrong = alpha_lang::core::compile(&built.source.replace("plus 2", "plus 3")).unwrap();
    let init = alpha_lang::prompt::components::initial(
        &plan,
        alpha_lang::prompt::interactive::link(&plan)
            .unwrap()
            .initial(),
    )
    .unwrap();
    assert!(alpha_lang::prompt::components::verify_behavior(&plan, &wrong, &init).is_err());
}
#[cfg(feature = "browser")]
#[test]
fn navigation_and_search_preserve_other_runtime_state() {
    let p="navigation links Home and About; search box Find among Apple and Banana; counter Score starting at 2; button \"Plus\" increments Score";
    let b = emit::build(p).unwrap();
    let mut app = alpha_lang::app::App::new(b.program).unwrap();
    app.dispatch("search-1", serde_json::json!("banana"))
        .unwrap();
    app.dispatch("control-3", serde_json::Value::Null).unwrap();
    app.dispatch("nav-0-1", serde_json::Value::Null).unwrap();
    let v = app.response();
    assert_eq!(v["view"]["children"][0]["children"][1]["text"], "About");
    assert_eq!(v["view"]["children"][1]["children"][0]["value"], "banana");
    assert_eq!(v["view"]["children"][2]["text"], "Score: 3");
}
