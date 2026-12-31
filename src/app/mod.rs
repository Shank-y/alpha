//! Host-independent interactive application model. Application actions and
//! view calculations execute on the same Alpha Core VM, including in Wasm.
pub mod api;
pub mod audit;
pub mod bundle;
pub mod platform;
#[cfg(feature = "server")]
pub mod preview;
pub mod pwa;
mod scene;
mod ssr;
mod style;
use crate::{
    core::{
        self,
        ir::Program,
        value::{Type, Value},
        Limits,
    },
    Diagnostic,
};
use serde_json::{json, Value as Json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
const MAX_STATE: usize = 131_072;
const MAX_VIEW: usize = 262_144;
const MAX_NODES: usize = 1024;
fn bad(e: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, e)
}
fn mapping(v: &Value) -> Result<&BTreeMap<Arc<str>, Value>, Diagnostic> {
    if let Value::Map(m) = v {
        Ok(m)
    } else {
        Err(bad("expected MAP"))
    }
}
fn text(v: &Value) -> Result<&str, Diagnostic> {
    if let Value::Text(s) = v {
        Ok(s)
    } else {
        Err(bad("expected TEXT"))
    }
}
fn list(v: &Value) -> Result<&[Value], Diagnostic> {
    if let Value::List(xs) = v {
        Ok(xs)
    } else {
        Err(bad("expected LIST"))
    }
}
fn valmap(items: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::map(items.into_iter().map(|(k, v)| (Arc::from(k), v)).collect())
}
fn attr<'a>(m: &'a BTreeMap<Arc<str>, Value>, key: &str) -> Result<&'a Value, Diagnostic> {
    m.get(key)
        .ok_or_else(|| bad(format!("missing property {key}")))
}
fn optional_bool(m: &BTreeMap<Arc<str>, Value>, key: &str) -> Result<bool, Diagnostic> {
    match m.get(key) {
        None => Ok(false),
        Some(Value::Boolean(b)) => Ok(*b),
        _ => Err(bad(format!("{key} must be BOOLEAN"))),
    }
}
fn optional_text<'a>(m: &'a BTreeMap<Arc<str>, Value>, key: &str) -> Result<&'a str, Diagnostic> {
    m.get(key).map_or(Ok(""), text)
}
fn label(m: &BTreeMap<Arc<str>, Value>) -> Result<&str, Diagnostic> {
    let s = text(attr(m, "label")?)?;
    if s.trim().is_empty() {
        return Err(bad("control label cannot be empty"));
    }
    Ok(s)
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}
#[derive(Clone, Debug)]
struct Control {
    kind: String,
    action: String,
    payload: Value,
    disabled: bool,
    options: Vec<String>,
    params: Value,
    dimensions: Option<(i64, i64)>,
}
#[derive(Default)]
struct Tree {
    controls: BTreeMap<String, Control>,
    keys: BTreeSet<String>,
    nodes: usize,
    open_dialogs: usize,
    timers: usize,
    requests: usize,
    frames: usize,
}
fn valid_child(parent: &str, child: &Value) -> Result<(), Diagnostic> {
    let child_kind = text(attr(mapping(child)?, "kind")?)?;
    let valid = match parent {
        "list" => child_kind == "item",
        "table" => matches!(child_kind, "table_head" | "table_body"),
        "table_head" | "table_body" => child_kind == "table_row",
        "table_row" => matches!(child_kind, "table_header" | "table_cell"),
        _ => !matches!(
            child_kind,
            "item" | "table_head" | "table_body" | "table_row" | "table_header" | "table_cell"
        ),
    };
    if !valid {
        return Err(bad("invalid semantic child node"));
    }
    Ok(())
}
impl Tree {
    fn render(
        &mut self,
        v: &Value,
        depth: usize,
        in_form: bool,
        inherited_disabled: bool,
    ) -> Result<Json, Diagnostic> {
        let mut out = self.render_node(v, depth, in_form, inherited_disabled)?;
        if let Some(style_value) = mapping(v)?.get("style") {
            out["style"] = style::checked(style_value)?;
        }
        Ok(out)
    }
    fn render_node(
        &mut self,
        v: &Value,
        depth: usize,
        in_form: bool,
        inherited_disabled: bool,
    ) -> Result<Json, Diagnostic> {
        self.nodes += 1;
        if depth > 24 || self.nodes > MAX_NODES {
            return Err(bad("view tree limit exceeded"));
        }
        let m = mapping(v)?;
        let kind = text(attr(m, "kind")?)?;
        let allowed: &[&str] = match kind {
            "column" | "row" | "section" | "list" | "item" | "table" | "table_head"
            | "table_body" | "table_row" | "table_header" | "table_cell" => {
                &["kind", "children", "label", "key"]
            }
            "image" => &["kind", "mime", "data", "alt"],
            "audio" | "video" => &["kind", "mime", "data", "label"],
            "dialog" => &[
                "kind", "key", "label", "action", "payload", "open", "children",
            ],
            "timer" => &["kind", "key", "action", "interval_ms", "repeat", "payload"],
            "request" => &["kind", "key", "action", "endpoint", "payload", "disabled"],
            "canvas" | "svg" => &[
                "kind", "key", "label", "action", "width", "height", "commands", "assets",
                "disabled",
            ],
            "scene3d" => &[
                "kind", "key", "label", "action", "width", "height", "vertices", "edges", "yaw",
                "pitch", "scale", "color", "disabled",
            ],
            "chart" => &["kind", "label", "labels", "values"],
            "frame" => &["kind", "key", "action", "interval_ms", "disabled"],
            "platform" => &[
                "kind",
                "key",
                "action",
                "label",
                "capability",
                "message",
                "disabled",
            ],
            "lifecycle" => &["kind", "key", "action"],
            "form" => &[
                "kind", "children", "key", "label", "action", "disabled", "payload",
            ],
            "heading" => &["kind", "text", "level"],
            "text" => &["kind", "text"],
            "status" => &["kind", "text", "status"],
            // A user-click-only local CSV export, never a host or network operation.
            "local-download" => &["kind", "key", "label", "filename", "content"],
            "button" => &[
                "kind",
                "key",
                "label",
                "action",
                "disabled",
                "payload",
                "accessible_label",
                "expanded",
            ],
            "submit" => &["kind", "key", "label", "disabled"],
            "input" => &[
                "kind",
                "key",
                "label",
                "action",
                "disabled",
                "value",
                "input_type",
                "required",
                "readonly",
                "error",
            ],
            "checkbox" => &["kind", "key", "label", "action", "disabled", "value"],
            "select" => &[
                "kind", "key", "label", "action", "disabled", "value", "options",
            ],
            "link" | "anchor" => &["kind", "key", "label", "route", "params", "disabled"],
            _ => return Err(bad(format!("unknown view kind {kind}"))),
        };
        if m.keys()
            .any(|k| k.as_ref() != "style" && !allowed.contains(&k.as_ref()))
        {
            return Err(bad(format!("unknown property in {kind}")));
        }
        match kind {
            "chart" => {
                let mut out = scene::chart(m)?;
                out["kind"] = json!("chart");
                out["label"] = json!(label(m)?);
                return Ok(out);
            }
            "heading" | "text" | "status" => {
                let status = optional_text(m, "status")?;
                if !matches!(status, "" | "ready" | "loading" | "error" | "empty") {
                    return Err(bad("invalid status kind"));
                }
                let level = if kind == "heading" {
                    match m.get("level") {
                        None => 2,
                        Some(Value::Integer(n)) if (1..=6).contains(n) => *n,
                        _ => return Err(bad("invalid heading level")),
                    }
                } else {
                    2
                };
                return Ok(
                    json!({"kind":kind,"text":text(attr(m,"text")?)?,"status":status,"level":level}),
                );
            }
            "local-download" => {
                let key = text(attr(m, "key")?)?;
                let filename = text(attr(m, "filename")?)?;
                let content = text(attr(m, "content")?)?;
                if !id(key)
                    || !self.keys.insert(key.into())
                    || filename.len() > 64
                    || !filename.ends_with(".csv")
                    || filename.len() <= 4
                    || !filename[..filename.len() - 4]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    || content.len() > 65_536
                    || content.contains('\0')
                    || in_form
                {
                    return Err(bad("invalid local CSV export"));
                }
                return Ok(
                    json!({"kind":"button","local_download":true,"key":key,"label":label(m)?,"filename":filename,"content":content,"disabled":inherited_disabled}),
                );
            }
            "image" | "audio" | "video" => {
                let mime = text(attr(m, "mime")?)?;
                let data = text(attr(m, "data")?)?;
                let valid = match kind {
                    "image" => matches!(
                        mime,
                        "image/png" | "image/jpeg" | "image/webp" | "image/gif"
                    ),
                    "audio" => matches!(mime, "audio/mpeg" | "audio/ogg" | "audio/wav"),
                    _ => matches!(mime, "video/mp4" | "video/webm"),
                };
                if !valid
                    || data.is_empty()
                    || data.len() > 160_000
                    || !data.len().is_multiple_of(4)
                    || !data
                        .bytes()
                        .all(|x| x.is_ascii_alphanumeric() || matches!(x, b'+' | b'/' | b'='))
                    || data.trim_end_matches('=').contains('=')
                    || data.len() - data.trim_end_matches('=').len() > 2
                {
                    return Err(bad("invalid bounded embedded media"));
                }
                let title = if kind == "image" {
                    text(attr(m, "alt")?)?
                } else {
                    label(m)?
                };
                if title.trim().is_empty() {
                    return Err(bad("media requires a meaningful label"));
                }
                return Ok(json!({"kind":kind,"mime":mime,"data":data,"label":title}));
            }
            "column" | "row" | "section" | "list" | "item" | "table" | "table_head"
            | "table_body" | "table_row" | "table_header" | "table_cell" => {
                let component_key = optional_text(m, "key")?;
                if !component_key.is_empty()
                    && (!id(component_key) || !self.keys.insert(component_key.into()))
                {
                    return Err(bad("invalid or duplicate component key"));
                }
                let mut children = Vec::new();
                for child in list(attr(m, "children")?)? {
                    valid_child(kind, child)?;
                    children.push(self.render(child, depth + 1, in_form, inherited_disabled)?);
                }
                return Ok(
                    json!({"kind":kind,"label":optional_text(m,"label")?,"key":component_key,"children":children}),
                );
            }
            _ => {}
        }
        if kind == "form" && in_form || kind == "submit" && !in_form {
            return Err(bad("invalid form nesting or submit outside form"));
        }
        let key = text(attr(m, "key")?)?;
        if !id(key) || !self.keys.insert(key.into()) {
            return Err(bad("invalid or duplicate control key"));
        }
        let title = if matches!(kind, "timer" | "request" | "frame" | "lifecycle") {
            ""
        } else {
            label(m)?
        };
        let open = kind == "dialog" && optional_bool(m, "open")?;
        if kind == "dialog" && open {
            if in_form || self.open_dialogs > 0 {
                return Err(bad("only one open dialog outside forms is allowed"));
            }
            self.open_dialogs += 1;
        }
        let disabled =
            inherited_disabled || optional_bool(m, "disabled")? || (kind == "dialog" && !open);
        let readonly = kind == "input" && optional_bool(m, "readonly")?;
        let action = if matches!(kind, "link" | "anchor") {
            "route"
        } else if kind == "submit" {
            "submit"
        } else {
            text(attr(m, "action")?)?
        };
        if !id(action) {
            return Err(bad("invalid action name"));
        }
        let mut payload = m.get("payload").cloned().unwrap_or(Value::Nothing);
        let mut options = Vec::new();
        let mut params = valmap([]);
        let mut dimensions = None;
        let mut out = json!({"kind":kind,"key":key,"label":title,"disabled":disabled});
        match kind {
            "input" => {
                let ty = optional_text(m, "input_type")?;
                if !matches!(
                    ty,
                    "" | "text"
                        | "number"
                        | "email"
                        | "search"
                        | "password"
                        | "date"
                        | "time"
                        | "datetime-local"
                        | "textarea"
                ) {
                    return Err(bad("unsupported input type"));
                }
                out["input_type"] = json!(if ty.is_empty() { "text" } else { ty });
                out["value"] = json!(optional_text(m, "value")?);
                out["required"] = json!(optional_bool(m, "required")?);
                out["readonly"] = json!(readonly);
                out["error"] = json!(optional_text(m, "error")?);
            }
            "checkbox" => out["value"] = json!(optional_bool(m, "value")?),
            "select" => {
                let mut seen = BTreeSet::new();
                let mut display = Vec::new();
                for option in list(attr(m, "options")?)? {
                    let opt = mapping(option)?;
                    if opt.len() != 2 {
                        return Err(bad("select options need label and value"));
                    }
                    let l = label(opt)?;
                    let val = text(attr(opt, "value")?)?;
                    if val.len() > 1024 || !seen.insert(val.to_owned()) {
                        return Err(bad("invalid or duplicate select value"));
                    }
                    options.push(val.to_owned());
                    display.push(json!({"label":l,"value":val}));
                }
                if options.is_empty() || options.len() > 256 {
                    return Err(bad("select option limit"));
                }
                let selected = text(attr(m, "value")?)?;
                if !options.iter().any(|s| s == selected) {
                    return Err(bad("select value absent from options"));
                }
                out["value"] = json!(selected);
                out["options"] = json!(display);
            }
            "button" => {
                out["accessible_label"] = json!(optional_text(m, "accessible_label")?);
                if m.contains_key("expanded") {
                    out["expanded"] = json!(optional_bool(m, "expanded")?);
                }
            }
            "canvas" | "svg" | "scene3d" => {
                let dims = scene::dimensions(m)?;
                dimensions = Some(dims);
                out["width"] = json!(dims.0);
                out["height"] = json!(dims.1);
                let drawing = if kind == "scene3d" {
                    scene::wireframe(m)?
                } else {
                    scene::draw(m)?
                };
                for (k, v) in drawing.as_object().unwrap() {
                    out[k] = v.clone();
                }
            }
            "platform" => {
                let alias = text(attr(m, "capability")?)?;
                let message = optional_text(m, "message")?;
                if !id(alias) || message.len() > 1024 {
                    return Err(bad("invalid platform capability or message"));
                }
                out["capability"] = json!(alias);
                out["message"] = json!(message);
                payload = Value::text(alias);
            }
            "lifecycle" => {}
            "frame" => {
                self.frames += 1;
                if self.frames > 2 {
                    return Err(bad("frame loop limit"));
                }
                let interval = match attr(m, "interval_ms")? {
                    Value::Integer(n) if (16..=1000).contains(n) => *n,
                    _ => return Err(bad("frame interval outside 16–1000 ms")),
                };
                out["interval_ms"] = json!(interval);
            }
            "request" => {
                self.requests += 1;
                if self.requests > 8 {
                    return Err(bad("request node limit"));
                }
                let endpoint = text(attr(m, "endpoint")?)?;
                if !id(endpoint) {
                    return Err(bad("invalid API endpoint alias"));
                }
                let body = to_json(&payload).to_string();
                if body.len() > 65536 {
                    return Err(bad("API request body size limit"));
                }
                out["endpoint"] = json!(endpoint);
                out["body"] = json!(body);
            }
            "timer" => {
                self.timers += 1;
                if self.timers > 8 {
                    return Err(bad("timer count limit"));
                }
                let interval = match attr(m, "interval_ms")? {
                    Value::Integer(n) if (100..=60_000).contains(n) => *n,
                    _ => return Err(bad("timer interval outside 100–60000 ms")),
                };
                out["interval_ms"] = json!(interval);
                out["repeat"] = json!(optional_bool(m, "repeat")?);
            }
            "dialog" => {
                let mut children = Vec::new();
                if open {
                    for child in list(attr(m, "children")?)? {
                        valid_child(kind, child)?;
                        children.push(self.render(child, depth + 1, false, disabled)?);
                    }
                }
                out["open"] = json!(open);
                out["children"] = json!(children);
            }
            "link" | "anchor" => {
                payload = Value::text(text(attr(m, "route")?)?);
                if let Some(p) = m.get("params") {
                    validate_params(p)?;
                    params = p.clone();
                }
                out["route"] = json!(text(&payload)?);
                out["params"] = to_json(&params);
            }
            "form" => {
                let mut children = Vec::new();
                for child in list(attr(m, "children")?)? {
                    valid_child(kind, child)?;
                    children.push(self.render(child, depth + 1, true, disabled)?);
                }
                out["children"] = json!(children);
            }
            _ => {}
        }
        if self
            .controls
            .insert(
                key.into(),
                Control {
                    kind: kind.into(),
                    action: action.into(),
                    payload,
                    disabled: disabled || readonly,
                    options,
                    params,
                    dimensions,
                },
            )
            .is_some()
        {
            return Err(bad("duplicate control key"));
        }
        Ok(out)
    }
}
fn validate_params(v: &Value) -> Result<(), Diagnostic> {
    let m = mapping(v)?;
    if m.len() > 16 {
        return Err(bad("too many route parameters"));
    }
    for (k, v) in m {
        if !id(k) || text(v)?.len() > 256 {
            return Err(bad("invalid route parameter"));
        }
    }
    Ok(())
}
fn to_json(v: &Value) -> Json {
    match v {
        Value::Integer(n) => json!(n),
        Value::Decimal(n) => json!(n),
        Value::Text(s) => json!(s.as_ref()),
        Value::Boolean(b) => json!(b),
        Value::Nothing => Json::Null,
        Value::List(xs) => Json::Array(xs.iter().map(to_json).collect()),
        Value::Map(m) => Json::Object(m.iter().map(|(k, v)| (k.to_string(), to_json(v))).collect()),
    }
}
fn from_json(v: Json, depth: usize) -> Result<Value, Diagnostic> {
    if depth > 48 {
        return Err(bad("storage state nesting limit"));
    }
    Ok(match v {
        Json::Null => Value::Nothing,
        Json::Bool(b) => Value::Boolean(b),
        Json::String(s) => Value::text(s),
        Json::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Integer(i)
            } else if n.is_i64() || n.is_u64() {
                return Err(bad("state integer out of range"));
            } else {
                Value::Decimal(
                    n.as_f64()
                        .filter(|n| n.is_finite())
                        .ok_or_else(|| bad("state number invalid"))?,
                )
            }
        }
        Json::Array(xs) => Value::list(
            xs.into_iter()
                .map(|x| from_json(x, depth + 1))
                .collect::<Result<_, _>>()?,
        ),
        Json::Object(m) => Value::map(
            m.into_iter()
                .map(|(k, v)| Ok((Arc::from(k), from_json(v, depth + 1)?)))
                .collect::<Result<_, Diagnostic>>()?,
        ),
    })
}
pub struct App {
    program: Program,
    state: Value,
    view: Json,
    tree: Tree,
    routes: BTreeSet<String>,
    validator: bool,
}
impl App {
    pub fn new(program: Program) -> Result<Self, Diagnostic> {
        for (name, params, result) in [
            ("APP_INIT", 0, Type::Map),
            ("APP_UPDATE", 2, Type::Map),
            ("APP_VIEW", 1, Type::Map),
        ] {
            let f = program
                .functions()
                .iter()
                .find(|f| f.name() == name)
                .ok_or_else(|| bad(format!("missing {name}")))?;
            if f.parameters() != params
                || f.returns() != result
                || f.slots()[..params].iter().any(|s| s.ty != Type::Map)
            {
                return Err(bad(format!(
                    "invalid {name} signature: require MAP parameters/return"
                )));
            }
        }
        let mut routes = BTreeSet::new();
        if let Some(f) = program
            .functions()
            .iter()
            .find(|f| f.name() == "APP_ROUTES")
        {
            if f.parameters() != 0 || f.returns() != Type::List {
                return Err(bad(
                    "APP_ROUTES signature requires zero parameters and LIST return",
                ));
            }
            let result = core::execute_function(&program, "APP_ROUTES", vec![], Limits::default())?
                .return_value;
            for route in list(&result)? {
                let route = text(route)?;
                if !id(route) || routes.len() >= 64 || !routes.insert(route.to_owned()) {
                    return Err(bad("invalid or duplicate route"));
                }
            }
        }
        let validator = if let Some(f) = program
            .functions()
            .iter()
            .find(|f| f.name() == "APP_VALIDATE")
        {
            if f.parameters() != 1 || f.returns() != Type::Boolean || f.slots()[0].ty != Type::Map {
                return Err(bad(
                    "APP_VALIDATE requires one MAP argument, BOOLEAN return",
                ));
            }
            true
        } else {
            false
        };
        let state =
            core::execute_function(&program, "APP_INIT", vec![], Limits::default())?.return_value;
        let mut app = Self {
            program,
            state: Value::Nothing,
            view: Json::Null,
            tree: Tree::default(),
            routes,
            validator,
        };
        app.commit(state)?;
        Ok(app)
    }
    pub fn storage_allowed(&self) -> bool {
        self.validator
    }
    fn render_state(&self, state: &Value) -> Result<(Json, Tree), Diagnostic> {
        let m = mapping(state)?;
        if to_json(state).to_string().len() > MAX_STATE {
            return Err(bad("application state size limit"));
        }
        if self.validator
            && !matches!(
                core::execute_function(
                    &self.program,
                    "APP_VALIDATE",
                    vec![state.clone()],
                    Limits::default()
                )?
                .return_value,
                Value::Boolean(true)
            )
        {
            return Err(bad("application state validation rejected"));
        }
        if !self.routes.is_empty() {
            let route = text(attr(m, "route")?)?;
            if !self.routes.contains(route) {
                return Err(bad("application state has unknown route"));
            }
            if let Some(params) = m.get("route_params") {
                validate_params(params)?;
            }
        }
        let tree_value = core::execute_function(
            &self.program,
            "APP_VIEW",
            vec![state.clone()],
            Limits::default(),
        )?
        .return_value;
        let mut tree = Tree::default();
        valid_child("root", &tree_value)?;
        let view = tree.render(&tree_value, 0, false, false)?;
        if view.to_string().len() > MAX_VIEW {
            return Err(bad("rendered view size limit"));
        }
        for c in tree.controls.values() {
            if matches!(c.kind.as_str(), "link" | "anchor")
                && !self.routes.contains(text(&c.payload)?)
            {
                return Err(bad("link references unknown route"));
            }
        }
        Ok((view, tree))
    }
    fn commit(&mut self, state: Value) -> Result<(), Diagnostic> {
        let (view, tree) = self.render_state(&state)?;
        self.state = state;
        self.view = view;
        self.tree = tree;
        Ok(())
    }
    fn event(
        &mut self,
        action: &str,
        kind: &str,
        key: &str,
        value: Value,
        params: Value,
    ) -> Result<(), Diagnostic> {
        let event = valmap([
            ("action", Value::text(action)),
            ("kind", Value::text(kind)),
            ("key", Value::text(key)),
            ("value", value),
            ("params", params),
        ]);
        let state = core::execute_function(
            &self.program,
            "APP_UPDATE",
            vec![self.state.clone(), event],
            Limits::default(),
        )?
        .return_value;
        self.commit(state)
    }
    pub fn dispatch(&mut self, key: &str, input: Json) -> Result<(), Diagnostic> {
        let c = self
            .tree
            .controls
            .get(key)
            .cloned()
            .ok_or_else(|| bad("unknown or stale control"))?;
        if c.disabled {
            return Err(bad("disabled control"));
        }
        let value = match c.kind.as_str() {
            "input" | "select" => {
                let s = input.as_str().ok_or_else(|| bad("control requires TEXT"))?;
                if s.len() > 4096 {
                    return Err(bad("input size limit"));
                }
                if c.kind == "select" && !c.options.iter().any(|o| o == s) {
                    return Err(bad("unknown select value"));
                }
                Value::text(s)
            }
            "checkbox" => Value::Boolean(
                input
                    .as_bool()
                    .ok_or_else(|| bad("checkbox requires BOOLEAN"))?,
            ),
            "submit" => return Err(bad("submit is dispatched by its form")),
            "platform" => {
                let m = input
                    .as_object()
                    .ok_or_else(|| bad("platform response required"))?;
                let ok = m
                    .get("ok")
                    .and_then(Json::as_bool)
                    .ok_or_else(|| bad("invalid platform response"))?;
                let value = m
                    .get("value")
                    .cloned()
                    .ok_or_else(|| bad("platform value required"))?;
                if m.len() != 2 || value.to_string().len() > 65536 {
                    return Err(bad("invalid platform response size"));
                }
                valmap([
                    ("ok", Value::Boolean(ok)),
                    ("capability", c.payload.clone()),
                    ("value", from_json(value, 0)?),
                ])
            }
            "lifecycle" => {
                let value = input
                    .as_str()
                    .filter(|s| matches!(*s, "active" | "inactive"))
                    .ok_or_else(|| bad("invalid lifecycle event"))?;
                Value::text(value)
            }
            "frame" => Value::Integer(
                input
                    .as_i64()
                    .filter(|v| (0..=1000).contains(v))
                    .ok_or_else(|| bad("invalid frame elapsed time"))?,
            ),
            "canvas" | "svg" | "scene3d" => {
                let m = input
                    .as_object()
                    .ok_or_else(|| bad("drawing event must be MAP"))?;
                let ty = m
                    .get("type")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| bad("drawing event type required"))?;
                match ty {
                    "key_down" | "key_up" => {
                        if m.len() != 2 {
                            return Err(bad("unexpected keyboard event fields"));
                        }
                        let k = m
                            .get("key")
                            .and_then(|v| v.as_str())
                            .filter(|k| {
                                matches!(
                                    *k,
                                    "ArrowUp"
                                        | "ArrowDown"
                                        | "ArrowLeft"
                                        | "ArrowRight"
                                        | "Space"
                                        | "a"
                                        | "d"
                                        | "w"
                                        | "s"
                                        | "Enter"
                                )
                            })
                            .ok_or_else(|| bad("unsupported game key"))?;
                        valmap([("type", Value::text(ty)), ("key", Value::text(k))])
                    }
                    "pointer_down" | "pointer_up" | "pointer_move" => {
                        if m.len() != 3 {
                            return Err(bad("unexpected pointer fields"));
                        }
                        let (w, h) = c
                            .dimensions
                            .ok_or_else(|| bad("scene dimensions missing"))?;
                        let x = m
                            .get("x")
                            .and_then(|v| v.as_i64())
                            .filter(|n| (0..=w).contains(n))
                            .ok_or_else(|| bad("pointer x outside scene"))?;
                        let y = m
                            .get("y")
                            .and_then(|v| v.as_i64())
                            .filter(|n| (0..=h).contains(n))
                            .ok_or_else(|| bad("pointer y outside scene"))?;
                        valmap([
                            ("type", Value::text(ty)),
                            ("x", Value::Integer(x)),
                            ("y", Value::Integer(y)),
                        ])
                    }
                    _ => return Err(bad("unknown drawing event")),
                }
            }
            "request" => {
                let m = input
                    .as_object()
                    .ok_or_else(|| bad("invalid API response"))?;
                if m.len() != 3 {
                    return Err(bad("unexpected API response fields"));
                }
                let status = m
                    .get("status")
                    .and_then(|x| x.as_i64())
                    .filter(|n| *n == 0 || (200..=599).contains(n))
                    .ok_or_else(|| bad("invalid API response status"))?;
                let body = m
                    .get("body")
                    .and_then(|x| x.as_str())
                    .filter(|s| s.len() <= 65536)
                    .ok_or_else(|| bad("invalid API response body"))?;
                let error = m
                    .get("error")
                    .and_then(|x| x.as_str())
                    .filter(|s| s.len() <= 256)
                    .ok_or_else(|| bad("invalid API error"))?;
                let (status, data, error) = if body.is_empty() {
                    (status, Value::Nothing, error)
                } else {
                    match core::json::parse_json(body) {
                        Ok(data) => (status, data, error),
                        Err(_) => (0, Value::Nothing, "invalid API JSON"),
                    }
                };
                valmap([
                    ("status", Value::Integer(status)),
                    ("body", data),
                    ("error", Value::text(error)),
                ])
            }
            _ => {
                if !input.is_null() {
                    return Err(bad("control payload is supplied by Alpha, not browser"));
                }
                c.payload
            }
        };
        if matches!(c.kind.as_str(), "link" | "anchor")
            && !mapping(&c.params)?.is_empty()
            && !mapping(&self.state)?.contains_key("route_params")
        {
            return Err(bad("route parameters require state.route_params"));
        }
        self.event(&c.action, &c.kind, key, value, c.params)
    }
    pub fn route(&mut self, route: &str) -> Result<(), Diagnostic> {
        self.route_with_params(route, serde_json::json!({}))
    }
    pub fn route_with_params(&mut self, route: &str, params: Json) -> Result<(), Diagnostic> {
        if !self.routes.contains(route) {
            return Err(bad("unknown route"));
        }
        let params = from_json(params, 0)?;
        validate_params(&params)?;
        if !mapping(&params)?.is_empty() && !mapping(&self.state)?.contains_key("route_params") {
            return Err(bad("route parameters require state.route_params"));
        }
        self.event("route", "history", "", Value::text(route), params)
    }
    pub fn snapshot(&self) -> String {
        to_json(&self.state).to_string()
    }
    pub fn restore(&mut self, s: &str) -> Result<(), Diagnostic> {
        if !self.validator {
            return Err(bad("storage restore requires APP_VALIDATE"));
        }
        if s.len() > MAX_STATE {
            return Err(bad("storage state size limit"));
        }
        self.commit(from_json(
            serde_json::from_str(s).map_err(|_| bad("invalid storage state"))?,
            0,
        )?)
    }
    pub fn response(&self) -> Json {
        let route = if self.routes.is_empty() {
            Json::Null
        } else {
            json!(mapping(&self.state)
                .ok()
                .and_then(|m| m.get("route"))
                .and_then(|v| text(v).ok()))
        };
        let params = mapping(&self.state)
            .ok()
            .and_then(|m| m.get("route_params"))
            .map(to_json)
            .unwrap_or(json!({}));
        json!({"view":self.view,"route":route,"params":params,"snapshot":self.snapshot()})
    }
}
