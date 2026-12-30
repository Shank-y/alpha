//! Bounded, pure-source REPL. Editing the buffer never runs host effects.
//! :run recompiles the session buffer; failed execution does not mutate it.
use crate::core::{self, Limits};
use std::io::{BufRead, Write};
pub fn run<R: BufRead, W: Write>(input: R, mut output: W) -> std::io::Result<()> {
    writeln!(
        output,
        "Alpha REPL: type source, :run, :check, :show, :pop, :reset or :quit. No host access."
    )?;
    let mut lines: Vec<String> = Vec::new();
    let mut bytes = 0usize;
    for line in input.lines() {
        let line = line?;
        match line.trim() {
            ":quit" => break,
            ":show" => writeln!(output, "{}", lines.join("\n"))?,
            ":reset" => {
                lines.clear();
                bytes = 0;
                writeln!(output, "Reset")?;
            }
            ":pop" => {
                if let Some(last) = lines.pop() {
                    bytes = bytes.saturating_sub(last.len() + 1);
                }
            }
            ":check" => match core::compile(&lines.join("\n")) {
                Ok(_) => writeln!(output, "Valid Alpha source")?,
                Err(e) => writeln!(output, "{e}")?,
            },
            ":run" => match core::run(&lines.join("\n"), &[], Limits::default()) {
                Ok(r) => {
                    write!(output, "{}", r.output)?;
                    writeln!(output, "Return: {}", r.return_value)?
                }
                Err(e) => writeln!(output, "{e}")?,
            },
            command if command.starts_with(':') => writeln!(output, "Unknown REPL command")?,
            _ => {
                if bytes.saturating_add(line.len() + 1) > 65536 || lines.len() >= 2048 {
                    writeln!(output, "REPL buffer limit; :reset or :pop")?;
                } else {
                    bytes += line.len() + 1;
                    lines.push(line);
                }
            }
        }
        output.flush()?;
    }
    Ok(())
}
