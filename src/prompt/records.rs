//! Checked local numeric record collections. User-named records and exact
//! integer/cents totals, no persistence, remote operations, or invented rows.
use super::emit;
use crate::Diagnostic;
use serde_json::{json, Value};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Inventory,
    Expense,
}
impl Kind {
    pub fn schema(self) -> (&'static str, &'static str, &'static str, &'static str, bool) {
        match self {
            Self::Inventory => (
                "Inventory tracker",
                "Item name",
                "Quantity",
                "Total quantity: ",
                false,
            ),
            Self::Expense => (
                "Expense tracker",
                "Category",
                "Amount",
                "Total amount: ",
                true,
            ),
        }
    }
    pub fn canonical(self) -> &'static str {
        match self {
            Self::Inventory => "inventory-records",
            Self::Expense => "expense-records",
        }
    }
}
pub fn field(i: usize, s: &str) -> String {
    format!("records{i}{s}")
}
pub fn key(i: usize, s: &str) -> String {
    format!("records-{i}-{s}")
}
fn q(s: &str) -> Result<String, Diagnostic> {
    emit::quote(s)
}
pub fn initial(i: usize) -> Vec<(String, Value)> {
    [
        ("rows", json!([])),
        ("label", json!("")),
        ("num", json!("")),
        ("next", json!(1)),
        ("total", json!(0)),
        ("message", json!("Enter a record")),
    ]
    .into_iter()
    .map(|(s, v)| (field(i, s), v))
    .collect()
}
pub const HELPERS: &str = r#"Function RECORD_AMOUNT with value as Integer, money as Boolean returns Text
    If not money
        Return text(value)
    Let rendered is decimal_op("div",text(value),"100",2)
    If slice(rendered,length(rendered) minus 1,length(rendered)) is "0"
        Set rendered to slice(rendered,0,length(rendered) minus 1)
        If slice(rendered,length(rendered) minus 1,length(rendered)) is "0"
            Set rendered to slice(rendered,0,length(rendered) minus 1)
            Set rendered to slice(rendered,0,length(rendered) minus 1)
    Return rendered

Function RECORD_ROWS with rows as List,prefix as Text,action as Text,money as Boolean returns List
    Let result is []
    For each item in rows
        Let row is {"kind":"table_row","children":[{"kind":"table_cell","children":[{"kind":"text","text":item.label}]},{"kind":"table_cell","children":[{"kind":"text","text":RECORD_AMOUNT(item.amount,money)}]},{"kind":"table_cell","children":[{"kind":"button","key":prefix plus text(item.id),"label":"Remove " plus item.label,"action":action,"payload":item.id}]}]}
        Set result to append(result,row)
    Return result

