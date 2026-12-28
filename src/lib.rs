pub mod encoding;
mod html;
pub mod ir;
mod lexer;
mod parser;
pub mod semantics;
pub mod vocabulary;
use std::fmt;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub line: usize,
    pub message: String,
}
impl Diagnostic {
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Line {}: {}", self.line, self.message)
    }
}
impl std::error::Error for Diagnostic {}
pub use html::render_html;
pub use parser::parse;
pub fn compile(source: &str) -> Result<String, Diagnostic> {
    Ok(render_html(&parse(source)?))
}

pub mod core;
pub mod core_abi;

#[doc(hidden)]
pub mod input;

#[cfg(feature = "host")]
pub mod host_runtime;

/// Offline AI capability directory and structured diagnostics.
pub mod ai;

/// Machine-friendly command implementation for the Alpha CLI.
pub mod ai_cli;

/// Explicit, locked local project sources and offline project tests.
pub mod project;

#[cfg(feature = "browser")]
pub mod app;
#[cfg(all(feature = "browser", target_arch = "wasm32"))]
mod browser_abi;

#[cfg(feature = "playground")]
pub mod playground;
#[cfg(all(feature = "playground", target_arch = "wasm32"))]
mod playground_abi;

#[cfg(feature = "server")]
pub mod server;

pub mod modules;
pub mod package;

pub mod ide;
pub mod repl;
pub mod session;

pub mod benchmark;

#[cfg(not(target_arch = "wasm32"))]
pub mod performance;

/// Deterministic, offline prompt language front end.
pub mod prompt;
