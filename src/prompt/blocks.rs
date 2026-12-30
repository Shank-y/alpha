//! Composable static page blocks. All content and arithmetic operands originate
//! from the prompt; unknown data and unsupported operations are not invented.
use super::Token;
use crate::Diagnostic;
use serde_json::{json, Value};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arithmetic {
    Sum(Vec<i64>),
    Product(Vec<i64>),
    Difference(i64, i64),
    Quotient(i64, i64),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Card(String),
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Calculation(Arithmetic),
    DecimalCalculation(super::math::Expr),
    Chart {
        labels: Vec<String>,
        values: Vec<i64>, // exact hundredths
    },
    OrderedList(Vec<String>),
    ProductCard {
        title: String,
        description: String,
        price: String,
    },
    MetricCard {
        title: String,
        value: String,
    },
    ContentSection {
        title: String,
        body: String,
    },
    MetricDashboard {
        title: String,
        columns: usize,
        metrics: Vec<(String, String)>,
    },
}
fn bad(line: usize, msg: impl Into<String>) -> Diagnostic {
    Diagnostic::new(line, msg)
}
fn key(ts: &[Token], i: usize) -> String {
    ts.get(i)
        .filter(|t| !t.quoted)
        .map(Token::key)
        .unwrap_or_default()
}
fn strip(mut ts: &[Token]) -> &[Token] {
    while !ts.is_empty()
        && ["a", "an", "the", "with", "of", "called", "titled", "named"]
            .contains(&key(ts, 0).as_str())
    {
        ts = &ts[1..];
    }
    ts
}
pub fn whole(s: &str) -> Option<i64> {
    Some(match s {
        "zero" => 0,
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        x => x.parse().ok()?,
    })
}
fn numeral(t: &Token) -> Option<i64> {
    if t.quoted {
        None
    } else {
        whole(&t.key())
    }
}
fn tok(s: impl Into<String>) -> Token {
    Token {
        text: s.into(),
        quoted: false,
    }
}
/// Recognize a complete grid specification and return canonical property
/// tokens. This is separate from card content and does not generate rows.
pub fn grid_phrase(tokens: &[Token]) -> Option<Vec<Token>> {
    let mut ts = super::intent::natural_prefix(super::intent::skip_prefix(tokens));
    if ["create", "build", "make", "use", "set"].contains(&key(ts, 0).as_str()) {
        ts = &ts[1..];
    }
    ts = strip(ts);
    let count = if key(ts, 0) == "grid" {
        let mut rest = strip(&ts[1..]);
        if key(rest, 0) == "columns" {
            rest = &rest[1..];
        }
        if rest.len() == 1
            || (rest.len() == 2 && ["column", "columns"].contains(&key(rest, 1).as_str()))
        {
            numeral(&rest[0])?
        } else {
            return None;
        }
    } else if ts.len() == 3
        && ["column", "columns"].contains(&key(ts, 1).as_str())
        && key(ts, 2) == "grid"
    {
        numeral(&ts[0])?
    } else if ts.len() == 2 && key(ts, 1) == "grid" {
        whole(key(ts, 0).strip_suffix("-column")?)?
    } else {
        return None;
    };
    Some(vec![tok("grid columns"), tok(count.to_string())])
}
pub fn starts(tokens: &[Token]) -> bool {
    let ts = strip(tokens);
    [
        "card",
        "cards",
        "table",
        "chart",
        "draw",
        "sorted-list",
        "product-card",
        "metric-card",
        "content-section",
        "metric-dashboard",
        "bar",
        "calculate",
        "calculation",
        "sum",
        "total",
        "product",
        "difference",
        "show",
        "display",
        "write",
    ]
    .contains(&key(ts, 0).as_str())
        || key(ts, 0) == "grid"
        || key(ts, 0).ends_with("-column") && key(ts, 1) == "grid"
        || (ts.first().and_then(numeral).is_some()
            && ["cards", "column", "columns"].contains(&key(ts, 1).as_str()))
}
/// Split the complete "N cards on a grid of M columns" construction before
/// general inline splitting. The clauses retain the original source line.
pub fn card_grid(tokens: &[Token]) -> Option<(Vec<Token>, Vec<Token>)> {
    let ts = strip(tokens);
    if ts.len() < 5
        || ts.first().and_then(numeral).is_none()
        || key(ts, 1) != "cards"
        || key(ts, 2) != "on"
    {
        return None;
    }
    let grid = grid_phrase(&ts[3..])?;
    Some((grid, ts[..2].to_vec()))
}
pub(super) fn entries(ts: &[Token], line: usize) -> Result<Vec<String>, Diagnostic> {
    let mut values = Vec::new();
    let mut cur = Vec::new();
    for t in ts {
        if !t.quoted && ["and", ",", ""].contains(&t.key().as_str()) {
            if !cur.is_empty() {
                values.push(cur.join(" "));
                cur.clear();
            }
            continue;
        }
        let comma = !t.quoted && t.text.ends_with(',');
        let value = if comma {
            t.text.trim_end_matches(',').to_owned()
        } else {
            t.text.clone()
        };
        if !value.is_empty() {
            cur.push(value);
        }
        if comma && !cur.is_empty() {
            values.push(cur.join(" "));
            cur.clear();
        }
    }
    if !cur.is_empty() {
        values.push(cur.join(" "));
    }
    if values.is_empty()
        || values.len() > 24
        || values
            .iter()
            .any(|s| s.is_empty() || s.len() > 256 || s.chars().any(char::is_control))
    {
        return Err(bad(line, "Provide 1–24 bounded, nonempty content values"));
    }
    Ok(values)
}
fn cells(s: &str, line: usize) -> Result<Vec<String>, Diagnostic> {
    let parts = s
        .split('|')
        .map(str::trim)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if parts.is_empty() || parts.len() > 8 || parts.iter().any(String::is_empty) {
        return Err(bad(line, "Use 1–8 nonempty table columns separated by |"));
    }
    Ok(parts)
}
fn table(ts: &[Token], line: usize) -> Result<Block, Diagnostic> {
    let mut rest = strip(&ts[1..]);
    let mut columns = None;
    if ["columns", "headings", "headers"].contains(&key(rest, 0).as_str()) {
        let split = rest
            .iter()
            .position(|t| !t.quoted && t.key() == "rows")
            .ok_or_else(|| bad(line, "Specify the table rows after its columns"))?;
        let col_text = entries(&rest[1..split], line)?;
        if col_text.len() == 1 {
            columns = Some(cells(&col_text[0], line)?);
        } else {
            columns = Some(col_text);
        }
        rest = &rest[split + 1..];
    }
    let mut expected = None;
    if rest.first().and_then(numeral).is_some() && ["row", "rows"].contains(&key(rest, 1).as_str())
    {
        expected = numeral(&rest[0]);
        rest = &rest[2..];
    } else if ["row", "rows"].contains(&key(rest, 0).as_str()) {
        rest = &rest[1..];
    }
    let rows = entries(strip(rest), line)?
        .iter()
        .map(|r| cells(r, line))
        .collect::<Result<Vec<_>, _>>()?;
    if expected.is_some_and(|x| x != rows.len() as i64) {
        return Err(bad(
            line,
            "Requested table row count does not match supplied data",
        ));
    }
    let count = rows[0].len();
    let columns = columns.unwrap_or_else(|| {
        if count == 1 {
            vec!["Value".into()]
        } else {
            (1..=count).map(|n| format!("Column {n}")).collect()
        }
    });
    if columns.len() != count || rows.iter().any(|r| r.len() != count) {
        return Err(bad(
            line,
            "Every table row must have the same number of cells as the headers",
        ));
    }
    if rows.len() * count > 96 {
        return Err(bad(line, "At most 96 table cells in a custom page table"));
    }
    Ok(Block::Table { columns, rows })
}
/// Explicit label/value bars only. No fabricated data, inferred units,
/// or external source access; numeric labels and values stay distinct.
fn chart(tokens: &[Token], line: usize) -> Result<Option<Block>, Diagnostic> {
    let mut ts = tokens;
    if ["show", "display", "draw"].contains(&key(ts, 0).as_str()) {
        ts = strip(&ts[1..]);
    }
    if key(ts, 0) == "bar" && key(ts, 1) == "chart" {
        ts = &ts[1..];
    }
    if key(ts, 0) != "chart" || ts.len() == 1 {
        return Ok(None);
    }
    let rest = strip(&ts[1..]);
    let numeric = |s: &str| -> Result<i64, Diagnostic> {
        let raw = s.trim_end_matches([',', '.']).to_ascii_lowercase();
        let value = if let Some(n) = whole(&raw) {
            n.checked_mul(100)
        } else if let Some((head, frac)) = raw.split_once('.') {
            if head.is_empty()
                || frac.is_empty()
                || frac.len() > 2
                || !head.bytes().all(|b| b.is_ascii_digit())
                || !frac.bytes().all(|b| b.is_ascii_digit())
            {
                None
            } else {
                head.parse::<i64>()
                    .ok()
                    .and_then(|n| n.checked_mul(100))
                    .and_then(|n| {
                        n.checked_add(
                            frac.parse::<i64>().ok()? * if frac.len() == 1 { 10 } else { 1 },
                        )
                    })
            }
        } else {
            None
        }
        .ok_or_else(|| {
            bad(
                line,
                "Supply explicit nonnegative chart values with at most two decimals",
            )
        })?;
        if !(0..=100_000_000).contains(&value) {
            return Err(bad(line, "Chart values must be 0–1,000,000"));
        }
        Ok(value)
    };
    let (labels, values) = if key(rest, 0) == "labels" {
        let j = rest
            .iter()
            .position(|t| !t.quoted && t.key() == "values")
            .ok_or_else(|| bad(line, "Supply chart values after the labels"))?;
        let labels = entries(&rest[1..j], line)?;
        let values = entries(strip(&rest[j + 1..]), line)?
            .iter()
            .map(|v| numeric(v))
            .collect::<Result<Vec<_>, _>>()?;
        (labels, values)
    } else if key(rest, 0) == "comparing" || key(rest, 0) == "compare" {
        let pairs = entries(&rest[1..], line)?;
        let mut labels = Vec::new();
        let mut values = Vec::new();
        for pair in pairs {
            let (label, raw) = pair
                .rsplit_once(' ')
                .ok_or_else(|| bad(line, "Provide each chart label followed by its value"))?;
            labels.push(label.to_owned());
            values.push(numeric(raw)?);
        }
        (labels, values)
    } else {
        return Err(bad(
            line,
            "Supply chart labels and values, or explicit label-value pairs",
        ));
    };
    let unique = labels
        .iter()
        .map(|l| l.to_lowercase())
        .collect::<std::collections::BTreeSet<_>>();
    if labels.len() != values.len()
        || labels.is_empty()
        || labels.len() > 24
        || labels.iter().any(|l| l.len() > 80)
        || unique.len() != labels.len()
    {
        return Err(bad(
            line,
            "Supply 1–24 distinct chart labels and one value per label",
        ));
    }
    Ok(Some(Block::Chart { labels, values }))
}
fn arithmetic(tokens: &[Token], line: usize) -> Result<Option<Block>, Diagnostic> {
    let mut ts = tokens;
    // Operations must be explicit. "show" followed by an unrelated object
    // is left to that object's own intent parser.
    if key(ts, 0) == "write" {
        // Do not swallow earlier requirements before the display operation.
        // Match only an explicit request to write an app/page that shows it.
        let rest = strip(&ts[1..]);
        if rest.len() < 3
            || !["app", "page"].contains(&key(rest, 0).as_str())
            || key(rest, 1) != "that"
            || !["shows", "displays"].contains(&key(rest, 2).as_str())
        {
            return Ok(None);
        }
        ts = &rest[3..];
    } else if ["show", "display", "calculate", "calculation"].contains(&key(ts, 0).as_str()) {
        ts = &ts[1..];
    }
    ts = strip(ts);
    let op = key(ts, 0);
    let (operation, rest) =
        if ["sum", "total", "product", "difference", "quotient"].contains(&op.as_str()) {
            (op, strip(&ts[1..]))
        } else if ts.len() == 4 && key(ts, 1) == "divided" && key(ts, 2) == "by" {
            let a = numeral(&ts[0]).ok_or_else(|| bad(line, "Use whole-number operands"))?;
            let b = numeral(&ts[3]).ok_or_else(|| bad(line, "Use whole-number operands"))?;
            let calc = Arithmetic::Quotient(a, b);
            calc.result(line)?;
            return Ok(Some(Block::Calculation(calc)));
        } else {
            return Ok(None);
        };
    let mut values = Vec::new();
    for t in rest {
        let k = t.key();
        if !t.quoted && ["and", "between", "by", ",", ""].contains(&k.as_str()) {
            continue;
        }
        let raw = k.trim_end_matches(',');
        let n = if t.quoted { None } else { whole(raw) }
            .ok_or_else(|| bad(line, "Use whole-number operands separated by and or commas"))?;
        values.push(n);
    }
    if values.len() < 2 || values.len() > 16 {
        return Err(bad(line, "Provide 2–16 whole-number operands"));
    }
    let calc = match operation.as_str() {
        "sum" | "total" => Arithmetic::Sum(values),
        "product" => Arithmetic::Product(values),
        "difference" | "quotient" if values.len() == 2 => {
            if operation == "difference" {
                Arithmetic::Difference(values[0], values[1])
            } else {
                Arithmetic::Quotient(values[0], values[1])
            }
        }
        _ => {
            return Err(bad(
                line,
                "Difference and quotient require exactly two operands",
            ))
        }
    };
    calc.result(line)?;
    Ok(Some(Block::Calculation(calc)))
}
pub fn parse(tokens: &[Token], line: usize) -> Result<Option<Vec<Block>>, Diagnostic> {
    let ts = strip(tokens);
    if key(ts, 0) == "metric-dashboard" {
        let invalid = || {
            bad(
                line,
                "Supply a title, 1–4 columns, and 1–12 distinct metric pairs",
            )
        };
        if ts.len() < 7
            || !ts[1].quoted
            || key(ts, 2) != "columns"
            || key(ts, 4) != "cards"
            || !(ts.len() - 5).is_multiple_of(2)
        {
            return Err(invalid());
        }
        let columns = ts
            .get(3)
            .and_then(numeral)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| (1..=4).contains(n))
            .ok_or_else(invalid)?;
        let valid = |t: &Token, max: usize| {
            t.quoted
                && !t.text.trim().is_empty()
                && t.text.len() <= max
                && !t.text.chars().any(char::is_control)
        };
        if !valid(&ts[1], 128) || (ts.len() - 5) / 2 > 12 {
            return Err(invalid());
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut metrics = Vec::new();
        for pair in ts[5..].as_chunks::<2>().0 {
            if !valid(&pair[0], 128)
                || !valid(&pair[1], 256)
                || !seen.insert(pair[0].text.to_lowercase())
            {
                return Err(invalid());
            }
            metrics.push((pair[0].text.clone(), pair[1].text.clone()));
        }
        return Ok(Some(vec![Block::MetricDashboard {
            title: ts[1].text.clone(),
            columns,
            metrics,
        }]));
    }
    if key(ts, 0) == "content-section" {
        let valid = |t: &Token, max: usize| {
            t.quoted
                && !t.text.trim().is_empty()
                && t.text.len() <= max
                && !t.text.chars().any(char::is_control)
        };
        if ts.len() != 4 || key(ts, 2) != "text" || !valid(&ts[1], 128) || !valid(&ts[3], 1024) {
            return Err(bad(
                line,
                "Supply a quoted section title and quoted paragraph text",
            ));
        }
        return Ok(Some(vec![Block::ContentSection {
            title: ts[1].text.clone(),
            body: ts[3].text.clone(),
        }]));
    }
    if key(ts, 0) == "metric-card" {
        if ts.len() != 4
            || key(ts, 2) != "value"
            || !ts[1].quoted
            || !ts[3].quoted
            || ts[1].text.is_empty()
            || ts[1].text.len() > 128
            || ts[3].text.is_empty()
            || ts[3].text.len() > 256
        {
            return Err(bad(
                line,
                "Supply a quoted card title and quoted displayed metric",
            ));
        }
        return Ok(Some(vec![Block::MetricCard {
            title: ts[1].text.clone(),
            value: ts[3].text.clone(),
        }]));
    }
    if key(ts, 0) == "product-card" {
        if ts.len() != 6
            || key(ts, 2) != "description"
            || key(ts, 4) != "price"
            || !ts[1].quoted
            || !ts[3].quoted
            || !ts[5].quoted
        {
            return Err(bad(
                line,
                "Provide a literal product title, description and explicit price",
            ));
        }
        let [title, desc, price] = [ts[1].text.clone(), ts[3].text.clone(), ts[5].text.clone()];
        let mut n = price.split('.');
        let whole = n.next().unwrap_or("");
        let valid = !whole.is_empty()
            && whole.len() <= 9
            && whole.bytes().all(|b| b.is_ascii_digit())
            && n.next().is_none_or(|f| {
                !f.is_empty() && f.len() <= 2 && f.bytes().all(|b| b.is_ascii_digit())
            })
            && n.next().is_none();
        if !valid || title.is_empty() || title.len() > 128 || desc.is_empty() || desc.len() > 1024 {
            return Err(bad(line,"Supply a bounded literal product description and a nonnegative price with at most two decimals"));
        }
        return Ok(Some(vec![Block::ProductCard {
            title,
            description: desc,
            price,
        }]));
    }
    let list = if key(ts, 0) == "sorted-list" {
        Some(&ts[1..])
    } else if ["show", "display"].contains(&key(ts, 0).as_str()) {
        let rest = strip(&ts[1..]);
        if key(rest, 0) == "alphabetically" && key(rest, 1) == "sorted" && key(rest, 2) == "list" {
            Some(strip(&rest[3..]))
        } else {
            None
        }
    } else {
        None
    };
    if let Some(values) = list {
        if values.iter().any(|t| {
            !t.quoted
                && [
                    "send", "upload", "fetch", "execute", "run", "shell", "external", "api",
                    "webhook", "then", "when", "if",
                ]
                .contains(&t.key().as_str())
        }) {
            return Err(bad(line, "Supply literal list entries only"));
        }
        let mut tokens = values.to_vec();
        if let Some(last) = tokens.last_mut() {
            if !last.quoted {
                last.text = last.text.trim_end_matches(['.', '!', '?']).to_owned();
            }
        }
        let mut items = entries(&tokens, line)?;
        items.sort_by_cached_key(|s| s.to_lowercase());
        return Ok(Some(vec![Block::OrderedList(items)]));
    }
    if let Some(block) = chart(ts, line)? {
        return Ok(Some(vec![block]));
    }
    if let Some(expr) = super::math::parse(ts, line)? {
        return Ok(Some(vec![Block::DecimalCalculation(expr)]));
    }
    if let Some(block) = arithmetic(ts, line)? {
        return Ok(Some(vec![block]));
    }
    if key(ts, 0) == "table" {
        return Ok(Some(vec![table(ts, line)?]));
    }
    let count = if key(ts, 0) == "cards" && ts.len() == 2 {
        ts.get(1).and_then(numeral)
    } else if key(ts, 1) == "cards" && ts.len() == 2 {
        ts.first().and_then(numeral)
    } else {
        None
    };
    if let Some(n) = count {
        if !(1..=24).contains(&n) {
            return Err(bad(line, "Card count must be 1–24"));
        }
        return Ok(Some(
            (1..=n).map(|i| Block::Card(format!("Card {i}"))).collect(),
        ));
    }
    if key(ts, 0) == "card" || key(ts, 0) == "cards" {
        let rest = strip(&ts[1..]);
        if rest.is_empty() && key(ts, 0) == "card" {
            return Ok(Some(vec![Block::Card("Card".into())]));
        }
        let titles = entries(rest, line)?;
        if key(ts, 0) == "card" && titles.len() != 1 {
            return Err(bad(line, "Use cards for multiple titles"));
        }
        return Ok(Some(titles.into_iter().map(Block::Card).collect()));
    }
    Ok(None)
}
impl Arithmetic {
    pub fn result(&self, line: usize) -> Result<i64, Diagnostic> {
        let values = match self {
            Self::Sum(v) | Self::Product(v) => v.clone(),
            Self::Difference(a, b) | Self::Quotient(a, b) => vec![*a, *b],
        };
        if values.iter().any(|x| x.unsigned_abs() > 1_000_000) {
            return Err(bad(line, "Operands must be within ±1,000,000"));
        }
        let value = match self {
            Self::Sum(v) => v.iter().try_fold(0i64, |a, b| a.checked_add(*b)),
            Self::Product(v) => v.iter().try_fold(1i64, |a, b| a.checked_mul(*b)),
            Self::Difference(a, b) => a.checked_sub(*b),
            Self::Quotient(a, b) => {
                if *b != 0 && a % b == 0 {
                    a.checked_div(*b)
                } else {
                    None
                }
            }
        };
        value
            .filter(|v| v.unsigned_abs() <= 1_000_000_000_000)
            .ok_or_else(|| {
                bad(
                    line,
                    "Arithmetic result out of range, division by zero, or non-whole quotient",
                )
            })
    }
    pub fn expression(&self) -> String {
        match self {
            Self::Sum(v) => v
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(" plus "),
            Self::Product(v) => v
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(" times "),
            Self::Difference(a, b) => format!("{a} minus {b}"),
            Self::Quotient(a, b) => format!("integer({a} / {b})"),
        }
    }
    fn canonical(&self) -> String {
        match self {
            Self::Sum(v) => format!(
                "calculation sum of {}",
                v.iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
            Self::Product(v) => format!(
                "calculation product of {}",
                v.iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
            Self::Difference(a, b) => format!("calculation difference {a} and {b}"),
            Self::Quotient(a, b) => format!("calculation quotient {a} and {b}"),
        }
    }
}
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
impl Block {
    pub fn canonical(&self) -> String {
        match self {
            Self::Card(title) => format!("card {}", quote(title)),
            Self::Table { columns, rows } => format!(
                "table columns {} rows {}",
                quote(&columns.join("|")),
                rows.iter()
                    .map(|r| quote(&r.join("|")))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
            Self::Calculation(calc) => calc.canonical(),
            Self::DecimalCalculation(expr) => expr.canonical(),
            Self::ContentSection { title, body } => {
                format!("content-section {} text {}", quote(title), quote(body))
            }
            Self::MetricCard { title, value } => {
                format!("metric-card {} value {}", quote(title), quote(value))
            }
            Self::MetricDashboard {
                title,
                columns,
                metrics,
            } => format!(
                "metric-dashboard {} columns {columns} cards {}",
                quote(title),
                metrics
                    .iter()
                    .map(|(l, v)| format!("{} {}", quote(l), quote(v)))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            Self::ProductCard {
                title,
                description,
                price,
            } => format!(
                "product-card {} description {} price {}",
                quote(title),
                quote(description),
                quote(price)
            ),
            Self::OrderedList(items) => format!(
                "sorted-list {}",
                items
                    .iter()
                    .map(|s| quote(s))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
            Self::Chart { labels, values } => format!(
                "chart labels {} values {}",
                labels
                    .iter()
                    .map(|l| quote(l))
                    .collect::<Vec<_>>()
                    .join(" and "),
                values
                    .iter()
                    .map(|n| format!("{}.{:02}", n / 100, n % 100))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
        }
    }
    pub fn node(&self, line: usize) -> Result<Value, Diagnostic> {
        match self {
            Self::Card(title) => Ok(
                json!({"kind":"section","style":{"border_color":"#CBD5E1","border_width":1,"border_style":"solid","radius":10,"padding":12},"children":[{"kind":"heading","level":2,"text":title}]}),
            ),
            Self::Table { columns, rows } => {
                let row = |values: &[String], header: bool| json!({"kind":"table_row","children":values.iter().map(|v|json!({"kind":if header{"table_header"}else{"table_cell"},"children":[{"kind":"text","text":v}]})).collect::<Vec<_>>()});
                Ok(
                    json!({"kind":"table","children":[{"kind":"table_head","children":[row(columns,true)]},{"kind":"table_body","children":rows.iter().map(|r|row(r,false)).collect::<Vec<_>>()}]}),
                )
            }
            Self::Calculation(calc) => {
                Ok(json!({"kind":"text","text":calc.result(line)?.to_string()}))
            }
            Self::DecimalCalculation(expr) => Ok(json!({"kind":"text","text":expr.result(line)?})),
            Self::Chart { labels, values } => {
                let numbers = values.iter().map(|n| *n as f64 / 100.0).collect::<Vec<_>>();
                Ok(json!({"kind":"chart","label":"Comparison","labels":labels,"values":numbers}))
            }
            Self::MetricDashboard {
                title,
                columns,
                metrics,
            } => {
                let cards = metrics
                    .iter()
                    .map(|(l, v)| {
                        Self::MetricCard {
                            title: l.clone(),
                            value: v.clone(),
                        }
                        .node(line)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(
                    json!({"kind":"section","style":{"display":"flex","direction":"column","gap":12},"children":[{"kind":"heading","level":1,"text":title},{"kind":"column","style":{"display":"grid","columns":columns,"gap":12,"compact":{"columns":1}},"children":cards}]}),
                )
            }
            Self::ContentSection { title, body } => Ok(
                json!({"kind":"section","style":{"display":"flex","direction":"column","gap":6,"padding":12},"children":[{"kind":"heading","level":2,"text":title},{"kind":"text","text":body}]}),
            ),
            Self::MetricCard { title, value } => Ok(
                json!({"kind":"section","style":{"border_color":"#CBD5E1","border_width":1,"border_style":"solid","radius":10,"padding":12},"children":[{"kind":"heading","level":2,"text":title},{"kind":"text","text":value}]}),
            ),
            Self::ProductCard {
                title,
                description,
                price,
            } => Ok(
                json!({"kind":"section","style":{"border_color":"#CBD5E1","border_width":1,"border_style":"solid","radius":10,"padding":12},"children":[{"kind":"heading","level":2,"text":title},{"kind":"text","text":description},{"kind":"text","text":price}]}),
            ),
            Self::OrderedList(items) => Ok(
                json!({"kind":"list","children":items.iter().map(|text|json!({"kind":"item","children":[{"kind":"text","text":text}]})).collect::<Vec<_>>()}),
            ),
        }
    }
}
