//! Typed, bounded, user-declared local record collections. No persistence or host calls.
use super::{emit, Clause, Token};
use crate::Diagnostic;
use serde_json::{json, Value};
use std::collections::BTreeSet;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Text,
    Email,
    Date,
    Checkbox,
    OptionalText,
    OptionalEmail,
    OptionalDate,
    Whole,
    Money,
    Choices(Vec<String>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub label: String,
    pub kind: Kind,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Plus,
    Minus,
    Times,
}
impl Op {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "plus" | "+" => Self::Plus,
            "minus" | "-" => Self::Minus,
            "times" | "*" => Self::Times,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::Times => "times",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    label: String,
    left: usize,
    right: usize,
    op: Op,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub title: String,
    pub fields: Vec<Field>,
    pub search: Option<usize>,
    pub total: Option<usize>,
    pub sort: Option<(usize, bool)>,
    pub export: bool,
    pub derived: Option<Derived>,
    pub(super) count: Option<(usize, String)>,
    pub(super) filter: Option<usize>,
    pub(super) conditional_total: Option<(usize, usize, String)>,
    pub(super) average: Option<usize>,
    pub(super) range: Option<usize>,
}
fn label_ok(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && s.split_whitespace().count() <= 6
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
        && s.trim() == s
}
impl Spec {
    fn derived_kind(&self) -> Option<Kind> {
        let d = self.derived.as_ref()?;
        let a = &self.fields.get(d.left)?.kind;
        let b = &self.fields.get(d.right)?.kind;
        if !matches!(a, Kind::Money | Kind::Whole) || !matches!(b, Kind::Money | Kind::Whole) {
            return None;
        }
        match d.op {
            Op::Plus | Op::Minus if a == b => Some(a.clone()),
            Op::Times if *a == Kind::Whole || *b == Kind::Whole => {
                Some(if *a == Kind::Money || *b == Kind::Money {
                    Kind::Money
                } else {
                    Kind::Whole
                })
            }
            _ => None,
        }
    }
    fn columns(&self) -> Vec<&str> {
        self.fields
            .iter()
            .map(|f| f.label.as_str())
            .chain(self.derived.iter().map(|d| d.label.as_str()))
            .collect()
    }
    fn column_kind(&self, n: usize) -> Option<Kind> {
        if n == self.fields.len() {
            self.derived_kind()
        } else {
            self.fields.get(n).map(|f| f.kind.clone())
        }
    }
    fn count_options(&self, n: usize) -> Option<Vec<&str>> {
        match &self.fields.get(n)?.kind {
            Kind::Checkbox => Some(vec!["Yes", "No"]),
            Kind::Choices(opts) => Some(opts.iter().map(String::as_str).collect()),
            _ => None,
        }
    }
    fn filter_label(&self) -> Option<String> {
        Some(format!(
            "Filter by {}",
            self.fields.get(self.filter?)?.label
        ))
    }
    pub(super) fn filter_options(&self) -> Option<Vec<String>> {
        let opts = self.count_options(self.filter?)?;
        Some(
            std::iter::once(String::new())
                .chain(opts.into_iter().map(str::to_owned))
                .collect(),
        )
    }
    fn filter_nodes(&self) -> Option<Value> {
        Some(json!(self
            .filter_options()?
            .iter()
            .map(|o| json!({
                "label": if o.is_empty() { "All values (no filter)" } else { o.as_str() },
                "value":o
            }))
            .collect::<Vec<_>>()))
    }
    fn range_labels(&self) -> Option<[String; 2]> {
        let field = self.fields.get(self.range?)?;
        Some([
            format!("From {}", field.label),
            format!("To {}", field.label),
        ])
    }
    pub fn valid(&self) -> bool {
        if !label_ok(&self.title, 80)
            || !(2..=6).contains(&self.fields.len())
            || matches!(
                self.fields[0].kind,
                Kind::OptionalText | Kind::OptionalEmail | Kind::OptionalDate
            )
        {
            return false;
        }
        let mut seen = BTreeSet::new();
        if !self.fields.iter().all(|f| {
            let reserved = [
                "add", "edit", "remove", "save", "cancel", "search", "action",
            ]
            .contains(&f.label.to_lowercase().as_str())
                || (self.sort.is_some() && f.label.eq_ignore_ascii_case("Sort"))
                || (self.export && f.label.eq_ignore_ascii_case("Export CSV"));
            label_ok(&f.label, 48)
                && !reserved
                && seen.insert(f.label.to_lowercase())
                && match &f.kind {
                    Kind::Choices(opts) => {
                        (2..=8).contains(&opts.len())
                            && opts.iter().all(|o| label_ok(o, 48))
                            && opts
                                .iter()
                                .map(|o| o.to_lowercase())
                                .collect::<BTreeSet<_>>()
                                .len()
                                == opts.len()
                    }
                    _ => true,
                }
        }) {
            return false;
        }
        if let Some(d) = &self.derived {
            if !label_ok(&d.label, 48)
                || !seen.insert(d.label.to_lowercase())
                || [
                    "add",
                    "edit",
                    "remove",
                    "save",
                    "cancel",
                    "search",
                    "sort",
                    "action",
                    "export csv",
                ]
                .contains(&d.label.to_lowercase().as_str())
                || self.derived_kind().is_none()
            {
                return false;
            }
        }
        if self.filter.is_some() {
            let Some(label) = self.filter_label() else {
                return false;
            };
            if self.filter_options().is_none()
                || self
                    .columns()
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(&label))
            {
                return false;
            }
        }
        if let Some(n) = self.range {
            if !matches!(
                self.fields.get(n).map(|f| &f.kind),
                Some(Kind::Date | Kind::OptionalDate)
            ) {
                return false;
            }
            let labels = self.range_labels().unwrap();
            if labels
                .iter()
                .any(|label| self.columns().iter().any(|f| f.eq_ignore_ascii_case(label)))
            {
                return false;
            }
        }
        self.count.as_ref().is_none_or(|(n, value)| {
            self.count_options(*n)
                .is_some_and(|opts| opts.contains(&value.as_str()))
        }) && self
            .conditional_total
            .as_ref()
            .is_none_or(|(n, condition, value)| {
                matches!(self.column_kind(*n), Some(Kind::Whole | Kind::Money))
                    && self
                        .count_options(*condition)
                        .is_some_and(|opts| opts.contains(&value.as_str()))
            })
            && self.average.is_none_or(|n| {
                matches!(
                    self.fields.get(n).map(|f| &f.kind),
                    Some(Kind::Whole | Kind::Money)
                )
            })
            && self.sort.is_none_or(|(n, _)| self.column_kind(n).is_some())
            && self.search.is_none_or(|n| n < self.fields.len())
            && self
                .total
                .is_none_or(|n| matches!(self.column_kind(n), Some(Kind::Whole | Kind::Money)))
    }
    pub fn decode(s: &str, line: usize) -> Result<Self, Diagnostic> {
        let bad = || Diagnostic::new(line, "Invalid or noncanonical local record schema");
        let raw: Value = serde_json::from_str(s).map_err(|_| bad())?;
        if raw.as_object().is_none_or(|o| !(4..=12).contains(&o.len())) {
            return Err(bad());
        }
        let index = |v: &Value| -> Option<Option<usize>> {
            if v.is_null() {
                Some(None)
            } else {
                Some(Some(usize::try_from(v.as_u64()?).ok()?))
            }
        };
        let fields = raw["fields"]
            .as_array()
            .ok_or_else(bad)?
            .iter()
            .map(|f| -> Option<Field> {
                if f.as_object()?.len() != 2 {
                    return None;
                }
                let kind = match f["kind"].as_str() {
                    Some("text") => Kind::Text,
                    Some("email") => Kind::Email,
                    Some("date") => Kind::Date,
                    Some("checkbox") => Kind::Checkbox,
                    Some("optional_text") => Kind::OptionalText,
                    Some("optional_email") => Kind::OptionalEmail,
                    Some("optional_date") => Kind::OptionalDate,
                    Some("whole") => Kind::Whole,
                    Some("money") => Kind::Money,
                    None if f["kind"].as_object()?.len() == 1 => Kind::Choices(
                        f["kind"]["choices"]
                            .as_array()?
                            .iter()
                            .map(|o| o.as_str().map(str::to_owned))
                            .collect::<Option<Vec<_>>>()?,
                    ),
                    _ => return None,
                };
                Some(Field {
                    label: f["label"].as_str()?.into(),
                    kind,
                })
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(bad)?;
        let v = Self {
            title: raw["title"].as_str().ok_or_else(bad)?.into(),
            fields,
            search: index(raw.get("search").ok_or_else(bad)?).ok_or_else(bad)?,
            total: index(raw.get("total").ok_or_else(bad)?).ok_or_else(bad)?,
            sort: if let Some(v) = raw.get("sort") {
                let arr = v.as_array().ok_or_else(bad)?;
                if arr.len() != 2 {
                    return Err(bad());
                }
                Some((
                    usize::try_from(arr[0].as_u64().ok_or_else(bad)?).map_err(|_| bad())?,
                    arr[1].as_bool().ok_or_else(bad)?,
                ))
            } else {
                None
            },
            export: if let Some(v) = raw.get("export") {
                v.as_bool().ok_or_else(bad)?
            } else {
                false
            },
            range: if let Some(v) = raw.get("range") {
                Some(usize::try_from(v.as_u64().ok_or_else(bad)?).map_err(|_| bad())?)
            } else {
                None
            },
            filter: if let Some(v) = raw.get("filter") {
                Some(usize::try_from(v.as_u64().ok_or_else(bad)?).map_err(|_| bad())?)
            } else {
                None
            },
            count: if let Some(v) = raw.get("count") {
                let arr = v.as_array().ok_or_else(bad)?;
                if arr.len() != 2 {
                    return Err(bad());
                }
                Some((
                    usize::try_from(arr[0].as_u64().ok_or_else(bad)?).map_err(|_| bad())?,
                    arr[1].as_str().ok_or_else(bad)?.to_owned(),
                ))
            } else {
                None
            },
            conditional_total: if let Some(v) = raw.get("conditional_total") {
                let a = v.as_array().ok_or_else(bad)?;
                if a.len() != 3 {
                    return Err(bad());
                }
                Some((
                    usize::try_from(a[0].as_u64().ok_or_else(bad)?).map_err(|_| bad())?,
                    usize::try_from(a[1].as_u64().ok_or_else(bad)?).map_err(|_| bad())?,
                    a[2].as_str().ok_or_else(bad)?.to_owned(),
                ))
            } else {
                None
            },
            average: if let Some(v) = raw.get("average") {
                Some(usize::try_from(v.as_u64().ok_or_else(bad)?).map_err(|_| bad())?)
            } else {
                None
            },
            derived: if let Some(v) = raw.get("derived") {
                Some(Derived {
                    label: v["label"].as_str().ok_or_else(bad)?.into(),
                    left: usize::try_from(v["left"].as_u64().ok_or_else(bad)?)
                        .map_err(|_| bad())?,
                    right: usize::try_from(v["right"].as_u64().ok_or_else(bad)?)
                        .map_err(|_| bad())?,
                    op: Op::parse(v["op"].as_str().ok_or_else(bad)?).ok_or_else(bad)?,
                })
            } else {
                None
            },
        };
        if !v.valid() || v.canonical() != s {
            return Err(bad());
        }
        Ok(v)
    }
    pub fn canonical(&self) -> String {
        let fields=self.fields.iter().map(|f|json!({"label":f.label,"kind":match &f.kind{Kind::Text=>json!("text"),Kind::Email=>json!("email"),Kind::Date=>json!("date"),Kind::Checkbox=>json!("checkbox"),Kind::OptionalText=>json!("optional_text"),Kind::OptionalEmail=>json!("optional_email"),Kind::OptionalDate=>json!("optional_date"),Kind::Whole=>json!("whole"),Kind::Money=>json!("money"),Kind::Choices(opts)=>json!({"choices":opts})}})).collect::<Vec<_>>();
        let mut value =
            json!({"title":self.title,"fields":fields,"search":self.search,"total":self.total});
        if let Some((n, desc)) = self.sort {
            value["sort"] = json!([n, desc]);
        }
        if self.export {
            value["export"] = json!(true);
        }
        if let Some(d) = &self.derived {
            value["derived"] =
                json!({"label":d.label,"left":d.left,"right":d.right,"op":d.op.name()});
        }
        if let Some((n, value_text)) = &self.count {
            value["count"] = json!([n, value_text]);
        }
        if let Some(n) = self.filter {
            value["filter"] = json!(n);
        }
        if let Some(n) = self.range {
            value["range"] = json!(n);
        }
        if let Some((n, condition, expected)) = &self.conditional_total {
            value["conditional_total"] = json!([n, condition, expected]);
        }
        if let Some(n) = self.average {
            value["average"] = json!(n);
        }
        value.to_string()
    }
}
// Only a narrowly declared named record collection, not a general instruction classifier.
fn header(ts: &[Token]) -> Option<(String, usize)> {
    let ks = ts.iter().map(Token::key).collect::<Vec<_>>();
    let at = |n: usize, phrase: &[&str]| {
        ks.get(n..n + phrase.len())
            .is_some_and(|words| words.iter().zip(phrase).all(|(a, b)| a == b))
    };
    let mut p = match ks.first()?.as_str() {
        "create" | "make" | "build" => 1,
        "i" if matches!(ks.get(1)?.as_str(), "need" | "want") => 2,
        "keep" => 0,
        "a" | "an" | "local" | "offline" => 0,
        _ => return None,
    };
    if at(p, &["to", "keep", "track", "of"]) {
        p += 1;
    }
    let tracking = at(p, &["keep", "track", "of"]);
    if tracking {
        p += 3;
    }
    let bare = p == 0;
    if matches!(ks.get(p)?.as_str(), "a" | "an" | "the") {
        p += 1;
    }
    let mut local = false;
    for _ in 0..2 {
        match ks.get(p).map(String::as_str) {
            Some("local" | "offline") if !local => {
                local = true;
                p += 1;
            }
            Some("simple") => p += 1,
            _ => break,
        }
    }
    let collection = |s: &str| {
        [
            "tracker",
            "register",
            "directory",
            "list",
            "sheet",
            "manager",
            "log",
        ]
        .contains(&s)
    };
    let marker = (p + 1..ks.len()).find(|n| {
        matches!(ks[*n].as_str(), "with" | "fields")
            || at(*n, &["where", "i", "can", "enter"])
            || at(*n, &["where", "users", "can", "enter"])
    })?;
    if ts[..=marker].iter().any(|t| t.quoted) {
        return None;
    }
    let mut end = marker;
    if matches!(ks.get(end.checked_sub(1)?)?.as_str(), "locally" | "offline") {
        local = true;
        end -= 1;
    }
    let typed_declaration = ts[marker + 1..]
        .iter()
        .any(|t| !t.quoted && t.text.starts_with('('));
    if (tracking && !local) || (bare && !local && !typed_declaration) {
        return None;
    }
    if end <= p {
        return None;
    }
    // A declared subject is not a hidden operation. Internal punctuation is
    // also not a separator: only the explicit final field marker is structural.
    let name = |i: usize| {
        if i + 1 == end {
            ts[i].text.trim_end_matches([',', '.']).to_owned()
        } else {
            ts[i].text.clone()
        }
    };
    let safe_subject = |start: usize, end: usize| {
        start < end
            && ks[start..end].iter().all(|w| {
                ![
                    "send", "upload", "delete", "execute", "run", "email", "publish", "sync",
                    "and", "then", "to", "with", "where", "from",
                ]
                .contains(&w.as_str())
            })
    };
    let title = if tracking {
        safe_subject(p, end).then_some(())?;
        format!(
            "{} tracker",
            (p..end).map(name).collect::<Vec<_>>().join(" ")
        )
    } else if collection(&ks[end - 1]) {
        if p + 1 == end {
            // A generic collection still needs a fully specified typed schema.
            format!("Local {}", name(p))
        } else {
            safe_subject(p, end - 1).then_some(())?;
            (p..end).map(name).collect::<Vec<_>>().join(" ")
        }
    } else if collection(&ks[p]) && matches!(ks.get(p + 1)?.as_str(), "of" | "for") {
        let start = p + 2 + usize::from(ks.get(p + 2).is_some_and(|s| s == "my" || s == "the"));
        safe_subject(start, end).then_some(())?;
        format!(
            "{} {}",
            (start..end).map(name).collect::<Vec<_>>().join(" "),
            name(p)
        )
    } else {
        return None;
    };
    if !label_ok(&title, 80) {
        return None;
    }
    Some((
        title,
        if ks[marker] == "fields" {
            marker
        } else if ks[marker] == "where" {
            marker + 4
        } else {
            marker + 1
        },
    ))
}
pub fn recognizes(ts: &[Token]) -> bool {
    header(ts).is_some()
}
// Split fields by top-level comma/and. Parenthesized choices stay one field.
fn split_fields(s: &str) -> Option<Vec<String>> {
    let mut out = vec![];
    let mut depth = 0;
    let mut cur = String::new();
    let mut rest = s.trim();
    while !rest.is_empty() {
        let c = rest.chars().next()?;
        if depth == 0
            && rest
                .get(..5)
                .is_some_and(|v| v.eq_ignore_ascii_case(" and "))
        {
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string())
            }
            cur.clear();
            rest = &rest[5..];
            continue;
        }
        if depth == 0 && c == ',' {
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string())
            }
            cur.clear();
            rest = &rest[1..];
            rest = rest.trim_start();
            if rest
                .get(..4)
                .is_some_and(|v| v.eq_ignore_ascii_case("and "))
            {
                rest = &rest[4..]
            }
            continue;
        }
        if c == '(' {
            depth += 1;
            if depth > 1 {
                return None;
            }
        } else if c == ')' {
            if depth == 0 {
                return None;
            }
            depth -= 1
        }
        cur.push(c);
        rest = &rest[c.len_utf8()..];
    }
    if depth != 0 {
        return None;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string())
    }
    Some(out)
}
fn parse_field(s: &str) -> Option<Field> {
    let s = if let Some((article, rest)) = s.split_once(' ') {
        if article == "a" || article == "an" {
            rest.trim_start()
        } else {
            s
        }
    } else {
        s
    };
    let (name, kind) = if let Some((n, t)) = s.split_once('(') {
        let t = t.strip_suffix(')')?.trim();
        let lower = t.to_ascii_lowercase();
        let kind = match lower.as_str() {
            "text" => Kind::Text,
            "email" => Kind::Email,
            "date" => Kind::Date,
            "checkbox" | "boolean" => Kind::Checkbox,
            "optional text" => Kind::OptionalText,
            "optional email" => Kind::OptionalEmail,
            "optional date" => Kind::OptionalDate,
            "whole number" | "integer" | "number" => Kind::Whole,
            "money" => Kind::Money,
            _ if lower.starts_with("choices ") => {
                let opts = regex::Regex::new(r"(?i)\s+(?:or|and)\s+")
                    .ok()?
                    .replace_all(&t[8..], ", ");
                Kind::Choices(opts.split(',').map(|s| s.trim().to_string()).collect())
            }
            _ => return None,
        };
        (n.trim(), kind)
    } else {
        (s.trim(), Kind::Text)
    };
    // Unquoted field declarations are labels, not arbitrary prose instructions.
    if name.split_whitespace().any(|w| {
        [
            "send",
            "run",
            "upload",
            "webhook",
            "execute",
            "persist",
            "external",
            "cloud",
            "delete",
            "automatically",
            "default",
            "unique",
            "exactly",
            "calculate",
            "calculated",
            "show",
            "search",
            "allow",
            "add",
            "edit",
            "remove",
            "let",
            "me",
            "each",
            "record",
            "to",
            "by",
            "with",
            "of",
        ]
        .contains(&w.to_ascii_lowercase().as_str())
    }) {
        return None;
    }
    Some(Field {
        label: name.into(),
        kind,
    })
}
fn match_column(words: &[String], labels: &[&str]) -> Option<(usize, usize)> {
    labels
        .iter()
        .enumerate()
        .filter_map(|(n, f)| {
            let label = f.to_ascii_lowercase();
            let parts = label
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            if words
                .first()
                .is_some_and(|w| w.strip_prefix('\0') == Some(label.as_str()))
            {
                Some((n, 1))
            } else {
                words.starts_with(&parts).then_some((n, parts.len()))
            }
        })
        .max_by_key(|(_, len)| *len)
}
fn starts_words(words: &[String], prefix: &[&str]) -> bool {
    words
        .get(..prefix.len())
        .is_some_and(|part| part.iter().zip(prefix).all(|(a, b)| a == b))
}
pub fn parse(c: &Clause) -> Option<Clause> {
    let (title, start) = header(&c.tokens)?;
    let mut fields = vec![];
    let mut quoted_labels = vec![];
    let mut tail_idx = None;
    let mut depth = 0;
    let mut pos = start;
    if c.tokens.get(pos)?.key() == "fields" {
        pos += 1;
    }
    for (n, t) in c.tokens.iter().enumerate().skip(pos) {
        if t.quoted {
            if depth != 0 || !label_ok(&t.text, 48) {
                return None;
            }
            fields.push(format!("\0quoted{}", quoted_labels.len()));
            quoted_labels.push(t.text.clone());
            continue;
        }
        let key = t.key();
        let action_intro = key == "with"
            && c.tokens
                .get(n.wrapping_sub(1))
                .is_some_and(|prev| prev.key() == "fields")
            && c.tokens.get(n + 1).is_some_and(|next| {
                ["add", "edit", "remove", "delete"].contains(&next.key().as_str())
            });
        let new_operation = c.tokens.get(n + 1).is_some_and(|next| {
            !next.quoted
                && ((matches!(key.as_str(), "sort" | "filter") && next.key() == "by")
                    || ((key == "export" || key == "download") && next.key() == "csv"))
        });
        if depth == 0
            && (action_intro
                || new_operation
                || [
                    "let",
                    "allow",
                    "add",
                    "adding",
                    "edit",
                    "editing",
                    "remove",
                    "removing",
                    "delete",
                    "deleting",
                    "search",
                    "find",
                    "finding",
                    "show",
                    "see",
                    "sum",
                    "total",
                    "display",
                    "calculate",
                    "calculated",
                    "compute",
                    "derive",
                ]
                .contains(&key.as_str()))
        {
            tail_idx = Some(n);
            break;
        }
        depth += t.text.matches('(').count() as i32 - t.text.matches(')').count() as i32;
        if depth < 0 {
            return None;
        }
        fields.push(t.text.clone());
        if depth == 0 && t.text.ends_with('.') {
            tail_idx = Some(n + 1);
            break;
        }
    }
    let tail_idx = tail_idx?;
    if depth != 0 || tail_idx >= c.tokens.len() {
        return None;
    }
    let raw = fields.join(" ");
    let raw = raw.trim().trim_end_matches(['.', ',']).trim();
    let raw = if raw.to_ascii_lowercase().ends_with(" fields") {
        raw[..raw.len() - 7].trim()
    } else {
        raw
    };
    let mut fs = split_fields(raw)?
        .iter()
        .map(|s| parse_field(s))
        .collect::<Option<Vec<_>>>()?;
    for field in &mut fs {
        if let Some(n) = field
            .label
            .strip_prefix('\0')
            .and_then(|v| v.strip_prefix("quoted"))
            .and_then(|v| v.parse::<usize>().ok())
        {
            field.label = quoted_labels.get(n)?.clone();
        }
    }
    let mut spec = Spec {
        title,
        fields: fs,
        search: None,
        total: None,
        sort: None,
        export: false,
        derived: None,
        count: None,
        conditional_total: None,
        average: None,
        filter: None,
        range: None,
    };
    // Split symbolic formula delimiters without changing a quoted label,
    // ordinary hyphenated name, or any other token. This remains exactly
    // two declared fields and one of the supported binary operations.
    let tail = c.tokens[tail_idx..]
        .iter()
        .flat_map(|t| {
            if t.quoted {
                return vec![t.clone()];
            }
            t.text
                .replace('=', " = ")
                .replace('+', " + ")
                .replace('*', " * ")
                .split_whitespace()
                .map(|text| Token {
                    text: text.to_owned(),
                    quoted: false,
                })
                .collect()
        })
        .collect::<Vec<_>>();
    let raw_words = tail
        .iter()
        .filter(|t| !t.key().is_empty())
        .map(|t| {
            if t.quoted {
                t.text.clone()
            } else {
                t.text.trim_matches([',', '.', ':', '!', '?']).to_string()
            }
        })
        .collect::<Vec<_>>();
    let mut words = tail
        .iter()
        .map(|t| {
            if t.quoted {
                format!("\0{}", t.text.to_ascii_lowercase())
            } else {
                t.key()
            }
        })
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>();
    let mut verbs = 0;
    let subject: Vec<String> = spec
        .title
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .collect();
    let subject = subject.get(subject.len().checked_sub(2)?)?;
    let first_label = spec.fields.first()?.label.to_ascii_lowercase();
    let names_object = |w: &str, name: &str| {
        !name.contains(' ')
            && (w == name
                || w == format!("{name}s")
                || (name.ends_with('y') && w == format!("{}ies", &name[..name.len() - 1])))
    };
    while !words.is_empty() {
        if matches!(words[0].as_str(), "and" | "then" | "allow" | "with") {
            words.remove(0);
            if words.is_empty() {
                return None;
            }
            continue;
        }
        let prefix = [
            &["let", "me"][..],
            &["i", "should", "be", "able", "to"],
            &["i", "can"],
            &["be", "able", "to"],
        ]
        .iter()
        .find(|prefix| starts_words(&words, prefix))
        .map(|p| p.len());
        if let Some(n) = prefix {
            words.drain(..n);
            if words.is_empty() {
                return None;
            }
            continue;
        }
        if [
            "add", "adding", "enter", "edit", "editing", "update", "updating", "remove",
            "removing", "delete", "deleting",
        ]
        .contains(&words[0].as_str())
        {
            verbs += 1;
            words.remove(0);
            if words
                .first()
                .is_some_and(|w| w == "new" || w == "a" || w == "the")
            {
                words.remove(0);
                if words.is_empty() {
                    return None;
                }
            }
            if words.first().is_some_and(|w| {
                [
                    "record", "records", "row", "rows", "entry", "entries", "them", "actions",
                ]
                .contains(&w.as_str())
                    || names_object(w, subject)
                    || names_object(w, &first_label)
            }) {
                words.remove(0);
            }
            continue;
        }
        if words.starts_with(&["export".to_string(), "csv".to_string()])
            || words.starts_with(&["download".to_string(), "csv".to_string()])
        {
            if spec.export {
                return None;
            }
            spec.export = true;
            words.drain(..2);
            if words.first().is_some_and(|w| w == "button") {
                words.remove(0);
            }
            continue;
        }
        let explicit_formula = words[1..]
            .iter()
            .take_while(|w| {
                ![
                    "and",
                    "then",
                    "add",
                    "edit",
                    "remove",
                    "delete",
                    "search",
                    "show",
                    "display",
                    "calculate",
                    "compute",
                    "derive",
                    "calculated",
                ]
                .contains(&w.as_str())
            })
            .any(|w| w == "=");
        let declarative = words
            .windows(3)
            .position(|w| starts_words(w, &["column", "should", "equal"]))
            .filter(|&i| {
                let skip = usize::from(words[0] == "the");
                if i <= skip || i - skip > 6 {
                    return false;
                }
                let parts = &words[skip..i];
                // A formula declaration cannot swallow another action as its
                // column name. A quoted label is an explicit literal.
                if parts.len() == 1 && parts[0].starts_with('\0') {
                    return true;
                }
                if skip == 0 && matches!(parts[0].as_str(), "total" | "sum") {
                    return false;
                }
                !parts.iter().any(|w| {
                    w.starts_with('\0')
                        || [
                            "and",
                            "then",
                            "add",
                            "adding",
                            "edit",
                            "editing",
                            "remove",
                            "delete",
                            "upload",
                            "send",
                            "email",
                            "publish",
                            "sync",
                            "execute",
                            "run",
                            "show",
                            "see",
                            "display",
                            "search",
                            "find",
                            "filter",
                            "sort",
                            "allow",
                            "let",
                            "calculate",
                            "compute",
                            "derive",
                            "should",
                            "must",
                            "can",
                            "please",
                            "call",
                            "api",
                            "from",
                            "with",
                            "to",
                            "by",
                            "the",
                        ]
                        .contains(&w.as_str())
                })
            });
        if declarative.is_some()
            || (matches!(
                words[0].as_str(),
                "calculate" | "calculated" | "compute" | "derive"
            ) && (explicit_formula
                || words[0] == "calculated"
                || !words
                    .get(1)
                    .is_some_and(|w| w == "total" || w == "the" || w == "count" || w == "sum")))
        {
            if spec.derived.is_some() {
                return None;
            }
            let label = if let Some(n) = declarative {
                let skip = usize::from(words[0] == "the");
                if n <= skip {
                    return None;
                }
                let consumed = raw_words.len().checked_sub(words.len())?;
                let label = raw_words.get(consumed + skip..consumed + n)?.join(" ");
                words.drain(..n + 3);
                label
            } else {
                words.remove(0);
                let delimiter = words.iter().position(|w| w == "as" || w == "=")?;
                if delimiter == 0 {
                    return None;
                }
                let consumed = raw_words.len().checked_sub(words.len())?;
                let label = raw_words.get(consumed..consumed + delimiter)?.join(" ");
                words.drain(..delimiter + 1);
                label
            };
            let input_labels = spec
                .fields
                .iter()
                .map(|f| f.label.as_str())
                .collect::<Vec<_>>();
            let (left, len) = match_column(&words, &input_labels)?;
            words.drain(..len);
            let op = if starts_words(&words, &["multiplied", "by"]) {
                words.drain(..2);
                Op::Times
            } else {
                let op = Op::parse(words.first()?)?;
                words.remove(0);
                op
            };
            let (right, len) = match_column(&words, &input_labels)?;
            words.drain(..len);
            spec.derived = Some(Derived {
                label,
                left,
                right,
                op,
            });
            spec.derived_kind()?;
            continue;
        }
        let sort = starts_words(&words, &["sort", "by"]);
        let search_prefix = [
            &["search", "by"][..],
            &["find", "by"],
            &["find", "them", "by"],
            &["finding", "them", "by"],
            &["searching", "by"],
        ]
        .iter()
        .find(|p| starts_words(&words, p))
        .map(|p| p.len());
        let search = search_prefix.is_some();
        let filter =
            starts_words(&words, &["filter", "by"]) || starts_words(&words, &["filtering", "by"]);
        let direct_total = matches!(words[0].as_str(), "total" | "sum");
        let total =
            direct_total || matches!(words[0].as_str(), "show" | "display" | "calculate" | "see");
        if search || sort || filter {
            words.drain(..search_prefix.unwrap_or(2));
        } else if total {
            if !direct_total {
                words.remove(0);
                if words.first().is_some_and(|w| w == "the") {
                    words.remove(0);
                }
            }
            if words.first()? == "count" {
                if spec.count.is_some() {
                    return None;
                }
                words.remove(0);
                if !words.starts_with(&[
                    "of".to_string(),
                    "records".to_string(),
                    "where".to_string(),
                ]) {
                    return None;
                }
                words.drain(..3);
                let labels = spec
                    .fields
                    .iter()
                    .map(|f| f.label.as_str())
                    .collect::<Vec<_>>();
                let (n, len) = match_column(&words, &labels)?;
                words.drain(..len);
                if !matches!(words.first()?.as_str(), "is" | "equals") {
                    return None;
                }
                words.remove(0);
                let opts = spec.count_options(n)?;
                let (option, len) = match_column(&words, &opts)?;
                let value = opts[option].to_owned();
                words.drain(..len);
                spec.count = Some((n, value));
                continue;
            }
            if !matches!(words.first()?.as_str(), "total" | "sum") {
                return None;
            }
            words.remove(0);
            if starts_words(&words, &["up", "the"]) {
                words.drain(..2);
            } else if words
                .first()
                .is_some_and(|w| w == "of" || w == "up" || w == "the")
            {
                words.remove(0);
            }
        } else {
            return None;
        }
        let range_prefix = filter
            && words.starts_with(&["date".to_string(), "range".to_string(), "for".to_string()]);
        if range_prefix {
            words.drain(..3);
        }
        let n_and_len = match_column(&words, &spec.columns()).or_else(|| {
            // "total the quantities" binds only an unambiguous, explicitly named
            // quantity field, never a guessed numeric column.
            if !total || words.first()? != "quantities" {
                return None;
            }
            let labels = spec.columns();
            let matches = labels
                .iter()
                .enumerate()
                .filter(|(_, name)| {
                    name.eq_ignore_ascii_case("qty") || name.eq_ignore_ascii_case("quantity")
                })
                .map(|(n, _)| n)
                .collect::<Vec<_>>();
            (matches.len() == 1).then(|| (matches[0], 1))
        })?;
        let (n, len) = n_and_len;
        words.drain(..len);
        if sort {
            let desc = match words.first()?.as_str() {
                "ascending" => false,
                "descending" => true,
                _ => return None,
            };
            words.remove(0);
            if spec.sort.replace((n, desc)).is_some() {
                return None;
            }
            continue;
        }
        if filter {
            let range_suffix = words.starts_with(&["date".to_string(), "range".to_string()]);
            if range_prefix || range_suffix {
                if range_prefix && range_suffix {
                    return None;
                }
                if range_suffix {
                    words.drain(..2);
                }
                if !matches!(
                    spec.fields.get(n).map(|f| &f.kind),
                    Some(Kind::Date | Kind::OptionalDate)
                ) || spec.range.replace(n).is_some()
                {
                    return None;
                }
                continue;
            }
            spec.count_options(n)?;
            if spec.filter.replace(n).is_some() {
                return None;
            }
            continue;
        }
        let slot = if search {
            &mut spec.search
        } else {
            &mut spec.total
        };
        if slot.replace(n).is_some() {
            return None;
        }
    }
    if verbs == 0 || !spec.valid() {
        return None;
    }
    Some(Clause {
        line: c.line,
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
    })
}
fn q(s: &str) -> Result<String, Diagnostic> {
    emit::quote(s)
}
pub fn field(i: usize, s: &str) -> String {
    format!("generic{i}{s}")
}
pub fn key(i: usize, s: &str) -> String {
    format!("generic-{i}-{s}")
}
pub(super) fn draft(n: usize) -> String {
    format!("draft{n}")
}
pub(super) fn default(f: &Field) -> String {
    match &f.kind {
        Kind::Choices(opts) => opts[0].clone(),
        Kind::Checkbox => "No".into(),
        _ => String::new(),
    }
}
pub(super) fn sort_options(s: &Spec) -> Option<[String; 3]> {
    let (n, _) = s.sort?;
    Some([
        "Insertion".into(),
        format!("{} ascending", s.columns()[n]),
        format!("{} descending", s.columns()[n]),
    ])
}
pub fn initial(i: usize, s: &Spec) -> Vec<(String, Value)> {
    let mut v = vec![
        (field(i, "rows"), json!([])),
        (field(i, "next"), json!(1)),
        (field(i, "editing"), json!(0)),
        (field(i, "query"), json!("")),
        (field(i, "message"), json!("Enter a record")),
    ];
    if let Some((_, desc)) = s.sort {
        v.push((
            field(i, "sort"),
            json!(sort_options(s).unwrap()[if desc { 2 } else { 1 }]),
        ));
    }
    if s.filter.is_some() {
        v.push((field(i, "filter"), json!("")));
    }
    if s.range.is_some() {
        v.push((field(i, "rangefrom"), json!("")));
        v.push((field(i, "rangeto"), json!("")));
    }
    v.extend(
        s.fields
            .iter()
            .enumerate()
            .map(|(n, f)| (field(i, &draft(n)), json!(default(f)))),
    );
    v
}
pub const HELPERS: &str = r#"Function GENERIC_BOOL_LABEL with value as Boolean returns Text
    If value
        Return "Yes"
    Return "No"

