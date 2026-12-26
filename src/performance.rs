//! Native opt-in analytics and isolated data-parallel jobs; no external host.
use crate::{
    core::{self, ir::Program, value::Value, Limits},
    Diagnostic,
};
use serde_json::{json, Value as Json};
use std::time::Instant;
pub fn profile(program: &Program, inputs: &[String], limits: Limits) -> Result<Json, Diagnostic> {
    let start = Instant::now();
    let (run, counters) = core::execute_profiled(program, inputs, limits)?;
    Ok(
        json!({"output":run.output,"return_value":run.return_value.to_string(),"steps":run.steps,"profile":{"instructions":counters.instructions,"functions":counters.functions,"peak_stack_values":counters.peak_stack_values,"peak_call_depth":counters.peak_call_depth,"peak_value_items":counters.peak_value_items,"peak_value_text_bytes":counters.peak_value_text_bytes,"scalar_validations":counters.scalar_validations,"host_calls":counters.host_calls},"elapsed_ns":start.elapsed().as_nanos().min(u64::MAX as u128) as u64,"portable_bytes":core::bytecode::encode(program)?.len(),"value_slot_bytes":std::mem::size_of::<Value>()}),
    )
}
/// Per-job independent machines with deterministic input ordering. Each job
/// has its own budget, host access denied. No shared mutable Alpha variables.
pub fn parallel(
    program: &Program,
    function: &str,
    jobs: Vec<Vec<Value>>,
    workers: usize,
    limits: Limits,
) -> Result<Vec<core::Execution>, Diagnostic> {
    if !(1..=8).contains(&workers) || jobs.len() > 64 || limits.max_steps > 1_000_000 {
        return Err(Diagnostic::new(
            1,
            "parallel job limits: 1..8 workers, at most 64 jobs, one million steps each",
        ));
    }
    let batch = jobs.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let handles = jobs
            .chunks(batch)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|args| core::execute_function(program, function, args.clone(), limits))
                        .collect::<Result<Vec<_>, _>>()
                })
            })
            .collect::<Vec<_>>();
        let mut output = Vec::new();
        for h in handles {
            output.extend(
                h.join()
                    .map_err(|_| Diagnostic::new(1, "parallel worker failed"))??,
            );
        }
        Ok(output)
    })
}

