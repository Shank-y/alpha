//! Offline, versioned reusable modules. All program behaviour is authored in
//! Alpha; this layer validates configuration, selects stored code and emits
//! checked source. Planned rows are discoverable but cannot be generated.
use crate::{
    core::{self, value::Value, Limits},
    Diagnostic,
};
use serde_json::{json, Value as Json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

fn bad(m: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, m)
}
type Result<T> = std::result::Result<T, Diagnostic>;
const CATALOG: &str = include_str!("../modules/catalog.json");
fn entries() -> Result<Vec<Json>> {
    let rows: Vec<Json> =
        serde_json::from_str(CATALOG).map_err(|_| bad("invalid built-in module catalog"))?;
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut originals = BTreeSet::new();
    for row in &rows {
        for field in ["id", "name", "title", "group"] {
            if row[field].as_str().is_none() {
                return Err(bad("invalid module metadata"));
            }
        }
        if !ids.insert(row["id"].as_str().unwrap()) || !names.insert(row["name"].as_str().unwrap())
        {
            return Err(bad("duplicate module identifier"));
        }
        for v in row["aliases"]
            .as_array()
            .ok_or_else(|| bad("invalid aliases"))?
        {
            if !names.insert(v.as_str().ok_or_else(|| bad("invalid alias"))?) {
                return Err(bad("duplicate module alias"));
            }
        }
        for v in row["original"]
            .as_array()
            .ok_or_else(|| bad("invalid origin"))?
        {
            if !originals.insert(v.as_str().ok_or_else(|| bad("invalid origin"))?) {
                return Err(bad("duplicate origin"));
            }
        }
    }
    if rows.len() != 168 || originals.len() != 200 {
        return Err(bad(
            "module catalog must reconcile 168 modules and 200 original entries",
        ));
    }
    Ok(rows)
}
fn ready(row: &Json) -> bool {
    !row["implementation"].is_null()
}
fn summary(row: &Json) -> Json {
    json!({"id":row["id"],"name":row["name"],"title":row["title"],"group":row["group"],"aliases":row["aliases"],"status":if ready(row){"ready"}else{"planned"},"kind":row["implementation"]["kind"]})
}
pub fn list(query: Option<&str>) -> Result<Json> {
    let rows = entries()?;
    let q = query.unwrap_or("").to_ascii_lowercase();
    let matched: Vec<_> = rows
        .iter()
        .filter(|r| q.is_empty() || summary(r).to_string().to_ascii_lowercase().contains(&q))
        .map(summary)
        .collect();
    Ok(
        json!({"total":rows.len(),"ready":rows.iter().filter(|r|ready(r)).count(),"matched":matched.len(),"modules":matched}),
    )
}
fn find(id: &str) -> Result<Json> {
    entries()?
        .into_iter()
        .find(|r| {
            r["id"].as_str().is_some_and(|v| v.eq_ignore_ascii_case(id))
                || r["name"]
                    .as_str()
                    .is_some_and(|v| v.eq_ignore_ascii_case(id))
                || r["aliases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v.as_str().is_some_and(|v| v.eq_ignore_ascii_case(id)))
        })
        .ok_or_else(|| bad("unknown exact module ID or alias"))
}
pub fn inspect(id: &str) -> Result<Json> {
    let row = find(id)?;
    let mut out = summary(&row);
    out["original"] = row["original"].clone();
    // Bounded entry context; source is deliberately omitted until requested.
    if ready(&row) {
        let i = &row["implementation"];
        out["default_config"] = i["input"].clone();
        out["result_type"] = i["result_type"].clone();
        out["requirements"] = i["requirements"].clone();
        out["customization"]=json!("Override known keys in a JSON object; title and light/dark theme can be customized for generated UI.");
    }
    Ok(out)
}
pub fn source(id: &str) -> Result<String> {
    let row = find(id)?;
    row["implementation"]["source"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| bad("module is planned or has no single source"))
}
fn config(row: &Json, overrides: &Json) -> Result<Json> {
    let i = &row["implementation"];
    let mut cfg = i["input"]
        .as_object()
        .ok_or_else(|| bad("missing default configuration"))?
        .clone();
    for (k, v) in overrides
        .as_object()
        .ok_or_else(|| bad("module config must be a JSON object"))?
    {
        let original = cfg
            .get(k)
            .ok_or_else(|| bad(format!("unknown configuration field {k}")))?;
        let same = match (original, v) {
            (Json::Number(a), Json::Number(b)) => !a.is_i64() || b.is_i64(),
            (Json::String(_), Json::String(_))
            | (Json::Bool(_), Json::Bool(_))
            | (Json::Array(_), Json::Array(_))
            | (Json::Object(_), Json::Object(_))
            | (Json::Null, _) => true,
            _ => false,
        };
        if !same {
            return Err(bad(format!("incorrect configuration type for {k}")));
        }
        cfg.insert(k.clone(), v.clone());
    }
    let value = Json::Object(cfg);
    if value.to_string().len() > 32768 {
        return Err(bad("module configuration byte limit"));
    }
    Ok(value)
}
fn quote(s: &str) -> Result<String> {
    if s.len() > 8192
        || s.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(bad("unsupported module text or text exceeds limit"));
    }
    Ok(format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t")
    ))
}
fn literal(j: &Json) -> Result<String> {
    Ok(match j {
        Json::Null => "nothing".into(),
        Json::Bool(v) => v.to_string(),
        Json::Number(n) => {
            if let Some(n) = n.as_i64() {
                n.to_string()
            } else if n.is_f64() {
                let n = n
                    .as_f64()
                    .filter(|v| v.is_finite() && v.abs() <= 1e12)
                    .ok_or_else(|| bad("number outside configuration bounds"))?;
                format!("{n:.12}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned()
            } else {
                return Err(bad("integer configuration exceeds i64"));
            }
        }
        Json::String(s) => quote(s)?,
        Json::Array(a) => format!(
            "[{}]",
            a.iter().map(literal).collect::<Result<Vec<_>>>()?.join(",")
        ),
        Json::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| Ok(format!("{}:{}", quote(k)?, literal(v)?)))
                .collect::<Result<Vec<_>>>()?
                .join(",")
        ),
    })
}
fn val(j: &Json) -> Result<Value> {
    Ok(match j {
        Json::Null => Value::Nothing,
        Json::Bool(v) => Value::Boolean(*v),
        Json::Number(n) => {
            if let Some(v) = n.as_i64() {
                Value::Integer(v)
            } else if n.is_f64() {
                Value::Decimal(n.as_f64().ok_or_else(|| bad("invalid number"))?)
            } else {
                return Err(bad("integer exceeds i64"));
            }
        }
        Json::String(v) => Value::text(v),
        Json::Array(a) => Value::list(a.iter().map(val).collect::<Result<Vec<_>>>()?),
        Json::Object(o) => Value::map(
            o.iter()
                .map(|(k, v)| Ok((k.as_str().into(), val(v)?)))
                .collect::<Result<BTreeMap<_, _>>>()?,
        ),
    })
}
fn function(row: &Json) -> Result<&str> {
    row["implementation"]["function"]
        .as_str()
        .ok_or_else(|| bad("module has no reusable function"))
}
fn code(row: &Json) -> Result<&str> {
    row["implementation"]["source"]
        .as_str()
        .ok_or_else(|| bad("module is not implemented yet"))
}
fn validate_theme(theme: &str) -> Result<(&str, &str)> {
    match theme {
        "light" => Ok(("#F0F6F5", "#142B38")),
        "dark" => Ok(("#142B38", "#E8F2F1")),
        _ => Err(bad("theme must be light or dark")),
    }
}
fn action_app(title: &str, theme: &str, config: &Json, row: &Json) -> Result<String> {
    let (bg, fg) = validate_theme(theme)?;
    let function = function(row)?;
    let src = code(row)?;
    let cfg = literal(config)?;
    let title = quote(title)?;
    // Interactive scalar field scaffold. Structured values remain configurable data.
    let mut cases = String::new();
    let mut fields = String::new();
    let obj = config
        .as_object()
        .ok_or_else(|| bad("config must be map"))?;
    let mut initial = serde_json::Map::new();
    for (k, v) in obj {
        if !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(bad("unsupported field identifier"));
        }
        let action = format!("field_{k}");
        let label = quote(&k.replace('_', " "))?;
        if v.is_string() || v.is_number() || v.is_boolean() {
            initial.insert(
                k.clone(),
                Json::String(match v {
                    Json::String(s) => s.clone(),
                    _ => v.to_string(),
                }),
            );
            cases.push_str(&format!(
                "        When \"{action}\"\n            Set state.fields[\"{k}\"] to event.value\n"
            ));
            fields.push_str(&format!("    Set nodes to append(nodes,{{\"kind\":\"input\",\"key\":\"{action}\",\"label\":{label},\"action\":\"{action}\",\"value\":state.fields[\"{k}\"]}})\n"));
        }
    }
    let mut conversion = String::new();
    for (k, v) in obj {
        if v.is_string() {
            conversion.push_str(&format!("    Set data[\"{k}\"] to fields[\"{k}\"]\n"));
        } else if v.is_number() {
            let convert = if v.as_i64().is_some() {
                "integer"
            } else {
                "number"
            };
            conversion.push_str(&format!("    Let field_{k} is fields[\"{k}\"]\n    Assert length(field_{k}) is above 0 and length(field_{k}) is at most 14, \"Enter a valid number\"\n    For each char_{k} in field_{k}\n        Assert contains(\"0123456789.-\",char_{k}), \"Invalid number\"\n    Set data[\"{k}\"] to {convert}(field_{k})\n"));
        } else if v.is_boolean() {
            conversion.push_str(&format!("    Assert fields[\"{k}\"] is \"true\" or fields[\"{k}\"] is \"false\", \"Enter true or false\"\n    Set data[\"{k}\"] to fields[\"{k}\"] is \"true\"\n"));
        }
    }
    let initial = literal(&Json::Object(initial))?;
    let kind = row["implementation"]["kind"].as_str().unwrap_or("logic");
    let output = if kind == "view" {
        "    If state.ok\n        Set nodes to append(nodes,state.result)\n"
    } else {
        "    If state.ok\n        Set nodes to append(nodes,{\"kind\":\"text\",\"text\":text(state.result)})\n"
    };
    Ok(format!(
        r#"Program {title}
{src}
Function MODULE_EVALUATE with fields as Map returns Any
    Let data is {cfg}
{conversion}    Return {function}(data)
Function APP_INIT returns Map
    Let fields is {initial}
    Let value is try_invoke(function_ref("MODULE_EVALUATE"),[fields])
    Return {{"fields":fields,"result":get(value,"value"),"ok":value.ok,"message":"Ready","last":""}}
Function APP_UPDATE with state as Map,event as Map returns Map
    Choose event.action
{cases}        When "calculate"
            Let value is try_invoke(function_ref("MODULE_EVALUATE"),[state.fields])
            Set state.ok to value.ok
            Set state.result to get(value,"value")
            Set state.message to "Updated"
            If not value.ok
                Set state.message to "Check inputs"
        Otherwise
            Set state.last to event.action
    Return state
Function APP_VIEW with state as Map returns Map
    Let nodes is [{{"kind":"heading","level":1,"text":{title}}}]
{fields}    Set nodes to append(nodes,{{"kind":"button","key":"calculate","label":"Run","action":"calculate"}})
    Set nodes to append(nodes,{{"kind":"status","text":state.message}})
{output}    Return {{"kind":"column","children":nodes,"style":{{"background":"{bg}","color":"{fg}","padding":18,"radius":16,"gap":10}}}}
"#
    ))
}
pub fn generate(
    id: &str,
    overrides: &Json,
    title: Option<&str>,
    theme: &str,
    app: bool,
) -> Result<String> {
    let row = find(id)?;
    if !ready(&row) {
        return Err(bad("module is planned; no executable implementation yet"));
    }
    let cfg = config(&row, overrides)?;
    let title = title.unwrap_or(row["title"].as_str().unwrap());
    validate_theme(theme)?;
    let kind = row["implementation"]["kind"].as_str().unwrap_or("");
    let app = app || row["implementation"]["preferred"] == "app";
    let out = if kind == "app" {
        if !overrides.as_object().is_some_and(|o| o.is_empty()) {
            return Err(bad("this standalone app template does not accept arbitrary config; edit generated Alpha source"));
        }
        let (bg, fg) = validate_theme(theme)?;
        code(&row)?
            .replace("__MODULE_TITLE__", &quote(title)?)
            .replace("__MODULE_BACKGROUND__", bg)
            .replace("__MODULE_FOREGROUND__", fg)
    } else if kind == "host" {
        if app {
            return Err(bad(
                "host module requires explicit caller policy; cannot run in browser",
            ));
        }
        format!(
            "Program {}\n{}\nShow {}({})\n",
            quote(title)?,
            code(&row)?,
            function(&row)?,
            literal(&cfg)?
        )
    } else if app || kind == "view" {
        action_app(title, theme, &cfg, &row)?
    } else {
        format!(
            "Program {}\n{}\nShow {}({})\n",
            quote(title)?,
            code(&row)?,
            function(&row)?,
            literal(&cfg)?
        )
    };
    let program = core::compile(&out)?;
    #[cfg(feature = "browser")]
    if app || kind == "view" || kind == "app" {
        crate::app::App::new(program)?;
    }
    #[cfg(not(feature = "browser"))]
    let _ = program;
    Ok(out)
}
pub fn compose(manifest: &Json) -> Result<String> {
    let title = quote(manifest["title"].as_str().unwrap_or("Alpha composition"))?;
    let (bg, fg) = validate_theme(manifest["theme"].as_str().unwrap_or("light"))?;
    let modules = manifest["modules"]
        .as_array()
        .ok_or_else(|| bad("composition requires modules list"))?;
    if modules.is_empty() || modules.len() > 24 {
        return Err(bad("composition requires 1–24 modules"));
    }
    let mut body = String::new();
    let mut funcs = String::new();
    let mut used = BTreeSet::new();
    for (i, selection) in modules.iter().enumerate() {
        let row = find(
            selection["id"]
                .as_str()
                .ok_or_else(|| bad("missing module ID"))?,
        )?;
        let kind = row["implementation"]["kind"].as_str().unwrap_or("");
        if !matches!(kind, "logic" | "view") {
            return Err(bad("composition currently supports ready logic/view modules, not host or standalone apps"));
        }
        let cfg = config(&row, selection.get("config").unwrap_or(&json!({})))?;
        if used.insert(row["name"].to_string()) {
            funcs.push_str(code(&row)?);
            funcs.push('\n');
        }
        let call = format!("{}({})", function(&row)?, literal(&cfg)?);
        body.push_str(&format!("    Let part_{i} is {call}\n"));
        if kind == "view" {
            body.push_str(&format!("    Set children to append(children,part_{i})\n"));
        } else {
            body.push_str(&format!("    Set children to append(children,{{\"kind\":\"text\",\"text\":text(part_{i})}})\n"));
        }
    }
    let source = format!(
        r#"Program {title}
{funcs}
Function APP_INIT returns Map
    Return {{"last":""}}
Function APP_UPDATE with state as Map,event as Map returns Map
    Set state.last to event.action
    Return state
Function APP_VIEW with state as Map returns Map
    Let children is [{{"kind":"heading","text":{title}}}]
{body}    Return {{"kind":"column","children":children,"style":{{"background":"{bg}","color":"{fg}","padding":16,"gap":10}}}}
"#
    );
    let program = core::compile(&source)?;
    #[cfg(feature = "browser")]
    crate::app::App::new(program)?;
    #[cfg(not(feature = "browser"))]
    let _ = program;
    Ok(source)
}
fn equivalent(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Integer(n), Value::Decimal(d)) | (Value::Decimal(d), Value::Integer(n)) => {
            n.unsigned_abs() <= 9_007_199_254_740_992u64 && *d == *n as f64
        }
        (Value::List(a), Value::List(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| equivalent(a, b))
        }
        (Value::Map(a), Value::Map(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|w| equivalent(v, w)))
        }
        _ => a == b,
    }
}
pub fn check() -> Result<Json> {
    let rows = entries()?;
    let mut count = 0;
    let mut hosts = 0;
    for row in rows.iter().filter(|r| ready(r)) {
        let i = &row["implementation"];
        let kind = i["kind"]
            .as_str()
            .ok_or_else(|| bad("missing implementation kind"))?;
        let id = row["id"].as_str().unwrap();
        let src = generate(id, &json!({}), None, "light", false)
            .map_err(|e| bad(format!("{id}: {e}")))?;
        if matches!(kind, "logic" | "view") {
            let lib = core::compile(code(row)?)?;
            let arg = val(&i["input"])?;
            let result = core::execute_function(&lib, function(row)?, vec![arg], Limits::default())
                .map_err(|e| bad(format!("{id}: {e}")))?;
            if let Some(expected) = i.get("expected") {
                let expected = val(expected)?;
                if !equivalent(&result.return_value, &expected) {
                    return Err(bad(format!(
                        "{id}: expected {expected}, got {}",
                        result.return_value
                    )));
                }
            } else if kind == "view" {
                let Value::Map(v) = result.return_value else {
                    return Err(bad(format!("{id}: expected view map")));
                };
                if !v.contains_key("kind") {
                    return Err(bad(format!("{id}: missing view kind")));
                }
            } else {
                return Err(bad(format!("{id}: missing expected result")));
            }
        } else if kind == "app" {
            let program = core::compile(&src)?;
            for test in i["tests"]
                .as_array()
                .ok_or_else(|| bad("app requires tests"))?
            {
                let args = test["args"]
                    .as_array()
                    .ok_or_else(|| bad("invalid app args"))?
                    .iter()
                    .map(val)
                    .collect::<Result<Vec<_>>>()?;
                let result = core::execute_function(
                    &program,
                    test["function"]
                        .as_str()
                        .ok_or_else(|| bad("missing test function"))?,
                    args,
                    Limits::default(),
                )?;
                if !equivalent(&result.return_value, &val(&test["expected"])?) {
                    return Err(bad(format!("{id}: app test mismatch")));
                }
            }
        } else if kind == "host" {
            hosts += 1;
        } else {
            return Err(bad("unknown implementation mode"));
        }
        count += 1;
    }
    Ok(
        json!({"total":rows.len(),"ready":count,"planned":rows.len()-count,"host_templates_requiring_fixtures":hosts}),
    )
}
pub fn read_json(path: &Path) -> Result<Json> {
    let data = fs::read(path).map_err(|_| bad("cannot read module configuration"))?;
    if data.len() > 65536 {
        return Err(bad("configuration byte limit"));
    }
    serde_json::from_slice(&data).map_err(|_| bad("invalid module configuration JSON"))
}
pub fn write_new(path: &Path, source: &str) -> Result<()> {
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|_| bad("output already exists or cannot create it"))?;
    if f.write_all(source.as_bytes()).is_err() {
        drop(f);
        let _ = fs::remove_file(path);
        return Err(bad("cannot write generated source"));
    }
    Ok(())
}