Function GENERIC_DATE_OK with value as Text returns Boolean
    If length(regex_find("^[0-9]{4}-[0-9]{2}-[0-9]{2}$",value)) is 0
        Return false
    Let year is integer(slice(value,0,4))
    Let month is integer(slice(value,5,7))
    Let day is integer(slice(value,8,10))
    If year is 0 or month is below 1 or month is above 12 or day is below 1
        Return false
    Let limit is 31
    If contains([4,6,9,11],month)
        Set limit to 30
    If month is 2
        Set limit to 28
        If (year modulo 400 is 0) or (year modulo 4 is 0 and year modulo 100 is not 0)
            Set limit to 29
    Return day is at most limit

Function GENERIC_DATE_NUMBER with value as Text returns Integer
    Return integer(replace(value,"-",""))

Function GENERIC_RANGE_OK with lo as Text,hi as Text returns Boolean
    If lo is not "" and not GENERIC_DATE_OK(lo)
        Return false
    If hi is not "" and not GENERIC_DATE_OK(hi)
        Return false
    If lo is "" or hi is ""
        Return true
    Return GENERIC_DATE_NUMBER(lo) is at most GENERIC_DATE_NUMBER(hi)

Function GENERIC_RANGE_STATUS with lo as Text,hi as Text returns Text
    If not GENERIC_RANGE_OK(lo,hi)
        Return "Invalid date range"
    If lo is "" and hi is ""
        Return "Date range: all dates"
    Return "Date range applied"

