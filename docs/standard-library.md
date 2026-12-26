# Alpha standard library — v0.5 (P8)

The library is written in ordinary Alpha code. Core builtins retain their 35
numeric IDs; the bundled library adds 16 reusable functions in three modules.
The library is not a host I/O API or a package manager. Runtime execution is
still deterministic, offline and subject to the existing resource limits.

## Import and call

```text
Program "Stock report"
Import "std/math"
Import "std/data"
Let rows is [{"sku": "rice", "qty": 8}, {"sku": "rice", "qty": 3}]
Show data_sum_field(rows, "qty")
Show math_clamp(25, 0, 20)
```

Outputs `11` and `20`. Imports are top-level declarations after the optional
program header and before the first function or executable statement. Names
are exact, case-sensitive module identifiers; use a quoted registered name,
not a file path. `IMPORT` is a contextual keyword, so an existing variable or
function named `import` still works. Function names are case-insensitive.

Each module is a set of ordinary prefixed Alpha functions. Imports resolve a
module and its declared dependencies in deterministic order; transitive exports
are available and linked once. Unknown modules, repeated explicit imports,
cycles and colliding function names fail rather than shadow an operation.
Importing `std/data` also links `std/math` because `data_average_field` reuses
`math_average`. This is intentionally a flat prefixed namespace, rather than a
package manager or a full private/public namespace system. A program may
continue defining its own functions without importing anything. Runtime errors
name the function; errors originating within a library function refer to its
source line rather than a user instruction ID.

The compiler links imports and lowers the combined program to the same Core IR
v1. No runtime native opcode was added. An `.alc` file includes the linked
functions, so execution does not need the library source files or network.
The module identifiers shown below name version 1 contracts and will remain
compatible; an incompatible version must use a new registered name. No silent
changes to existing functions or existing builtin IDs are allowed.

## Find a function without loading the full catalog

```sh
cargo run -- model catalog --search "group count" --json
cargo run -- model catalog --inspect DATA_GROUP_COUNT --json
cargo run -- model catalog --inspect 3 --json
cargo run -- model catalog --module std/math --json
```

`--search` matches all whitespace-separated query words across an operation's
name, description and category/module. `--inspect` matches an exact
case-insensitive function name or a numeric builtin ID; no match is an error.
`--module` filters exact module names or categories (`core`, `math`, `text`,
`data`). `--json` is optional. The original JSON `operations` array still contains
native builtins; `library_operations` lists module name, version, function name,
arity, parameter names/types, result type, and description. Module exports use
names plus a module version, not newly allocated native opcode numbers.

| Module | Reusable functions |
|---|---|
| `std/math` | `math_min`, `math_max`, `math_clamp`, `math_average`, `math_sign` |
| `std/text` | `text_is_blank`, `text_starts_with`, `text_ends_with`, `text_repeat`, `text_word_count` |
| `std/data` | `data_count`, `data_unique`, `data_sum_field`, `data_group_count`, `data_remove_nothing`, `data_average_field` |

The executable catalog is authoritative. Text slicing and comparisons use the
same Unicode character rules as Core. Empty averages, invalid clamp bounds,
negative repetition counts and invalid field types fail explicitly. Removing
`NOTHING` preserves false, zero and empty values. Data grouping requires text
keys. Lists and maps remain immutable.

## Human and AI views

An import has a stable instruction/declaration ID in the `.alm` document:

```text
A1 3 "Example"
(1 j "std/math")
(2 p (@ MATH_CLAMP 25 0 20))
```

The model compiler resolves imports directly; human rendering preserves the
import and ID, and model fingerprints include declarations. Use `@` for library
function calls, not `$` (which still addresses native numeric builtin IDs).
To add or remove imports, edit the full English or compact model, maintaining
IDs and high-water mark. P1 patches may edit calling instructions but do not
rewrite module declarations. Old programs, models and bytecode without imports
remain supported; older model readers reject the new `j` declaration. Existing
IR v1 opcodes are unchanged.

## Extending the standard library

- Add an ordinary Alpha function to a module under `library/std/` with a `#:`
  description on the preceding line. Use the module's function-name prefix and
  types where useful. No parser, VM opcode or separate catalog entry is needed.
- A new bundled module requires one registration in `src/core/library.rs` and
  its source file. Imports are resolved from this explicit registry, not the
  filesystem. Add dependency names only when actually required. There is no
  arbitrary package import or untrusted runtime loading in this phase.
- Add a behavioral test (including invalid arguments), the model/source/portable
  compatibility check where appropriate, and run formatting, tests and lint.
  Existing exports must remain compatible; create a new named module for a
  breaking change. Keep actual measured AI savings separate from the design goal.

Try `examples/standard-library.alpha`. The example and tests use fictional data.
