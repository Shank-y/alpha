use alpha_lang::{
    compile,
    encoding::WordId,
    ir::*,
    parse,
    semantics::{lookup, lookup_word, Keyword},
    vocabulary::Vocabulary,
};
use std::{collections::HashSet, io::Cursor, path::Path};
#[test]
fn encoding_known_values() {
    assert_eq!(WordId::encode("RED").unwrap().bits(), "100100010100100");
    assert_eq!(
        WordId::encode("HEADER").unwrap().bits(),
        "010000010100001001000010110010"
    );
    assert_eq!(
        WordId::from_bits("100100010100100").unwrap().decode(),
        "RED"
    );
    assert_eq!(
        WordId::encode("red").unwrap(),
        WordId::encode("RED").unwrap()
    );
    assert_ne!(WordId::encode("A").unwrap(), WordId::encode("AA").unwrap());
}
#[test]
fn exhaustive_short_no_collisions() {
    fn visit(word: &mut String, depth: usize, seen: &mut HashSet<WordId>) {
        if !word.is_empty() {
            let id = WordId::encode(word).unwrap();
            assert_eq!(id.decode(), *word);
            assert!(seen.insert(id));
        }
        if depth > 0 {
            for c in 'A'..='Z' {
                word.push(c);
                visit(word, depth - 1, seen);
                word.pop();
            }
        }
    }
    let mut seen = HashSet::new();
    visit(&mut String::new(), 3, &mut seen);
    assert_eq!(seen.len(), 18278);
}
#[test]
fn invalid_binary_rejected() {
    for b in ["", "1", "00000", "11111", "xyzzy"] {
        assert!(WordId::from_bits(b).is_err(), "{b}");
    }
    assert!(WordId::from_packed(1, vec![9]).is_err());
    assert!(WordId::encode("A-B").is_err());
}
#[test]
fn semantic_dictionary() {
    let mut set = HashSet::new();
    for &k in Keyword::ALL {
        let id = WordId::encode(k.spelling()).unwrap();
        assert!(set.insert(id.clone()));
        assert_eq!(lookup(&id), Some(k));
    }
    assert_eq!(lookup_word("red"), Some(Keyword::Red));
    assert_eq!(lookup_word("photosynthesis"), None);
}
#[test]
fn vocabulary_reversible_and_deduplicated() {
    let v = Vocabulary::from_words(["RED", "red", "Welcome", "a-b"]);
    assert_eq!(v.len(), 2);
    assert!(v.contains("red"));
    assert!(!v.contains("blue"));
    let mut bytes = Vec::new();
    v.write(&mut bytes).unwrap();
    assert_eq!(
        Vocabulary::read(Cursor::new(&bytes))
            .unwrap()
            .identities()
            .collect::<Vec<_>>(),
        v.identities().collect::<Vec<_>>()
    );
    let mut bad = bytes.clone();
    bad.push(0);
    assert!(Vocabulary::read(Cursor::new(bad)).is_err());
    assert!(Vocabulary::read(Cursor::new(&bytes[..bytes.len() - 1])).is_err());
}
#[test]
fn complete_corpus_unique_and_roundtrips() {
    let v = Vocabulary::from_directory(Path::new("dictionary/words")).unwrap();
    assert_eq!(v.len(), 346550);
    let mut seen = HashSet::with_capacity(v.len());
    for id in v.identities() {
        assert_eq!(WordId::encode(&id.decode()).unwrap(), *id);
        assert!(seen.insert(id));
    }
    let mut bytes = Vec::new();
    v.write(&mut bytes).unwrap();
    assert_eq!(bytes.as_slice(), include_bytes!("../dictionary/words.abv"));
    let r = Vocabulary::read(Cursor::new(bytes)).unwrap();
    assert_eq!(r.len(), v.len());
    assert!(v.identities().eq(r.identities()));
    assert!(r.contains("photosynthesis"));
    assert!(r.contains("header"));
}
#[test]
fn shorthand_and_explicit_are_equivalent() {
    let a = parse("PAGE 1\nHEADER RED TOP").unwrap();
    let b = parse("PAGE 1\nHEADER BACKGROUND COLOR RED POSITION TOP").unwrap();
    assert_eq!(a, b);
}
#[test]
fn flat_and_nested_scopes() {
    let p=parse("WEBSITE NAME \"WELCOME\"\nPAGE 1\nHEADER RED TOP\n    TEXT \"WELCOME नमस्ते\" WHITE CENTER\nBUTTON GREEN TEXT \"RED\"\n    TEXT COLOR WHITE").unwrap();
    assert_eq!(p.name, "WELCOME");
    assert_eq!(p.pages[0].children, vec![0, 2]);
    assert_eq!(p.components[0].children, vec![1]);
    assert_eq!(
        p.components[1].properties.text.as_deref(),
        Some("WELCOME नमस्ते")
    );
    assert_eq!(p.components[1].properties.color, Some("#ffffff"));
    assert_eq!(p.components[2].properties.text.as_deref(), Some("RED"));
    assert_eq!(p.components[2].properties.background, Some("#008000"));
}
#[test]
fn explicit_page_binding_and_navigation() {
    let p=parse("PAGE 1\nPAGE 2\nHEADER RED PAGE 1 TOP\n    TEXT \"hello\" WHITE\nBUTTON TEXT \"Go\" CLICK OPEN PAGE 1").unwrap();
    assert_eq!(p.pages[0].children, vec![0]);
    assert_eq!(p.components[0].children, vec![1]);
    assert_eq!(p.pages[1].children, vec![2]);
    assert_eq!(p.components[2].properties.open.as_deref(), Some("1"));
    assert!(parse("PAGE PAGE\nBUTTON \"go\" CLICK OPEN PAGE PAGE").is_ok());
    assert!(parse("PAGE PAGE\nPAGE 2\nHEADER RED PAGE PAGE TOP").is_ok());
}
#[test]
fn contexts_reject_invalid_commands() {
    for (source, msg) in [
        ("HEADER RED", "declare PAGE"),
        ("PAGE 1\nHEADER DIVIDE PHOTOSYNTHESIS", "DIVIDE"),
        ("PAGE 1\nHEADER RED BLUE", "duplicate"),
        (
            "PAGE 1\nBUTTON \"Go\" CLICK OPEN PAGE 2",
            "unknown navigation",
        ),
        ("PAGE 1\nTEXT WELCOME", "WELCOME"),
        ("PAGE 1\nHEADER FIXED", "FIXED requires"),
        ("PAGE 1\nBUTTON \"Go\" TOP", "not supported"),
        ("PAGE 1\nPAGE 1", "duplicate page"),
        ("PAGE 1\nHEADER COLOR \"RED\"", "known color"),
        ("PAGE 1\nHEADER RED PAGE 2", "unknown page"),
        ("PAGE 1\nTEXT \"unterminated", "unterminated"),
        ("PAGE 1\nHEADER WIDTH 0", "dimension"),
        ("PAGE 1\nBUTTON \"Go\"\n    HEADER RED", "cannot contain"),
        ("PAGE 1\n    \tTEXT \"bad\"", "spaces"),
        ("PAGE 1\nHEADER RED PAGE 1 PAGE 1", "multiple explicit"),
    ] {
        let e = parse(source).unwrap_err();
        assert!(e.message.contains(msg), "{source}\n{e}");
        assert!(e.line > 0);
    }
}
#[test]
fn render_escapes_user_content_and_is_deterministic() {
    let src = "WEBSITE NAME \"<script>\"\nPAGE 1\nTEXT \"<img src=x onerror=alert(1)>\"";
    let a = compile(src).unwrap();
    assert_eq!(a, compile(src).unwrap());
    assert!(a.contains("&lt;img"));
    assert!(!a.contains("<img"));
    assert!(a.contains("<title>&lt;script&gt;</title>"));
}
#[test]
fn literal_escapes_and_hash_comments() {
    let p = parse("PAGE HOME # comment\nTEXT \"A # B \\\"C\\\"\\nD\" WHITE").unwrap();
    assert_eq!(
        p.components[0].properties.text.as_deref(),
        Some("A # B \"C\"\nD")
    );
}
#[test]
fn dimensions_and_positions() {
    let p =
        parse("PAGE 1\nHEADER RED WIDTH 300 PX FIXED TOP HEIGHT 60\nFOOTER BLACK BOTTOM").unwrap();
    assert_eq!(p.components[0].properties.width, Some(300));
    assert_eq!(p.components[0].properties.position, Some(Position::Top));
    assert!(p.components[0].properties.fixed);
    let html = alpha_lang::render_html(&p);
    assert!(html.contains("position:fixed"));
    assert!(html.contains("height:60px"));
}
#[test]
fn sample_navigation() {
    let html = compile(include_str!("../examples/welcome.alpha")).unwrap();
    assert!(html.contains("href=\"#page-SHOP\""));
    assert!(html.contains("href=\"#page-HOME\""));
    assert!(html.contains("background-color:#ff0000"));
    assert!(html.contains("id=\"page-SHOP\" class=\"alpha-page\" hidden"));
}