Function GENERIC_RANGE_ROWS with rows as List,position as Integer,lo as Text,hi as Text returns List
    If not GENERIC_RANGE_OK(lo,hi)
        Return []
    If lo is "" and hi is ""
        Return rows
    Let low_num is 0
    Let high_num is 99991231
    If lo is not ""
        Set low_num to GENERIC_DATE_NUMBER(lo)
    If hi is not ""
        Set high_num to GENERIC_DATE_NUMBER(hi)
    Let result is []
    For each item in rows
        If item.values[position] is not ""
            Let value is GENERIC_DATE_NUMBER(item.values[position])
            If value is at least low_num and value is at most high_num
                Set result to append(result,item)
    Return result

Function GENERIC_FILTER with rows as List,position as Integer,choice as Text returns List
    If choice is ""
        Return rows
    Let result is []
    For each item in rows
        If item.values[position] is choice
            Set result to append(result,item)
    Return result

Function GENERIC_ROWS with rows as List,prefix as Text,remove_action as Text,edit_action as Text,query as Text,search as Integer returns List
    Let result is []
    For each item in rows
        If contains(lowercase(item.values[search]),lowercase(query))
            Let cells is []
            For each value in item.values
                Set cells to append(cells,{"kind":"table_cell","children":[{"kind":"text","text":value}]})
            Set cells to append(cells,{"kind":"table_cell","children":[{"kind":"button","key":prefix plus "remove-" plus text(item.id),"label":"Remove " plus item.values[0],"action":remove_action,"payload":item.id},{"kind":"button","key":prefix plus "edit-" plus text(item.id),"label":"Edit " plus item.values[0],"action":edit_action,"payload":item.id}]})
            Set result to append(result,{"kind":"table_row","children":cells})
    Return result

