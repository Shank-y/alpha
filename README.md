# Alpha

**Write structured English instructions. Execute them deterministically.**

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

FUNCTION FACTORIAL WITH N AS INTEGER RETURNS INTEGER
    IF N IS BELOW 2
        RETURN 1
    RETURN N TIMES FACTORIAL(N MINUS 1)

INTEGER VALUE = INTEGER(INPUT())
SHOW "Factorial:", CALL FACTORIAL WITH VALUE
```

Save it as `factorial.alpha` and run:

```sh
cargo run --release -- run factorial.alpha --input 6
# Factorial: 720
```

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

| Area | Alpha Core v0.2 |
|---|---|
| Declarations | `LET`, `VARIABLE`, `CONSTANT`, typed declarations |
| Types | INTEGER, NUMBER, TEXT, BOOLEAN, LIST, NOTHING, ANY |
| Expressions | English and symbolic operators, grouping, indexing, function calls |
| Logic | IF / ELSE IF / OTHERWISE, short-circuit AND / OR / NOT |
| Repetition | REPEAT / WHILE / FOR EACH, BREAK, CONTINUE |
| Functions | Parameters, optional type annotations, return values, recursion |
| Builtins | INPUT, LENGTH, RANGE, SUM, APPEND, ABS, UPPERCASE, LOWERCASE, TEXT, NUMBER, INTEGER |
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

The corpus is a lexical resource, not a full definitions database. **105 executable or syntactic keywords** share the same binary-keyed dictionary across the core and web grammars. A contextual word such as TEXT may refer to a data type, conversion function or web component. The compiler does not scan the full dictionary to interpret an instruction.

## Architecture

```text
Alpha source → binary-keyed lexical tokens → scoped AST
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

P1–P6 of the general-purpose foundation are implemented. The language remains intentionally structured and deterministic, rather than unrestricted English. More data structures, modules, richer types and host capabilities can be added to this foundation. Platform targets, UI and benchmarks are deferred.

See [roadmap](docs/roadmap.md) and [dictionary provenance](dictionary/README.md). Third-party vocabulary notices in `dictionary/licenses/` apply independently; no license for the Alpha core has been selected by the repository owner.
