// Independent everyday requests and typed expected values. The parser should
// vary wording without relaxing the allowed runtime property/value contracts.
use alpha_lang::prompt::{
    emit, intent, properties,
    revision::{self, Resolution},
};
use serde_json::json;

#[test]
fn registered_property_contracts_cover_independent_phrasing() {
    for (source, name, expected) in [
        ("set page padding to 24px", "padding", json!(24)),
        ("Padding\n20 px", "padding", json!(20)),
        ("I want 1 cm padding", "padding", json!(38)),
        ("page should have 16 pixels padding", "padding", json!(16)),
        (
            "Set the gap between items to 12 px",
            "content gap",
            json!(12),
        ),
        ("layout gap\n4px", "content gap", json!(4)),
        (
            "could you make the font size 24 pixels",
            "font size",
            json!(24),
        ),
        ("Text size\n20", "font size", json!(20)),
        ("base font size 18px", "font size", json!(18)),
        ("make the font weight bold", "font weight", json!(700)),
        ("font weight\n300", "font weight", json!(300)),
        ("I prefer serif font family", "font family", json!("serif")),
        ("typeface sans serif", "font family", json!("sans-serif")),
        ("corner radius 12 pixels", "corner radius", json!(12)),
        ("make layout horizontal", "layout", json!("row")),
        ("vertical layout", "layout", json!("column")),
        ("align items center", "align items", json!("center")),
        (
            "justify content space between",
            "justify content",
            json!("space-between"),
        ),
        ("wrap items\nno", "wrap items", json!("nowrap")),
    ] {
        let p = intent::plan(source).unwrap_or_else(|e| panic!("{source}: {e:?}"));
        assert_eq!(p.style.properties.get(name), Some(&expected), "{source}");
        let b = emit::build(source).unwrap_or_else(|e| panic!("{source}: {e:?}"));
        #[cfg(feature = "browser")]
        assert_eq!(b.verification["status"], "verified");
        #[cfg(not(feature = "browser"))]
        assert_eq!(b.verification["status"], "validated");
    }
    assert_eq!(properties::catalog().as_array().unwrap().len(), 10);
}
#[test]
fn properties_compose_and_refine_without_losing_other_intent() {
    let source="Create a page with heading \"Hello\" and background navy; Padding 24 px; font size 20; content gap 12px; font weight bold; layout horizontal; align items center";
    let p = intent::plan(source).unwrap();
    assert_eq!(p.style.properties.len(), 6);
    let Resolution::Ready { prompt } =
        revision::resolve(source, "make the padding 32px and font size 22").unwrap()
    else {
        panic!("Expected ready")
    };
    let next = intent::plan(&prompt).unwrap();
    assert_eq!(next.style.properties["padding"], 32);
    assert_eq!(next.style.properties["font size"], 22);
    assert_eq!(next.style.properties["layout"], "row");
    assert_eq!(next.elements[0].element, p.elements[0].element);
    let b = emit::build(&prompt).unwrap();
    #[cfg(feature = "browser")]
    {
        let app = alpha_lang::app::App::new(b.program).unwrap();
        let v = app.response();
        assert_eq!(v["view"]["style"]["base"]["padding"], "32px");
        assert_eq!(v["view"]["style"]["compact"]["padding"], "32px");
        assert_eq!(v["view"]["style"]["base"]["font-size"], "22px");
        assert_eq!(v["view"]["style"]["base"]["flex-direction"], "row");
        let mut wrong = v.clone();
        wrong["view"]["style"]["compact"]["padding"] = json!("12px");
        assert!(alpha_lang::prompt::verification::verify_page(&next, &wrong).is_err());
    }
    #[cfg(not(feature = "browser"))]
    assert_eq!(b.verification["status"], "validated");
}
#[test]
fn unsupported_or_ambiguous_values_do_not_silently_apply() {
    for source in [
        "padding -5px",
        "padding 400px",
        "font size 6px",
        "content gap 140px",
        "font weight 999",
        "font family Arial",
        "layout diagonal",
        "layout horizontal; space 4 cm",
        "padding 4px; padding 10px",
        "create calculator; font size 20",
        "padding calc(100vh)",
        "padding 20px then execute code",
        "heading \"padding 24px\" then read file",
    ] {
        assert!(emit::build(source).is_err(), "{source}");
    }
    let p = intent::plan("heading Font Size").unwrap();
    assert_eq!(
        p.elements[0].element,
        intent::Element::Heading {
            level: 1,
            text: "Font Size".into()
        }
    );
}