Function GENERIC_TOTAL with rows as List,position as Integer,money as Boolean returns Text
    Let total is 0
    For each item in rows
        If money
            Set total to total plus integer(decimal_op("mul",item.values[position],"100",0))
        Else
            Set total to total plus integer(item.values[position])
    Return RECORD_AMOUNT(total,money)

Function GENERIC_AVERAGE with rows as List,position as Integer,money as Boolean returns Text
    If length(rows) is 0
        Return "No records"
    Let total is 0
    For each item in rows
        If money
            Set total to total plus integer(decimal_op("mul",item.values[position],"100",0))
        Else
            Set total to total plus integer(item.values[position]) times 100
    Let count is length(rows)
    Let rounded is integer(decimal_op("div",text(total),text(count),0))
    Let rendered is RECORD_AMOUNT(rounded,true)
    If total modulo count is not 0
        Return rendered plus " (rounded to 2 decimals)"
    Return rendered

Function GENERIC_COUNT with rows as List,position as Integer,expected as Text returns Text
    Let result is 0
    For each item in rows
        If item.values[position] is expected
            Set result to result plus 1
    Return text(result)

Function GENERIC_NUMERIC with value as Text,money as Boolean returns Integer
    If money
        Return integer(decimal_op("mul",value,"100",0))
    Return integer(value)