"#;
pub fn expression(i: usize, kind: Kind) -> Result<String, Diagnostic> {
    let (title, label, num, total, money) = kind.schema();
    let header = json!({"kind":"table_head","children":[{"kind":"table_row","children":[{"kind":"table_header","children":[{"kind":"text","text":label}]},{"kind":"table_header","children":[{"kind":"text","text":num}]},{"kind":"table_header","children":[{"kind":"text","text":"Action"}]}]}]});
    let field_node = |s: &str, label: &str| -> Result<String, Diagnostic> {
        Ok(format!(
            "{{\"kind\":\"input\",\"key\":{},\"label\":{},\"action\":{},\"value\":state.{}}}",
            q(&key(i, s))?,
            q(label)?,
            q(&key(i, s))?,
            field(i, s)
        ))
    };
    Ok(format!("{{\"kind\":\"section\",\"children\":[{{\"kind\":\"heading\",\"text\":{}}},{},{},{{\"kind\":\"button\",\"key\":{},\"label\":\"Add\",\"action\":{}}},{{\"kind\":\"table\",\"children\":[{},{{\"kind\":\"table_body\",\"children\":RECORD_ROWS(state.{},{},{},{money})}}]}},{{\"kind\":\"status\",\"text\":{} plus RECORD_AMOUNT(state.{},{money})}},{{\"kind\":\"status\",\"text\":state.{}}}]}}",q(title)?,field_node("label",label)?,field_node("num",num)?,q(&key(i,"add"))?,q(&key(i,"add"))?,emit::literal(&header)?,field(i,"rows"),q(&format!("records-{i}-remove-"))?,q(&key(i,"remove"))?,q(total)?,field(i,"total"),field(i,"message")))
}
pub fn actions(i: usize, kind: Kind) -> Result<Vec<(String, String)>, Diagnostic> {
    let (_, _, _, _, money) = kind.schema();
    let rows = field(i, "rows");
    let label = field(i, "label");
    let num = field(i, "num");
    let next = field(i, "next");
    let total = field(i, "total");
    let message = field(i, "message");
    let pattern = q(if money {
        r"^[0-9]{1,6}(\.[0-9]{1,2})?$"
    } else {
        r"^[0-9]{1,6}$"
    })?;
    let numeric = if money {
        format!("integer(decimal_op(\"mul\",trim(state.{num}),\"100\",0))")
    } else {
        format!("integer(trim(state.{num}))")
    };
    Ok(vec![
        (key(i,"label"),format!("Set state.{label} to event.value")),
        (key(i,"num"),format!("Set state.{num} to event.value")),
        (key(i,"add"),format!("If length(trim(state.{label})) is 0 or length(trim(state.{label})) is above 120\n                Set state.{message} to \"Enter a record name\"\n            Else\n                If length(regex_find({pattern},trim(state.{num}))) is 0\n                    Set state.{message} to \"Enter a nonnegative amount in range\"\n                Else\n                    If length(state.{rows}) is at least 100\n                        Set state.{message} to \"Record limit reached\"\n                    Else\n                        Let value is {numeric}\n                        Set state.{rows} to append(state.{rows},{{\"id\":state.{next},\"label\":trim(state.{label}),\"amount\":value}})\n                        Set state.{total} to state.{total} plus value\n                        Set state.{next} to state.{next} plus 1\n                        Set state.{label} to \"\"\n                        Set state.{num} to \"\"\n                        Set state.{message} to \"Added\"")),
        (key(i,"remove"),format!("Let remaining is []\n            Let remaining_total is 0\n            For each item in state.{rows}\n                If item.id is not event.value\n                    Set remaining to append(remaining,item)\n                    Set remaining_total to remaining_total plus item.amount\n            Set state.{rows} to remaining\n            Set state.{total} to remaining_total\n            Set state.{message} to \"Removed\"")),
    ])
}
fn amount(v: i64, money: bool) -> String {
    if !money {
        return v.to_string();
    }
    let mut out = format!("{}.{:02}", v / 100, v % 100);
    while out.ends_with('0') {
        out.pop();
    }
    if out.ends_with('.') {
        out.pop();
    }
    out
}
pub fn verify(
    i: usize,
    kind: Kind,
    state: &Value,
    view: &Value,
    line: usize,
) -> Result<(), Diagnostic> {
    let (title, label, num, total, money) = kind.schema();
    let fail = || {
        Diagnostic::new(
            line,
            "Local record collection does not match its checked schema or state",
        )
    };
    let rows = state[field(i, "rows")].as_array().ok_or_else(fail)?;
    let drawn = view["children"][4]["children"][1]["children"]
        .as_array()
        .ok_or_else(fail)?;
    let sum = rows
        .iter()
        .map(|r| r["amount"].as_i64())
        .collect::<Option<Vec<_>>>()
        .ok_or_else(fail)?
        .iter()
        .sum::<i64>();
    if state[field(i, "total")] != json!(sum)
        || view["kind"] != "section"
        || view["children"][0]["text"] != title
        || view["children"][1]["label"] != label
        || view["children"][1]["value"] != state[field(i, "label")]
        || view["children"][2]["label"] != num
        || view["children"][2]["value"] != state[field(i, "num")]
        || view["children"][3]["label"] != "Add"
        || view["children"][4]["kind"] != "table"
        || view["children"][5]["text"] != format!("{total}{}", amount(sum, money))
        || view["children"][6]["text"] != state[field(i, "message")]
        || rows.len() != drawn.len()
    {
        return Err(fail());
    }
    for (r, d) in rows.iter().zip(drawn) {
        if d["children"][0]["children"][0]["text"] != r["label"]
            || d["children"][1]["children"][0]["text"]
                != amount(r["amount"].as_i64().ok_or_else(fail)?, money)
            || d["children"][2]["children"][0]["key"] != format!("records-{i}-remove-{}", r["id"])
        {
            return Err(fail());
        }
    }
    Ok(())
}

pub fn order_total(qty: &str, price: &str) -> String {
    let q = qty.trim();
    let p = price.trim();
    let mut parts = p.split('.');
    let whole = parts.next().unwrap_or("");
    let frac = parts.next();
    let valid = |s: &str, max: usize| {
        !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_digit())
    };
    if !valid(q, 6)
        || !valid(whole, 6)
        || frac.is_some_and(|s| !valid(s, 2))
        || parts.next().is_some()
    {
        return "Enter valid quantity and unit price".into();
    }
    let cents = whole.parse::<i64>().unwrap() * 100
        + frac.map_or(0, |s| {
            s.parse::<i64>().unwrap() * if s.len() == 1 { 10 } else { 1 }
        });
    format!("Total: {}", amount(q.parse::<i64>().unwrap() * cents, true))
}
