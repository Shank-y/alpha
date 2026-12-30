//! Local text records with validated contact emails or a bounded ticket
//! status. Filtering and removal operate only on supplied VM state.
use super::emit;
use crate::Diagnostic;
use serde_json::{json, Value};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Customer,
    Support,
}
impl Kind {
    pub fn schema(self) -> (&'static str, &'static str, &'static str, bool) {
        match self {
            Self::Customer => ("Customer list", "Name", "Email", false),
            Self::Support => ("Support tickets", "Title", "Description", true),
        }
    }
    pub fn canonical(self) -> &'static str {
        match self {
            Self::Customer => "customer-records",
            Self::Support => "support-records",
        }
    }
}
pub fn field(i: usize, s: &str) -> String {
    format!("textrecords{i}{s}")
}
pub fn key(i: usize, s: &str) -> String {
    format!("textrecords-{i}-{s}")
}
fn q(s: &str) -> Result<String, Diagnostic> {
    emit::quote(s)
}
pub fn initial(i: usize, kind: Kind) -> Vec<(String, Value)> {
    let (_, _, _, support) = kind.schema();
    [
        ("rows", json!([])),
        ("first", json!("")),
        ("second", json!("")),
        ("status", json!(if support { "Open" } else { "" })),
        ("query", json!("")),
        ("next", json!(1)),
        ("message", json!("Enter a record")),
        ("editing", json!(0)),
    ]
    .into_iter()
    .map(|(s, v)| (field(i, s), v))
    .collect()
}
pub const HELPERS: &str = r#"Function TEXT_RECORD_SAVE_LABEL with editing as Integer returns Text
    If editing is 0
        Return "Add"
    Return "Save"

Function TEXT_RECORD_ROWS with rows as List,prefix as Text,action as Text,edit_prefix as Text,edit_action as Text,query as Text,support as Boolean returns List
    Let result is []
    For each item in rows
        If contains(lowercase(item.first),lowercase(query))
            Let cells is [{"kind":"table_cell","children":[{"kind":"text","text":item.first}]},{"kind":"table_cell","children":[{"kind":"text","text":item.second}]}]
            If support
                Set cells to append(cells,{"kind":"table_cell","children":[{"kind":"text","text":item.status}]})
            Set cells to append(cells,{"kind":"table_cell","children":[{"kind":"button","key":prefix plus text(item.id),"label":"Remove " plus item.first,"action":action,"payload":item.id},{"kind":"button","key":edit_prefix plus text(item.id),"label":"Edit " plus item.first,"action":edit_action,"payload":item.id}]})
            Set result to append(result,{"kind":"table_row","children":cells})
    Return result

