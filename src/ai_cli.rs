//! Offline JSON entry points for AI clients. Validation never runs the program.
use crate::{
    ai::{self, Catalog},
    core::{self, model::Document},
    Diagnostic,
};
use std::{fs, io::Write};
type CliResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
fn read(path: &str) -> Result<String, Diagnostic> {
    crate::input::source(path)
        .map_err(|e| Diagnostic::new(0, format!("unable to read supplied input: {e}")))
}
fn validation(format: &str, path: &str) -> Result<String, Diagnostic> {
    let detail = match format {
        "core" => {
            let p = core::compile(&read(path)?)?;
            ai::object(&[
                ("functions", p.functions().len().to_string()),
                (
                    "main_instructions",
                    p.main().instructions().len().to_string(),
                ),
                ("ir_version", p.version().to_string()),
            ])
        }
        "model" => {
            let doc = Document::from_compact(&read(path)?)?;
            let p = doc.compile()?;
            ai::object(&[
                ("fingerprint", ai::quote(&doc.fingerprint())),
                ("functions", p.functions().len().to_string()),
                (
                    "main_instructions",
                    p.main().instructions().len().to_string(),
                ),
            ])
        }
        "web" => {
            let p = crate::parse(&read(path)?)?;
            ai::object(&[
                ("pages", p.pages.len().to_string()),
                ("components", p.components.len().to_string()),
            ])
        }
        "portable" => {
            let bytes = crate::input::file(path, crate::input::PORTABLE_LIMIT, "portable input")
                .map_err(|e| {
                    Diagnostic::new(0, format!("unable to read supplied portable file: {e}"))
                })?;
            let p = core::bytecode::decode(&bytes)?;
            ai::object(&[
                ("functions", p.functions().len().to_string()),
                ("ir_version", p.version().to_string()),
            ])
        }
        _ => {
            return Err(Diagnostic::new(
                0,
                "format must be core, model, web or portable",
            ))
        }
    };
    Ok(ai::object(&[
        ("ok", "true".into()),
        ("format", ai::quote(format)),
        ("validated", detail),
        ("executed", "false".into()),
    ]))
}
fn apply_patch(input: &str, patch: &str, out: &str) -> Result<String, Diagnostic> {
    let doc = Document::from_compact(&read(input)?)?;
    let before = doc.fingerprint();
    let edited = doc.patch(&read(patch)?)?;
    // Validation is complete before opening output. Create a new file only, never overwrite original.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out)
        .map_err(|_| {
            Diagnostic::new(
                0,
                "patch output must be a new writable file; original unchanged",
            )
        })?;
    if file.write_all(edited.compact().as_bytes()).is_err() {
        drop(file);
        let _ = fs::remove_file(out);
        return Err(Diagnostic::new(0, "patch output write failed"));
    }
    Ok(ai::object(&[
        ("ok", "true".into()),
        ("format", ai::quote("patch")),
        ("previous_fingerprint", ai::quote(&before)),
        ("fingerprint", ai::quote(&edited.fingerprint())),
        ("output", ai::quote(out)),
        ("executed", "false".into()),
    ]))
}
fn page_options(args: &[&str], allow_offset: bool) -> Result<(usize, usize), String> {
    let mut offset = None;
    let mut limit = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i];
        i += 1;
        let n = args
            .get(i)
            .ok_or("option requires a number")?
            .parse::<usize>()
            .map_err(|_| "invalid option number")?;
        match flag {
            "--limit" if limit.is_none() => limit = Some(n),
            "--offset" if allow_offset && offset.is_none() => offset = Some(n),
            _ => return Err("unknown or duplicate browse/search option".into()),
        }
        i += 1;
    }
    Ok((
        offset.unwrap_or(0),
        limit.unwrap_or(if allow_offset { 20 } else { 8 }),
    ))
}
fn discovery(args: &[&str]) -> Result<String, String> {
    if args == ["guide"] {
        return Ok(ai::guide());
    }
    let c = Catalog::new()?;
    match args{
        ["browse"]=>c.browse("ALPHA",0,20),
        ["browse",id,options @ ..]=>{let(offset,limit)=page_options(options,true)?;c.browse(id,offset,limit)},
        ["search",query,options @ ..]=>{let(_,limit)=page_options(options,false)?;c.search(query,limit)},
        ["inspect",id]=>c.inspect(id),
        ["plan",query]=>{
            if query.len()>256{return Err("plan query too long".into());}
            let mut candidates=Vec::new();let mut ids=std::collections::BTreeSet::new();
            for q in std::iter::once(*query).chain(query.split_whitespace().take(10)){
                if q.len()<2{continue;}
                let result:serde_json::Value=serde_json::from_str(&c.search(q,6)?).map_err(|_|"invalid discovery response")?;
                if let Some(results)=result["results"].as_array(){for item in results{
                    if let Some(id)=item["id"].as_str(){if ids.insert(id.to_owned()){candidates.push(item.clone());}}
                    if candidates.len()>=8{break;}
                }}
                if candidates.len()>=8{break;}
            }
            Ok(serde_json::json!({"query":query,"candidates":candidates,"next":"Inspect exact addresses; author and validate Core/model/app separately. No invented operations."}).to_string())
        },
        _=>Err("use ai guide, browse ADDRESS, search QUERY, inspect ADDRESS, validate FORMAT FILE or patch MODEL PATCH OUTPUT".into()),
    }
}
fn emit(result: Result<String, Diagnostic>, format: &str) -> CliResult {
    match result {
        Ok(s) => {
            println!("{s}");
            Ok(())
        }
        Err(d) => {
            println!("{}", ai::diagnostic_json(format, &d));
            Err("Alpha AI command failed; see structured diagnostic".into())
        }
    }
}
pub fn run(args: &[&str]) -> CliResult {
    match args {
        ["validate", format, path] => emit(validation(format, path), format),
        ["patch", input, patch, out] => emit(apply_patch(input, patch, out), "patch"),
        _ => emit(
            discovery(args).map_err(|e| Diagnostic::new(0, e)),
            "discovery",
        ),
    }
}
