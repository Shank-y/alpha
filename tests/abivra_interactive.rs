use alpha_lang::prompt::{
    emit, intent,
    revision::{self, Resolution},
};
#[cfg(feature = "browser")]
use serde_json::json;

const COUNTER:&str="Create a page with heading Scoreboard\nCounter Score starting at 5\nButton \"Add points\" that increases counter Score by two\nButton \"Take one\" decrements Score\nButton \"Reset\" resets Score";
const INPUT:&str="Create page; heading Contact form; text input Name; display input Name; button \"Clear\" clears Name";

#[test]
fn typed_interactive_prompts_compile_to_real_state_and_events() {
    for input in [
        COUNTER,
        INPUT,
        "Create page with a counter starting at 3 and button \"Add\" increments counter by 2",
        "input Email; show the input Email; button \"Clear\" clears input Email",
    ] {
        let plan = intent::plan(input).unwrap_or_else(|e| panic!("{input}: {e:?}"));
        assert!(plan
            .elements
            .iter()
            .any(|e| matches!(e.element, intent::Element::Interactive(_))));
        let built = emit::build(input).unwrap_or_else(|e| panic!("{input}: {e:?}"));
        assert!(built.source.contains("Choose event.action"));
        assert!(built.source.contains("Set state.field"));
        #[cfg(feature = "browser")]
        {
            assert_eq!(built.verification["status"], "verified");
            assert!(built.verification["behavior_count"].as_u64().unwrap() > 0);
        }
    }
}
#[test]
fn unsupported_ambiguous_or_unsafe_actions_fail_closed() {
    for prompt in [
        "button Click",
        "button Go increments Missing",
        "counter A; counter B; button Add increments counter",
        "counter Score; counter score",
        "text input Name; button Add increments Name",
        "counter Score; button Add increments Score by -1",
        "counter Score; button Add increments Score by 2000",
        "counter Score; button \"Run\" executes shell",
        "counter that tracks orders",
        "display input Missing",
        "counter Score; button \"Reset\" resets Score then read file",
    ] {
        assert!(emit::build(prompt).is_err(), "{prompt}");
    }
}
#[test]
fn append_interaction_retains_existing_fields_and_content() {
    let prior = "create page; heading Hello; background blue; counter Score";
    let Resolution::Ready { prompt } =
        revision::resolve(prior, "add a button \"Plus\" increments Score by one").unwrap()
    else {
        panic!()
    };
    let plan = intent::plan(&prompt).unwrap();
    assert_eq!(plan.elements.len(), 3);
    assert_eq!(plan.style.background.as_deref(), Some("#0000FF"));
    emit::build(&prompt).unwrap();
}
#[cfg(feature = "browser")]
#[test]
fn counter_input_and_repeated_actions_verified_against_real_vm() {
    let built = emit::build(COUNTER).unwrap();
    let mut app = alpha_lang::app::App::new(built.program.clone()).unwrap();
    assert_eq!(app.response()["view"]["children"][1]["text"], "Score: 5");
    app.dispatch("control-2", json!(null)).unwrap();
    app.dispatch("control-2", json!(null)).unwrap();
    assert_eq!(app.response()["view"]["children"][1]["text"], "Score: 9");
    app.dispatch("control-3", json!(null)).unwrap();
    assert_eq!(app.response()["view"]["children"][1]["text"], "Score: 8");
    app.dispatch("control-4", json!(null)).unwrap();
    assert_eq!(app.response()["view"]["children"][1]["text"], "Score: 5");
    // Tampering that still compiles and produces the correct initial view
    // must fail behavioral verification.
    let wrong = built.source.replace("plus 2", "plus 3");
    let wrong = alpha_lang::core::compile(&wrong).unwrap();
    let plan = intent::plan(COUNTER).unwrap();
    assert!(alpha_lang::prompt::verification::verify_behavior(&plan, &wrong).is_err());
    let mut input = alpha_lang::app::App::new(emit::build(INPUT).unwrap().program).unwrap();
    input
        .dispatch("control-1", json!("<script>literal</script>"))
        .unwrap();
    assert_eq!(
        input.response()["view"]["children"][2]["text"],
        "Name: <script>literal</script>"
    );
    input.dispatch("control-3", json!(null)).unwrap();
    assert_eq!(input.response()["view"]["children"][2]["text"], "Name: ");
}

