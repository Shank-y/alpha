#![cfg(feature = "browser")]
use alpha_lang::{app::App, core};
fn with_view(view: &str) -> Result<App, alpha_lang::Diagnostic> {
    let source = format!(
        r##"Function APP_INIT returns Map
    Return {{}}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return {view}"##
    );
    App::new(core::compile(&source)?)
}
#[test]
fn typed_responsive_styles() {
    let app=with_view(r##"{"kind":"column","style":{"display":"grid","columns":3,"gap":12,"background":"#112233","color":"#FFFFFF","radius":8,"shadow":"soft","compact":{"columns":1,"padding":8},"wide":{"columns":4}},"children":[{"kind":"button","key":"x","label":"Go","action":"go","style":{"font_size":20,"transition_ms":100,"animation":"fade","animation_ms":200}}]}"##).unwrap();
    let r = app.response();
    let s = &r["view"]["style"];
    assert_eq!(
        s["base"]["grid-template-columns"],
        "repeat(3,minmax(0,1fr))"
    );
    assert_eq!(s["base"]["gap"], "12px");
    assert_eq!(
        s["compact"]["grid-template-columns"],
        "repeat(1,minmax(0,1fr))"
    );
    assert_eq!(
        s["wide"]["grid-template-columns"],
        "repeat(4,minmax(0,1fr))"
    );
    assert_eq!(
        r["view"]["children"][0]["style"]["base"]["animation-name"],
        "alpha-fade"
    );
}
#[test]
fn style_rejects_arbitrary_css() {
    for style in [
        r##"{"background":"url(https://example.com)"}"##,
        r##"{"color":"#fff;display:none"}"##,
        r##"{"padding":-1}"##,
        r##"{"columns":13}"##,
        r##"{"font_family":"url(x)"}"##,
        r##"{"unknown":"position:absolute"}"##,
        r##"{"compact":{"wide":{"columns":4}}}"##,
        r##"{"animation":"evil"}"##,
    ] {
        let v = format!(r##"{{"kind":"text","text":"hello","style":{style}}}"##);
        assert!(with_view(&v).is_err(), "{style}");
    }
}
