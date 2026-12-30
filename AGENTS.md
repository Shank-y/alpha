# Alpha — AI coding guide (v0.16.0-beta.1 public browser beta)

Alpha has one source of program meaning and two authoring formats. Use the
compact model for targeted AI edits; use English for human collaboration.
No retraining or AI API is required. Validate every generated program.

## Start here

Clone the versioned branch `release/v0.16.0-beta.1` and record the exact commit.
Run the first example in
[First 10 minutes](docs/first-steps.md). You can use either an installed verified
Alpha executable or `cargo run --locked --` from the versioned release checkout. The
CLI and [Alpha Studio](https://alpha-studio-beta-none-dbe5.vercel.app/) are deterministic browser-local/offline tools, not hosted AI models.
Use compact or readable Alpha source and report every unsupported feature.

## Discover without loading the full reference

Start with `cargo run --locked -- ai guide`. Use `ai browse ALPHA`, `ai search QUERY --limit 4`, then `ai inspect EXACT_ADDRESS` for a typed contract, required permission/import and compiler-generated compact example. Examples: `LIBRARY.DATA.GROUP_COUNT`, `HOST.FILE.READ_TEXT`, `WEB.PAGE.LAYOUT.HEADER`. Inspect before using an unfamiliar operation; these addresses are not model token IDs. `ai validate core|model|web|portable FILE` verifies without execution and returns structured errors. `ai patch MODEL PATCH NEW_MODEL` validates and creates a new output, not an overwrite. See [AI discovery](docs/ai-discovery.md) for details. Do not invent grammar. Static Web source uses alpha compile; interactive apps use the Core/Wasm app check/build path. For interactive UI use alpha ai browse APP and follow docs/phase2-interactive-web.md; for a local backend follow docs/phase4-backend-integrations.md.

## Quick workflow

From the repository root (Rust 1.89+):
- `cargo run -- model catalog --search QUERY --json` — discover only relevant operations.
- `cargo run -- model catalog --inspect NAME_OR_ID --json` — retrieve a single operation.
- `cargo run -- model catalog --module std/data --json` — list exports from one library module.
- `cargo run -- model check FILE.alm` — validate model and compile checks.
- `cargo run -- model run FILE.alm --input VALUE` — execute; repeat input flags as needed.
- `cargo run -- model view FILE.alm` — readable English, without metadata.
- `cargo run -- model render FILE.alm FILE.alpha` — English with stable IDs.
- `cargo run -- model import FILE.alpha FILE.alm` — import human edits.
- `cargo run -- model fingerprint FILE.alm` and `model patch FILE.alm EDIT.patch OUT.alm` — local edits with revision checks.
- `cargo run -- model build FILE.alm FILE.alc` and `cargo run -- execute FILE.alc` — portable execution.

Read only the relevant part of [the core specification](docs/core-language.md)
for operation contracts, and [model specification](docs/semantic-model.md)
for syntax, limits and patch rules.

## Compact language

Header: `A1 NEXT "Program name"`. Every statement is `(ID OPCODE args...)`.
IDs are positive and unique, NEXT is greater than all IDs. Blocks use brackets.
Keep existing IDs when editing. Function/binding names canonicalize to uppercase.
Import module names are exact strings: `(ID j "std/math")`, before functions and statements. Library functions use `(@ MATH_CLAMP 25 0 20)`, not `$`. Human form: `Import "std/math"`.

Types: a any, i integer, n number, t text, b boolean, l list, m map, v nothing.
`X` is an untyped binding; `X:i` is an integer binding.

Statements:
- `(1 d X 3)` declare; `k` constant; `s X value` set; `u X + value` update.
- `(2 x STOCK ["sku" 0 "qty"] 8)` nested indexed update.
- `p expr...` show; `e call` discard result; `r [expr]` return.
- `i condition [then] [else]`; `w condition [body]`; `n count [body]`.
- `g NAME collection [body]` iterate; `b` break; `c` continue.
- `h selector [(test [body]) ...] [otherwise]` choose.
- `a condition [optional message expression]` assert; `z message` fail.
- `(ID f NAME [PARAM PARAM:i] a [body])` function returning any.

Expressions: literal values, identifiers, `[expr ...]` list,
`(m "key" value ...)` map, `(: collection key)` index,
`(@ USERFUNC args...)`, `($ CAPABILITY_ID args...)`.
Prefix operators: + - * / % == != < <= > >= & | in ??; unary - !.
Booleans are true/false; missing value is ~. ?? lazily handles missing values.

Example:
```text
A1 5 "Stock"
(1 d STOCK (m "rice" 12 "potato" 20))
(2 x STOCK ["rice"] (+ (: STOCK "rice") 8))
(3 a (in "rice" STOCK))
(4 p ($ 3 ($ 15 STOCK)))
```
Output: 40. IDs 3 and 15 call SUM and VALUES (not instruction IDs).

Patch only what changed:
```text
P1 CURRENT_FINGERPRINT
(= 2 x STOCK ["rice"] 25)
```
Replace a leaf using =, insert after an instruction using + (new ID assigned),
delete an instruction/subtree using -. Use direct model edits for block
headers or function changes. Never reuse deleted IDs.

## Guardrails

- Do not invent operations. Use the executable catalog and combine operations.
- Use ANY unless a type constraint is useful. Maps hold arbitrary values with TEXT keys.
- GET (16) plus ?? safely handles absent keys; strict indexing fails if absent.
- Typed output, invalid references, scope, calls and runtime resource limits are checked.
- Keep data deterministic and results testable. Do not claim a platform capability that is not implemented.
- Core has bundled library imports. Host operations require explicit caller permission and the host adapter; never invent paths, URLs, credentials or SQL in Alpha code. Consult [host capabilities](docs/host-capabilities.md) and `model catalog --module host --json` for contracts. Local locked projects and explicit FAIL recovery are supported; arbitrary remote packages, general exception catching and native UI remain later work.
- When changing the compiler itself, maintain append-only opcode and capability IDs,
  test English/model/bytecode equivalence, then run `cargo fmt --check`,
  `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`.

## v0.8 foundation

Read [Phase 1 foundation](docs/phase1-foundation.md) for typed schemas, results, callback references, defaults, local project lock/test and exact extension grants. Discover IDs 46–54 through the catalog before use. Dynamic calls require all parameters; only explicit FAIL/assertion is recoverable. A project uses a caller-selected manifest; run alpha project lock/check/test and do not fabricate dependencies. Never treat a function reference or extension name as a grant. For the public beta, keep stable module IDs and original aliases compatible; see docs/public-beta-release.md.

## Developer preview tools (v0.13)
Use alpha ai plan QUERY to retrieve a bounded list of exact catalog addresses, then inspect only the required contracts. Use alpha ide complete|definition SOURCE NAME, alpha ide lint SOURCE, and alpha format SOURCE NEW_FILE for checked editing. The local alpha preview SOURCE WASM LOOPBACK_BIND requires server,browser features; alpha app audit FORMAT INPUT checks the initial view, not full accessibility compliance. Package installation requires a trusted SHA-256 pin. Benchmark reports are deterministic task correctness and local runtime measurements; do not claim AI token savings unless actual caller-provided usage reports are available.

## Ready-made reusable modules

Before writing an application from scratch, use alpha module search QUERY or
alpha ai browse MODULE, then alpha module inspect MODULE.EXACT_ID. The 168
canonical modules include pre-authored logic, interactive apps, view components,
permissioned host adapters, and multi-file project bundles. Generation selects
stored Alpha source, not an AI call. Use alpha module create ID NEW_OUTPUT
with optional --config JSON, --title TITLE and --theme light|dark where
supported. A bundle target is a new directory; a single-source module target
is an Alpha source file. Use compose manifests for ready logic/view modules;
standalone app state or external host permissions are not silently merged.
See modules/README.md. Explicitly distinguish a provider contract tested on
fictional fixtures from a live integration.
