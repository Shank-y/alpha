# Alpha

**Write what you want, not the boilerplate to build it.**

Alpha is an experimental, deterministic English-style programming language. Its first domain is web UI: declarative specifications compile into a self-contained HTML, CSS and JavaScript document. No AI, API key, internet connection or third-party Rust dependency is needed to compile or run the initial programs.

## Try Alpha

Install Rust (1.80 or newer) from [rustup.rs](https://rustup.rs), then:

```sh
git clone https://github.com/Shank-y/alpha.git
cd alpha
cargo build --release --locked
cargo run --release -- compile examples/welcome.alpha welcome.html
```

Open `welcome.html` in any modern browser.

```text
WEBSITE NAME "Welcome"
PAGE 1
    HEADER RED TOP
        TEXT "WELCOME" WHITE CENTER LARGE
    BUTTON GREEN TEXT "CONTINUE" TEXT COLOR WHITE CLICK OPEN PAGE 2
PAGE 2
    TEXT "Second page" BLACK CENTER
    BUTTON BLUE TEXT "BACK" TEXT COLOR WHITE CLICK OPEN PAGE 1
```

Use the explicit form `HEADER RED PAGE 1 TOP` to select a previously declared page, or nest instructions under their scope. Quotation marks always distinguish user text from commands.

## Binary dictionary

Four redistributable English vocabulary sources contribute **346,550 unique normalized spellings**. Each word is assigned a reversible binary identity, not a hash.

```text
A      = 00001
Z      = 11010
RED    = 10010 00101 00100
HEADER = 01000 00101 00001 00100 00101 10010
```

The entire normalized corpus is committed as alphabetical shards in `dictionary/words/`. The [precomputed compact binary index](dictionary/words.abv) is also committed (2,741,761 bytes), and is reproducible from those files:

```sh
cargo run --release -- dictionary build dictionary/words words.abv
cargo run --release -- dictionary verify words.abv
cargo run --release -- dictionary lookup words.abv HEADER
cargo run --release -- encode HEADER
cargo run --release -- decode 100100010100100
cargo run --release -- keywords
```

The vocabulary is a lexical resource, not a full English definitions database. The initial **37** executable keywords are maintained in a separate binary-keyed semantic dictionary. The compiler only looks up recognized command identities; it never loads or scans the entire English corpus.

## Architecture

```text
Alpha source
    → lexer and five-bit command identity
    → indexed computational dictionary
    → scoped parser + context/property checks
    → typed intermediate representation
    → HTML/CSS/JS backend
```

| Module | Responsibility |
|---|---|
| `encoding.rs` | reversible packed binary word IDs |
| `vocabulary.rs` | deduplication, ordered binary index, validation |
| `semantics.rs` | executable keywords, categories, values |
| `lexer.rs` | quoted literals, tokens and comments |
| `parser.rs` | page/component scopes, property rules, navigation validation |
| `ir.rs` | structured, backend-neutral program |
| `html.rs` | web compilation backend |
| `main.rs` | command-line interface |

```sh
cargo test --locked
cargo run -- check examples/welcome.alpha
cargo run -- ir examples/welcome.alpha
```

## Current status

- [x] Rust core architecture
- [x] Four-source vocabulary collection and merge
- [x] Canonical packed binary identity system
- [x] Context-restricted semantic dictionary and grammar
- [x] Initial working compiler and navigation runtime
- [ ] General-purpose variables, control flow, functions and types
- [ ] Database, networking and server execution
- [ ] Rust-to-WASM playground
- [ ] Native CPU compilation or a custom virtual machine
- [ ] Performance and memory benchmarking (deliberately deferred)

See [language specification](docs/specification.md), [dictionary provenance](dictionary/README.md) and [roadmap](docs/roadmap.md).

Alpha's core is original code. Third-party vocabulary notices in `dictionary/licenses/` apply independently; no open-source license for the Alpha core has been selected by the repository owner yet.