Function GENERIC_DERIVED_ROWS with rows as List,left as Integer,right as Integer,op as Text,left_money as Boolean,right_money as Boolean returns List
    Let result is []
    For each item in rows
        Let a is GENERIC_NUMERIC(item.values[left],left_money)
        Let b is GENERIC_NUMERIC(item.values[right],right_money)
        Let value is 0
        Choose op
            When "plus"
                Set value to a plus b
            When "minus"
                Set value to a minus b
            When "times"
                Set value to a times b
        Set item.values to append(item.values,RECORD_AMOUNT(value,left_money or right_money))
        Set result to append(result,item)
    Return result

Function GENERIC_SORT_KEY with item as Map,position as Integer,kind as Text returns Any
    If kind is "money"
        Return integer(decimal_op("mul",item.values[position],"100",0))
    If kind is "whole"
        Return integer(item.values[position])
    Return lowercase(item.values[position])

Function GENERIC_ORDER with rows as List,position as Integer,kind as Text,mode as Text,descending as Text returns List
    If mode is "Insertion"
        Return rows
    Let keys is []
    For each item in rows
        Let k is GENERIC_SORT_KEY(item,position,kind)
        If not contains(keys,k)
            Set keys to append(keys,k)
    Set keys to sort(keys)
    If mode is descending
        Set keys to reverse(keys)
    Let result is []
    For each k in keys
        For each item in rows
            If GENERIC_SORT_KEY(item,position,kind) is k
                Set result to append(result,item)
    Return result

Function GENERIC_CSV_CELL with value as Text,numeric as Boolean returns Text
    If length(value) is 0
        Return "\"\""
    If not numeric and contains(["=","+","-","@","＝","＋","－","＠"],slice(value,0,1))
        Set value to "'" plus value
    Return "\"" plus replace(value,"\"","\"\"") plus "\""

Function GENERIC_CSV_ROW with values as List,numeric as List returns Text
    Let result is ""
    Let separator is ""
    Let n is 0
    For each value in values
        Set result to result plus separator plus GENERIC_CSV_CELL(value,contains(numeric,n))
        Set separator to ","
        Set n to n plus 1
    Return result plus "\r\n"

Function GENERIC_CSV with rows as List,labels as List,numeric as List returns Text
    Let result is GENERIC_CSV_ROW(labels,[])
    For each row in rows
        Set result to result plus GENERIC_CSV_ROW(row.values,numeric)
    Return result

Function GENERIC_EXPORT_OK with csv as Text returns Boolean
    If length(csv) is above 16000
        Return false
    Return length(regex_find("\\x00",csv)) is 0

Function GENERIC_EXPORT_STATUS with csv as Text returns Text
    If GENERIC_EXPORT_OK(csv)
        Return "Export includes all committed records in insertion order"
    Return "CSV exceeds the safe export limit or contains an unsupported character"

