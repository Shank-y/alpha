# Alpha

**Humans write simple English. AI edits the semantic model. Both run the same program.**

Alpha is an experimental general-purpose programming language implemented in Rust. It uses a canonical five-bit word identity, an indexed semantic dictionary, context-aware grammar, typed intermediate representation, and a portable stack virtual machine. No AI API, internet connection, web browser or third-party Rust dependency is required for its core execution.

## Run your first program

Install Rust (1.80 or newer) from [rustup.rs](https://rustup.rs), clone this repository and run:

```sh
git clone https://github.com/Shank-y/alpha.git
cd alpha
cargo build --release --locked
cargo run --release -- run examples/algorithms.alpha
```

Write any Alpha program using supported semantics, rather than editing a predefined result.

```text
PROGRAM "Factorial"

Function factorial with n
    If n below 2 return 1
    Return product of numbers from 1 to n

Let value is integer(input())
Show "Factorial:", factorial(value)
```

Save it as `factorial.alpha` and run:

```sh
cargo run --release -- run factorial.alpha --input 6
# Factorial: 720
```

## One program, two editable views (v0.4)

Humans can write [simple English](examples/factorial-simple.alpha). AI can write [the semantic model](examples/factorial.alm) directly using stable instruction IDs and a reusable capability catalog.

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

The model is compiled directly to the existing Core IR. English is regenerated from the model, not by an AI service. Small patches modify only targeted instructions, and revision checks prevent accidental stale edits. For editing, the English render includes hidden-in-comments stable IDs; the clean view omits them.

[Semantic model format and AI editing guide](docs/semantic-model.md). Token savings are a design goal, not yet measured.

## Richer core: v0.4

Alpha now supports nested maps, list and map field updates, multiline data,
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
agents; the machine-readable catalog exposes all **35 capabilities** using
stable IDs. This is still a deterministic offline core, not a complete
application framework.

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

| Area | Alpha Core v0.4 |
|---|---|
| Declarations | `LET`, `VARIABLE`, `CONSTANT`, typed declarations |
| Types | INTEGER, NUMBER, TEXT, BOOLEAN, LIST, MAP, NOTHING, ANY |
| Expressions | English and symbolic operators, multiline literals, field paths, membership, lazy defaults, calls |
| Logic | IF / ELSE IF / OTHERWISE, CHOOSE / WHEN, short-circuit AND / OR / NOT, ASSERT / FAIL |
| Repetition | REPEAT / WHILE / FOR EACH, FOR FROM TO STEP, BREAK, CONTINUE |
| Functions | Parameters, optional type annotations, return values, recursion |
| Builtins | 35 stable operations for data, math, text, conversion, iteration and input |
| Compilation | Validated source → typed Core IR → portable binary file → VM |
| Runtime | Explicit host-provided input, deterministic output, execution/resource limits |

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

The corpus is a lexical resource, not a full definitions database. **138 executable or syntactic keywords** share the same binary-keyed dictionary across the core and web grammars. A contextual word such as TEXT may refer to a data type, conversion function or web component. The compiler does not scan the full dictionary to interpret an instruction.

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

## Testing

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

The suite covers the full lexical corpus, legacy web compilation, grammar, contextual resolution, types, recursion, control flow, input, runtime limits, compiled-file validation and CLI execution with varied inputs.

## Status

P1–P7 of the general-purpose foundation are implemented. The language remains intentionally structured and deterministic, rather than unrestricted English. Modules, additional type abstractions, external libraries and host capabilities are next. Platform targets, UI and benchmarks are deferred.

See [roadmap](docs/roadmap.md) and [dictionary provenance](dictionary/README.md). Third-party vocabulary notices in `dictionary/licenses/` apply independently; no license for the Alpha core has been selected by the repository owner.
