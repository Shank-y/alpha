use alpha_lang::core::{
    self,
    ir::Builtin,
    model::{Document, CATALOG},
    Limits,
};

fn output(doc: &Document) -> String {
    core::execute(&doc.compile().unwrap(), &[], Limits::default())
        .unwrap()
        .output
}
fn roundtrip(source: &str) {
    let d = Document::from_source(source).unwrap();
    let c = Document::from_compact(&d.compact()).unwrap();
    let h = Document::from_source(&c.english()).unwrap();
    assert_eq!(d.compact(), c.compact());
    assert_eq!(d.compact(), h.compact());
    assert_eq!(output(&d), output(&h));
    assert_eq!(
        output(&d),
        core::run(source, &[], Limits::default()).unwrap().output
    );
}
#[test]
fn human_and_ai_factorial() {
    let source = include_str!("../examples/factorial-simple.alpha");
    let ai = Document::from_compact(include_str!("../examples/factorial.alm")).unwrap();
    let human = Document::from_source(source).unwrap();
    assert_eq!(output(&ai), "720\n");
    assert_eq!(ai.compact(), human.compact());
    roundtrip(source);
    assert!(ai.english().contains("product of"));
    let bytes = core::bytecode::encode(&ai.compile().unwrap()).unwrap();
    let loaded = core::bytecode::decode(&bytes).unwrap();
    assert_eq!(
        core::execute(&loaded, &[], Limits::default())
            .unwrap()
            .output,
        "720\n"
    );
}
#[test]
fn arbitrary_programs_roundtrip() {
    roundtrip(include_str!("../examples/algorithms.alpha"));
    roundtrip(
        r##"Program "Mixed # @id 99"
Function calc with x as number returns number
    Return x times 2.0
Function greet
    Show "Hello"
    Return
Constant base as integer is 2
Let values is [1, 2, 3]
Let total is 0
Repeat 2 times
    Add base to total
While total below 6
    Add 1 to total
For each item in values
    If item is 2
        Continue
    Else if item is 3
        Break
    Otherwise
        Show values[0]
Subtract 1 from total
Set total to calc(total)
Call greet
Show -4, -9223372036854775808, 2.0, true, false, nothing, not (1 is 2), "a\n\"# @id 77", total
Show sum of [3, 4], product of numbers from 1 to 4
"##,
    );
}
#[test]
fn direct_model_and_targeted_edits() {
    let original =
        Document::from_compact("A1 4 \"Shop\" (1 d QTY 3) (2 d COST 20) (3 p (* QTY COST))")
            .unwrap();
    assert_eq!(output(&original), "60\n");
    let patch = format!(
        "P1 {} (= 2 d COST 25) (+ 3 p \"Done\")",
        original.fingerprint()
    );
    let changed = original.patch(&patch).unwrap();
    assert_eq!(output(&changed), "75\nDone\n");
    assert_eq!(output(&original), "60\n");
    assert!(changed.compact().contains("(1 d QTY 3)"));
    assert!(changed.compact().contains("(3 p (* QTY COST))"));
    assert!(changed.compact().contains("(4 p \"Done\")"));
    assert!(changed.patch(&patch).is_err());
    let cleaned = changed
        .patch(&format!("P1 {} (- 4)", changed.fingerprint()))
        .unwrap();
    let appended = cleaned
        .patch(&format!("P1 {} (+ 0 p 9)", cleaned.fingerprint()))
        .unwrap();
    assert!(appended.compact().contains("(5 p 9)"));
    assert_eq!(
        Document::from_source(&appended.english())
            .unwrap()
            .compact(),
        appended.compact()
    );
}
#[test]
fn invalid_models_and_patches_rejected() {
    for source in [
        "A2 2 \"x\" (1 p 1)",
        "A1 2 \"x\" (1 p 1) (1 p 2)",
        "A1 2 \"x\" (0 p 1)",
        "A1 2 \"x\" (2 p 1)",
        "A1 2 \"x\" (1 p ($ 99))",
        "A1 2 \"x\" (1 p UNKNOWN)",
        "A1 2 \"x\" (1 i true [] [])",
        "A1 2 \"x\" (1 p ($ 1))",
        "A1 2 \"x\" (1 p 1",
    ] {
        assert!(Document::from_compact(source).is_err(), "{source}");
    }
    let doc = Document::from_compact("A1 3 \"x\" (1 d X 1) (2 p X)").unwrap();
    for edit in [
        "(- 1)",
        "(= 2 p UNKNOWN)",
        "(+ 99 p 1)",
        "(= 1 i true [(2 p 1)] [])",
    ] {
        assert!(doc
            .patch(&format!("P1 {} {edit}", doc.fingerprint()))
            .is_err());
    }
    assert_eq!(output(&doc), "1\n");
}
#[test]
fn stable_ids_survive_human_changes() {
    let d = Document::from_compact("A1 10 \"x\" (2 d X 4) (7 p X)").unwrap();
    let human = d.english().replace("X is 4", "X is 9") + "Show 11\n";
    let altered = Document::from_source(&human).unwrap();
    assert!(altered.compact().contains("(2 d X 9)"));
    assert!(altered.compact().contains("(7 p X)"));
    assert!(altered.compact().contains("(10 p 11)"));
    assert_eq!(output(&altered), "9\n11\n");
    assert!(Document::from_source("Show 1 # @id 2\nShow 2 # @id 2").is_err());
}
#[test]
fn catalog_matches_runtime_and_new_builtins_are_general() {
    for &(builtin, name, _) in CATALOG {
        assert_eq!(Builtin::named(name), Some(builtin));
    }
    assert_eq!(core::run("Show product of [2, 3, 4]\nShow numbers from 3 to 5\nShow product of []\nShow numbers from 5 to 3", &[], Limits::default()).unwrap().output,"24\n[3, 4, 5]\n1\n[]\n");
}
