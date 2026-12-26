# Run the examples

Run the commands from the repository root. Install [Rust](https://rustup.rs/)
first. Cargo builds Alpha on the first run. Later runs reuse that build.

| Try | Learn | What to look for |
| --- | --- | --- |
| [Factorial](factorial-simple.alpha) | Define a function and return a value | Output of `720` |
| [Reorder planner](reorder.alpha) | Validate two inputs and make a decision | An order amount, zero or an error |
| [Invoice](calculator.alpha) | Use typed parameters and conditionals | Discount starting at 1,000 |
| [Algorithms](algorithms.alpha) | Use loops, recursion and lists | Primes and factorials |
| [Inventory ledger](inventory.alpha) | Apply transactions to a map | Total stock of 39 |
| [Welcome page](welcome.alpha) | Compile the separate Web grammar | An HTML file |

## Reorder planner

A shop wants 20 units on the shelf. It has 12. The program reads two values,
checks both and prints the gap. The first command checks the grammar without
running the program. The second also shows the value a caller would receive.

```sh
cargo run --quiet --locked -- check examples/reorder.alpha
cargo run --quiet --locked -- run examples/reorder.alpha --input 12 --input 20 --show-return
```

Expected output from the second command

```text
Order: 8
Return: 8
```

| Stock | Target | Result |
| ---: | ---: | --- |
| 0 | 20 | Order 20 |
| 20 | 20 | Order 0 |
| 22 | 20 | Order 0 |
| -1 | 20 | Fails with “Stock cannot be negative” |
| 12 | -1 | Fails with “Target cannot be negative” |

### Run the same logic in three formats

Use fresh output paths. The commands below create or overwrite two files in
Cargo’s build directory. Keep your original source outside that directory.

```sh
cargo run --quiet --locked -- model import examples/reorder.alpha target/reorder.alm
cargo run --quiet --locked -- model check target/reorder.alm
cargo run --quiet --locked -- model run target/reorder.alm --input 12 --input 20
cargo run --quiet --locked -- build examples/reorder.alpha target/reorder.alc
cargo run --quiet --locked -- verify target/reorder.alc
cargo run --quiet --locked -- execute target/reorder.alc --input 12 --input 20
```

Both runs should print `Order: 8`. Change just the inputs to rerun the
compiled program. For the automated comparison, run
`cargo test --locked --test cli reorder_example`.

### Troubleshooting

- **Missing input** — supply one `--input` per call to `input()`, in order.
- **Conversion error** — use whole numbers such as `12`. Text such as `12kg` fails.
- **A command waits after you passed `-`** — pipe the full source to it or use
  a filename. Alpha reads source until the end of the stream.
- **Wrong file format** — use `run` for Core source, `model run` for a compact
  model and `execute` for bytecode. For the web example, run
  `cargo run --locked -- compile examples/welcome.alpha target/welcome.html`.

[Back to Alpha](../README.md) · [Language reference](../docs/core-language.md) · [Editing a model](../docs/semantic-model.md)

## Source-backed standard library

Run `cargo run -- run examples/standard-library.alpha`. It imports reusable
math, text and data operations and prints a stock total (`17`), map of counts,
clamped limit (`20`), and word count (`3`). The same example runs as a compact
model or portable bytecode. See [the standard library guide](../docs/standard-library.md)
for filtered catalog commands and all available functions.

## Opt-in host example

`cargo run --locked --features host -- run examples/host/inventory.alpha --host-policy examples/host/policy.json` processes fictional CSV and creates a new JSON report. Read the [host guide](../docs/host-capabilities.md) before granting real services.
