//! Typed local calculators: complete English relation parsing, bounded editable
//! numeric operands, exact fixed-point arithmetic and independent view checks.
use super::{emit, Clause, Token};
use crate::Diagnostic;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Relation {
    Sum,
    Difference,
    Product,
    Split,
    Tax(u32),
    Discount(u32),
    Conversion { from: Unit, to: Unit },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Kilometres,
    Metres,
    Centimetres,
    Millimetres,
    Kilograms,
    Grams,
}
impl Unit {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "km" | "kilometre" | "kilometres" | "kilometer" | "kilometers" => Self::Kilometres,
            "m" | "metre" | "metres" | "meter" | "meters" => Self::Metres,
            "cm" | "centimetre" | "centimetres" | "centimeter" | "centimeters" => Self::Centimetres,
            "mm" | "millimetre" | "millimetres" | "millimeter" | "millimeters" => Self::Millimetres,
            "kg" | "kilogram" | "kilograms" => Self::Kilograms,
            "g" | "gram" | "grams" => Self::Grams,
            _ => return None,
        })
    }
    fn basis(self) -> (u8, i64) {
        match self {
            Self::Kilometres => (0, 1_000_000),
            Self::Metres => (0, 1000),
            Self::Centimetres => (0, 10),
            Self::Millimetres => (0, 1),
            Self::Kilograms => (1, 1000),
            Self::Grams => (1, 1),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Kilometres => "kilometres",
            Self::Metres => "metres",
            Self::Centimetres => "centimetres",
            Self::Millimetres => "millimetres",
            Self::Kilograms => "kilograms",
            Self::Grams => "grams",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub fields: Vec<String>,
    pub result: String,
    pub relation: Relation,
}
fn bad(line: usize) -> Diagnostic {
    Diagnostic::new(
        line,
        "Specify distinct calculator inputs, one bounded formula and its result",
    )
}

fn valid_label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.split_whitespace().count() <= 6
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '\'' || c == '’')
        && !s.split_whitespace().any(|w| {
            matches!(
                w.to_ascii_lowercase().as_str(),
                "and"
                    | "or"
                    | "with"
                    | "then"
                    | "show"
                    | "calculate"
                    | "display"
                    | "enter"
                    | "type"
                    | "upload"
                    | "email"
                    | "send"
                    | "execute"
                    | "run"
                    | "server"
                    | "database"
                    | "charge"
                    | "javascript"
                    | "fetch"
                    | "save"
                    | "delete"
                    | "from"
                    | "which"
                    | "that"
                    | "is"
                    | "as"
            )
        })
}
impl Spec {
    fn validate(&self, line: usize) -> Result<(), Diagnostic> {
        let two = matches!(
            self.relation,
            Relation::Sum | Relation::Difference | Relation::Product | Relation::Split
        );
        if self.fields.len() != if two { 2 } else { 1 }
            || !self.fields.iter().all(|s| valid_label(s))
            || !valid_label(&self.result)
            || self
                .fields
                .iter()
                .any(|x| x.eq_ignore_ascii_case(&self.result))
            || (two && self.fields[0].eq_ignore_ascii_case(&self.fields[1]))
        {
            return Err(bad(line));
        }
        match self.relation {
            Relation::Tax(rate) | Relation::Discount(rate) if rate > 10_000 => Err(bad(line)),
            Relation::Conversion { from, to }
                if from.basis().0 != to.basis().0
                    || from == to
                    || Unit::parse(&self.fields[0].to_ascii_lowercase()) != Some(from)
                    || Unit::parse(&self.result.to_ascii_lowercase()) != Some(to) =>
            {
                Err(bad(line))
            }
            _ => Ok(()),
        }
    }
    pub fn decode(s: &str, line: usize) -> Result<Self, Diagnostic> {
        let v: Value = serde_json::from_str(s).map_err(|_| bad(line))?;
        let parsed = (|| {
            if v.as_object()?.len() != 3 {
                return None;
            }
            let fields = v["fields"]
                .as_array()?
                .iter()
                .map(|x| x.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()?;
            let result = v["result"].as_str()?.to_owned();
            let r = &v["relation"];
            let n = r.as_object()?.len();
            let relation = match (r["kind"].as_str()?, n) {
                ("sum", 1) => Relation::Sum,
                ("difference", 1) => Relation::Difference,
                ("product", 1) => Relation::Product,
                ("split", 1) => Relation::Split,
                ("tax", 2) => Relation::Tax(u32::try_from(r["rate"].as_u64()?).ok()?),
                ("discount", 2) => Relation::Discount(u32::try_from(r["rate"].as_u64()?).ok()?),
                ("conversion", 3) => Relation::Conversion {
                    from: Unit::parse(r["from"].as_str()?)?,
                    to: Unit::parse(r["to"].as_str()?)?,
                },
                _ => return None,
            };
            Some(Self {
                fields,
                result,
                relation,
            })
        })()
        .ok_or_else(|| bad(line))?;
        parsed.validate(line)?;
        Ok(parsed)
    }
    pub fn canonical(&self) -> String {
        let r = match self.relation {
            Relation::Sum => json!({"kind":"sum"}),
            Relation::Difference => json!({"kind":"difference"}),
            Relation::Product => json!({"kind":"product"}),
            Relation::Split => json!({"kind":"split"}),
            Relation::Tax(rate) => json!({"kind":"tax","rate":rate}),
            Relation::Discount(rate) => json!({"kind":"discount","rate":rate}),
            Relation::Conversion { from, to } => {
                json!({"kind":"conversion","from":from.label(),"to":to.label()})
            }
        };
        json!({"fields":self.fields,"result":self.result,"relation":r}).to_string()
    }
}

#[derive(Default)]
struct Draft {
    fields: Option<Vec<String>>,
    result: Option<String>,
    relation: Option<Relation>,
    split_constraint: Option<String>,
}
fn put<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    if slot.is_some() {
        return None;
    }
    *slot = Some(value);
    Some(())
}
fn keys(ts: &[Token]) -> Vec<String> {
    ts.iter().map(|t| t.key()).collect()
}
fn starts(ts: &[Token], p: &[&str]) -> bool {
    ts.len() >= p.len() && ts.iter().zip(p).all(|(t, k)| !t.quoted && t.key() == *k)
}
fn drop<'a>(ts: &'a [Token], choices: &[&[&str]]) -> &'a [Token] {
    choices
        .iter()
        .find(|p| starts(ts, p))
        .map_or(ts, |p| &ts[p.len()..])
}
fn article(ts: &[Token]) -> &[Token] {
    if ts.len() > 1 {
        drop(ts, &[&["the"], &["a"], &["an"]])
    } else {
        ts
    }
}
fn label(ts: &[Token]) -> Option<String> {
    let s = article(ts)
        .iter()
        .map(|t| t.text.trim_end_matches([',', '.', '?', '!']))
        .collect::<Vec<_>>()
        .join(" ");
    valid_label(&s).then_some(s)
}
fn field_list(ts: &[Token]) -> Option<Vec<String>> {
    let mut result = Vec::new();
    let mut start = 0;
    for i in 0..=ts.len() {
        if i == ts.len() || (!ts[i].quoted && ts[i].key() == "and") {
            result.push(label(&ts[start..i])?);
            start = i + 1;
        }
    }
    (1..=2).contains(&result.len()).then_some(result)
}
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
fn sentence_segments(clauses: &[Clause]) -> Vec<Vec<Token>> {
    let mut out = Vec::new();
    for c in clauses {
        let mut cur = Vec::new();
        for t in &c.tokens {
            let mut t = t.clone();
            let end = !t.quoted && t.text.ends_with(['.', '!', '?']);
            if end {
                t.text = t.text.trim_end_matches(['.', '!', '?']).into();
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
fn split_connectors(ts: &[Token]) -> Vec<&[Token]> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..ts.len() {
        if starts(&ts[i..], &["and", "show"])
            || starts(&ts[i..], &["and", "display"])
            || starts(&ts[i..], &["and", "give", "me"])
            || starts(&ts[i..], &["then", "show"])
            || starts(&ts[i..], &["and", "reject"])
            || starts(&ts[i..], &["then", "calculate"])
        {
            out.push(&ts[start..i]);
            start = i + 1;
        }
    }
    out.push(&ts[start..]);
    out
}
fn input_fields(ts: &[Token]) -> Option<Vec<String>> {
    let ts = drop(
        ts,
        &[
            &["let", "me", "enter"],
            &["let", "me", "type"],
            &["i", "enter"],
            &["i", "type"],
            &["enter"],
            &["inputs"],
            &["input", "fields"],
            &["with", "inputs"],
        ],
    );
    field_list(ts)
}
fn parse_rate(ts: &[Token]) -> Option<(u32, usize)> {
    // Up to two fractional decimal digits, represented as basis points.
    for n in 1..=ts.len().min(5) {
        if !ts
            .get(n)
            .is_some_and(|t| matches!(t.key().as_str(), "percent" | "%"))
        {
            continue;
        }
        let words = keys(&ts[..n]);
        let value = super::math::quantity_atom(&words)?;
        if value > 100 * super::math::S || value % 10_000 != 0 {
            return None;
        }
        return Some(((value / 10_000) as u32, n + 1));
    }
    None
}
fn unit_relation(ts: &[Token]) -> Option<Spec> {
    let ts = drop(
        ts,
        &[
            &["i", "need", "a", "calculator", "to", "convert"],
            &["create", "a", "converter", "from"],
            &["make", "a", "converter", "from"],
            &["i", "need", "a", "tool", "for", "converting"],
            &["convert"],
            &["converter", "from"],
        ],
    );
    if ts.len() < 3 || !matches!(ts[1].key().as_str(), "to" | "into") {
        return None;
    }
    let from = Unit::parse(&ts[0].key())?;
    let to = Unit::parse(&ts[2].key())?;
    let tail = &ts[3..];
    if !tail.is_empty()
        && ![&["as", "i", "type"][..], &["while", "i", "type"]]
            .iter()
            .any(|p| tail.len() == p.len() && starts(tail, p))
    {
        return None;
    }
    Some(Spec {
        fields: vec![ts[0].text.clone()],
        result: to.label().into(),
        relation: Relation::Conversion { from, to },
    })
}
fn parse_formula(ts: &[Token], d: &mut Draft) -> Option<()> {
    let ts = article(drop(
        ts,
        &[&["show"], &["calculate"], &["display"], &["give", "me"]],
    ));
    let fields = d.fields.as_ref()?;
    if fields.len() != 2 {
        return None;
    }
    for i in 1..ts.len() {
        let rest = drop(
            &ts[i..],
            &[&["which", "is"], &["equal", "to"], &["is"], &["as"], &["="]],
        );
        if rest.len() == ts.len() - i {
            continue;
        }
        let result = label(&ts[..i])?;
        let rel = if starts(rest, &["the", "two", "numbers", "multiplied"]) && rest.len() == 4 {
            Relation::Product
        } else {
            let mut parsed = None;
            for j in 1..rest.len() {
                let (relation, n) = if starts(&rest[j..], &["multiplied", "by"]) {
                    (Relation::Product, 2)
                } else {
                    match rest[j].key().as_str() {
                        "times" | "*" => (Relation::Product, 1),
                        "plus" | "+" => (Relation::Sum, 1),
                        "minus" | "-" => (Relation::Difference, 1),
                        _ => continue,
                    }
                };
                let left = label(&rest[..j])?;
                let right = label(&rest[j + n..])?;
                if same(&left, &fields[0]) && same(&right, &fields[1]) {
                    parsed = Some(relation);
                    break;
                }
                if same(&left, &fields[1])
                    && same(&right, &fields[0])
                    && !matches!(relation, Relation::Difference)
                {
                    parsed = Some(relation);
                    break;
                }
            }
            parsed?
        };
        put(&mut d.relation, rel)?;
        put(&mut d.result, result)?;
        return Some(());
    }
    None
}
fn complete(ts: &[Token], p: &[&str]) -> bool {
    ts.len() == p.len() && starts(ts, p)
}
fn parse_part(mut ts: &[Token], d: &mut Draft) -> Option<()> {
    if ts.is_empty() {
        return None;
    }
    // A bounded context clause is not an executable instruction.
    if starts(ts, &["for", "my"]) || starts(ts, &["for", "our"]) {
        let at = ts.iter().position(|t| t.text.ends_with(','))?;
        label(&ts[2..=at])?;
        ts = &ts[at + 1..];
    }
    let intro = drop(
        ts,
        &[
            &["build", "a", "little", "calculator"],
            &["build", "a", "calculator"],
            &["make", "a", "small", "tool", "where"],
            &["make", "a", "calculator"],
            &["create", "a", "calculator"],
            &["a", "price", "calculator"],
            &["calculator"],
        ],
    );
    if intro.len() != ts.len() {
        if intro.is_empty() {
            return Some(());
        }
        if starts(intro, &["for"]) && label(&intro[1..]).is_some() {
            return Some(());
        }
        if starts(intro, &["with"]) {
            let tail = &intro[1..];
            let end = tail.len().checked_sub(3)?;
            if complete(&tail[end..], &["as", "editable", "values"]) {
                return put(&mut d.fields, field_list(&tail[..end])?);
            }
        }
        ts = intro;
    }
    if starts(
        ts,
        &["make", "a", "bill", "splitting", "tool", "with", "inputs"],
    ) {
        put(&mut d.relation, Relation::Split)?;
        put(&mut d.fields, field_list(&ts[7..])?)?;
        return Some(());
    }
    if complete(
        ts,
        &[
            "split", "a", "total", "amount", "equally", "among", "a", "number", "of", "guests",
        ],
    ) {
        return put(&mut d.relation, Relation::Split);
    }
    if [
        &["let", "me", "enter"][..],
        &["let", "me", "type"],
        &["i", "enter"],
        &["i", "type"],
        &["enter"],
        &["inputs"],
        &["input", "fields"],
    ]
    .iter()
    .any(|p| starts(ts, p))
    {
        return put(&mut d.fields, input_fields(ts)?);
    }
    if starts(ts, &["do", "not", "allow", "zero"]) || starts(ts, &["reject", "zero"]) {
        let rest = drop(ts, &[&["do", "not", "allow", "zero"], &["reject", "zero"]]);
        return put(&mut d.split_constraint, label(rest)?);
    }
    if complete(ts, &["it", "should", "recalculate", "while", "i", "type"])
        || complete(
            ts,
            &[
                "update", "the", "answer", "when", "i", "change", "the", "number",
            ],
        )
        || complete(ts, &["recalculate", "as", "i", "type"])
    {
        return Some(());
    }
    if let Some(spec) = unit_relation(ts) {
        put(&mut d.fields, spec.fields)?;
        put(&mut d.relation, spec.relation)?;
        return put(&mut d.result, spec.result);
    }
    if starts(ts, &["a", "price", "should", "include", "a", "tax", "of"]) {
        let rest = &ts[7..];
        let (rate, n) = parse_rate(rest)?;
        if n != rest.len() {
            return None;
        }
        return put(&mut d.relation, Relation::Tax(rate));
    }
    let out = article(drop(ts, &[&["display"], &["show"], &["give", "me"]]));
    if complete(out, &["final", "price"]) && matches!(d.relation, Some(Relation::Tax(_))) {
        return put(&mut d.result, "Final price".into());
    }
    if starts(out, &["price", "after"]) {
        let rest = article(&out[2..]);
        let (rate, n) = parse_rate(rest)?;
        if !complete(&rest[n..], &["tax"]) {
            return None;
        }
        put(&mut d.relation, Relation::Tax(rate))?;
        return put(&mut d.result, "Price after tax".into());
    }
    if starts(out, &["discounted", "price", "after", "taking", "off"]) {
        let rest = &out[5..];
        let (rate, n) = parse_rate(rest)?;
        if n != rest.len() {
            return None;
        }
        put(&mut d.relation, Relation::Discount(rate))?;
        return put(&mut d.result, "Discounted price".into());
    }
    if complete(out, &["each", "share"]) && matches!(d.relation, Some(Relation::Split)) {
        return put(&mut d.result, "Each share".into());
    }
    parse_formula(ts, d)
}
pub(super) fn normalize(clauses: &[Clause]) -> Result<Option<Vec<Clause>>, Diagnostic> {
    if clauses.iter().flat_map(|c| &c.tokens).any(|t| t.quoted) {
        return Ok(None);
    }
    let mut d = Draft::default();
    for sentence in sentence_segments(clauses) {
        for part in split_connectors(&sentence) {
            if parse_part(part, &mut d).is_none() {
                return Ok(None);
            }
        }
    }
    let (Some(fields), Some(relation)) = (d.fields, d.relation) else {
        return Ok(None);
    };
    let result = if matches!(relation, Relation::Split) {
        if fields.len() != 2
            || !fields[0].to_ascii_lowercase().contains("total")
            || !matches!(
                fields[1].to_ascii_lowercase().as_str(),
                "people" | "guests" | "persons"
            )
            || d.split_constraint
                .as_ref()
                .is_some_and(|s| !same(s, &fields[1]))
        {
            return Ok(None);
        }
        d.result.unwrap_or_else(|| "Per person".into())
    } else {
        if d.split_constraint.is_some() {
            return Ok(None);
        }
        let Some(result) = d.result else {
            return Ok(None);
        };
        result
    };
    if matches!(relation, Relation::Tax(_) | Relation::Discount(_))
        && !fields
            .first()
            .is_some_and(|s| s.to_ascii_lowercase().contains("price"))
    {
        return Ok(None);
    }
    let spec = Spec {
        fields,
        result,
        relation,
    };
    spec.validate(clauses[0].line)?;
    Ok(Some(vec![Clause {
        line: clauses[0].line,
        tokens: vec![
            Token {
                text: "numeric-calculator".into(),
                quoted: false,
            },
            Token {
                text: spec.canonical(),
                quoted: true,
            },
        ],
    }]))
}

pub fn state_key(i: usize, n: usize) -> String {
    format!("numeric{i}field{n}")
}
pub fn control_key(i: usize, n: usize) -> String {
    format!("numeric-{i}-{n}")
}
pub fn initial(i: usize, s: &Spec) -> Vec<(String, Value)> {
    (0..s.fields.len())
        .map(|n| (state_key(i, n), json!("")))
        .collect()
}
pub fn expression(i: usize, s: &Spec) -> Result<String, Diagnostic> {
    let mut nodes = Vec::new();
    for (n, label) in s.fields.iter().enumerate() {
        nodes.push(format!("{{\"kind\":\"input\",\"input_type\":\"number\",\"key\":{},\"action\":{},\"label\":{},\"value\":state.{}}}",emit::quote(&control_key(i,n))?,emit::quote(&control_key(i,n))?,emit::quote(label)?,state_key(i,n)));
    }
    let args = (0..s.fields.len())
        .map(|n| format!("state.{}", state_key(i, n)))
        .collect::<Vec<_>>()
        .join(",");
    nodes.push(format!(
        "{{\"kind\":\"status\",\"text\":{} plus NUMERIC_RESULT_{i}({args})}}",
        emit::quote(&format!("{}: ", s.result))?
    ));
    Ok(format!(
        "{{\"kind\":\"section\",\"children\":[{}]}}",
        nodes.join(",")
    ))
}
pub const HELPERS: &str = r#"Function NUMERIC_RENDER with numerator as Integer,denominator as Integer,precision as Integer returns Text
    Let rendered is decimal_op("div",text(numerator),text(denominator),precision)
    If precision is above 0
        While slice(rendered,length(rendered) minus 1,length(rendered)) is "0"
            Set rendered to slice(rendered,0,length(rendered) minus 1)
        If slice(rendered,length(rendered) minus 1,length(rendered)) is "."
            Set rendered to slice(rendered,0,length(rendered) minus 1)
    Return rendered

"#;
pub fn helper(i: usize, s: &Spec) -> String {
    let two = s.fields.len() == 2;
    let mut code = format!(
        "Function NUMERIC_RESULT_{i} with first as Text{} returns Text\n",
        if two { ",second as Text" } else { "" }
    );
    let valid = |name: &str| {
        format!(r#"length(regex_find("^[0-9]{{1,6}}(\\.[0-9]{{1,3}})?$",trim({name}))) is 0"#)
    };
    let invalid = if two {
        format!("{} or {}", valid("first"), valid("second"))
    } else {
        valid("first")
    };
    code.push_str(&format!("    If {invalid}\n        Return \"Enter valid nonnegative numbers (up to 3 decimal places)\"\n    Let a is integer(decimal_op(\"mul\",trim(first),\"1000\",0))\n"));
    if two {
        code.push_str("    Let b is integer(decimal_op(\"mul\",trim(second),\"1000\",0))\n");
    }
    let body=match s.relation {
        Relation::Sum=>"    Return NUMERIC_RENDER(a plus b,1000,3)\n".into(),
        Relation::Difference=>"    Return NUMERIC_RENDER(a minus b,1000,3)\n".into(),
        Relation::Product=>"    Return NUMERIC_RENDER(a times b,1000000,6)\n".into(),
        Relation::Split=>"    If b is 0 or b modulo 1000 is not 0\n        Return \"Enter a positive whole number of people\"\n    Let count is integer(decimal_op(\"div\",text(b),\"1000\",0))\n    Let numerator is a times 1000\n    If numerator modulo count is not 0\n        Return \"Result needs more than 6 decimal places\"\n    Return NUMERIC_RENDER(integer(decimal_op(\"div\",text(numerator),text(count),0)),1000000,6)\n".into(),
        Relation::Tax(rate)=>format!("    Return NUMERIC_RENDER(a times {},10000000,7)\n",10000+rate),
        Relation::Discount(rate)=>format!("    Return NUMERIC_RENDER(a times {},10000000,7)\n",10000-rate),
        Relation::Conversion{from,to}=>{
            let (_,f)=from.basis();let (_,t)=to.basis();
            format!("    Let numerator is a times {f} times 1000\n    If numerator modulo {t} is not 0\n        Return \"Result needs more than 6 decimal places\"\n    Return NUMERIC_RENDER(integer(decimal_op(\"div\",text(numerator),\"{t}\",0)),1000000,6)\n")
        }
    };
    code.push_str(&body);
    code.push('\n');
    code
}
fn scaled(s: &str) -> Option<i64> {
    let s = s.trim();
    let (head, frac) = s.split_once('.').map_or((s, ""), |(h, f)| (h, f));
    if head.is_empty()
        || head.len() > 6
        || !head.bytes().all(|c| c.is_ascii_digit())
        || frac.len() > 3
        || !frac.bytes().all(|c| c.is_ascii_digit())
        || (s.contains('.') && frac.is_empty())
    {
        return None;
    }
    Some(
        head.parse::<i64>().ok()? * 1000
            + if frac.is_empty() {
                0
            } else {
                frac.parse::<i64>().ok()? * 10i64.pow(3 - frac.len() as u32)
            },
    )
}
fn render(n: i64, den: i64, p: u32) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let abs = n.abs();
    let q = abs / den;
    let r = abs % den;
    if r == 0 {
        return format!("{sign}{q}");
    }
    let f = format!("{:0width$}", r, width = p as usize);
    format!("{sign}{q}.{}", f.trim_end_matches('0'))
}
fn expected(s: &Spec, values: &[&str]) -> String {
    let result = (|| {
        let a = scaled(values[0])?;
        let b = if values.len() == 2 {
            scaled(values[1])?
        } else {
            0
        };
        Some(match s.relation {
            Relation::Sum => render(a + b, 1000, 3),
            Relation::Difference => render(a - b, 1000, 3),
            Relation::Product => render(a * b, 1_000_000, 6),
            Relation::Tax(rate) => render(a * (10_000 + rate as i64), 10_000_000, 7),
            Relation::Discount(rate) => render(a * (10_000 - rate as i64), 10_000_000, 7),
            Relation::Split => {
                if b == 0 || b % 1000 != 0 {
                    "Enter a positive whole number of people".into()
                } else if a * 1000 % (b / 1000) != 0 {
                    "Result needs more than 6 decimal places".into()
                } else {
                    render(a * 1000 / (b / 1000), 1_000_000, 6)
                }
            }
            Relation::Conversion { from, to } => {
                let f = from.basis().1;
                let t = to.basis().1;
                if a * f * 1000 % t != 0 {
                    "Result needs more than 6 decimal places".into()
                } else {
                    render(a * f * 1000 / t, 1_000_000, 6)
                }
            }
        })
    })();
    format!(
        "{}: {}",
        s.result,
        result.unwrap_or_else(|| "Enter valid nonnegative numbers (up to 3 decimal places)".into())
    )
}
pub fn verify(
    i: usize,
    s: &Spec,
    state: &Value,
    view: &Value,
    line: usize,
) -> Result<(), Diagnostic> {
    let fail = || Diagnostic::new(line, "Calculator intent verification failed");
    let children = view["children"].as_array().ok_or_else(fail)?;
    if children.len() != s.fields.len() + 1 {
        return Err(fail());
    }
    let mut values = Vec::new();
    for (n, label) in s.fields.iter().enumerate() {
        let v = state[state_key(i, n)].as_str().ok_or_else(fail)?;
        if children[n]["kind"] != "input"
            || children[n]["label"] != *label
            || children[n]["key"] != control_key(i, n)
            || children[n]["value"] != v
            || children[n]["readonly"] != false
        {
            return Err(fail());
        }
        values.push(v);
    }
    if children[s.fields.len()]["text"] != expected(s, &values) {
        return Err(fail());
    }
    Ok(())
}
