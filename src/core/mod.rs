//! General-purpose Alpha language. Does not depend on websites, an operating system API, or an AI service.
pub mod ast;
pub mod bytecode;
mod collections;
mod compiler;
pub mod host;
pub mod ir;
mod lexer;
pub mod library;
pub mod model;
mod parser;
mod schema;
pub mod value;
mod vm;
use crate::Diagnostic;
pub use compiler::compile;
pub use compiler::compile_ast as compile_program;
pub use parser::parse;
pub use vm::{execute, execute_function, execute_with_host, Execution, Limits};
pub fn run(source: &str, inputs: &[String], limits: Limits) -> Result<Execution, Diagnostic> {
    execute(&compile(source)?, inputs, limits)
}