#[cfg(feature = "browser")]
#[test]
fn local_submission_validates_blank_and_preserves_committed_text() {
    let prompt="Create page; text input Name; display submitted input Name; button \"Submit\" submits input Name; button \"Clear\" clears input Name";
    let built = emit::build(prompt).unwrap();
    assert_eq!(built.verification["behavior_count"], 3);
    let mut app = alpha_lang::app::App::new(built.program).unwrap();
    app.dispatch("control-2", json!(null)).unwrap();
    assert_eq!(app.response()["view"]["children"][0]["error"], "Enter Name");
    app.dispatch("control-0", json!("  ")).unwrap();
    app.dispatch("control-2", json!(null)).unwrap();
    assert_eq!(app.response()["view"]["children"][0]["error"], "Enter Name");
    app.dispatch("control-0", json!("Alex")).unwrap();
    app.dispatch("control-2", json!(null)).unwrap();
    assert_eq!(
        app.response()["view"]["children"][1]["text"],
        "Submitted Name: Alex"
    );
    app.dispatch("control-3", json!(null)).unwrap();
    assert_eq!(app.response()["view"]["children"][0]["value"], "");
    assert_eq!(
        app.response()["view"]["children"][1]["text"],
        "Submitted Name: Alex"
    );
    assert!(emit::build("input Name; display submitted input Name").is_err());
}
#[cfg(feature = "browser")]
#[test]
fn named_targets_isolate_two_counters() {
    let prompt="Counter A starts at 10; counter B starts at 3; button \"Plus A\" increases A by 2; button \"Reset B\" resets B";
    let built = emit::build(prompt).unwrap();
    let mut app = alpha_lang::app::App::new(built.program).unwrap();
    app.dispatch("control-2", json!(null)).unwrap();
    assert_eq!(app.response()["view"]["children"][0]["text"], "A: 12");
    assert_eq!(app.response()["view"]["children"][1]["text"], "B: 3");
}

#[test]
fn ambiguous_refinement_names_real_target_choices() {
    let base = "counter A; counter B";
    let Resolution::Clarify { choices, .. } =
        revision::resolve(base, "add a button \"Plus\" increments counter").unwrap()
    else {
        panic!("Expected target options")
    };
    assert_eq!(
        choices.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
        vec!["A", "B"]
    );
    let Resolution::Ready { prompt } = revision::resolve(base, &choices[1].instruction).unwrap()
    else {
        panic!()
    };
    emit::build(&prompt).unwrap();
    #[cfg(feature = "browser")]
    {
        let mut app = alpha_lang::app::App::new(emit::build(&prompt).unwrap().program).unwrap();
        app.dispatch("control-2", json!(null)).unwrap();
        assert_eq!(app.response()["view"]["children"][0]["text"], "A: 0");
        assert_eq!(app.response()["view"]["children"][1]["text"], "B: 1");
    }
}

#[test]
fn accepted_implicit_target_is_pinned_when_another_counter_is_added() {
    let base = "counter Score; button \"Plus\" adds one to Score";
    let Resolution::Ready { prompt } = revision::resolve(base, "add a counter Other").unwrap()
    else {
        panic!()
    };
    emit::build(&prompt).unwrap();
    let base = "counter Score; button \"Plus\" increments counter";
    let Resolution::Ready { prompt } = revision::resolve(base, "add a counter Other").unwrap()
    else {
        panic!()
    };
    assert!(prompt.contains("increments counter \"Score\""));
    #[cfg(feature = "browser")]
    {
        let mut app = alpha_lang::app::App::new(emit::build(&prompt).unwrap().program).unwrap();
        app.dispatch("control-1", json!(null)).unwrap();
        assert_eq!(app.response()["view"]["children"][0]["text"], "Score: 1");
        assert_eq!(app.response()["view"]["children"][2]["text"], "Other: 0");
    }
}
