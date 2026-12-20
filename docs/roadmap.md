# Development roadmap

## Phase 1 — completed foundations
1. GitHub repository and Rust package.
2. Four-source lexical corpus, normalization and notices.
3. Canonical 5-bit word identities and compact, verifiable binary index.
4. Indexed executable keyword dictionary, declared scopes and validation.
5. Typed intermediate representation and self-contained web compiler.
6. CLI with encode, decode, dictionary, check, IR and compile commands.

## Phase 2 — semantics expansion
- Prioritize the vocabulary of computational actions, objects, properties and values; distinguish lexical words from executable semantics.
- Define grammar for variables, constants, types, arithmetic, conditions, loops, functions, errors and modules.
- Add additional UI components and typed interactions.
- Design a stable source/IR format, editor diagnostics and Rust-to-WebAssembly-based playground.

## Phase 3 — general execution
- Introduce runtime capabilities, files, HTTP, database operations and permission boundaries.
- Decide whether a VM, bytecode or native code generation offers meaningful advantages.
- Establish correctness conformance, security tests and compatibility policy.
- Then measure performance and memory with representative workloads (not a requirement for the first version).
