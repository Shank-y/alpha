# Phase 6 — developer and AI tools (Alpha v0.13)

This bounded developer-preview milestone implements T04, T06, T08, T09,
T10, T11, X07 and X13. The existing structured-English and compact model
remain the shared executable representation.

## T04 / X13: deterministic packages and build integrity

A caller-selected local project is validated against its existing lock. Only
its explicitly declared manifest, lock and source files are included in an
ALPHA_PACKAGE_1 archive, in deterministic order. Each entry has SHA-256;
the archive's expected SHA-256 is supplied by a trusted distributor.
Duplicate/case-conflicting, traversing, reserved and oversize paths are
rejected. Installation is create-only, checks the pinned compiler version
and revalidates the extracted project. It never executes package code.

```sh
alpha package pack stock-example 1.0.0 examples/project/alpha.project example.alp
alpha package inspect example.alp
alpha package verify example.alp EXPECTED_SHA256
alpha package install example.alp EXPECTED_SHA256 new-project-directory
alpha project test new-project-directory/alpha.project
```

Pin the digest from a trusted distribution channel independently of
untrusted bytes. SHA-256 proves integrity against the pin, not publisher
identity by itself. Project locks retain the existing offline semantic
fingerprints; the package provides cryptographic checks of the whole
artifact. No arbitrary public registry auto-resolution, dependency downloads,
dynamic libraries or automatic package execution. Distribute the file through
an approved code release/file channel; no public release is created here.

## T06: format, lint, completion and location

```
alpha format SOURCE NEW_FILE
alpha ide symbols SOURCE
alpha ide complete SOURCE PREFIX
alpha ide definition SOURCE NAME
alpha ide lint SOURCE
```

Format creates a separate canonical English file after proving its compact
semantic model is identical. It may normalize whitespace and omit comments;
the original is unchanged. Symbols include line and scopes, declared
functions/parameters/variables, and directly imported library definitions.
Completion can still return registered capabilities if incomplete source
doesn't parse. Multiple matches are labeled ambiguous, not assigned invented
positions. Lint compiles without executing and flags host policies and long
lines. This is a small machine-readable IDE interface, not a full editor
extension/LSP server.

## T08: reproducible release-preview install/export

The command alpha export core|model|project|web INPUT NEW_OUTPUT creates
checked portable IR or static HTML and reports SHA-256. Existing CLI
commands remain: run, model, project test/check/build, app build, server serve,
and package. The beta CI matrix builds versioned preview archives for supported Windows,
Linux and macOS targets: native CLI (server/browser enabled), matching browser
Wasm, examples, a locked package, toolchain/source metadata, license notices
and SHA-256. It verifies deterministic packaging, a fresh pinned install,
source/compact/portable execution, module generation and application build.
These are CI artifacts, not automatically published public releases or
bit-identical native binaries across OSes. See [install guide](release-install.md).

Use python scripts/install_alpha.py ARCHIVE TRUSTED_SHA256 NEW_DIRECTORY
to verify the archive then extract only the expected filenames, validating
all file hashes. No automatic PATH/global setting modification.

## T09: loopback preview and initial app checks

```
cargo run --features server,browser -- preview examples/apps/tictactoe-styled.alpha target/wasm32-unknown-unknown/release/alpha_lang.wasm 127.0.0.1:8080
cargo run --features browser -- app audit core examples/apps/tictactoe-styled.alpha
```

Preview is loopback-only, reloads from a SHA-256 source revision without
publishing, and produces an escaped diagnostic page on syntax errors that
recovers on a source fix. No external network/host grant is introduced.
Audit validates initial state/view and reports node/heading counts, ambiguous
labels, heading hierarchy and potential denied host operations; prior compiler
and browser validation enforce typed controls and checked styles. It is not
a full WCAG audit, penetration test, or arbitrary dynamic app guarantee.

## T10: AI-first development workflow

The command alpha ai plan "interactive stock table" returns up to eight exact
catalog addresses from deterministic whole-query and keyword lookups. It returns
candidates, not guessed source or invented operations. Inspect those
addresses, use existing compact examples, write Core/Model, validate, then
run or build. Use the IDE completion/symbol/diagnostic commands when editing.
The command alpha ai browse TOOL retrieves the developer-tool contracts.

## T11: local benchmark and actual token telemetry

```
alpha benchmark benchmarks/tasks.json
python benchmarks/compare.py target/debug/alpha
```

The explicit manifest controls local relative Alpha sources, expected output,
inputs and bounded repeats. The harness runs the same checked source,
compact model and portable bytecode; refuses incorrect output; reports
artifact bytes, actual local execution medians/range, compile time, VM steps
and output SHA-256. The fixed baseline script runs Python and JavaScript
implementations of the same Fibonacci workload and checks output. Python/JS
process timings include startup, while Alpha VM timings do not, so the
report does not present a misleading speedup ratio. The initial task suite
is intentionally small.

Optional ai_usage telemetry is caller-reported only: model, source,
accounting_scope, and nonnegative input_tokens/output_tokens/total_tokens/
retries if available. No model API is called, no token count is inferred
from code bytes, and no AI-cost/efficiency result is claimed.

## X07: isolated embedding and REPL

Rust embedders may construct session::Session from checked Program and two
public functions (init returns MAP, update accepts state MAP/event MAP and
returns MAP), configured Limits, and use dispatch/state/reset. Each instance
has isolated immutable values; a failed update keeps prior state. Host
capabilities remain denied by default. This is a bounded Rust embedding
interface, not an ABI-stability promise across all major versions.

The alpha repl command accepts a bounded source buffer, :check, :run, :show,
:pop, :reset and :quit. It recompiles/replays pure source on :run, never
executing host effects by default. Persistent data state across embedding
dispatches uses Session rather than the REPL replay buffer.

Acceptance covers deterministic package/invalid checksum/new destination,
canonical semantic equivalence, exact discovery, diagnostics, isolated state
and failed-transaction preservation, benchmark correctness, actual Chromium
preview reload/error recovery, earlier server/browser/data regression,
and Linux/Windows release-archive verification.