fn bad(s: impl Into<String>) -> Diagnostic {
    Diagnostic::new(1, s)
}
fn decode(v: Json, depth: usize, remaining: &mut usize) -> Result<Value, Diagnostic> {
    if depth > 32 || *remaining == 0 {
        return Err(bad("parallel input value limit"));
    }
    *remaining -= 1;
    Ok(match v {
        Json::Null => Value::Nothing,
        Json::Bool(b) => Value::Boolean(b),
        Json::String(s) => {
            if s.len() > 65536 {
                return Err(bad("parallel text input limit"));
            }
            Value::text(s)
        }
        Json::Number(n) => {
            if let Some(x) = n.as_i64() {
                Value::Integer(x)
            } else if n.is_u64() {
                return Err(bad("integer exceeds i64"));
            } else {
                Value::Decimal(n.as_f64().ok_or_else(|| bad("invalid number"))?)
            }
        }
        Json::Array(a) => Value::list(
            a.into_iter()
                .map(|x| decode(x, depth + 1, remaining))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Json::Object(m) => Value::map(
            m.into_iter()
                .map(|(k, v)| Ok((k.into(), decode(v, depth + 1, remaining)?)))
                .collect::<Result<_, Diagnostic>>()?,
        ),
    })
}
pub fn parallel_json(
    program: &Program,
    function: &str,
    input: &str,
    workers: usize,
) -> Result<Json, Diagnostic> {
    if input.len() > 1_048_576 {
        return Err(bad("parallel input byte limit"));
    }
    let json: Json = serde_json::from_str(input).map_err(|_| bad("invalid JSON arguments"))?;
    let Value::List(jobs) = decode(json, 0, &mut 65536)? else {
        return Err(bad("jobs must be a JSON list of argument lists"));
    };
    let jobs = jobs
        .iter()
        .map(|j| match j {
            Value::List(args) => Ok(args.to_vec()),
            _ => Err(bad("job must be a list")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let results = parallel(program, function, jobs, workers, Limits::default())?;
    Ok(json!(results.iter().map(|r|json!({"output":r.output,"return":r.return_value.to_string(),"return_type":r.return_value.type_name(),"steps":r.steps})).collect::<Vec<_>>()))
}

/// A compact, hostless-by-default embedded execution profile and deterministic
/// simulated temperature/indicator adapter. This is not MCU RAM enforcement.
pub fn embedded_limits() -> Limits {
    Limits {
        max_steps: 100_000,
        max_host_calls: 64,
        max_call_depth: 16,
        max_stack_values: 256,
        max_value_items: 512,
        max_text_bytes: 4096,
        max_output_bytes: 4096,
        max_value_depth: 12,
    }
}
pub fn embedded_sim(program: &Program, temperatures: &[i64]) -> Result<Json, Diagnostic> {
    use core::{
        host::{DeniedHost, ExtensionHost},
        value::Type,
    };
    if temperatures.len() > 32 || temperatures.iter().any(|t| !(-100..=150).contains(t)) {
        return Err(bad("invalid simulation temperature fixture"));
    }
    if core::bytecode::encode(program)?.len() > 32768 {
        return Err(bad("embedded portable program exceeds 32KiB"));
    }
    let mut indicators = Vec::new();
    let mut base = DeniedHost;
    let mut host = ExtensionHost::new(&mut base);
    let mut readings = temperatures.iter().copied();
    host.register("sensor.temperature@1", vec![], Type::Integer, move |_| {
        readings
            .next()
            .map(Value::Integer)
            .ok_or_else(|| "temperature fixture exhausted".to_owned())
    })
    .map_err(bad)?;
    host.register(
        "indicator.set@1",
        vec![Type::Boolean],
        Type::Boolean,
        |args| {
            let [Value::Boolean(b)] = args else {
                return Err("indicator requires boolean".into());
            };
            indicators.push(*b);
            Ok(Value::Boolean(*b))
        },
    )
    .map_err(bad)?;
    let result = core::execute_with_host(program, &[], embedded_limits(), &mut host)?;
    drop(host);
    Ok(
        json!({"simulated":true,"output":result.output,"indicator_states":indicators,"steps":result.steps,"portable_bytes":core::bytecode::encode(program)?.len(),"limits":{"steps":100000,"stack_values":256,"value_items":512,"text_bytes":4096,"output_bytes":4096,"depth":12}}),
    )
}
pub fn wasm_export(
    program: &Program,
    wasm: &[u8],
    destination: &std::path::Path,
) -> Result<(), Diagnostic> {
    use crate::package::write_new;
    if wasm.len() > 4_194_304 || !wasm.starts_with(b"\0asm\x01\0\0\0") {
        return Err(bad("expected Alpha browser Wasm runtime"));
    }
    let portable = core::bytecode::encode(program)?;
    if portable.len() > 3_800_000 {
        return Err(bad("Wasm program byte limit"));
    }
    std::fs::create_dir(destination).map_err(|_| bad("Wasm output directory must be new"))?;
    let result = (|| {
        write_new(&destination.join("program.alp"), &portable)?;
        write_new(&destination.join("runtime.wasm"), wasm)?;
        write_new(&destination.join("run.mjs"), include_bytes!("wasm-run.mjs"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(destination);
    }
    result
}

/// A self-contained native CLI plus compiled portable program; runtime
/// executes bytecode rather than claiming direct machine-code lowering.
pub fn native_export(program: &Program, destination: &std::path::Path) -> Result<(), Diagnostic> {
    use crate::package::{sha256, write_new};
    let binary = std::env::current_exe().map_err(|_| bad("native runtime unavailable"))?;
    let meta = std::fs::metadata(&binary).map_err(|_| bad("native runtime unavailable"))?;
    if meta.len() > 128 * 1024 * 1024 {
        return Err(bad("native runtime too large; build release CLI"));
    }
    let bin = std::fs::read(&binary).map_err(|_| bad("native runtime unavailable"))?;
    let name = if cfg!(windows) { "alpha.exe" } else { "alpha" };
    let portable = core::bytecode::encode(program)?;
    let manifest = json!({"target":std::env::consts::OS,"architecture":std::env::consts::ARCH,"version":env!("CARGO_PKG_VERSION"),"runtime":name,"runtime_sha256":sha256(&bin),"program":"program.alp","program_sha256":sha256(&portable),"execution":"portable Alpha VM"});
    std::fs::create_dir(destination).map_err(|_| bad("native output directory must be new"))?;
    let result = (|| {
        write_new(&destination.join(name), &bin)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                destination.join(name),
                std::fs::Permissions::from_mode(0o755),
            )
            .map_err(|_| bad("native runtime permission failed"))?;
        }
        write_new(&destination.join("program.alp"), &portable)?;
        write_new(
            &destination.join("native.json"),
            manifest.to_string().as_bytes(),
        )?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(destination);
    }
    result
}