"#;
pub fn expression(i: usize, kind: Kind) -> Result<String, Diagnostic> {
    let (title, first, second, support) = kind.schema();
    let mut columns = vec![first, second];
    if support {
        columns.push("Status");
    }
    columns.push("Action");
    let header = json!({"kind":"table_head","children":[{"kind":"table_row","children":columns.iter().map(|name|json!({"kind":"table_header","children":[{"kind":"text","text":name}]})).collect::<Vec<_>>()}]});
    let input = |s: &str, label: &str, ty: &str| -> Result<String, Diagnostic> {
        Ok(format!("{{\"kind\":\"input\",\"key\":{},\"label\":{},\"input_type\":{},\"action\":{},\"value\":state.{}}}",q(&key(i,s))?,q(label)?,q(ty)?,q(&key(i,s))?,field(i,s)))
    };
    let extra = if support {
        format!("{{\"kind\":\"select\",\"key\":{},\"label\":\"Status\",\"action\":{},\"value\":state.{},\"options\":[{{\"label\":\"Open\",\"value\":\"Open\"}},{{\"label\":\"Closed\",\"value\":\"Closed\"}}]}}",q(&key(i,"status"))?,q(&key(i,"status"))?,field(i,"status"))
    } else {
        input("query", "Search", "search")?
    };
    let mut children=vec![
        format!("{{\"kind\":\"heading\",\"text\":{}}}",q(title)?),
        input("first",first,"text")?,input("second",second,if support{"textarea"}else{"email"})?,extra,
        format!("{{\"kind\":\"button\",\"key\":{},\"label\":TEXT_RECORD_SAVE_LABEL(state.{}),\"action\":{}}}",q(&key(i,"add"))?,field(i,"editing"),q(&key(i,"add"))?),
        format!("{{\"kind\":\"table\",\"children\":[{},{{\"kind\":\"table_body\",\"children\":TEXT_RECORD_ROWS(state.{},{},{},{},{},state.{},{support})}}]}}",emit::literal(&header)?,field(i,"rows"),q(&format!("textrecords-{i}-remove-"))?,q(&key(i,"remove"))?,q(&format!("textrecords-{i}-edit-"))?,q(&key(i,"edit"))?,field(i,"query")),
        format!("{{\"kind\":\"status\",\"text\":state.{}}}",field(i,"message")),
        format!("{{\"kind\":\"button\",\"key\":{},\"label\":\"Cancel\",\"action\":{},\"disabled\":state.{} is 0}}",q(&key(i,"cancel"))?,q(&key(i,"cancel"))?,field(i,"editing")),
    ];
    if support {
        children.push(input("query", "Search", "search")?);
    }
    Ok(format!(
        "{{\"kind\":\"section\",\"children\":[{}]}}",
        children.join(",")
    ))
}
pub fn actions(i: usize, kind: Kind) -> Result<Vec<(String, String)>, Diagnostic> {
    let (_, _, _, support) = kind.schema();
    let mut out = Vec::new();
    for s in ["first", "second", "query", "status"] {
        out.push((
            key(i, s),
            format!("Set state.{} to event.value", field(i, s)),
        ));
    }
    let rows = field(i, "rows");
    let first = field(i, "first");
    let second = field(i, "second");
    let status = field(i, "status");
    let next = field(i, "next");
    let message = field(i, "message");
    let condition = if support {
        format!("length(trim(state.{second})) is 0 or length(trim(state.{second})) is above 1024")
    } else {
        let pattern = q(
            r"^[A-Za-z0-9_+\-]+(\.[A-Za-z0-9_+\-]+)*@[A-Za-z0-9]([A-Za-z0-9\-]*[A-Za-z0-9])?(\.[A-Za-z0-9]([A-Za-z0-9\-]*[A-Za-z0-9])?)+$",
        )?;
        format!("length(regex_find({pattern},trim(state.{second}))) is 0")
    };
    let diagnostic = if support {
        "Enter an issue description"
    } else {
        "Enter a valid email format"
    };
    let editing = field(i, "editing");
    let default_status = if support { "Open" } else { "" };
    out.push((key(i,"edit"),format!("For each item in state.{rows}\n                If item.id is event.value\n                    Set state.{editing} to item.id\n                    Set state.{first} to item.first\n                    Set state.{second} to item.second\n                    Set state.{status} to item.status\n                    Set state.{message} to \"Editing\"")));
    out.push((key(i,"cancel"),format!("Set state.{editing} to 0\n            Set state.{first} to \"\"\n            Set state.{second} to \"\"\n            Set state.{status} to \"{default_status}\"\n            Set state.{message} to \"Cancelled\"")));
    out.push((key(i,"add"),format!("If length(trim(state.{first})) is 0 or length(trim(state.{first})) is above 120\n                Set state.{message} to \"Enter a record title\"\n            Else\n                If {condition}\n                    Set state.{message} to \"{diagnostic}\"\n                Else\n                    If state.{editing} is 0 and length(state.{rows}) is at least 100\n                        Set state.{message} to \"Record limit reached\"\n                    Else\n                        If state.{editing} is 0\n                            Set state.{rows} to append(state.{rows},{{\"id\":state.{next},\"first\":trim(state.{first}),\"second\":trim(state.{second}),\"status\":state.{status}}})\n                            Set state.{next} to state.{next} plus 1\n                            Set state.{message} to \"Added\"\n                        Else\n                            Let updated is []\n                            For each item in state.{rows}\n                                If item.id is state.{editing}\n                                    Set item.first to trim(state.{first})\n                                    Set item.second to trim(state.{second})\n                                    Set item.status to state.{status}\n                                Set updated to append(updated,item)\n                            Set state.{rows} to updated\n                            Set state.{message} to \"Saved\"\n                        Set state.{editing} to 0\n                        Set state.{first} to \"\"\n                        Set state.{second} to \"\"")));
    out.push((key(i,"remove"),format!("Let remaining is []\n            For each item in state.{rows}\n                If item.id is not event.value\n                    Set remaining to append(remaining,item)\n            Set state.{rows} to remaining\n            If state.{editing} is event.value\n                Set state.{editing} to 0\n                Set state.{first} to \"\"\n                Set state.{second} to \"\"\n                Set state.{status} to \"{default_status}\"\n            Set state.{message} to \"Removed\"")));
    Ok(out)
}
pub fn verify(
    i: usize,
    kind: Kind,
    state: &Value,
    view: &Value,
    line: usize,
) -> Result<(), Diagnostic> {
    let (title, first, second, support) = kind.schema();
    let fail = || Diagnostic::new(line, "Text record collection does not match checked state");
    let query = state[field(i, "query")]
        .as_str()
        .ok_or_else(fail)?
        .to_lowercase();
    let items = state[field(i, "rows")].as_array().ok_or_else(fail)?;
    let expected = items
        .iter()
        .filter(|v| {
            v["first"]
                .as_str()
                .is_some_and(|s| s.to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
    let drawn = view["children"][5]["children"][1]["children"]
        .as_array()
        .ok_or_else(fail)?;
    if view["kind"] != "section"
        || view["children"][0]["text"] != title
        || view["children"][1]["label"] != first
        || view["children"][1]["value"] != state[field(i, "first")]
        || view["children"][2]["label"] != second
        || view["children"][2]["value"] != state[field(i, "second")]
        || view["children"][3]["label"] != if support { "Status" } else { "Search" }
        || view["children"][3]["value"] != state[field(i, if support { "status" } else { "query" })]
        || view["children"][4]["label"]
            != if state[field(i, "editing")] == json!(0) {
                "Add"
            } else {
                "Save"
            }
        || view["children"][6]["text"] != state[field(i, "message")]
        || view["children"][7]["disabled"] != json!(state[field(i, "editing")] == json!(0))
        || (support && view["children"][8]["value"] != state[field(i, "query")])
        || drawn.len() != expected.len()
    {
        return Err(fail());
    }
    for (v, r) in drawn.iter().zip(expected) {
        if v["children"][0]["children"][0]["text"] != r["first"]
            || v["children"][1]["children"][0]["text"] != r["second"]
            || (support && v["children"][2]["children"][0]["text"] != r["status"])
            || v["children"][if support { 3 } else { 2 }]["children"][0]["key"]
                != format!("textrecords-{i}-remove-{}", r["id"])
            || v["children"][if support { 3 } else { 2 }]["children"][1]["key"]
                != format!("textrecords-{i}-edit-{}", r["id"])
        {
            return Err(fail());
        }
    }
    Ok(())
}