"#;
pub fn view_helper(i: usize, s: &Spec) -> Result<String, Diagnostic> {
    let mut children = vec![format!(
        "{{\"kind\":\"heading\",\"text\":{}}}",
        q(&s.title)?
    )];
    for (n, f) in s.fields.iter().enumerate() {
        let d = draft(n);
        let k = q(&key(i, &d))?;
        let label = q(&f.label)?;
        let state = field(i, &d);
        let node=match &f.kind{Kind::Checkbox=>format!("{{\"kind\":\"checkbox\",\"key\":{k},\"label\":{label},\"action\":{k},\"value\":state.{state} is \"Yes\"}}"),Kind::Choices(opts)=>format!("{{\"kind\":\"select\",\"key\":{k},\"label\":{label},\"action\":{k},\"value\":state.{state},\"options\":{}}}",emit::literal(&json!(opts.iter().map(|o|json!({"label":o,"value":o})).collect::<Vec<_>>()))?),_=>format!("{{\"kind\":\"input\",\"key\":{k},\"label\":{label},\"input_type\":{},\"action\":{k},\"value\":state.{state}}}",q(match f.kind{Kind::Email|Kind::OptionalEmail=>"email",Kind::Date|Kind::OptionalDate=>"date",_=>"text"})?)};
        children.push(node);
    }
    let add = q(&key(i, "add"))?;
    let cancel = q(&key(i, "cancel"))?;
    children.push(format!("{{\"kind\":\"button\",\"key\":{add},\"label\":RECORD_SAVE_LABEL(state.{}),\"action\":{add}}}",field(i,"editing")));
    children.push(format!("{{\"kind\":\"button\",\"key\":{cancel},\"label\":\"Cancel\",\"action\":{cancel},\"disabled\":state.{} is 0}}",field(i,"editing")));
    if s.search.is_some() {
        let k = q(&key(i, "query"))?;
        children.push(format!("{{\"kind\":\"input\",\"key\":{k},\"label\":\"Search\",\"input_type\":\"search\",\"action\":{k},\"value\":state.{}}}",field(i,"query")));
    }
    if let Some(opts) = sort_options(s) {
        let k = q(&key(i, "sort"))?;
        children.push(format!("{{\"kind\":\"select\",\"key\":{k},\"label\":\"Sort\",\"action\":{k},\"value\":state.{},\"options\":{}}}",field(i,"sort"),emit::literal(&json!(opts.iter().map(|o|json!({"label":o,"value":o})).collect::<Vec<_>>()))?));
    }
    let visible_rows = if let Some(n) = s.filter {
        let k = q(&key(i, "filter"))?;
        children.push(format!("{{\"kind\":\"select\",\"key\":{k},\"label\":{},\"action\":{k},\"value\":state.{},\"options\":{}}}",q(&s.filter_label().unwrap())?,field(i,"filter"),emit::literal(&s.filter_nodes().unwrap())?));
        format!(
            "GENERIC_FILTER(display_rows,{n},state.{})",
            field(i, "filter")
        )
    } else {
        "display_rows".to_string()
    };
    let visible_rows = if let Some(n) = s.range {
        for (suffix, label) in ["rangefrom", "rangeto"]
            .into_iter()
            .zip(s.range_labels().unwrap())
        {
            let k = q(&key(i, suffix))?;
            children.push(format!("{{\"kind\":\"input\",\"key\":{k},\"label\":{},\"input_type\":\"date\",\"action\":{k},\"value\":state.{}}}",q(&label)?,field(i,suffix)));
        }
        let lo = field(i, "rangefrom");
        let hi = field(i, "rangeto");
        children.push(format!(
            "{{\"kind\":\"status\",\"text\":GENERIC_RANGE_STATUS(state.{lo},state.{hi})}}"
        ));
        format!("GENERIC_RANGE_ROWS({visible_rows},{n},state.{lo},state.{hi})")
    } else {
        visible_rows
    };
    let ordered = if let Some((n, _)) = s.sort {
        let kind = match s.column_kind(n).expect("valid sort column") {
            Kind::Money => "money",
            Kind::Whole => "whole",
            _ => "text",
        };
        format!(
            "GENERIC_ORDER({visible_rows},{n},{},state.{},{})",
            q(kind)?,
            field(i, "sort"),
            q(&sort_options(s).unwrap()[2])?
        )
    } else {
        visible_rows
    };
    let header = json!({"kind":"table_head","children":[{"kind":"table_row","children":s.columns().into_iter().chain(["Action"]).map(|l|json!({"kind":"table_header","children":[{"kind":"text","text":l}]})).collect::<Vec<_>>()}]});
    children.push(format!("{{\"kind\":\"table\",\"children\":[{},{{\"kind\":\"table_body\",\"children\":GENERIC_ROWS({ordered},{},{},{},state.{},{})}}]}}",emit::literal(&header)?,q(&format!("generic-{i}-"))?,q(&key(i,"remove"))?,q(&key(i,"edit"))?,field(i,"query"),s.search.unwrap_or(0)));
    if let Some(n) = s.total {
        children.push(format!(
            "{{\"kind\":\"status\",\"text\":{} plus GENERIC_TOTAL(display_rows,{n},{})}}",
            q(&format!("Total {}: ", s.columns()[n]))?,
            s.column_kind(n) == Some(Kind::Money)
        ));
    }
    if let Some((n, value)) = &s.count {
        children.push(format!(
            "{{\"kind\":\"status\",\"text\":{} plus GENERIC_COUNT(display_rows,{n},{})}}",
            q(&format!("Count {} = {value}: ", s.fields[*n].label))?,
            q(value)?
        ));
    }
    if let Some((n, condition, value)) = &s.conditional_total {
        children.push(format!("{{\"kind\":\"status\",\"text\":{} plus GENERIC_TOTAL(GENERIC_FILTER(display_rows,{condition},{}),{n},{})}}",q(&format!("Total {} where {} = {value}: ",s.columns()[*n],s.fields[*condition].label))?,q(value)?,s.column_kind(*n)==Some(Kind::Money)));
    }
    if let Some(n) = s.average {
        children.push(format!(
            "{{\"kind\":\"status\",\"text\":{} plus GENERIC_AVERAGE(display_rows,{n},{})}}",
            q(&format!("Average {}: ", s.fields[n].label))?,
            s.fields[n].kind == Kind::Money
        ));
    }
    children.push(format!(
        "{{\"kind\":\"status\",\"text\":state.{}}}",
        field(i, "message")
    ));
    let mut result = format!(
        "Function GENERIC_VIEW_{i} with state as Map returns Map\n    Let children is []\n"
    );
    if let Some(d) = &s.derived {
        result.push_str(&format!(
            "    Let display_rows is GENERIC_DERIVED_ROWS(state.{},{},{},{},{},{})\n",
            field(i, "rows"),
            d.left,
            d.right,
            q(d.op.name())?,
            s.fields[d.left].kind == Kind::Money,
            s.fields[d.right].kind == Kind::Money
        ));
    } else {
        result.push_str(&format!(
            "    Let display_rows is state.{}\n",
            field(i, "rows")
        ));
    }
    for child in children {
        result.push_str(&format!("    Set children to append(children,{child})\n"));
    }
    if s.export {
        let labels = s.columns();
        let numeric = (0..labels.len())
            .filter(|n| matches!(s.column_kind(*n), Some(Kind::Money | Kind::Whole)))
            .collect::<Vec<_>>();
        result.push_str(&format!(
            "    Let csv is GENERIC_CSV(display_rows,{},{})\n",
            emit::literal(&json!(labels))?,
            emit::literal(&json!(numeric))?
        ));
        result.push_str(&format!("    If GENERIC_EXPORT_OK(csv)\n        Set children to append(children,{{\"kind\":\"local-download\",\"key\":{},\"label\":\"Export CSV\",\"filename\":\"records.csv\",\"content\":csv}})\n    Else\n        Set children to append(children,{{\"kind\":\"status\",\"text\":\"Export CSV unavailable\"}})\n",q(&key(i,"export"))?));
        result.push_str("    Set children to append(children,{\"kind\":\"status\",\"text\":GENERIC_EXPORT_STATUS(csv)})\n");
    }
    result.push_str("    Return {\"kind\":\"section\",\"children\":children}\n\n");
    Ok(result)
}
pub fn expression(i: usize) -> String {
    format!("GENERIC_VIEW_{i}(state)")
}

