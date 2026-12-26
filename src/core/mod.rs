//! General-purpose Alpha language. Does not depend on websites, an operating system API, or an AI service.
pub mod ast;
pub mod bytecode;
mod collections;
mod compiler;
mod data_ops;
pub mod host;
pub mod ir;
#[cfg(any(feature = "host", feature = "browser"))]
pub(crate) mod json;
mod lexer;
pub mod library;
pub mod model;
mod numeric;
mod parser;
mod physics;
mod schema;
pub mod value;
mod vm;
use crate::Diagnostic;
pub use compiler::compile;
pub use compiler::compile_ast as compile_program;
pub use parser::parse;
pub use vm::{
    execute, execute_function, execute_function_controlled, execute_function_with_host,
    execute_profiled, execute_with_host, Execution, ExecutionProfile, Limits,
};
/// Validate a structural contract with the same schema checker as Core.
pub fn check_schema(value: &value::Value, contract: &value::Value) -> Result<(), String> {
    match schema::validate(value, contract, || Ok(()))? {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
pub fn run(source: &str, inputs: &[String], limits: Limits) -> Result<Execution, Diagnostic> {
    execute(&compile(source)?, inputs, limits)
}
