# Alpha release-candidate support matrix

This describes the candidate's scope, not a finished beta release or a guarantee
for production workloads. Check the exact commit and CI results before reporting
a successful test. See [release acceptance gates](public-beta-release.md).

| Capability | Current implementation | Important limits |
|---|---|---|
| Core structured-English source | Rust lexer/parser/compiler/VM, checked values/IR | Structured grammar, not arbitrary natural language. No new operation is invented from a word. |
| Compact AI model | A1 format, round-trip and revision-checked P1 patches | Stable instruction/capability IDs; patches support restricted leaf changes. |
| Portable Core bytecode | ALPHAC01 format, verified execution | Versioned VM bytecode, not native machine-code lowering. Reject malformed data. |
| Standard library and modules | Source-backed imports; 168 reusable modules, stable IDs and aliases | Explicit module configuration; no arbitrary combination of unrelated standalone state or host grants. |
| Legacy static Web language | Static HTML/CSS/navigation output | Separate grammar; not the interactive Core/Wasm app model. |
| Core interactive web apps | Live Alpha VM state/actions, checked UI/style, forms, routes, storage, Canvas/SVG | Build with browser feature and matching Wasm runtime; not arbitrary JavaScript/browser access. |
| Browser-local Alpha Studio | Real bounded compiler/VM worker, module discovery, source and compact editing, sandboxed app preview | No native host, remote services or server execution. Responsive touch sections tested with browser emulation; physical phone and public rollout require separate verification. |
| Backend and reports | Server routes, scoped sessions/roles, SQLite/PostgreSQL, permissioned report creation/downloads | Run with explicit server configuration and isolated storage. Prototype not certified for public production data. |
| Provider connectors | Permission-gated file/HTTP/DB operations, Supabase/Firebase and module adapters | Fixtures are not live-service verification; user supplies trusted, scoped credentials and policies outside source. |
| Desktop/mobile/embedded | Desktop/mobile export scaffolds, platform simulation, native/C ABI and embedded simulator | No physical device/hardware support guarantee; verify actual target. |
| AI assistance | Offline catalog, search/inspect, validate, targeted editing and plan | No built-in hosted AI model; token savings remain unmeasured. |
| Release packages | Versioned native candidate ZIPs and matching Wasm; checksum-pinned extraction and clean-install smoke tests in CI | Only targets whose exact jobs pass are verified. No signed/notarized assets or production release yet. |

## Interface stability

- Core portable IR v1 and compact A1/P1 keep existing meaning and IDs. Reserve
  new capabilities/opcodes additively and maintain old source/model/bytecode tests.
- Module catalog names, IDs and aliases resolve case-insensitively. The initial
  368 lookup addresses are locked to their original canonical module
  ([manifest](../modules/addresses-v1.tsv)); the original 200 research IDs
  remain reconciled. New entries can extend the library without reusing addresses.
- Source, compact text and patches accept up to 1 MiB UTF-8 through the CLI.
  Portable files are limited to 32 MiB, Wasm inputs to 4 MiB and module
  configuration to 64 KiB. Runtime data, steps, host calls, depth and output
  have further independent limits. Bounds are not a proof of a secure native
  sandbox.
- The declared Rust compiler minimum is 1.89.0; locked server/browser build
  checked locally and enforced by CI. Hosted device/OS support depends on
  verified packages; Windows/Linux checks do not prove macOS installation.
- Keep generated outputs and policies distinct from source credentials. Public
  browser examples must not be allowed to execute arbitrary native commands
  or access real accounts.

Changes to user-visible behavior should have a regression test and a direct
documentation update. Breaking changes must have an explicit release decision;
a version string alone is not a compatibility guarantee.
