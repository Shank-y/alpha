//! Repeatable local correctness and timing manifest. No model API or inferred
//! token counts. Optional usage telemetry is explicitly supplied by a caller.
use crate::{
    core::{self, bytecode, model::Document, Limits},
    package, Diagnostic,
};
use serde_json::{json, Value};
use std::{io::Read, path::Path, time::Instant};
fn bad(s: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, s)
}
fn bounded(path: &Path, limit: usize) -> Result<String, Diagnostic> {
    let mut out = String::new();
    std::fs::File::open(path)
        .and_then(|f| f.take((limit + 1) as u64).read_to_string(&mut out))
        .map_err(|_| bad("benchmark input unavailable"))?;
    if out.len() > limit {
        return Err(bad("benchmark input exceeds limit"));
    }
    Ok(out)
}
fn checked_source(root: &Path, name: &str) -> Result<String, Diagnostic> {
    if !name.ends_with(".alpha")
        || name.len() > 256
        || name.split('/').any(|s| {
            s.is_empty()
                || matches!(s, "." | "..")
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        })
    {
        return Err(bad(
            "benchmark source path must be local relative Alpha file",
        ));
    }
    let p = root
        .join(name)
        .canonicalize()
        .map_err(|_| bad("benchmark source unavailable"))?;
    if !p.starts_with(root) || !p.is_file() {
        return Err(bad("benchmark source escapes root"));
    }
    bounded(&p, 1_048_576)
}
fn run_form(
    p: &core::ir::Program,
    inputs: &[String],
    expected: &str,
    repeats: usize,
) -> Result<Value, Diagnostic> {
    let mut runs = Vec::new();
    let mut steps = 0;
    for _ in 0..repeats {
        let start = Instant::now();
        let result = core::execute(p, inputs, Limits::default())?;
        let ns = start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        if result.output != expected {
            return Err(bad("benchmark correctness check failed"));
        }
        steps = result.steps;
        runs.push(ns);
    }
    runs.sort_unstable();
    Ok(
        json!({"correct":true,"repeats":repeats,"median_execution_ns":runs[runs.len()/2],"min_execution_ns":runs[0],"max_execution_ns":runs[runs.len()-1],"vm_steps":steps}),
    )
}
fn telemetry(value: Option<&Value>) -> Result<Value, Diagnostic> {
    let Some(v) = value else {
        return Ok(Value::Null);
    };
    let m = v
        .as_object()
        .ok_or_else(|| bad("usage telemetry must be an object"))?;
    if m.keys().any(|k| {
        !matches!(
            k.as_str(),
            "model"
                | "source"
                | "input_tokens"
                | "output_tokens"
                | "total_tokens"
                | "retries"
                | "accounting_scope"
        )
    }) {
        return Err(bad("unknown telemetry field"));
    }
    for k in ["model", "source", "accounting_scope"] {
        if !m
            .get(k)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty() && s.len() <= 256)
        {
            return Err(bad(
                "reported usage requires model, source and accounting_scope",
            ));
        }
    }
    for k in ["input_tokens", "output_tokens", "total_tokens", "retries"] {
        if m.get(k).is_some_and(|n| n.as_u64().is_none()) {
            return Err(bad("reported usage counts must be nonnegative integers"));
        }
    }
    Ok(json!({"reported_by_caller":v,"estimated":false}))
}
pub fn run(path: &Path) -> Result<Value, Diagnostic> {
    let actual = path
        .canonicalize()
        .map_err(|_| bad("benchmark manifest unavailable"))?;
    let root = actual
        .parent()
        .ok_or_else(|| bad("benchmark root unavailable"))?;
    let manifest: Value = serde_json::from_str(&bounded(&actual, 262144)?)
        .map_err(|_| bad("invalid benchmark manifest"))?;
    if manifest["version"] != 1 {
        return Err(bad("benchmark manifest version must be 1"));
    }
    let tasks = manifest["tasks"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 20)
        .ok_or_else(|| bad("benchmark task count limit"))?;
    let mut ids = std::collections::BTreeSet::new();
    let mut reports = Vec::new();
    for task in tasks {
        let id = task["id"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 64 && ids.insert(s.to_owned()))
            .ok_or_else(|| bad("invalid benchmark task ID"))?;
        let source = checked_source(
            root,
            task["source"]
                .as_str()
                .ok_or_else(|| bad("benchmark source missing"))?,
        )?;
        let expected = task["expected"]
            .as_str()
            .filter(|s| s.len() <= 1_048_576)
            .ok_or_else(|| bad("expected output missing"))?;
        let repeats = task["repeats"]
            .as_u64()
            .filter(|n| (1..=20).contains(n))
            .ok_or_else(|| bad("repeats must be 1–20"))? as usize;
        let inputs = task
            .get("inputs")
            .map(|v| {
                v.as_array()
                    .ok_or_else(|| bad("inputs must be array"))
                    .and_then(|a| {
                        a.iter()
                            .map(|v| {
                                v.as_str()
                                    .map(str::to_owned)
                                    .ok_or_else(|| bad("input must be text"))
                            })
                            .collect::<Result<Vec<_>, _>>()
                    })
            })
            .transpose()?
            .unwrap_or_default();
        if inputs.len() > 64 || inputs.iter().map(String::len).sum::<usize>() > 65536 {
            return Err(bad("input limit"));
        }
        let start = Instant::now();
        let program = core::compile(&source)?;
        let compile_ns = start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
        let doc = Document::from_source(&source)?;
        let compact = doc.compact();
        let model = Document::from_compact(&compact)?.compile()?;
        let bytes = bytecode::encode(&program)?;
        let portable = bytecode::decode(&bytes)?;
        reports.push(json!({"id":id,"correct":true,"output_sha256":package::sha256(expected.as_bytes()),"source_bytes":source.len(),"model_bytes":compact.len(),"portable_bytes":bytes.len(),"compile_ns":compile_ns,"source":run_form(&program,&inputs,expected,repeats)?,"model":run_form(&model,&inputs,expected,repeats)?,"portable":run_form(&portable,&inputs,expected,repeats)?,"ai_usage":telemetry(task.get("ai_usage"))?}));
    }
    Ok(
        json!({"compiler":env!("CARGO_PKG_VERSION"),"measurements":"local VM execution, not AI generation cost","actual_paid_ai_calls":0,"tasks":reports}),
    )
}
