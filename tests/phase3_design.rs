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

#[test]
fn bounded_semantics_and_timer_events() {
    let src = include_str!("../examples/apps/gallery.alpha");
    let mut a = App::new(core::compile(src).unwrap()).unwrap();
    assert!(!a.response()["view"]["children"][7]["open"]
        .as_bool()
        .unwrap());
    a.dispatch("open", serde_json::Value::Null).unwrap();
    assert!(a.response()["view"]["children"][7]["open"]
        .as_bool()
        .unwrap());
    a.dispatch("detail", serde_json::Value::Null).unwrap();
    a.dispatch("timing", serde_json::Value::Null).unwrap();
    a.dispatch("tick", serde_json::Value::Null).unwrap();
    assert!(a.dispatch("tick", serde_json::Value::Null).is_err());
    a.dispatch("gallery", serde_json::Value::Null).unwrap();
    assert_eq!(a.response()["route"], "gallery");
    assert_eq!(a.response()["params"]["tab"], "media");
    let state: serde_json::Value = serde_json::from_str(&a.snapshot()).unwrap();
    assert_eq!(state["ticks"], 1);
    for view in [
        r#"{"kind":"image","mime":"image/svg+xml","data":"AAAA","alt":"bad"}"#,
        r#"{"kind":"image","mime":"image/png","data":"AAAA","alt":""}"#,
        r#"{"kind":"audio","mime":"audio/wav","data":"http://bad","label":"bad"}"#,
        r#"{"kind":"list","children":[{"kind":"text","text":"bad"}]}"#,
        r#"{"kind":"table_row","children":[]}"#,
        r#"{"kind":"timer","key":"t","action":"go","interval_ms":1}"#,
        r#"{"kind":"anchor","key":"x","label":"X","route":"unknown"}"#,
        r##"{"kind":"text","text":"low contrast","style":{"background":"#FFFFFF","color":"#EEEEEE"}}"##,
    ] {
        assert!(with_view(view).is_err(), "{view}");
    }
}
#[test]
fn styled_game_retains_alpha_logic() {
    let game = include_str!("../examples/apps/tictactoe-styled.alpha");
    let mut a = App::new(core::compile(game).unwrap()).unwrap();
    a.dispatch("cell-0", serde_json::Value::Null).unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&a.snapshot()).unwrap();
    assert_eq!(snapshot["board"][0], "X");
    assert_eq!(snapshot["board"][4], "O");
    let r = a.response();
    assert_eq!(
        r["view"]["children"][4]["style"]["base"]["grid-template-columns"],
        "repeat(3,minmax(0,1fr))"
    );
}

#[test]
fn ssr_renders_user_markup_as_inert_text() {
    let source = r#"Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return {"kind":"text","text":"<script>window.fixture=1</script><img src=x onerror=fixture>"}"#;
    let compiled = core::compile(source).unwrap();
    let wasm = b"\0asm\x01\0\0\0";
    let html = alpha_lang::app::bundle::build_options(
        compiled,
        wasm,
        false,
        &Default::default(),
        true,
        &Default::default(),
    )
    .unwrap();
    assert!(html.contains("&lt;script&gt;window.fixture=1&lt;/script&gt;"));
    assert!(html.contains("&lt;img src=x onerror=fixture&gt;"));
    assert!(!html.contains("<script>window.fixture=1"));
    assert!(!html.contains("<img src=x onerror=fixture>"));
}

#[test]
fn optional_expanded_is_strictly_boolean_and_button_only() {
    for expanded in [true, false] {
        let source = format!(
            r#"{{"kind":"button","key":"toggle","label":"Toggle","action":"toggle","expanded":{expanded}}}"#
        );
        let a = with_view(&source).unwrap();
        assert_eq!(a.response()["view"]["expanded"], expanded);
    }
    let a = with_view(r#"{"kind":"button","key":"x","label":"Plain","action":"go"}"#).unwrap();
    assert!(a.response()["view"].get("expanded").is_none());
    assert!(with_view(
        r#"{"kind":"button","key":"x","label":"Plain","action":"go","expanded":"false"}"#
    )
    .is_err());
    assert!(with_view(r#"{"kind":"text","text":"No","expanded":true}"#).is_err());
}

#[test]
fn ssr_preserves_declared_expanded_semantics_in_disabled_fallback() {
    let source = r#"Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return {"kind":"button","key":"toggle","label":"Toggle","action":"toggle","expanded":false}"#;
    let html = alpha_lang::app::bundle::build_options(
        core::compile(source).unwrap(),
        b"\0asm\x01\0\0\0",
        false,
        &Default::default(),
        true,
        &Default::default(),
    )
    .unwrap();
    assert!(html.contains("disabled type=\"button\" aria-expanded=\"false\""));
}
