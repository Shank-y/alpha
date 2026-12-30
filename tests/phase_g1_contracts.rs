use alpha_lang::prompt::{
    emit, intent,
    revision::{self, Resolution},
};
#[test]
fn grid_and_table_are_real_and_bounded() {
    let p = intent::plan("Use a three column grid with six cards").unwrap();
    assert_eq!(p.style.properties["grid columns"], 3);
    assert_eq!(p.elements.len(), 6);
    emit::build("Create page; grid columns 2; card \"Stock\"; table columns \"Item|Qty\" rows \"Rice|3\" and \"Potato|2\"").unwrap();
    for bad in [
        "grid columns 0",
        "grid columns 13",
        "25 cards",
        "table columns \"X|Y\" rows \"One\"",
        "write an app that reads a file and displays sum of 12 and 18",
        "calculate product of 1000000 and 1000000 and 1000000",
        "show 1 divided by 0",
        "show 1 divided by 2",
        "layout horizontal; grid columns 2",
        "alias \"grid\" means heading; grid Hello",
        "alias \"checkbox\" means heading; checkbox Hello",
    ] {
        assert!(emit::build(bad).is_err(), "{bad}");
    }
}
#[test]
fn canonical_refinement_preserves_blocks() {
    let p="create page; grid columns 2; card \"Stock\"; table rows \"Rice\" and \"Potato\"; calculation total of 3 and 2";
    let before = intent::plan(p).unwrap();
    let Resolution::Ready { prompt } = revision::resolve(p, "background blue").unwrap() else {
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
fn independent_verification_catches_wrong_table_or_math() {
    let p =
        "table columns \"Item|Qty\" rows \"Rice|3\" and \"Potato|2\"; calculation total of 3 and 2";
    let plan = intent::plan(p).unwrap();
    let b = emit::build(p).unwrap();
    let app = alpha_lang::app::App::new(b.program.clone()).unwrap();
    let mut response = app.response();
    response["view"]["children"][0]["children"][1]["children"][0]["children"][1]["children"][0]
        ["text"] = "99".into();
    assert!(alpha_lang::prompt::verification::verify_page(&plan, &response).is_err());
    let wrong = alpha_lang::core::compile(&b.source.replace("3 plus 2", "3 plus 3")).unwrap();
    let app = alpha_lang::app::App::new(wrong).unwrap();
    assert!(alpha_lang::prompt::verification::verify_page(&plan, &app.response()).is_err());
}
