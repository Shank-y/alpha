use alpha_lang::core::{self, library, model::Document, Limits};
use std::collections::HashSet;

fn run(source: &str) -> String {
    core::run(source, &[], Limits::default()).unwrap().output
}
fn rejects(source: &str, expected: &str) {
    let error = core::run(source, &[], Limits::default()).unwrap_err();
    assert!(error.to_string().contains(expected), "{error}");
}

#[test]
fn imported_functions_all_execute() {
    let source = r#"Import "std/math"
Import "std/text"
Import "std/data"
Show math_min(2, 6), math_max(-2, -6), math_clamp(25, 0, 20), math_average([1, 2, 3]), math_sign(-0.25)
Show text_is_blank(" \t"), text_starts_with("é家!", "é家"), text_ends_with("é家!", "家!"), text_repeat("é", 3), text_word_count("  one\tदो\nthree  ")
Let rows is [{"item": "rice", "qty": 8}, {"item": "rice", "qty": 3}, {"item": "potato", "qty": 6}]
Show data_count([1, 2, 1, 3], 1), data_unique([2, 1, 2, 3]), data_sum_field(rows, "qty"), data_group_count(rows, "item"), data_remove_nothing([nothing, 0, false, "", nothing])
"#;
    assert_eq!(run(source), "2 -2 20 2 -1\nTRUE TRUE TRUE ééé 3\n2 [2, 1, 3] 17 {\"potato\": 1, \"rice\": 2} [0, FALSE, \"\"]\n");
}

#[test]
fn library_edges_and_types() {
    assert_eq!(
        run("Import \"std/math\"\nShow math_clamp(4, 3, 3), math_sign(0), math_average([1, 2])"),
        "3 0 1.5\n"
    );
    assert_eq!(run("Import \"std/text\"\nShow text_starts_with(\"\", \"\"), text_ends_with(\"a\", \"long\"), text_starts_with(\"a\", \"long\"), text_word_count(\" \"), length(text_repeat(\"a\", 0))"), "TRUE FALSE FALSE 0 0\n");
    assert_eq!(run("Import \"std/data\"\nShow data_count([], 1), data_unique([]), data_group_count([], \"key\"), data_sum_field([], \"key\")"), "0 [] {} 0\n");
    rejects(
        "Import \"std/math\"\nShow math_average([])",
        "Average requires a nonempty list",
    );
    rejects(
        "Import \"std/math\"\nShow math_clamp(1, 8, 2)",
        "Invalid clamp bounds",
    );
    rejects(
        "Import \"std/text\"\nShow text_repeat(\"a\", -1)",
        "Repeat count must be nonnegative",
    );
    rejects(
        "Import \"std/data\"\nShow data_sum_field([{}], \"qty\")",
        "key",
    );
    rejects(
        "Import \"std/data\"\nShow data_group_count([{\"sku\": 1}], \"sku\")",
        "TEXT",
    );
    rejects(
        "Import \"std/math\"\nShow math_min(\"a\", 1)",
        "expects NUMBER",
    );
    rejects(
        "Import \"std/math\"\nShow math_min(1)",
        "expects 2 argument",
    );
    assert!(core::run(
        "Import \"std/text\"\nShow text_repeat(\"z\", 100000)",
        &[],
        Limits {
            max_steps: 100,
            ..Limits::default()
        }
    )
    .is_err());
}

#[test]
fn imports_are_explicit_bounded_and_do_not_shadow() {
    assert_eq!(
        alpha_lang::semantics::lookup_word("import"),
        Some(alpha_lang::semantics::Keyword::Import)
    );
    rejects("Show math_min(1, 2)", "unknown function");
    rejects("Import \"../secrets\"\nShow 1", "unknown library module");
    rejects(
        "Import \"std/math\"\nImport \"std/math\"\nShow 1",
        "duplicate import",
    );
    rejects("Show 1\nImport \"std/math\"", "must precede");
    rejects("Import \"std/math\" other", "exactly one");
    rejects(
        "Import \"std/math\"\nFunction math_min with a, b\n    Return a\nShow math_min(1, 2)",
        "duplicate or reserved function",
    );
    // IMPORT retains its old contextual identifier meaning when used as a binding.
    assert_eq!(run("Let import is 3\nImport = 4\nShow import"), "4\n");
    assert_eq!(run("Program \"No imports\"\nFunction math_min with a, b\n    Return a\nShow math_min(1, 2)"), "1\n");
}

#[test]
fn every_import_roundtrips_and_bytecode_is_self_contained() {
    let source = include_str!("../examples/standard-library.alpha");
    let model = Document::from_source(source).unwrap();
    let compact = model.compact();
    assert!(compact.contains("(1 j \"std/math\")"));
    let restored = Document::from_compact(&compact).unwrap();
    assert_eq!(restored.compact(), compact);
    assert_eq!(
        Document::from_source(&restored.english())
            .unwrap()
            .compact(),
        compact
    );
    assert!(restored.view().contains("Import \"std/data\""));
    let expected = run(source);
    let program = restored.compile().unwrap();
    let bytes = core::bytecode::encode(&program).unwrap();
    let decoded = core::bytecode::decode(&bytes).unwrap();
    assert_eq!(
        core::execute(&decoded, &[], Limits::default())
            .unwrap()
            .output,
        expected
    );
    let patch = format!("P1 {}\n(= 7 p (@ MATH_CLAMP 12 0 20))", model.fingerprint());
    let edited = model.patch(&patch).unwrap();
    assert!(edited.compact().contains("(1 j \"std/math\")"));
    assert!(
        core::execute(&edited.compile().unwrap(), &[], Limits::default())
            .unwrap()
            .output
            .contains("\n12\n")
    );
    assert!(model
        .patch(&format!("P1 {}\n(= 1 j \"std/data\")", model.fingerprint()))
        .is_err());
    assert!(Document::from_compact("A1 3 \"No\" (1 p 1) (2 j \"std/math\")").is_err());
    assert!(Document::from_compact("A1 3 \"No\" (1 j \"std/math\") (1 p 1)").is_err());
    assert!(Document::from_compact("A1 2 \"No\" (1 j \"outside\")").is_err());
}

#[test]
fn library_catalog_is_derived_from_valid_module_source() {
    let mut names = HashSet::new();
    for m in library::MODULES {
        assert_eq!(m.version, 1);
        assert!(names.insert(m.name.to_owned()));
        assert!(core::compile(&format!("Import {:?}", m.name)).is_ok());
        let functions = library::functions(m).unwrap();
        assert_eq!(
            functions.len(),
            match m.name {
                "std/data" => 6,
                "std/flow" => 4,
                _ => 5,
            }
        );
        for f in functions {
            assert!(!library::description(m, &f).is_empty());
            assert!(f
                .name
                .starts_with(&m.name.strip_prefix("std/").unwrap().to_ascii_uppercase()));
            assert!(names.insert(f.name));
        }
    }
    assert_eq!(names.len(), 24);
}

#[test]
fn dependencies_link_once_and_combine_existing_operations() {
    let source =
        "Import \"std/data\"\nShow data_average_field([{\"qty\": 2}, {\"qty\": 5}], \"qty\")";
    assert_eq!(run(source), "3.5\n");
    assert_eq!(run(&format!("Import \"std/math\"\n{source}")), "3.5\n");
    assert!(
        core::compile(source)
            .unwrap()
            .functions()
            .iter()
            .filter(|f| f.name() == "MATH_AVERAGE")
            .count()
            == 1
    );
}
