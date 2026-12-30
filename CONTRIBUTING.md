# Contributing to Alpha

A useful first contribution is a small program showing an unexpected result,
a clearer diagnostic or a correction to an example. Check the
[open issues](https://github.com/Shank-y/alpha/issues) for related work first.

## Reproduce a problem

1. Install [Rust 1.89 or newer](https://rustup.rs/) and clone the repository.
2. Check out the exact candidate commit you tested; see the [first steps](docs/first-steps.md).
   From its root, run `cargo test --locked --test cli` to check your setup.
3. Reduce the case to a short program. Include all `--input` flags and remove
   private data. For example, try changing the stock and target in the
   [reorder walkthrough](examples/README.md).
4. Report your OS, `rustc --version`, commit, command, expected result and
   actual output. Include the full diagnostic when possible.

## Find the relevant tests

| Area | Start here | Focused command |
| --- | --- | --- |
| Commands and input | [CLI](src/main.rs) | `cargo test --locked --test cli` |
| Parsing and execution | [Core](src/core/) | `cargo test --locked --test core_language` |
| Maps, assertions and loops | [Expanded Core tests](tests/expanded_core.rs) | `cargo test --locked --test expanded_core` |
| Model import and patches | [Model format](docs/semantic-model.md) | `cargo test --locked --test semantic_model` |
| Vocabulary and Web | [Foundation tests](tests/foundation.rs) | `cargo test --locked --test foundation` |

## Submit a change

Work on a branch in your fork. Include a regression test for bug fixes.
For language changes, compare English source, the compact model and portable
bytecode with the same inputs. Keep existing operation IDs and opcodes stable.
Add new ones at the end and update the relevant specification.

Run the same baseline checks as [CI](.github/workflows/ci.yml).

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Open a pull request describing the behaviour change and the checks you ran.
Flag any compatibility change. Keep generated files out of the diff unless
you are intentionally updating a tracked fixture or vocabulary index.

The core uses the [MIT License](LICENSE). For vocabulary changes, include
the source, permission terms and rebuild steps in the
[provenance notes](dictionary/README.md). Do not replace existing notices.