const EMAIL: &str = r"^[A-Za-z0-9_+\-]+(\.[A-Za-z0-9_+\-]+)*@[A-Za-z0-9]([A-Za-z0-9\-]*[A-Za-z0-9])?(\.[A-Za-z0-9]([A-Za-z0-9\-]*[A-Za-z0-9])?)+$";
const WHOLE: &str = r"^[0-9]{1,6}$";
const MONEY: &str = r"^[0-9]{1,6}(\.[0-9]{1,2})?$";
fn invalid(v: &str, f: &Field) -> Result<String, Diagnostic> {
    Ok(match &f.kind {
        Kind::Text => format!("length(trim({v})) is 0 or length(trim({v})) is above 120"),
        Kind::OptionalText=>format!("length(trim({v})) is above 120"),
        Kind::Checkbox=>format!("not contains([\"Yes\",\"No\"],{v})"),
        Kind::Date=>format!("not GENERIC_DATE_OK(trim({v}))"),
        Kind::OptionalDate=>format!("length(trim({v})) is not 0 and not GENERIC_DATE_OK(trim({v}))"),
        Kind::OptionalEmail=>format!("length(trim({v})) is above 120 or (length(trim({v})) is not 0 and length(regex_find({},trim({v}))) is 0)",q(EMAIL)?),
        Kind::Choices(opts) => format!("not contains({}, {v})", emit::literal(&json!(opts))?),
        k => format!(
            "length(trim({v})) is above 120 or length(regex_find({},trim({v}))) is 0",
            q(match k {
                Kind::Email => EMAIL,
                Kind::Whole => WHOLE,
                _ => MONEY,
            })?
        ),
    })
}
fn normalized(v: &str, f: &Field) -> String {
    match f.kind {
        Kind::Whole => format!("text(integer(trim({v})))"),
        Kind::Money => {
            format!("RECORD_AMOUNT(integer(decimal_op(\"mul\",trim({v}),\"100\",0)),true)")
        }
        Kind::Choices(_) => v.into(),
        _ => format!("trim({v})"),
    }
}
pub fn actions(i: usize, s: &Spec) -> Result<Vec<(String, String)>, Diagnostic> {
    let rows = field(i, "rows");
    let next = field(i, "next");
    let edit = field(i, "editing");
    let msg = field(i, "message");
    let mut out = vec![];
    let mut clear = vec![format!("Set state.{edit} to 0")];
    let mut restore = vec![format!("Set state.{edit} to item.id")];
    let mut conditions = vec![];
    let mut values = vec![];
    for (n, f) in s.fields.iter().enumerate() {
        let d = draft(n);
        let v = format!("state.{}", field(i, &d));
        out.push((
            key(i, &d),
            if f.kind == Kind::Checkbox {
                format!("Set {v} to GENERIC_BOOL_LABEL(event.value)")
            } else {
                format!("Set {v} to event.value")
            },
        ));
        clear.push(format!("Set {v} to {}", q(&default(f))?));
        restore.push(format!("Set {v} to item.values[{n}]"));
        conditions.push(format!("({})", invalid(&v, f)?));
        values.push(normalized(&v, f));
    }
    if s.search.is_some() {
        out.push((
            key(i, "query"),
            format!("Set state.{} to event.value", field(i, "query")),
        ));
    }
    if s.sort.is_some() {
        out.push((
            key(i, "sort"),
            format!("Set state.{} to event.value", field(i, "sort")),
        ));
    }
    if s.filter.is_some() {
        out.push((
            key(i, "filter"),
            format!("Set state.{} to event.value", field(i, "filter")),
        ));
    }
    if s.range.is_some() {
        for suffix in ["rangefrom", "rangeto"] {
            out.push((
                key(i, suffix),
                format!("Set state.{} to event.value", field(i, suffix)),
            ));
        }
    }
    let reset = |indent: &str| clear.join(&format!("\n{indent}"));
    out.push((key(i,"edit"),format!("For each item in state.{rows}\n                If item.id is event.value\n                    {}\n                    Set state.{msg} to \"Editing\"",restore.join("\n                    "))));
    out.push((
        key(i, "cancel"),
        format!(
            "{}\n            Set state.{msg} to \"Cancelled\"",
            reset("            ")
        ),
    ));
    out.push((key(i,"add"),format!("If {}\n                Set state.{msg} to \"Enter valid field values\"\n            Else\n                If state.{edit} is 0 and length(state.{rows}) is at least 40\n                    Set state.{msg} to \"Record limit reached\"\n                Else\n                    Let values is [{}]\n                    If state.{edit} is 0\n                        Set state.{rows} to append(state.{rows},{{\"id\":state.{next},\"values\":values}})\n                        Set state.{next} to state.{next} plus 1\n                        Set state.{msg} to \"Added\"\n                    Else\n                        Let updated is []\n                        For each item in state.{rows}\n                            If item.id is state.{edit}\n                                Set item.values to values\n                            Set updated to append(updated,item)\n                        Set state.{rows} to updated\n                        Set state.{msg} to \"Saved\"\n                    {}",conditions.join(" or "),values.join(","),reset("                    "))));
    out.push((key(i,"remove"),format!("Let remaining is []\n            For each item in state.{rows}\n                If item.id is not event.value\n                    Set remaining to append(remaining,item)\n            Set state.{rows} to remaining\n            If state.{edit} is event.value\n                {}\n            Set state.{msg} to \"Removed\"",reset("                "))));
    Ok(out)
}
fn value_ok(v: &str, f: &Field) -> bool {
    match &f.kind {
        Kind::Text => !v.trim().is_empty() && v.chars().count() <= 120,
        Kind::OptionalText => v.chars().count() <= 120,
        Kind::Checkbox => matches!(v, "Yes" | "No"),
        Kind::Date | Kind::OptionalDate => {
            if f.kind == Kind::OptionalDate && v.is_empty() {
                true
            } else {
                v.len() == 10
                    && !v.starts_with("0000")
                    && chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
                        .is_ok_and(|d| d.format("%Y-%m-%d").to_string() == v)
            }
        }
        Kind::OptionalEmail => {
            v.is_empty()
                || (v.chars().count() <= 120 && regex::Regex::new(EMAIL).unwrap().is_match(v))
        }
        Kind::Choices(opts) => opts.iter().any(|o| o == v),
        Kind::Email => v.chars().count() <= 120 && regex::Regex::new(EMAIL).unwrap().is_match(v),
        Kind::Whole => regex::Regex::new(WHOLE).unwrap().is_match(v),
        Kind::Money => regex::Regex::new(MONEY).unwrap().is_match(v),
    }
}
fn cents(v: &str, money: bool) -> Option<i64> {
    if !money {
        return v.parse().ok();
    }
    let (negative, v) = if let Some(s) = v.strip_prefix('-') {
        (true, s)
    } else {
        (false, v)
    };
    let (w, f) = v.split_once('.').unwrap_or((v, ""));
    let result = w
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(if f.is_empty() {
            0
        } else {
            f.parse::<i64>().ok()? * if f.len() == 1 { 10 } else { 1 }
        })?;
    Some(if negative { -result } else { result })
}
fn amount(v: i64, money: bool) -> String {
    if !money {
        return v.to_string();
    }
    let a = v.unsigned_abs();
    let sign = if v < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", a / 100, a % 100)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}
fn derive_value(s: &Spec, row: &Value) -> Option<String> {
    let d = s.derived.as_ref()?;
    let a = cents(
        row["values"][d.left].as_str()?,
        s.fields[d.left].kind == Kind::Money,
    )?;
    let b = cents(
        row["values"][d.right].as_str()?,
        s.fields[d.right].kind == Kind::Money,
    )?;
    let v = match d.op {
        Op::Plus => a.checked_add(b)?,
        Op::Minus => a.checked_sub(b)?,
        Op::Times => a.checked_mul(b)?,
    };
    Some(amount(v, s.derived_kind()? == Kind::Money))
}
pub fn verify(
    i: usize,
    s: &Spec,
    state: &Value,
    view: &Value,
    line: usize,
) -> Result<(), Diagnostic> {
    let fail = || {
        Diagnostic::new(
            line,
            "Generic record view or state does not match its typed schema",
        )
    };
    let children = view["children"].as_array().ok_or_else(fail)?;
    if children.len()
        != s.fields.len()
            + 5
            + usize::from(s.search.is_some())
            + usize::from(s.total.is_some())
            + usize::from(s.count.is_some())
            + usize::from(s.conditional_total.is_some())
            + usize::from(s.average.is_some())
            + usize::from(s.filter.is_some())
            + if s.range.is_some() { 3 } else { 0 }
            + usize::from(s.sort.is_some())
            + if s.export { 2 } else { 0 }
    {
        return Err(fail());
    }
    let rows = state[field(i, "rows")].as_array().ok_or_else(fail)?;
    let mut ids = BTreeSet::new();
    let next = state[field(i, "next")].as_i64().ok_or_else(fail)?;
    if rows.len() > 40
        || next < 1
        || view["kind"] != "section"
        || children.first().ok_or_else(fail)?["text"] != s.title
    {
        return Err(fail());
    }
    for row in rows {
        let id = row["id"].as_i64().ok_or_else(fail)?;
        let vs = row["values"].as_array().ok_or_else(fail)?;
        if id < 1
            || id >= next
            || !ids.insert(id)
            || vs.len() != s.fields.len()
            || vs
                .iter()
                .zip(&s.fields)
                .any(|(v, f)| !v.as_str().is_some_and(|v| value_ok(v, f)))
        {
            return Err(fail());
        }
    }
    let mut displayed = rows.clone();
    if s.derived.is_some() {
        for row in &mut displayed {
            let value = derive_value(s, row).ok_or_else(fail)?;
            row["values"]
                .as_array_mut()
                .ok_or_else(fail)?
                .push(json!(value));
        }
    }
    let rows = &displayed;
    for (n, f) in s.fields.iter().enumerate() {
        let node = &children[n + 1];
        let expected = if f.kind == Kind::Checkbox {
            json!(state[field(i, &draft(n))] == "Yes")
        } else {
            state[field(i, &draft(n))].clone()
        };
        if node["label"] != f.label || node["value"] != expected || node["key"] != key(i, &draft(n))
        {
            return Err(fail());
        }
        if let Kind::Choices(opts) = &f.kind {
            if node["kind"] != "select"
                || node["options"]
                    != json!(opts
                        .iter()
                        .map(|o| json!({"label":o,"value":o}))
                        .collect::<Vec<_>>())
            {
                return Err(fail());
            }
        } else if f.kind == Kind::Checkbox {
            if node["kind"] != "checkbox" {
                return Err(fail());
            }
        } else if node["kind"] != "input"
            || node["input_type"]
                != match f.kind {
                    Kind::Email | Kind::OptionalEmail => "email",
                    Kind::Date | Kind::OptionalDate => "date",
                    _ => "text",
                }
        {
            return Err(fail());
        }
    }
    let editing = state[field(i, "editing")].as_i64().ok_or_else(fail)?;
    let query = state[field(i, "query")].as_str().ok_or_else(fail)?;
    let mut p = s.fields.len() + 1;
    if (editing != 0 && !ids.contains(&editing))
        || children[p]["label"] != if editing == 0 { "Add" } else { "Save" }
        || children[p + 1]["disabled"] != json!(editing == 0)
    {
        return Err(fail());
    }
    p += 2;
    if s.search.is_some() {
        if children[p]["label"] != "Search" || children[p]["value"] != query {
            return Err(fail());
        }
        p += 1;
    } else if !query.is_empty() {
        return Err(fail());
    }
    let sort_mode = if let Some(opts) = sort_options(s) {
        let mode = state[field(i, "sort")].as_str().ok_or_else(fail)?;
        if !opts.iter().any(|o| o == mode)
            || children[p]["label"] != "Sort"
            || children[p]["value"] != mode
            || children[p]["options"]
                != json!(opts
                    .iter()
                    .map(|o| json!({"label":o,"value":o}))
                    .collect::<Vec<_>>())
        {
            return Err(fail());
        }
        p += 1;
        mode
    } else {
        "Insertion"
    };
    let filter_value = if let Some(opts) = s.filter_options() {
        let mode = state[field(i, "filter")].as_str().ok_or_else(fail)?;
        if !opts.iter().any(|o| o == mode)
            || children[p]["kind"] != "select"
            || children[p]["label"] != s.filter_label().unwrap()
            || children[p]["value"] != mode
            || children[p]["options"] != s.filter_nodes().unwrap()
        {
            return Err(fail());
        }
        p += 1;
        mode
    } else {
        ""
    };
    let (lo, hi, range_ok) = if let Some(labels) = s.range_labels() {
        let lo = state[field(i, "rangefrom")].as_str().ok_or_else(fail)?;
        let hi = state[field(i, "rangeto")].as_str().ok_or_else(fail)?;
        for (label, value) in labels.iter().zip([lo, hi]) {
            if children[p]["kind"] != "input"
                || children[p]["input_type"] != "date"
                || children[p]["label"] != *label
                || children[p]["value"] != value
            {
                return Err(fail());
            }
            p += 1;
        }
        let valid_bound = |v: &str| {
            v.is_empty()
                || (v.len() == 10
                    && !v.starts_with("0000")
                    && chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
                        .is_ok_and(|d| d.format("%Y-%m-%d").to_string() == v))
        };
        let ok = valid_bound(lo) && valid_bound(hi) && (lo.is_empty() || hi.is_empty() || lo <= hi);
        let status = if !ok {
            "Invalid date range"
        } else if lo.is_empty() && hi.is_empty() {
            "Date range: all dates"
        } else {
            "Date range applied"
        };
        if children[p]["kind"] != "status" || children[p]["text"] != status {
            return Err(fail());
        }
        p += 1;
        (lo, hi, ok)
    } else {
        ("", "", true)
    };
    let table = &children[p];
    let headers = table["children"][0]["children"][0]["children"]
        .as_array()
        .ok_or_else(fail)?;
    if headers.len() != s.columns().len() + 1
        || headers
            .iter()
            .zip(s.columns().into_iter().chain(["Action"]))
            .any(|(h, l)| h["children"][0]["text"] != l)
    {
        return Err(fail());
    }
    let mut visible = rows
        .iter()
        .filter(|r| {
            s.filter.is_none_or(|n| {
                filter_value.is_empty() || r["values"][n].as_str() == Some(filter_value)
            })
        })
        .filter(|r| {
            s.range.is_none_or(|n| {
                range_ok
                    && ((lo.is_empty() && hi.is_empty())
                        || r["values"][n].as_str().is_some_and(|v| {
                            !v.is_empty()
                                && (lo.is_empty() || v >= lo)
                                && (hi.is_empty() || v <= hi)
                        }))
            })
        })
        .filter(|r| {
            r["values"][s.search.unwrap_or(0)]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains(&query.to_lowercase())
        })
        .collect::<Vec<_>>();
    if let Some((n, _)) = s.sort {
        if sort_mode != "Insertion" {
            let desc = sort_mode == sort_options(s).unwrap()[2];
            visible.sort_by(|a, b| {
                let a = a["values"][n].as_str().unwrap();
                let b = b["values"][n].as_str().unwrap();
                let ord = match s.column_kind(n).expect("valid sort column") {
                    Kind::Money => cents(a, true).cmp(&cents(b, true)),
                    Kind::Whole => cents(a, false).cmp(&cents(b, false)),
                    _ => a.to_lowercase().cmp(&b.to_lowercase()),
                };
                if desc {
                    ord.reverse()
                } else {
                    ord
                }
            });
        }
    }
    let drawn = table["children"][1]["children"]
        .as_array()
        .ok_or_else(fail)?;
    if drawn.len() != visible.len() {
        return Err(fail());
    }
    for (row, node) in visible.into_iter().zip(drawn) {
        let cells = node["children"].as_array().ok_or_else(fail)?;
        if cells.len() != s.columns().len() + 1
            || cells
                .iter()
                .zip(row["values"].as_array().ok_or_else(fail)?)
                .any(|(node, v)| node["children"][0]["text"] != *v)
        {
            return Err(fail());
        }
        let a = &cells[s.columns().len()]["children"];
        for (n, action) in ["remove", "edit"].iter().enumerate() {
            if a[n]["key"] != format!("generic-{i}-{action}-{}", row["id"])
                || a[n]["label"]
                    != format!(
                        "{} {}",
                        if n == 0 { "Remove" } else { "Edit" },
                        row["values"][0].as_str().ok_or_else(fail)?
                    )
            {
                return Err(fail());
            }
        }
    }
    p += 1;
    if let Some(n) = s.total {
        let money = s.column_kind(n) == Some(Kind::Money);
        let total = rows
            .iter()
            .map(|r| cents(r["values"][n].as_str()?, money))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(fail)?
            .into_iter()
            .sum();
        if children[p]["text"] != format!("Total {}: {}", s.columns()[n], amount(total, money)) {
            return Err(fail());
        }
        p += 1;
    }
    if let Some((n, value)) = &s.count {
        let count = rows
            .iter()
            .filter(|r| r["values"][*n].as_str() == Some(value.as_str()))
            .count();
        if children[p]["kind"] != "status"
            || children[p]["text"] != format!("Count {} = {value}: {count}", s.fields[*n].label)
        {
            return Err(fail());
        }
        p += 1;
    }
    if let Some((n, condition, value)) = &s.conditional_total {
        let money = s.column_kind(*n) == Some(Kind::Money);
        let total = rows
            .iter()
            .filter(|r| r["values"][*condition].as_str() == Some(value.as_str()))
            .map(|r| cents(r["values"][*n].as_str()?, money))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(fail)?
            .into_iter()
            .sum();
        if children[p]["kind"] != "status"
            || children[p]["text"]
                != format!(
                    "Total {} where {} = {value}: {}",
                    s.columns()[*n],
                    s.fields[*condition].label,
                    amount(total, money)
                )
        {
            return Err(fail());
        }
        p += 1;
    }
    if let Some(n) = s.average {
        let money = s.fields[n].kind == Kind::Money;
        let result = if rows.is_empty() {
            "No records".into()
        } else {
            let total: i64 = rows
                .iter()
                .map(|r| cents(r["values"][n].as_str()?, money))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(fail)?
                .into_iter()
                .sum();
            let total = if money { total } else { total * 100 };
            let count = rows.len() as i64;
            let whole = total / count;
            let rem = total % count;
            let rounded =
                whole + i64::from(rem * 2 > count || (rem * 2 == count && whole % 2 != 0));
            let mut result = amount(rounded, true);
            if rem != 0 {
                result.push_str(" (rounded to 2 decimals)");
            }
            result
        };
        if children[p]["kind"] != "status"
            || children[p]["text"] != format!("Average {}: {result}", s.fields[n].label)
        {
            return Err(fail());
        }
        p += 1;
    }
    if children[p]["text"] != state[field(i, "message")] {
        return Err(fail());
    }
    p += 1;
    if s.export {
        let csv_cell = |v: &str, numeric: bool| {
            let prefix = if !numeric && v.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
            {
                "'"
            } else {
                ""
            };
            format!("\"{prefix}{}\"", v.replace('"', "\"\""))
        };
        let mut csv = s
            .columns()
            .into_iter()
            .map(|label| csv_cell(label, false))
            .collect::<Vec<_>>()
            .join(",")
            + "\r\n";
        for row in rows {
            csv.push_str(
                &row["values"]
                    .as_array()
                    .ok_or_else(fail)?
                    .iter()
                    .enumerate()
                    .map(|(n, v)| {
                        csv_cell(
                            v.as_str().unwrap(),
                            matches!(s.column_kind(n), Some(Kind::Money | Kind::Whole)),
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            );
            csv.push_str("\r\n");
        }
        let ok = csv.chars().count() <= 16000 && !csv.contains('\0');
        let text = if ok {
            "Export includes all committed records in insertion order"
        } else {
            "CSV exceeds the safe export limit or contains an unsupported character"
        };
        let export = &children[p];
        if ok {
            if export["kind"] != "button"
                || export["local_download"] != true
                || export["label"] != "Export CSV"
                || export["filename"] != "records.csv"
                || export["disabled"] != false
                || export["content"] != csv
            {
                return Err(fail());
            }
        } else if export["kind"] != "status" || export["text"] != "Export CSV unavailable" {
            return Err(fail());
        }
        if children[p + 1]["text"] != text {
            return Err(fail());
        }
        p += 2;
    }
    if children.len() != p {
        return Err(fail());
    }
    Ok(())
}
