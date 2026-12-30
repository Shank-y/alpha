//! Versioned, offline standard-library modules written in Alpha rather than native VM opcodes.
use super::ast::{Function, Program};
use crate::Diagnostic;
use std::{borrow::Cow, collections::HashSet};

/// Module names and exports are stable; incompatible changes require a new module name/version.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    pub name: &'static str,
    pub version: u32,
    pub description: &'static str,
    pub source: &'static str,
}

pub const MODULES: &[Module] = &[
    Module {
        name: "std/math",
        version: 1,
        description: "numeric bounds, averages and sign",
        source: include_str!("../../library/std/math.alpha"),
    },
    Module {
        name: "std/text",
        version: 1,
        description: "Unicode text boundaries, repetition and words",
        source: include_str!("../../library/std/text.alpha"),
    },
    Module {
        name: "std/data",
        version: 1,
        description: "list counting, deduplication, field totals, grouping and filtering",
        source: include_str!("../../library/std/data.alpha"),
    },
    Module {
        name: "std/flow",
        version: 1,
        description: "checked callback maps, filters, folds and bounded slices",
        source: include_str!("../../library/std/flow.alpha"),
    },
];

fn parse_module(m: &Module) -> Result<Program, Diagnostic> {
    let p = super::parse(m.source)?;
    if !p.body.is_empty() || p.functions.is_empty() {
        return Err(Diagnostic::new(
            1,
            format!("library {} must contain only imports and functions", m.name),
        ));
    }
    Ok(p)
}

/// Export signatures are derived from the actual library code, not a separately maintained list.
pub fn functions(m: &Module) -> Result<Vec<Function>, Diagnostic> {
    Ok(parse_module(m)?.functions)
}

/// Link named modules deterministically. No files, network or host execution are exposed.
pub(crate) fn link(program: &Program) -> Result<Cow<'_, Program>, Diagnostic> {
    link_from(program, MODULES)
}

fn link_from<'a>(
    program: &'a Program,
    registry: &[Module],
) -> Result<Cow<'a, Program>, Diagnostic> {
    if program.imports.is_empty() {
        return Ok(Cow::Borrowed(program));
    }
    fn visit(
        name: &str,
        line: usize,
        registry: &[Module],
        done: &mut HashSet<String>,
        visiting: &mut HashSet<String>,
        out: &mut Vec<Function>,
    ) -> Result<(), Diagnostic> {
        if done.contains(name) {
            return Ok(());
        }
        let m = registry
            .iter()
            .find(|m| m.name == name)
            .ok_or_else(|| Diagnostic::new(line, format!("unknown library module {name}")))?;
        if !visiting.insert(name.to_owned()) {
            return Err(Diagnostic::new(
                line,
                format!("cyclic library import {name}"),
            ));
        }
        let p =
            parse_module(m).map_err(|d| Diagnostic::new(line, format!("library {name}: {d}")))?;
        let mut declared = HashSet::new();
        for i in &p.imports {
            if !declared.insert(i.module.as_str()) {
                return Err(Diagnostic::new(
                    line,
                    format!("duplicate import {} in {name}", i.module),
                ));
            }
            visit(&i.module, line, registry, done, visiting, out)?;
        }
        if out.len().saturating_add(p.functions.len()) > 1024 {
            return Err(Diagnostic::new(
                line,
                "maximum 1024 linked library functions",
            ));
        }
        out.extend(p.functions);
        visiting.remove(name);
        done.insert(name.to_owned());
        Ok(())
    }
    let mut linked = program.clone();
    let mut direct = HashSet::new();
    let mut done = HashSet::new();
    let mut visiting = HashSet::new();
    for i in &program.imports {
        if !direct.insert(i.module.as_str()) {
            return Err(Diagnostic::new(
                i.line,
                format!("duplicate import {}", i.module),
            ));
        }
        visit(
            &i.module,
            i.line,
            registry,
            &mut done,
            &mut visiting,
            &mut linked.functions,
        )?;
    }
    linked.imports.clear();
    Ok(Cow::Owned(linked))
}

/// Existing numeric capability IDs are unchanged. These categories are for discovery only.
pub fn builtin_category(id: u8) -> &'static str {
    match id {
        2 | 3 | 5 | 10..=13 | 28 | 30..=34 => "math",
        6 | 7 | 9 | 21..=24 => "text",
        1 | 4 | 14..=20 | 25..=27 | 29 | 35 => "data",
        36..=45 | 54..=61 | 77..=81 | 84..=85 => "host",
        62..=68 => "data",
        69..=71 => "text",
        72..=74 | 82..=83 => "math",
        75..=76 => "data",
        46..=49 => "data",
        50..=53 => "core",
        _ => "core",
    }
}

/// Module function documentation follows the declaration's immediately preceding `#:` comment.
pub fn description(m: &Module, f: &Function) -> &'static str {
    f.line
        .checked_sub(2)
        .and_then(|i| m.source.lines().nth(i))
        .and_then(|s| s.trim().strip_prefix("#:"))
        .map(str::trim)
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_module_graphs_fail_closed() {
        let source = super::super::parse("Import \"x\"\nShow 1").unwrap();
        let test = |src: &'static str, expected: &str| {
            let registry = [Module {
                name: "x",
                version: 1,
                description: "fixture",
                source: src,
            }];
            let e = link_from(&source, &registry).unwrap_err();
            assert!(e.message.contains(expected), "{}", e.message);
        };
        test(
            "Import \"x\"\nFunction f\n    Return 1",
            "cyclic library import",
        );
        test(
            "Import \"missing\"\nFunction f\n    Return 1",
            "unknown library module",
        );
        test(
            "Show 1\nFunction f\n    Return 2",
            "only imports and functions",
        );
    }
}
