//! Lightweight machine-readable development commands. They resolve declared
//! symbols, not guessed IDE positions or external services.
use crate::{
    ai::Catalog,
    core::{
        self,
        ast::{Stmt, StmtKind},
        model::Document,
    },
    Diagnostic,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
fn error(s: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, s)
}
fn stmts(body: &[Stmt], scope: &str, out: &mut Vec<Value>) {
    for s in body {
        match &s.kind{
            StmtKind::Declare{name,ty,constant,..}=>out.push(json!({"name":name,"kind":if *constant{"constant"}else{"variable"},"type":ty.to_string(),"scope":scope,"line":s.line})),
            StmtKind::ForEach{name,body,..}=>{out.push(json!({"name":name,"kind":"loop_binding","scope":scope,"line":s.line}));stmts(body,scope,out);},
            StmtKind::If{then_body,else_body,..}=>{stmts(then_body,scope,out);stmts(else_body,scope,out);},
            StmtKind::Choose{cases,otherwise,..}=>{for(_,body)in cases{stmts(body,scope,out);}stmts(otherwise,scope,out);},
            StmtKind::While{body,..}|StmtKind::Repeat{body,..}=>stmts(body,scope,out),
            _=>{},
        }
    }
}
pub fn symbols(source: &str) -> Result<Vec<Value>, Diagnostic> {
    let ast = core::parse(source)?;
    let mut result = Vec::new();
    stmts(&ast.body, "main", &mut result);
    for f in &ast.functions {
        result.push(json!({"name":f.name,"kind":"function","scope":"global","line":f.line,"parameters":f.params.iter().map(|p|json!({"name":p.name,"type":p.ty.to_string(),"has_default":p.default.is_some()})).collect::<Vec<_>>(),"returns":f.returns.to_string()}));
        for p in &f.params {
            result.push(json!({"name":p.name,"kind":"parameter","scope":f.name,"line":f.line,"type":p.ty.to_string()}));
        }
        stmts(&f.body, &f.name, &mut result);
    }
    // Library exports point to their canonical module rather than a fabricated
    // source line in the caller.
    for i in &ast.imports {
        result.push(json!({"name":i.module,"kind":"import","line":i.line,"scope":"global"}));
        if let Some(m) = core::library::MODULES.iter().find(|m| m.name == i.module) {
            for f in core::library::functions(m)? {
                result.push(json!({"name":f.name,"kind":"library","module":m.name,"line":f.line,"scope":"library","returns":f.returns.to_string()}));
            }
        }
    }
    result.sort_by_key(|s| s["line"].as_u64().unwrap_or(0));
    Ok(result)
}
pub fn complete(source: &str, prefix: &str) -> Result<Value, Diagnostic> {
    if prefix.len() > 64 {
        return Err(error("completion prefix too long"));
    }
    let q = prefix.to_ascii_uppercase();
    // During editing, incomplete programs may not parse. Builtin contracts
    // remain useful; the caller sees an explicit parse-error reason.
    let (symbols, diagnostic) = match symbols(source) {
        Ok(s) => (s, None),
        Err(d) => (vec![], Some(d.to_string())),
    };
    let mut candidates = BTreeMap::new();
    for symbol in symbols {
        if let Some(name) = symbol["name"].as_str() {
            if name.to_ascii_uppercase().starts_with(&q) {
                candidates.entry(name.to_owned()).or_insert(symbol);
            }
        }
    }
    let c = Catalog::new().map_err(error)?;
    for e in c.entries() {
        if e.name.to_ascii_uppercase().starts_with(&q) {
            candidates
                .entry(e.name.clone())
                .or_insert(json!({"name":e.name,"kind":e.kind,"address":e.id,"returns":e.returns}));
        }
    }
    let total = candidates.len();
    Ok(
        json!({"prefix":prefix,"candidates":candidates.into_values().take(40).collect::<Vec<_>>(),"total":total,"diagnostic":diagnostic}),
    )
}
pub fn definition(source: &str, name: &str) -> Result<Value, Diagnostic> {
    let q = name.to_ascii_uppercase();
    let mut found = symbols(source)?
        .into_iter()
        .filter(|s| {
            s["name"]
                .as_str()
                .is_some_and(|v| v.to_ascii_uppercase() == q)
        })
        .collect::<Vec<_>>();
    if found.is_empty() {
        let c = Catalog::new().map_err(error)?;
        found.extend(
            c.entries()
                .filter(|e| e.name.eq_ignore_ascii_case(name) || e.id.eq_ignore_ascii_case(name))
                .map(|e| json!({"name":e.name,"address":e.id,"kind":e.kind,"module":e.module})),
        );
    }
    Ok(json!({"name":name,"definitions":found,"ambiguous":found.len()>1}))
}
pub fn format_source(source: &str) -> Result<String, Diagnostic> {
    let d = Document::from_source(source)?;
    let rendered = d.english();
    if Document::from_source(&rendered)?.compact() != d.compact() {
        return Err(error("canonical format changed semantic model"));
    }
    Ok(rendered)
}
pub fn lint(source: &str) -> Result<Value, Diagnostic> {
    let program = core::compile(source)?;
    let symbols = symbols(source)?;
    let mut warnings = Vec::new();
    use core::ir::{Callable, Op};
    for function in std::iter::once(program.main()).chain(program.functions()) {
        for ins in function.instructions() {
            if let Op::Call(Callable::Builtin(b), _) = ins.op {
                if let Some(sig) = b.host_signature() {
                    warnings.push(json!({"code":"HOST_POLICY_REQUIRED","line":ins.line,"operation":format!("{b:?}"),"permission":sig.permission}));
                }
            }
        }
    }
    for (n, line) in source.lines().enumerate() {
        if line.chars().count() > 150 {
            warnings.push(json!({"code":"LONG_LINE","line":n+1}));
        }
    }
    Ok(json!({"ok":true,"executed":false,"symbols":symbols.len(),"warnings":warnings}))
}
