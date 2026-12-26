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
