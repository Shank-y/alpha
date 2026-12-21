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

## Next — expand language capabilities

- Records/maps, structured data, richer types, modules and imports.
- More powerful semantic composition, user-defined vocabulary and grammar/diagnostics refinements.
- Errors, exceptions or result types; standard library design.
- Host capability interface for files, network, databases, and additional execution domains.
- Typed component/data integration between core and existing web grammar.
- Portable engine builds and editor when the core language is ready.

Do not prioritize websites, UI, deploy infrastructure or premature performance benchmarks during the core-language phase. Measure performance and memory only after representative workloads and correctness conformance exist.
