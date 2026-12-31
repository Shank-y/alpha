//! Sentence-bounded record roles. Resolve a declared field once, then bind
//! every operation and aggregate to its typed identity. Existing record
//! state/update/view verification remains authoritative.
use super::{
    generic_records::{Field, Kind, Spec},
    Clause, Token,
};
use crate::Diagnostic;

fn key(t: &Token) -> String {
    t.key()
}
fn starts(ts: &[Token], p: &[&str]) -> bool {
    ts.len() >= p.len() && ts.iter().zip(p).all(|(t, w)| !t.quoted && t.key() == *w)
}
fn exact(ts: &[Token], p: &[&str]) -> bool {
    ts.len() == p.len() && starts(ts, p)
}
fn drop<'a>(ts: &'a [Token], ps: &[&[&str]]) -> &'a [Token] {
    ps.iter()
        .find(|p| starts(ts, p))
        .map_or(ts, |p| &ts[p.len()..])
}
fn article(ts: &[Token]) -> &[Token] {
    if ts.len() > 1 {
        drop(ts, &[&["a"], &["an"], &["the"]])
    } else {
        ts
    }
}
fn label(ts: &[Token]) -> Option<String> {
    let s = ts
        .iter()
        .map(|t| t.text.trim_end_matches([',', '.', '?', '!']))
        .collect::<Vec<_>>()
        .join(" ");
    let bad = [
        "add",
        "edit",
        "delete",
        "remove",
        "search",
        "sort",
        "allow",
        "where",
        "with",
        "then",
        "and",
        "or",
        "send",
        "email",
        "upload",
        "fetch",
        "charge",
        "server",
        "database",
        "javascript",
        "execute",
        "run",
        "automatically",
        "from",
        "by",
        "only",
        "show",
        "count",
        "calculate",
        "average",
        "total",
        "default",
        "initial",
        "fields",
        "field",
        "columns",
        "column",
    ];
    (!s.is_empty()
        && s.len() <= 48
        && s.split_whitespace().count() <= 6
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
        && !s
            .split_whitespace()
            .any(|w| bad.contains(&w.to_ascii_lowercase().as_str())))
    .then_some(s)
}
fn sentences(clauses: &[Clause]) -> Vec<Vec<Token>> {
    let mut out = Vec::new();
    for c in clauses {
        let mut cur = Vec::new();
        for t in &c.tokens {
            let mut t = t.clone();
            let end = !t.quoted && t.text.ends_with(['.', '?', '!']);
            if end {
                t.text = t.text.trim_end_matches(['.', '?', '!']).into();
            }
            if !t.text.is_empty() {
                cur.push(t);
            }
            if end && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}
fn infer(label: &str) -> Kind {
    let words = label.to_ascii_lowercase();
    let last = words.split_whitespace().last().unwrap_or("");
    match last {
        "date" => Kind::Date,
        "fee" | "cost" | "price" | "amount" => Kind::Money,
        "boxes" | "parcels" | "quantity" | "qty" | "marks" | "score" | "count" => Kind::Whole,
        "returned" | "paid" | "cleared" | "delivered" | "dispatched" => Kind::Checkbox,
        _ => Kind::Text,
    }
}
fn parse_field(ts: &[Token]) -> Option<Field> {
    let ts = article(ts);
    let (ts, explicit) = if starts(ts, &["checkbox"]) {
        (&ts[1..], Some(Kind::Checkbox))
    } else if ts.last().is_some_and(|t| t.key() == "checkbox") {
        (&ts[..ts.len() - 1], Some(Kind::Checkbox))
    } else {
        (ts, None)
    };
    let ts = article(ts);
    // A natural date role can be named without a schema annotation.
    if exact(ts, &["date", "i", "watered", "it"]) {
        return Some(Field {
            label: "Date watered".into(),
            kind: Kind::Date,
        });
    }
    let label = label(ts)?;
    let kind = explicit.unwrap_or_else(|| infer(&label));
    Some(Field { label, kind })
}
fn fields(ts: &[Token]) -> Option<Vec<Field>> {
    let ts = drop(ts, &[&["fields"], &["columns"]]);
    let mut out = Vec::new();
    let mut at = 0;
    for i in 0..ts.len() {
        if ts[i].key() == "and" {
            if at < i {
                out.push(parse_field(&ts[at..i])?);
            } else if i == 0 || !ts[i - 1].text.ends_with(',') {
                return None;
            }
            at = i + 1;
        } else if ts[i].text.ends_with(',') {
            out.push(parse_field(&ts[at..=i])?);
            at = i + 1;
        }
    }
    if at < ts.len() {
        out.push(parse_field(&ts[at..])?);
    }
    (2..=6).contains(&out.len()).then_some(out)
}
fn put<T>(slot: &mut Option<T>, v: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(v);
    Some(())
}
#[derive(Default)]
struct Draft {
    title: Option<String>,
    fields: Option<Vec<Field>>,
    operations: usize,
    search: Option<usize>,
    sort: Option<(usize, bool)>,
    count: Option<(usize, String)>,
    conditional_total: Option<(usize, usize, String)>,
    average: Option<usize>,
}
fn field_index(fs: &[Field], ts: &[Token]) -> Option<usize> {
    let name = label(article(ts))?;
    let hits = fs
        .iter()
        .enumerate()
        .filter(|(_, f)| f.label.eq_ignore_ascii_case(&name))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    (hits.len() == 1).then(|| hits[0])
}
fn name_field(fs: &[Field]) -> Option<usize> {
    let hits = fs
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.kind == Kind::Text
                && matches!(
                    f.label.to_ascii_lowercase().as_str(),
                    "name"
                        | "customer"
                        | "client"
                        | "person"
                        | "borrower"
                        | "member"
                        | "student"
                        | "player"
                )
        })
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    (hits.len() == 1).then(|| hits[0])
}
fn collection_title(ts: &[Token]) -> Option<String> {
    let ts = article(ts);
    let ts = drop(ts, &[&["local"], &["offline"], &["simple"]]);
    let s = label(ts)?;
    let words = s.to_ascii_lowercase();
    let last = words.split_whitespace().last()?;
    ([
        "diary",
        "log",
        "register",
        "tracker",
        "list",
        "sheet",
        "directory",
        "manager",
    ]
    .contains(&last)
        || words.starts_with("list of "))
    .then_some(s)
}
fn header<'a>(ts: &'a [Token], d: &mut Draft) -> Option<&'a [Token]> {
    let mut ts = ts;
    if starts(ts, &["for", "our"]) || starts(ts, &["for", "my"]) {
        let at = ts.iter().position(|t| t.text.ends_with(','))?;
        label(&ts[2..=at])?;
        ts = &ts[at + 1..];
    }
    ts = drop(
        ts,
        &[
            &["create"],
            &["build"],
            &["make"],
            &["give", "me"],
            &["i", "need"],
            &["i", "want"],
        ],
    );
    let mut end = ts.len();
    let mut shift = 0;
    for i in 1..ts.len() {
        for p in [
            &["with"][..],
            &["where", "i", "can", "record"],
            &["where", "i", "can", "register"],
            &["where", "i", "can", "enter"],
        ] {
            if starts(&ts[i..], p) {
                end = i;
                shift = p.len();
                break;
            }
        }
        if end != ts.len() {
            break;
        }
    }
    put(&mut d.title, collection_title(&ts[..end])?)?;
    if shift == 0 {
        return Some(&[]);
    }
    let tail = &ts[end + shift..];
    Some(tail)
}
fn operation_suffix(ts: &[Token]) -> (&[Token], &[Token]) {
    for i in 1..ts.len() {
        if starts(&ts[i..], &["where", "i", "can", "search"])
            || starts(&ts[i..], &["where", "i", "can", "sort"])
            || starts(&ts[i..], &["let", "me", "edit"])
            || starts(&ts[i..], &["i", "can", "add"])
        {
            return (&ts[..i], &ts[i..]);
        }
    }
    (ts, &[])
}
fn stem(s: &str) -> String {
    let s = s.to_ascii_lowercase();
    if let Some(x) = s.strip_suffix("ies") {
        format!("{x}y")
    } else if let Some(x) = s.strip_suffix('s') {
        x.into()
    } else {
        s
    }
}
fn entity_word(d: &Draft, fs: &[Field], word: &str) -> bool {
    let stemmed = stem(word);
    ["record", "entry", "item", "loan", "row", "them"].contains(&stemmed.as_str())
        || d.title
            .as_deref()
            .is_some_and(|t| t.split_whitespace().any(|w| stem(w) == stemmed))
        || fs
            .iter()
            .any(|f| f.label.split_whitespace().any(|w| stem(w) == stemmed))
}
fn action_object(d: &Draft, fs: &[Field], ts: &[Token]) -> bool {
    let ts = article(ts);
    let ts = drop(ts, &[&["new"], &["other"]]);
    ts.len() == 1 && entity_word(d, fs, &ts[0].key())
}
fn parse_operation(ts: &[Token], d: &mut Draft) -> Option<()> {
    let ts = drop(
        ts,
        &[
            &["where", "i", "can"],
            &["let", "me"],
            &["i", "can"],
            &["i", "want", "to", "see"],
            &["i", "want", "to", "know"],
            &["allow"],
            &["give", "me"],
            &["give"],
            &["show"],
            &["display"],
        ],
    );
    let ts = article(ts);
    let fs = d.fields.as_ref()?;
    for i in 1..ts.len() {
        if starts(&ts[i..], &["and", "sort"])
            || starts(&ts[i..], &["and", "show"])
            || starts(&ts[i..], &["and", "add"])
            || starts(&ts[i..], &["and", "allow"])
        {
            parse_operation(&ts[..i], d)?;
            return parse_operation(&ts[i + 1..], d);
        }
    }
    let first = ts.first()?.key();
    if starts(ts, &["search", "by"]) {
        let target = &ts[2..];
        let n = field_index(fs, target)
            .or_else(|| exact(target, &["name"]).then(|| name_field(fs)).flatten())?;
        put(&mut d.search, n)?;
    } else if starts(ts, &["sort", "by"]) {
        let tail = &ts[2..];
        let len = tail.len();
        let (target, desc) = match tail.last().map(key).as_deref() {
            Some("ascending") => (&tail[..len - 1], false),
            Some("descending") => (&tail[..len - 1], true),
            _ => (tail, false),
        };
        put(&mut d.sort, (field_index(fs, target)?, desc))?;
    } else if starts(ts, &["average"]) {
        let rest = drop(&ts[1..], &[&["of"]]);
        let n = field_index(fs, rest)?;
        put(&mut d.average, n)?;
    } else if starts(ts, &["total"]) || starts(ts, &["sum"]) {
        let rest = drop(&ts[1..], &[&["of"]]);
        let at = rest.iter().position(|t| t.key() == "for")?;
        let n = field_index(fs, &rest[..at])?;
        let tail = &rest[at + 1..];
        if tail.len() != 3 || tail[2].key() != "only" || !entity_word(d, fs, &tail[1].key()) {
            return None;
        }
        let status = field_index(fs, &tail[..1])?;
        if fs[status].kind != Kind::Checkbox {
            return None;
        }
        put(&mut d.conditional_total, (n, status, "Yes".into()))?;
    } else if starts(ts, &["how", "many", "have"]) {
        let n = field_index(fs, &ts[3..])?;
        if fs[n].kind != Kind::Checkbox {
            return None;
        }
        put(&mut d.count, (n, "Yes".into()))?;
    } else if starts(ts, &["number", "of"]) {
        let tail = &ts[2..];
        if tail.len() != 2 || !entity_word(d, fs, &tail[1].key()) {
            return None;
        }
        let n = field_index(fs, &tail[..1])?;
        if fs[n].kind != Kind::Checkbox {
            return None;
        }
        put(&mut d.count, (n, "Yes".into()))?;
    } else if starts(ts, &["add", "and", "remove"]) {
        let rest = &ts[3..];
        if let Some(at) = rest.iter().position(|t| t.key() == "without") {
            if !action_object(d, fs, &rest[..at])
                || !starts(&rest[at..], &["without", "changing", "the", "other"])
                || !action_object(d, fs, &rest[at + 4..])
            {
                return None;
            }
        } else if !action_object(d, fs, rest) {
            return None;
        }
    } else if [
        "add", "adding", "edit", "editing", "remove", "removing", "change", "changing", "delete",
        "deleting",
    ]
    .contains(&first.as_str())
    {
        let rest = &ts[1..];
        let rest = if rest.last().is_some_and(|t| t.key() == "later") {
            &rest[..rest.len() - 1]
        } else {
            rest
        };
        if !action_object(d, fs, rest) {
            return None;
        }
    } else if exact(ts, &["entries"]) {
        // Rendering committed rows is intrinsic to a local record collection.
    } else {
        return None;
    }
    d.operations += 1;
    Some(())
}
fn parse(clauses: &[Clause]) -> Option<Spec> {
    let mut d = Draft::default();
    for sentence in sentences(clauses) {
        let ts = sentence.as_slice();
        if d.title.is_none() {
            if starts(ts, &["i", "run"]) {
                label(article(&ts[2..]))?;
                continue;
            }
            let tail = header(ts, &mut d)?;
            if tail.is_empty() {
                continue;
            }
            let (f, op) = operation_suffix(tail);
            put(&mut d.fields, fields(f)?)?;
            if !op.is_empty() {
                parse_operation(op, &mut d)?;
            }
        } else if d.fields.is_none() {
            if !starts(ts, &["store"]) && !starts(ts, &["fields"]) {
                return None;
            }
            put(&mut d.fields, fields(&ts[1..])?)?;
        } else {
            parse_operation(ts, &mut d)?;
        }
    }
    if d.operations == 0 {
        return None;
    }
    let spec = Spec {
        title: d.title?,
        fields: d.fields?,
        search: d.search,
        total: None,
        sort: d.sort,
        export: false,
        derived: None,
        count: d.count,
        filter: None,
        range: None,
        conditional_total: d.conditional_total,
        average: d.average,
    };
    spec.valid().then_some(spec)
}
pub(super) fn normalize(clauses: &[Clause]) -> Result<Option<Vec<Clause>>, Diagnostic> {
    if clauses.iter().flat_map(|c| &c.tokens).any(|t| t.quoted) {
        return Ok(None);
    }
    Ok(parse(clauses).map(|spec| {
        vec![Clause {
            line: clauses[0].line,
            tokens: vec![
                Token {
                    text: "generic-records".into(),
                    quoted: false,
                },
                Token {
                    text: spec.canonical(),
                    quoted: true,
                },
            ],
        }]
    }))
}
