# Alpha development roadmap

## v0.1 — binary foundation (completed)

- Five-bit alphabet and canonical word identities.
- Four-source dictionary (346,550 spellings), provenance and packed index.
- Initial scoped web grammar, web IR and HTML backend.
- Rust CLI, tests, GitHub CI.

## v0.2 — general-purpose core P1–P6 (completed)

| Phase | Result |
|---|---|
| P1 | Indexed semantic dictionary expanded to 105 keywords shared across domains |
| P2 | Scoped grammar, English/symbolic expression forms, contextual declarations and aliases |
| P3 | Variables, constants, types, expressions, lists and builtins |
| P4 | Conditional branching, loops, functions, recursion, break/continue |
| P5 | Target-neutral typed stack IR, versioned .alc encoding and verifier |
| P6 | Independent Rust VM, CLI source/compiled execution, tests and resource bounds |

## v0.3 — shared semantic model (completed)

- Direct AI compact model, English rendering and revision-checked edits.
- Stable instruction and capability IDs, 13 reusable core operations.
- English inline guards and natural numeric list expressions.

## v0.4 — P7 expanded core (completed)

- P7.1 Structured data: maps, nested indexed access/update, multiline literals,
  deterministic collection iteration and immutable value semantics.
- P7.2 Control and validation: CHOOSE/WHEN, signed-step loops, lazy missing-value
  defaults, membership, assertions and explicit failure.
- P7.3 Core operations: 22 additional stable operations covering collections,
  text, numerical computation and type inspection; 35 total.
- P7.4 Compiler/runtime: conservative static annotation checks, appended binary
  opcodes and resource bounds, with existing model and bytecode compatibility.
- P7.5 AI readiness and verification: agent guide, JSON catalog and a data-driven
  inventory ledger running from English, compact model and portable bytecode.

## v0.5 — P8 modular standard library (implemented)

- Three source-backed version 1 modules: mathematics, text and structured data.
- Sixteen reusable functions implemented in Alpha itself, with deterministic
  dependency linking, duplicate/cycle/collision errors and no runtime file access.
- Both English and compact models preserve explicit imports. Existing native
  builtin IDs, IR v1 bytecode and prior formats remain unchanged.
- Search, exact inspection and module filters in the machine-readable catalog.
- Compatibility, edge cases, resource bounds and source/model/bytecode tests.

## v0.6 — P9 controlled host bridge (implemented)

- Default-denied host trait and optional adapter for files, CSV/JSON, HTTP and SQLite.
- Typed operation IDs 36–45; explicit per-run caller policy and bounded I/O.
- Fixture-only integration tests across English, compact model and portable IR.

## v0.7 — P10 AI discovery and validation (implemented)

- Stable, model-independent hierarchical addresses; bounded search and exact inspection.
- Actual contracts, compiler-generated compact examples, requirements and related addresses.
- Offline JSON guide, validation and revision-checked patch commands; newcomer-client
  and stable-address compatibility tests. See [AI discovery](ai-discovery.md)
  and [the design brief](p10-design.md). No AI token-saving measurement yet.

## v0.8 — next-roadmap Phase 1 (foundation and safety)

- Bounded structural schema contracts, explicit recoverable results and callbacks, defaults and named invocation.
- Locked local multi-file projects, offline project tests, exact versioned trusted host extensions.
- [Scope and compatibility](phase1-foundation.md); no dynamic frontend yet.

## Next
- P11: real full-stack application implemented with Alpha.
- P12: measure end-to-end correctness, development time and actual AI token use.

Richer record schemas, custom types, external package imports and recoverable exception semantics
remain future core/library work. The current core is not a complete application
or sandbox platform. Do not prioritize UI, deployment infrastructure or premature
performance benchmarks until representative workloads and correctness exist.
