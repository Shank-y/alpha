use alpha_lang::{modules, prompt};
use prompt::intent::{Element, Target};

#[test]
fn wording_matrix_emits_the_same_checked_program() {
    let mut cases = 0;
    let reference = prompt::emit::source(
        "create page; heading alpha works; space 4 cm; subheading alpha is good",
    )
    .unwrap();
    for verb in ["create", "build", "make", "creat", "craete"] {
        for target in ["page", "a page", "website", "web page", "landing page"] {
            for heading in ["heading", "title", "headding", "heding"] {
                for gap in ["space 4 cm", "gap 40 mm", "spacing 151 px", "spcae 4cm"] {
                    let input = format!(
                        "{verb} {target}; {heading} alpha works; {gap}; subheading alpha is good"
                    );
                    let plan =
                        prompt::intent::plan(&input).unwrap_or_else(|e| panic!("{input}: {e:?}"));
                    assert_eq!(plan.target, Target::Page);
                    assert_eq!(plan.elements[1].element, Element::Spacer(151));
                    assert_eq!(prompt::emit::source(&input).unwrap(), reference, "{input}");
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 400);
}

#[test]
fn prompts_never_implicitly_grant_native_host_access() {
    let list = modules::list(None).unwrap();
    let mut tested = 0;
    for module in list["modules"].as_array().unwrap() {
        if matches!(module["kind"].as_str(), Some("host" | "bundle")) {
            let name = module["name"].as_str().unwrap();
            let input = format!("create {name}");
            assert!(prompt::emit::source(&input).is_err(), "{input}");
            tested += 1;
        }
    }
    assert!(tested >= 21);
}

#[test]
fn unsupported_instructions_and_resource_limits_fail_closed() {
    let oversized = format!("heading \"{}\"", "x".repeat(prompt::MAX_PROMPT_BYTES));
    let too_many = "paragraph hello;".repeat(prompt::MAX_CLAUSES + 1);
    let too_many_tokens = format!("heading {}", "x ".repeat(prompt::MAX_TOKENS + 1));
    for input in [
        "",
        "create",
        "create page; heading",
        "heading \"unclosed",
        "create page; heading hi then make arbitrary JavaScript",
        "create page; heading hi then read file",
        "create page; heading hi then run shell command",
        "create page; heading hi; execute code",
        "create page; heading hi; background red; background blue",
        "create page; heading hi; gap -1 px",
        "create page; heading hi; gap 1025 px",
        "create page; heading hi; gap 1 vh",
        "create calculator; configure invalid to 2",
        "create calculator; background red",
        "create calculator; create page",
        "create calculator; paragraph hi",
        "create nonexistent module",
        &oversized,
        &too_many,
        &too_many_tokens,
    ] {
        let diagnostic = prompt::emit::source(input).expect_err(input);
        assert!(!diagnostic.message.is_empty());
        assert!(diagnostic.line >= 1);
    }
}

#[test]
fn literal_text_and_fractional_spacing_are_preserved() {
    let input = "create page; heading \"Carisma; then <script>alert(1)</script>\"; space .5 cm; paragraph \"भारत — α\"" ;
    let plan = prompt::intent::plan(input).unwrap();
    assert_eq!(
        plan.elements[0].element,
        Element::Heading {
            level: 1,
            text: "Carisma; then <script>alert(1)</script>".into()
        }
    );
    assert_eq!(plan.elements[1].element, Element::Spacer(19));
    assert_eq!(
        plan.elements[2].element,
        Element::Paragraph("भारत — α".into())
    );
    let code = prompt::emit::source(input).unwrap();
    assert!(code.contains("<script>"));
    assert!(code.contains("भारत — α"));
    #[cfg(feature = "browser")]
    {
        let app = alpha_lang::app::App::new(prompt::emit::compile(input).unwrap()).unwrap();
        let response = app.response();
        assert_eq!(
            response["view"]["children"][1]["style"]["base"]["height"],
            "19px"
        );
        assert!(!app.storage_allowed());
    }
}
