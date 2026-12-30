use alpha_lang::prompt::{
    emit, intent,
    revision::{self, Resolution},
};
const PROJECT: &str = "alias \"canvas tone\" means background\ncanvas tone red\nheading Welcome";
#[test]
fn explicit_project_terms_are_scoped_and_reversible() {
    let plan = intent::plan(PROJECT).unwrap();
    assert_eq!(plan.glossary["canvas tone"], "background");
    assert_eq!(plan.style.background.as_deref(), Some("#FF0000"));
    emit::build(PROJECT).unwrap();
    assert!(emit::build("canvas tone red").is_err());
    let Resolution::Ready { prompt } = revision::resolve(PROJECT, "make canvas tone blue").unwrap()
    else {
        panic!()
    };
    let p = intent::plan(&prompt).unwrap();
    assert_eq!(p.glossary, plan.glossary);
    assert_eq!(p.style.background.as_deref(), Some("#0000FF"));
    assert_eq!(p.elements[0].element, plan.elements[0].element);
    assert!(revision::resolve(PROJECT, "alias \"canvas tone\" means text color").is_err());
}
#[test]
fn natural_explicit_correction_and_longest_match() {
    let p=intent::plan("When I say \"canvas tone\", I mean background\nAlias \"canvas tone accent\" means text color\ncanvas tone red\ncanvas tone accent black").unwrap();
    assert_eq!(p.style.background.as_deref(), Some("#FF0000"));
    assert_eq!(p.style.color.as_deref(), Some("#000000"));
    let p =
        intent::plan("alias \"hero words\" means heading\nhero words \"Keep canvas tone literal\"")
            .unwrap();
    assert_eq!(
        p.elements[0].element,
        intent::Element::Heading {
            level: 1,
            text: "Keep canvas tone literal".into()
        }
    );
}
#[test]
fn aliases_cannot_override_commands_colors_or_execute_arbitrary_actions() {
    for bad in [
        "alias \"background\" means heading\nbackground Red",
        "alias \"red\" means heading\nred Hello",
        "alias \"canvas tone\" means read file\ncanvas tone secret",
        "alias \"canvas tone\" means background; alias \"canvas tone\" means heading; canvas tone red",
        "alias \"canvas tone\" means background\ncanvas tone red then execute arbitrary code",
        "alias \"canvas tone\" means background\nheading \"canvas tone red\" then read file",
        "alias \"font size\" means background\nfont size red",
        "alias \"canvas tone\" means background",
    ]{
        assert!(emit::build(bad).is_err(),"{bad}");
    }
    let p = intent::plan("alias \"canvas tone\" means background\nheading \"canvas tone red\"")
        .unwrap();
    assert!(p.style.background.is_none());
    assert_eq!(
        p.elements[0].element,
        intent::Element::Heading {
            level: 1,
            text: "canvas tone red".into()
        }
    );
}
