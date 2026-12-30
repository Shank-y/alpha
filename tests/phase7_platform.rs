#![cfg(feature = "browser")]
use alpha_lang::{app::App, core};
use serde_json::{json, Value};
fn app(source: &str) -> App {
    App::new(core::compile(source).unwrap()).unwrap()
}
fn state(a: &App) -> Value {
    serde_json::from_str(&a.snapshot()).unwrap()
}
#[test]
fn checked_scene_input_frame_collision_and_motion() {
    let source = include_str!("../examples/apps/arena.alpha");
    let mut a = app(source);
    a.dispatch("arena", json!({"type":"key_down","key":"ArrowRight"}))
        .unwrap();
    assert_eq!(state(&a)["x"], 32);
    a.dispatch("arena", json!({"type":"pointer_down","x":60,"y":70}))
        .unwrap();
    assert_eq!(state(&a)["x"], 50);
    assert!(a
        .dispatch("arena", json!({"type":"pointer_down","x":9999,"y":0}))
        .is_err());
    assert!(a
        .dispatch("arena", json!({"type":"key_down","key":"unknown"}))
        .is_err());
    assert!(a.dispatch("loop", json!(33)).is_err());
    a.dispatch("toggle", Value::Null).unwrap();
    a.dispatch("loop", json!(33)).unwrap();
    assert_eq!(state(&a)["frames"], 1);
    assert!(a.dispatch("loop", json!(1001)).is_err());
    a.dispatch("toggle", Value::Null).unwrap();
    assert!(a.dispatch("loop", json!(33)).is_err());
    let r = app(include_str!("../examples/apps/wireframe.alpha"));
    assert_eq!(
        r.response()["view"]["children"][1]["vertices"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
    let physics=core::run(r#"Assert collide({"kind":"rect","x":0,"y":0,"w":10,"h":10},{"kind":"circle","x":8,"y":8,"r":3})
Assert not collide({"kind":"rect","x":0,"y":0,"w":10,"h":10},{"kind":"circle","x":80,"y":80,"r":3})
Show motion_step({"x":0,"y":0,"vx":2,"vy":1},0.5).x"#,&[],core::Limits::default()).unwrap();
    assert_eq!(physics.output, "1\n");
}
#[test]
fn reject_untrusted_draw_commands() {
    let prefix = r#"Function APP_INIT returns Map
    Return {}
Function APP_UPDATE with state as Map,event as Map returns Map
    Return state
Function APP_VIEW with state as Map returns Map
    Return "#;
    for view in [
        r#"{"kind":"canvas","key":"x","label":"scene","action":"go","width":90000,"height":320,"commands":[]}"#,
        r#"{"kind":"canvas","key":"x","label":"scene","action":"go","width":320,"height":320,"commands":[{"kind":"script","text":"evil"}]}"#,
        r#"{"kind":"canvas","key":"x","label":"scene","action":"go","width":320,"height":320,"commands":[{"kind":"sprite","asset":"missing","x":0,"y":0,"w":10,"h":10}]}"#,
        r#"{"kind":"scene3d","key":"x","label":"scene","action":"go","width":320,"height":320,"vertices":[[0,0,0]],"edges":[[0,1]],"yaw":0,"pitch":0,"scale":1,"color":"evil"}"#,
    ] {
        assert!(
            App::new(core::compile(&format!("{prefix}{view}")).unwrap()).is_err(),
            "{view}"
        );
    }
}
