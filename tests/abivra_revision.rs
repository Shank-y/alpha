// Real-world prompt fixtures, independently phrased, plus adversarial
// examples. This is a scoped acceptance suite, not universal language proof.
use alpha_lang::prompt::{
    emit, intent,
    revision::{self, Resolution},
};

const BASE: &str =
    "Create a page with heading \"Alpha Works\"\nbackground navy\nparagraph \"Keep this exact.\n\"";
// Use a valid single quoted line, containing punctuation and markup.
const PAGE: &str = "Create a page with heading \"Alpha Works\"\nbackground navy\nparagraph \"Keep this <b>exact</b>.\"\nspace 4 cm";

fn ready(previous: &str, instruction: &str) -> String {
    match revision::resolve(previous, instruction).unwrap() {
        Resolution::Ready { prompt } => prompt,
        other => panic!("Unexpected {other:?}"),
    }
}
#[test]
fn resolve_independent_user_phrases_without_replacing_other_content() {
    let reference = intent::plan(PAGE).unwrap();
    for instruction in [
        "Background\nRed",
        "Make the background red.",
        "I want a red background",
        "I'd prefer a red background",
        "I’d like a red background",
        "set page background to red",
        "change its background to #f00",
        "Please turn the page background red.",
    ] {
        let prompt = ready(PAGE, instruction);
        let p = intent::plan(&prompt).unwrap();
        assert_eq!(
            p.style.background.as_deref(),
            Some("#FF0000"),
            "{instruction}"
        );
        assert_eq!(
            p.elements.iter().map(|x| &x.element).collect::<Vec<_>>(),
            reference
                .elements
                .iter()
                .map(|x| &x.element)
                .collect::<Vec<_>>()
        );
        emit::build(&prompt).unwrap();
    }
    let next = ready(PAGE, "Change the heading to \"Alpha is good\"");
    let p = intent::plan(&next).unwrap();
    assert_eq!(
        p.elements[0].element,
        intent::Element::Heading {
            level: 1,
            text: "Alpha is good".into()
        }
    );
    assert_eq!(p.elements[1].element, reference.elements[1].element);
    let extra = ready(&next, "add a paragraph saying \"New line.\"");
    assert_eq!(intent::plan(&extra).unwrap().elements.len(), 4);
}
#[test]
fn ambiguity_returns_choices_without_assuming_an_intent() {
    let Resolution::Clarify { question, choices } = revision::resolve(PAGE, "Make it red").unwrap()
    else {
        panic!("Expected clarification")
    };
    assert!(question.contains("color"));
    assert_eq!(choices.len(), 2);
    let background = ready(PAGE, &choices[0].instruction);
    assert_eq!(
        intent::plan(&background)
            .unwrap()
            .style
            .background
            .as_deref(),
        Some("#FF0000")
    );
    let foreground = ready(PAGE, &choices[1].instruction);
    assert_eq!(
        intent::plan(&foreground).unwrap().style.color.as_deref(),
        Some("#FF0000")
    );
    // The same clarification can be submitted as a fresh explicit request.
    assert_eq!(
        revision::resolve(PAGE, "Please change it to red").unwrap(),
        revision::resolve(PAGE, "Make it red").unwrap()
    );
}
#[test]
fn unsupported_or_conflicting_refinements_never_mutate_context() {
    for instruction in [
        "read a file",
        "create calculator",
        "make it red then run arbitrary JS",
        "background red; background green",
        "change heading to",
        "create a new page",
        "Could you create a page with heading Changed",
        "make a page with a red background",
        "add a heading Hi; background red",
    ] {
        assert!(
            revision::resolve(PAGE, instruction).is_err(),
            "{instruction}"
        );
    }
    assert!(revision::resolve(
        "create page; heading One; heading Two",
        "change the heading to New"
    )
    .is_err());
    assert!(revision::resolve("create calculator", "background red").is_err());
    assert!(intent::plan(BASE).is_err());
    // The partial plan may be valid, but the verified build must reject
    // explicit low-contrast combinations.
    #[cfg(feature = "browser")]
    {
        let prior = "create page; heading Hello; text color white; background navy";
        let prompt = ready(prior, "background white");
        assert!(emit::build(&prompt).is_err());
    }
}
#[cfg(feature = "browser")]
#[test]
fn independent_initial_view_verification_detects_missing_or_wrong_requirements() {
    let built = emit::build(PAGE).unwrap();
    assert_eq!(built.verification["status"], "verified");
    assert!(built.verification["count"].as_u64().unwrap() >= 9);
    let app = alpha_lang::app::App::new(built.program).unwrap();
    let plan = intent::plan(PAGE).unwrap();
    let actual = app.response();
    for (path, bad) in [
        (
            "/view/style/base/background-color",
            serde_json::json!("#ff0000"),
        ),
        ("/view/children/0/text", serde_json::json!("Wrong")),
        (
            "/view/children/2/style/base/height",
            serde_json::json!("1px"),
        ),
        ("/view/children", serde_json::json!([])),
    ] {
        let mut modified = actual.clone();
        *modified.pointer_mut(path).unwrap() = bad;
        assert!(
            alpha_lang::prompt::verification::verify_page(&plan, &modified).is_err(),
            "{path}"
        );
    }
    let module = emit::build("create calculator").unwrap();
    assert!(!module.editable);
    assert_eq!(module.verification["status"], "validated");
}
