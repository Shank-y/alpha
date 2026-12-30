# Alpha

[![Alpha checks](https://github.com/Shank-y/alpha/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Shank-y/alpha/actions/workflows/ci.yml)
[**Open Alpha Studio — free browser beta**](https://alpha-studio-beta-none-dbe5.vercel.app/) · [First 10 minutes](docs/first-steps.md) · [Start here](#start-here-try-alpha-with-your-ai) · [Quick start](#run-alpha) · [Examples](examples/README.md) · [Language reference](docs/core-language.md) · [Contributing](CONTRIBUTING.md)

Alpha is an experimental programming language written in Rust. Write a program in
structured English, edit individual instructions in a compact model, and run either
version on the same virtual machine. The default core executes offline once built and needs no AI service. Cargo fetches dependencies for the first build. Optional host adapters are explicitly enabled.

```text
Program "Factorial"
Function factorial with n
    If n below 2 return 1
    Return product of numbers from 1 to n
Show factorial(6)
```

## Natural instructions (experimental, deterministic)

In Alpha Studio choose **Natural instructions (offline)**, paste the prompt,
then select **Build app**. The prompt parser, module selector, compiler and
preview run locally with no AI model or API key. For example:

```text
create A page
heading
alpha works
than space 4 cm
than alpha is good sub heading
```

This uses a heading, a 151 CSS-pixel spacer (4 cm CSS units), and a subheading.
Try `Build a calculator with dark theme` for a reusable module. Read
[the prompt compiler's scope](docs/prompt-compiler-roadmap.md): unrestricted
English, arbitrary new app logic and implicit host access are not supported.
Generated Alpha source is visible and may be converted/edited as ordinary
Alpha.

## Ready-made modules

Alpha v0.16.0-beta.1 includes a 168-entry [module catalog](modules/README.md).
Use alpha module search calculator, alpha module inspect calculator, and
alpha module create calculator calculator.alpha to select prewritten Alpha
logic and a configurable browser app without regenerating it. Project
bundles use a new directory; host adapters remain explicitly permissioned.
Use alpha module check for executable fixture validation. Token savings
remain an open benchmark, not a proven claim.

## Start here: try Alpha with your AI

**Alpha v0.16.0-beta.1 is an experimental public browser beta.** Open [Alpha Studio](https://alpha-studio-beta-none-dbe5.vercel.app/) on a desktop or phone without a login, installation, or AI API key. It runs the real Rust/Wasm compiler and VM locally in the browser. For native host-enabled apps or tool-enabled AI coding, use Git and Rust 1.89+ with the versioned release branch `release/v0.16.0-beta.1` (recommended), or review the [unsigned desktop CI preview packages](docs/release-install.md) if you have GitHub access. The browser beta has no native host or remote API access. Start with the [first 10 minutes guide](docs/first-steps.md).

### Copy this prompt into your preferred coding AI

> Use Alpha from https://github.com/Shank-y/alpha, not a different language
> named Alpha. Clone the versioned branch `release/v0.16.0-beta.1`, read README.md
> and AGENTS.md, and record the exact commit with `git rev-parse HEAD`.
> Confirm `cargo run --locked -- --version` reports 0.16.0-beta.1.
> Run the first example to verify the compiler works. Read the machine-readable
> guide using `cargo run --locked -- ai guide`. Use bounded search and exact
> inspection to discover the capabilities you need; do not invent syntax.
> Build the project I describe below using genuine Alpha source. Validate it
> with Alpha, execute or compile it, test realistic inputs and show me the
> result. If a feature is unsupported, explain the limitation explicitly
> rather than silently switching to another programming language. Report
> what worked, what failed, and what you had to write outside Alpha.
>
> My project: [describe what you want to build here]

A chat-only AI can read references and propose code, but cannot guarantee the
code works without running the compiler. Use a coding environment with
terminal access or run the commands yourself.

### Choose a first project

| Try | What it exercises |
|---|---|
| Calculator or stock-order tool | Core expressions, decisions and functions |
| Inventory report | Lists, maps, library operations and assertions |
| Simple static website | Separate Alpha Web grammar and HTML/CSS/JS generation |
| [Interactive tic-tac-toe](docs/phase2-interactive-web.md#quick-start) | Actual Alpha Core VM in WebAssembly, live UI and actions |
| [Loopback backend](docs/phase4-backend-integrations.md#first-test) | Typed routes, role checks, SQLite and controlled HTTP |
| Fictional CSV to SQLite/API report | Optional host adapter with explicit permissions |

Start with an existing example and change it, then build your own. A browser
can open the compiled website. Alpha Studio additionally compiles bounded Core
source directly inside a browser worker without native host access. The static Web grammar and interactive Core/Wasm application compiler are separate paths. For interactive apps, follow the Core/Wasm quickstart. Full-stack examples use the optional server runtime. Report unsupported features honestly.

### Where to find the exact rules

- [AI entry guide](AGENTS.md): the language workflow and compact syntax.
- [AI discovery API](docs/ai-discovery.md): find operations by stable addresses,
  inspect examples and validate or patch programs.
- [Core language reference](docs/core-language.md): human-readable syntax and rules.
- [Examples](examples/README.md): verified sample programs.
- [Standard library](docs/standard-library.md) and [host access](docs/host-capabilities.md):
  available operations, imports and permissions.
- [Semantic model](docs/semantic-model.md): machine-oriented source and precise edits.

### Send useful feedback

Try a small task independently. Record the Alpha commit (`git rev-parse HEAD`),
AI/model used (if any), original task, source code, validation/run commands,
expected and actual results, errors and approximate time or tokens if available.
Tell us whether you found the right operation easily, how often you had to
retry, which features were missing, and whether you would use Alpha again.
You can share this with the maintainer or open a GitHub issue; never include
credentials or private data.

Alpha is intentionally structured rather than unrestricted natural language.
The Core/Wasm path supports dynamic UI and authenticated same-origin APIs in this beta source release; the static Web compiler is separate. Arbitrary third-party imports and production-grade deployment are not guaranteed. See the [Stockroom trial](examples/inventory-app/README.md) for fictional data and local run instructions in this source release. Host access is optional and denied by default: use only
fictional/local data and your own explicit permission policy for trials.
Token savings are a goal, not a proven result. See the [release acceptance gates](docs/public-beta-release.md) for the foundation-first beta work.

## Run Alpha

For the public browser beta, [open Studio](https://alpha-studio-beta-none-dbe5.vercel.app/) without installing anything. For native work, prefer a source build; [desktop CI preview archives](docs/release-install.md) remain unsigned, sign-in and expiration limited. No global installation is required.
For source builds, install [Rust and Cargo](https://rustup.rs/) (Rust 1.89 or newer) and Git.
Run these commands in a terminal, including Windows PowerShell.

```sh
git clone --branch release/v0.16.0-beta.1 https://github.com/Shank-y/alpha.git
cd alpha
git rev-parse HEAD
cargo run --quiet --locked -- run examples/factorial-simple.alpha
```

Expected output is `720`. The [patch example below](#one-program-two-editable-views-v04) changes the input to 7 and produces `5040`.

To try a one-line program without creating a file, pipe source into `run -`.
The program reads its data from `--input`, so the source and data stay separate.

```sh
echo 'Show integer(input()) times 2' | cargo run --quiet --locked -- run - --input 21
```

Expected output is `42`. Use `-` in place of a source filename with `check`,
`build`, `compile` or `model import` too. Use `./-` for a file literally named `-`.

## Plan a stock order

The [reorder example](examples/reorder.alpha) takes current stock and a target.
It orders only the missing quantity. Try both cases without editing the program.

```sh
cargo run --quiet --locked -- run examples/reorder.alpha --input 12 --input 20
# Order: 8
cargo run --quiet --locked -- run examples/reorder.alpha --input 22 --input 20
# Order: 0
```

[Follow the walkthrough](examples/README.md) to validate inputs, compare formats
and troubleshoot errors. Alpha accepts defined grammar and operations. Free-form
English requests won't compile.

## One program, two editable views (v0.4)

Start from [English source](examples/factorial-simple.alpha) or the [compact model](examples/factorial.alm). The example patch changes the argument of the final call from 6 to 7. It keeps the function body intact. Use the original, unedited example for this sequence.

```sh
cargo run -- model import examples/factorial-simple.alpha factorial.alm
cargo run -- model catalog
cargo run -- model run factorial.alm
# 720
cargo run -- model view factorial.alm
cargo run -- model render factorial.alm factorial.alpha
cargo run -- model fingerprint factorial.alm
cargo run -- model patch factorial.alm examples/factorial.patch changed.alm
cargo run -- model run changed.alm
# 5040
cargo run -- model build changed.alm factorial.alc
```

Alpha compiles the model directly to its intermediate representation (IR).
The renderer generates English locally. Use `view` for reading and `render` for
editing with stable IDs in comments. A patch includes a fingerprint so Alpha can
reject edits against the wrong revision.

[Semantic model format and AI editing guide](docs/semantic-model.md). Token savings are a design goal, not yet measured.

## Working with collections

Alpha supports nested maps, list and map field updates, multiline data,
membership, lazy defaults, ordered choice branches, stepped loops,
assertions and explicit errors. Optional types reject provably incompatible
values at compile time; dynamic values still have runtime checks.

```text
Let stock is {"rice": 12, "potato": 20}
Set stock.rice to stock.rice plus 8
Set stock.potato to stock.potato minus 6
Show sum(values(stock))
# 34
```

Run the [inventory ledger](examples/inventory.alpha) to exercise multiple
functions, collections, rules and stock transactions in one program:

```sh
cargo run -- run examples/inventory.alpha
cargo run -- model run examples/inventory.alm
cargo run -- model catalog --json
```

[AI quick-start and editing instructions](AGENTS.md) are designed for coding
agents; the machine-readable catalog exposes **43 native operations** using
stable IDs and **16 reusable library functions**. This is still a deterministic offline core, not a complete
application framework.

## Use the standard library (v0.5)

```text
Import "std/math"
Import "std/data"
Show math_clamp(25, 0, 20)
Show data_average_field([{"qty": 2}, {"qty": 5}], "qty")
```

The output is `20` and `3.5`. Library functions are ordinary Alpha code, linked
through named modules with no native opcode changes. Find an operation without
requesting the full catalog:

```sh
cargo run -- model catalog --search "group count" --json
cargo run -- model catalog --inspect DATA_GROUP_COUNT --json
cargo run -- run examples/standard-library.alpha
```

[Standard library guide](docs/standard-library.md) explains imports, module
versions, catalog discovery and extending modules.

## Controlled host access (v0.6)

Alpha can use files, JSON/CSV, exact HTTP GET/POST endpoints and SQLite
statements through a caller-controlled permission policy. The default compiler
and VM remain offline and deny host operations. Try with fictional data:

```sh
cargo run --locked --features host -- run examples/host/inventory.alpha --host-policy examples/host/policy.json
cargo run -- model catalog --module host --json
```

[Host capability guide](docs/host-capabilities.md) explains the opt-in adapter,
10 new capability IDs and security boundaries. No real credentials are required.

## AI-first discovery (v0.7)

```sh
cargo run --locked -- ai guide
cargo run --locked -- ai search "group count" --limit 4
cargo run --locked -- ai inspect LIBRARY.DATA.GROUP_COUNT
cargo run --locked -- ai validate core examples/inventory.alpha
```

[AI discovery guide](docs/ai-discovery.md): a stable address tree, bounded search,
exact contracts with compiler-generated compact examples, structured diagnostics
and safe revision-checked patch output. The 122-address catalog is offline and
model-independent; the token-saving target still needs a measured comparison.

## Developer and AI tools (v0.13)

Deterministic SHA-256-pinned project packages, canonical formatting, IDE
symbol/definition/completion/lint commands, local hot-reload preview,
initial accessibility/security audit, persistent isolated embedding session,
pure REPL, fixed benchmark manifests and release-preview archives. AI uses
exact ai plan/inspect contracts and never guesses capability names. See
[Phase 6 developer tools](docs/phase6-dev-ai-tools.md).

## Data, mathematics and automation (v0.12)

Exact fixed-scale decimal arithmetic, deterministic dates, checked binary
buffers/endian/bit operations, Unicode regex, callback data flows, shaped
numeric tensors, statistics, tables and SVG charts are supported across Core
and Wasm. Opt-in host aliases provide paged CSV/text processing, guarded
text replacement and bounded Excel read/write. See
[Phase 5 data and automation](docs/phase5-data-automation.md) and
[the streaming inventory report](examples/data/report.alpha).

## Backend and integrations (v0.11)

Optional server runtime with typed HTTP/WebSocket routes, bounded request
handling, bearer role grants and expiring sessions, approved JSON/multipart
inputs, atomic SQLite transactions and explicit migrations, remote PostgreSQL
prepared pools, durable leased jobs, bounded GET pagination/retry, structured
audit and same-origin browser APIs. The server binds loopback only. See
[Phase 4 backend and integrations](docs/phase4-backend-integrations.md).
No production service credentials or unrestricted host access are required.

## Responsive UI and semantic design (v0.10)

Alpha view nodes accept checked style maps, responsive grid/flex layouts and
reusable styles. Semantic lists/tables/media, native navigation, dialogs, timer
events, contrast checks and reduced-motion animations are available. See
[Phase 3 responsive design](docs/phase3-responsive-ui.md) and the
[styled Alpha game](examples/apps/tictactoe-styled.alpha).

## Interactive web apps (v0.9)

Run Alpha logic directly in the browser with live buttons, forms, state,
navigation and optional local storage. The same Rust VM runs in WebAssembly.
No per-app JavaScript is required. See [Phase 2 interactive web](docs/phase2-interactive-web.md)
and [the tic-tac-toe example](examples/apps/tictactoe.alpha). For AI discovery,
run `alpha ai browse APP`; use `alpha app check` and `alpha app build`
with the browser feature.

## Language foundation and locked projects (v0.8)

Use structural schemas, explicit recovery results, declared user-function
references, scalar defaults, named invocation and local locked projects.
Trusted Rust embedders may register exact versioned extension aliases. See
[Phase 1 foundation](docs/phase1-foundation.md) for checked examples, scope
and compatibility. UI runtime work is not implemented here.

## Compile once, run with different input

```sh
cargo run --release -- build examples/calculator.alpha calculator.alc
cargo run --release -- verify calculator.alc
cargo run --release -- execute calculator.alc --input 20 --input 60 --show-return
cargo run --release -- execute calculator.alc --input 100 --input 2 --show-return
cargo run --release -- ir calculator.alc
```

The compiled `.alc` file contains versioned portable Alpha Core IR, not native CPU instructions. The same file can be executed by a compatible Alpha VM without the source file.

## Language capabilities

| Area | Alpha Core v0.8 |
|---|---|
| Declarations | `LET`, `VARIABLE`, `CONSTANT`, typed declarations |
| Types | INTEGER, NUMBER, TEXT, BOOLEAN, LIST, MAP, NOTHING, ANY |
| Expressions | English and symbolic operators, multiline literals, field paths, membership, lazy defaults, calls |
| Logic | IF / ELSE IF / OTHERWISE, CHOOSE / WHEN, short-circuit AND / OR / NOT, ASSERT / FAIL |
| Repetition | REPEAT / WHILE / FOR EACH, FOR FROM TO STEP, BREAK, CONTINUE |
| Functions | Parameters, optional type annotations, return values, recursion |
| Builtins | 43 stable operations for data, math, text, conversion, iteration and input |
| Standard library | 3 named, source-backed modules with 16 reusable functions and searchable catalog |
| Compilation | Validated source → typed Core IR → portable binary file → VM |
| Runtime | Explicit host-provided input, deterministic core, execution/resource limits |
| Host (optional) | 11 typed capabilities gated by an explicit caller policy |

See the [core language specification](docs/core-language.md) and [binary IR specification](docs/core-ir.md).

## Binary dictionary

Four redistributable English vocabulary sources contribute **346,550 unique normalized spellings**. Each word is assigned a reversible binary identity, not a hash.

```text
A      = 00001
Z      = 11010
RED    = 10010 00101 00100
HEADER = 01000 00101 00001 00100 00101 10010
```

The normalized corpus is committed in `dictionary/words/`. The [precomputed compact binary index](dictionary/words.abv) occupies 2,741,761 bytes. Reproduce or inspect it:

```sh
cargo run --release -- dictionary build dictionary/words words.abv
cargo run --release -- dictionary verify words.abv
cargo run --release -- dictionary lookup words.abv FUNCTION
cargo run --release -- encode HEADER
cargo run --release -- decode 100100010100100
cargo run --release -- keywords
```

The corpus is a lexical resource, not a full definitions database. **139 executable or syntactic keywords** share the same binary-keyed dictionary across the core and web grammars. A contextual word such as TEXT may refer to a data type, conversion function or web component. The compiler does not scan the full dictionary to interpret an instruction.

## Architecture

```text
English source → binary-keyed lexical tokens → semantic model (scoped AST)
AI compact model / patch ────────────────────→ semantic model
             ← regenerated English from the same model
             → name/arity/context resolution → Core IR v1
             → IR verification → portable .alc file (optional)
             → Rust stack VM → output / return value
```

The earlier Alpha Web domain remains supported as a separate typed web IR plus HTML/CSS/JavaScript backend:

```sh
cargo run --release -- compile examples/welcome.alpha welcome.html
```

The core and web compiler share the keyword and word-identity foundations. Combining general control flow with web components is a future integration task, not an assumption about the core.

## Testing and contributing

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

The suite covers the full lexical corpus, legacy web compilation, grammar, contextual resolution, types, recursion, control flow, input, runtime limits, compiled-file validation and CLI execution with varied inputs.

See [the contribution guide](CONTRIBUTING.md) for test commands by area, a bug report checklist and the rules for preserving compatibility.

## Status

P1–P10 of the original general-purpose foundation are implemented; v0.8 adds the next roadmap's bounded Phase 1 features. The language remains intentionally structured and deterministic, rather than unrestricted English. A representative full-stack application and comparative benchmark are next; external package interoperability and richer types remain future work. Interactive web apps arrive in v0.9; richer styling, further platform targets and benchmarks remain upcoming.

See the [roadmap](docs/roadmap.md) for planned work.

## Licensing

Alpha’s core and its documentation are available under the [MIT License](LICENSE).
The [third-party vocabulary](dictionary/README.md), including the word lists
and the vocabulary data in `words.abv`, retains its [original terms](dictionary/licenses/).

### Phase 7 platform and games

See [platform and games](docs/phase7-platform-games.md) for checked Canvas/SVG, frame and input events, collision/motion, SSR, offline PWA and desktop/mobile project exports. Mobile device APIs are simulated; this is not a signed native application.

### Phase 8 performance and platform targets

See [performance and embedded foundation](docs/phase8-performance-embedded.md) for measured VM profiling, copy-on-write updates, bounded parallel jobs, explicit process pipelines, native/Wasm Core bundles and C ABI, and constrained simulated devices. This does not claim native machine-code compilation or real MCU support.
