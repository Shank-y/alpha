//! Checked local numeric record collections. User-named records and exact
//! integer/cents totals, no persistence, remote operations, or invented rows.
use super::emit;
use crate::Diagnostic;
use serde_json::{json, Value};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Inventory,
    Expense,
    ExpenseDescending,
    ExpenseExport,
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
            Self::Expense | Self::ExpenseDescending | Self::ExpenseExport => (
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
            Self::ExpenseDescending => "expense-records-descending",
            Self::ExpenseExport => "expense-records-export",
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
pub fn initial(i: usize, kind: Kind) -> Vec<(String, Value)> {
    [
        ("rows", json!([])),
        ("label", json!("")),
        ("num", json!("")),
        ("next", json!(1)),
        ("total", json!(0)),
        ("message", json!("Enter a record")),
        ("editing", json!(0)),
        ("query", json!("")),
        (
            "sort",
            json!(if kind == Kind::ExpenseDescending {
                "Amount descending"
            } else {
                "Insertion"
            }),
        ),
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

Function RECORD_SAVE_LABEL with editing as Integer returns Text
    If editing is 0
        Return "Add"
    Return "Save"

Function RECORD_SORT_KEY with item as Map,mode as Text returns Any
    If mode is "Name A–Z"
        Return lowercase(item.label)
    If mode is "Amount descending"
        Return 0 minus item.amount
    Return item.amount

Function RECORD_ORDER with rows as List,mode as Text returns List
    If mode is "Insertion"
        Return rows
    Let keys is []
    For each item in rows
        Let order_key is RECORD_SORT_KEY(item,mode)
        If not contains(keys,order_key)
            Set keys to append(keys,order_key)
    Let result is []
    For each order_key in sort(keys)
        For each item in rows
            If RECORD_SORT_KEY(item,mode) is order_key
                Set result to append(result,item)
    Return result

Function RECORD_ROWS with rows as List,prefix as Text,action as Text,edit_prefix as Text,edit_action as Text,money as Boolean,query as Text,mode as Text returns List
    Let result is []
    For each item in RECORD_ORDER(rows,mode)
        If contains(lowercase(item.label),lowercase(query))
            Let row is {"kind":"table_row","children":[{"kind":"table_cell","children":[{"kind":"text","text":item.label}]},{"kind":"table_cell","children":[{"kind":"text","text":RECORD_AMOUNT(item.amount,money)}]},{"kind":"table_cell","children":[{"kind":"button","key":prefix plus text(item.id),"label":"Remove " plus item.label,"action":action,"payload":item.id},{"kind":"button","key":edit_prefix plus text(item.id),"label":"Edit " plus item.label,"action":edit_action,"payload":item.id}]}]}
            Set result to append(result,row)
    Return result

Function RECORD_CSV with rows as List returns Text
    Let result is "Category,Amount\r\n"
    For each item in rows
        Let category is item.label
        If contains(["=","+","-","@","＝","＋","－","＠"],slice(category,0,1))
            Set category to "'" plus category
        Set result to result plus "\"" plus replace(category,"\"","\"\"") plus "\"," plus RECORD_AMOUNT(item.amount,true) plus "\r\n"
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
    let options = json!([
        "Insertion",
        "Name A–Z",
        "Amount ascending",
        "Amount descending"
    ]
    .iter()
    .map(|s| json!({"label":s,"value":s}))
    .collect::<Vec<_>>());
    let mut children=vec![
        format!("{{\"kind\":\"heading\",\"text\":{}}}",q(title)?),
        field_node("label",label)?,field_node("num",num)?,
        format!("{{\"kind\":\"button\",\"key\":{},\"label\":RECORD_SAVE_LABEL(state.{}),\"action\":{}}}",q(&key(i,"add"))?,field(i,"editing"),q(&key(i,"add"))?),
        format!("{{\"kind\":\"table\",\"children\":[{},{{\"kind\":\"table_body\",\"children\":RECORD_ROWS(state.{},{},{},{},{},{money},state.{},state.{})}}]}}",emit::literal(&header)?,field(i,"rows"),q(&format!("records-{i}-remove-"))?,q(&key(i,"remove"))?,q(&format!("records-{i}-edit-"))?,q(&key(i,"edit"))?,field(i,"query"),field(i,"sort")),
        format!("{{\"kind\":\"status\",\"text\":{} plus RECORD_AMOUNT(state.{},{money})}}",q(total)?,field(i,"total")),
        format!("{{\"kind\":\"status\",\"text\":state.{}}}",field(i,"message")),
        field_node("query","Search")?,
        format!("{{\"kind\":\"select\",\"key\":{},\"label\":\"Sort\",\"action\":{},\"value\":state.{},\"options\":{}}}",q(&key(i,"sort"))?,q(&key(i,"sort"))?,field(i,"sort"),emit::literal(&options)?),
        format!("{{\"kind\":\"button\",\"key\":{},\"label\":\"Cancel\",\"action\":{},\"disabled\":state.{} is 0}}",q(&key(i,"cancel"))?,q(&key(i,"cancel"))?,field(i,"editing"))
    ];
    if kind == Kind::ExpenseExport {
        children.push(format!("{{\"kind\":\"local-download\",\"key\":{},\"label\":\"Export CSV\",\"filename\":\"expenses.csv\",\"content\":RECORD_CSV(state.{})}}",q(&key(i,"export"))?,field(i,"rows")));
    }
    Ok(format!(
        "{{\"kind\":\"section\",\"children\":[{}]}}",
        children.join(",")
    ))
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
    let editing = field(i, "editing");
    let query = field(i, "query");
    let sort = field(i, "sort");
    let clear=format!("Set state.{editing} to 0\n            Set state.{label} to \"\"\n            Set state.{num} to \"\"");
    Ok(vec![
        (key(i,"label"),format!("Set state.{label} to event.value")),
        (key(i,"num"),format!("Set state.{num} to event.value")),
        (key(i,"query"),format!("Set state.{query} to event.value")),
        (key(i,"sort"),format!("Set state.{sort} to event.value")),
        (key(i,"edit"),format!("For each item in state.{rows}\n                If item.id is event.value\n                    Set state.{editing} to item.id\n                    Set state.{label} to item.label\n                    Set state.{num} to RECORD_AMOUNT(item.amount,{money})\n                    Set state.{message} to \"Editing\"")),
        (key(i,"cancel"),format!("{clear}\n            Set state.{message} to \"Cancelled\"")),
        (key(i,"add"),format!("If length(trim(state.{label})) is 0 or length(trim(state.{label})) is above 120\n                Set state.{message} to \"Enter a record name\"\n            Else\n                If length(regex_find({pattern},trim(state.{num}))) is 0\n                    Set state.{message} to \"Enter a nonnegative amount in range\"\n                Else\n                    If state.{editing} is 0 and length(state.{rows}) is at least 100\n                        Set state.{message} to \"Record limit reached\"\n                    Else\n                        Let value is {numeric}\n                        If state.{editing} is 0\n                            Set state.{rows} to append(state.{rows},{{\"id\":state.{next},\"label\":trim(state.{label}),\"amount\":value}})\n                            Set state.{total} to state.{total} plus value\n                            Set state.{next} to state.{next} plus 1\n                            Set state.{message} to \"Added\"\n                        Else\n                            Let updated is []\n                            Let updated_total is 0\n                            For each item in state.{rows}\n                                If item.id is state.{editing}\n                                    Set item.label to trim(state.{label})\n                                    Set item.amount to value\n                                Set updated to append(updated,item)\n                                Set updated_total to updated_total plus item.amount\n                            Set state.{rows} to updated\n                            Set state.{total} to updated_total\n                            Set state.{message} to \"Saved\"\n                        Set state.{editing} to 0\n                        Set state.{label} to \"\"\n                        Set state.{num} to \"\"")),
        (key(i,"remove"),format!("Let remaining is []\n            Let remaining_total is 0\n            For each item in state.{rows}\n                If item.id is not event.value\n                    Set remaining to append(remaining,item)\n                    Set remaining_total to remaining_total plus item.amount\n            Set state.{rows} to remaining\n            Set state.{total} to remaining_total\n            If state.{editing} is event.value\n                Set state.{editing} to 0\n                Set state.{label} to \"\"\n                Set state.{num} to \"\"\n            Set state.{message} to \"Removed\"")),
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
    let query = state[field(i, "query")]
        .as_str()
        .ok_or_else(fail)?
        .to_lowercase();
    let mut visible = rows
        .iter()
        .filter(|r| {
            r["label"]
                .as_str()
                .is_some_and(|s| s.to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
    match state[field(i, "sort")].as_str().ok_or_else(fail)? {
        "Insertion" => {}
        "Name A–Z" => {
            visible.sort_by_cached_key(|r| r["label"].as_str().unwrap_or("").to_lowercase())
        }
        "Amount ascending" => visible.sort_by_key(|r| r["amount"].as_i64().unwrap_or(0)),
        "Amount descending" => {
            visible.sort_by_key(|r| std::cmp::Reverse(r["amount"].as_i64().unwrap_or(0)))
        }
        _ => return Err(fail()),
    }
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
        || view["children"][3]["label"]
            != if state[field(i, "editing")] == json!(0) {
                "Add"
            } else {
                "Save"
            }
        || view["children"][4]["kind"] != "table"
        || view["children"][5]["text"] != format!("{total}{}", amount(sum, money))
        || view["children"][6]["text"] != state[field(i, "message")]
        || view["children"][7]["value"] != state[field(i, "query")]
        || view["children"][8]["value"] != state[field(i, "sort")]
        || view["children"][9]["disabled"] != json!(state[field(i, "editing")] == json!(0))
        || visible.len() != drawn.len()
    {
        return Err(fail());
    }
    if kind == Kind::ExpenseExport {
        let mut csv = String::from("Category,Amount\r\n");
        for row in rows {
            let label = row["label"].as_str().ok_or_else(fail)?;
            let protected = if label.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠']) {
                format!("'{label}")
            } else {
                label.to_owned()
            };
            csv.push_str(&format!(
                "\"{}\",{}\r\n",
                protected.replace('"', "\"\""),
                amount(row["amount"].as_i64().ok_or_else(fail)?, true)
            ));
        }
        let export = &view["children"][10];
        if export["kind"] != "button"
            || export["local_download"] != true
            || export["filename"] != "expenses.csv"
            || export["label"] != "Export CSV"
            || export["content"] != csv
        {
            return Err(fail());
        }
    }
    for (r, d) in visible.into_iter().zip(drawn) {
        if d["children"][0]["children"][0]["text"] != r["label"]
            || d["children"][1]["children"][0]["text"]
                != amount(r["amount"].as_i64().ok_or_else(fail)?, money)
            || d["children"][2]["children"][0]["key"] != format!("records-{i}-remove-{}", r["id"])
            || d["children"][2]["children"][1]["key"] != format!("records-{i}-edit-{}", r["id"])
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

fn whole_value(s: &str, max: usize) -> Option<i64> {
    let s = s.trim();
    (s.len() <= max && !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}
fn cents_value(s: &str, max: usize) -> Option<i64> {
    let mut parts = s.trim().split('.');
    let whole = whole_value(parts.next()?, max)?;
    let frac = parts
        .next()
        .map(|v| whole_value(v, 2).map(|n| if v.len() == 1 { n * 10 } else { n }))
        .unwrap_or(Some(0))?;
    if parts.next().is_some() {
        return None;
    }
    Some(whole * 100 + frac)
}
pub fn reorder_status(qty: &str, threshold: &str) -> String {
    match whole_value(qty, 6).zip(whole_value(threshold, 6)) {
        Some((q, t)) if q < t => "Reorder",
        Some(_) => "Stock sufficient",
        None => "Enter valid quantity and threshold",
    }
    .into()
}
pub fn discount_total(price: &str, rate: &str) -> String {
    let Some((price, basis)) = cents_value(price, 6).zip(cents_value(rate, 3)) else {
        return "Enter a valid price and discount percent".into();
    };
    if basis > 10000 {
        return "Discount must be 0–100 percent".into();
    }
    let numerator = price * (10000 - basis);
    if numerator % 10000 != 0 {
        return "Result requires rounding; specify precision".into();
    }
    format!("Final price: {}", amount(numerator / 10000, true))
}
