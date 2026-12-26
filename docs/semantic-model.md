# Alpha semantic model v1 (experimental, Alpha v0.7)

Alpha has one high-level program representation with two ways to author it:
- Human: simple, deterministic English with optional type declarations.
- AI: compact operations, stable instruction IDs and reusable capabilities.

Both lower to the same verified Core IR and Rust runtime. A model is not raw
machine code, a prompt, or a collection of predefined output strings. It is
general-purpose structured program data. No generative model is required
for parsing, rendering or execution.

## Example

Human:
```text
Program "Factorial"
Function factorial with n
    If n below 2 return 1
    Return product of numbers from 1 to n
Show factorial(6)
```

AI-authored model (`.alm`):
```text
A1 6 "Factorial"
(1 f FACTORIAL [N] a [
    (2 i (< N 2) [(3 r 1)] [])
    (4 r ($ 12 ($ 13 1 N)))
])
(5 p (@ FACTORIAL 6))
```

This uses two generic operations from the capability catalog: 12 multiplies
a numeric list, and 13 constructs an inclusive list of integers. Either
can be reused in unrelated programs. Running either representation outputs 720.

## Model syntax

The header is `A1 next-id "program name"`. IDs are positive integers below
the next unused ID (less than 2^32-1). IDs are unique across functions and
nested statements. The high-water mark does not decrease on deletion.
Whitespace between tokens is insignificant. Strings use double quotes with
escapes for double quote, backslash, newline, carriage return and tab.
Identifiers are case-insensitive as in English; canonical model names are uppercase.

Every statement is `(id opcode arguments...)`; blocks are lists of statements.
Function declarations are `(id f NAME [PARAM PARAM:type ...] return-type [body])`.
The compact types are `a` any, `i` integer, `n` number, `t` text, `b` boolean,
`l` list, `m` map and `v` nothing. Bindings omit `:a` by default.

| Instruction | Arguments |
|---|---|
| j | quoted registered module name (top-level import declaration, before any functions or statements) |
| d / k | name[:type] value (variable / constant) |
| s | name value (set) |
| u | name + or - value (update) |
| x | name [path-expressions...] value (nested assignment) |
| a | condition [optional message expression, not a list] (assert) |
| z | failure text expression (fail) |
| p | one or more expressions (show) |
| e | a call expression (discard its result) |
| i | condition [then] [otherwise, possibly empty] |
| h | selector [(test [case body]) ...] [otherwise] (choose) |
| w | condition [body] |
| n | count [body] |
| g | loop-name list-expression [body] |
| b / c | none (break / continue) |
| r | optional return expression |

Expression atoms: nonnegative integers/decimals, the minimum signed integer,
quoted text, names, `true`, `false`, `~` (nothing). Lists are `[1 2 3]`.
Prefix operators are `(+ A B)`, `(- A B)`, `(* A B)`, `(/ A B)`, `(% A B)`,
`(== A B)`, `(!= A B)`, `(< A B)`, `(<= A B)`, `(> A B)`, `(>= A B)`,
`(& A B)`, `(| A B)`, `(in ITEM COLLECTION)`, `(?? A B)`, `(- A)` and `(! A)`. Index with `(: COLLECTION KEY)`. Maps use `(m KEY VALUE KEY VALUE ...)`; keys must evaluate to distinct TEXT values. `(m)` is an empty map. `(?? A B)` evaluates B only when A is NOTHING.
Call a user function with `(@ FUNCTION arg ...)` or a capability with
`($ ID arg ...)`. Numeric IDs in the catalog are append-only in model v1.

Query the executable catalog with `alpha model catalog`. It currently exposes
35 builtins for input, conversion, collection, text and numeric operations.
`alpha model catalog --json` provides stable IDs, names, arities and descriptions for native operations, plus separate lists of library exports and typed host operations with required permissions. `--search QUERY`, `--inspect NAME_OR_ID`, and `--module NAME` restrict the catalog returned.
The [AI guide](../AGENTS.md) gives concise working examples. Use the full core grammar for arbitrary new combinations of operations
and user-defined functions. English `PRODUCT OF ...` and `NUMBERS FROM ... TO ...`
are ordinary deterministic grammar rules, not special factorial behavior.
Range excludes the end; sequence includes it. Product of an empty list is 1.
Inline guards support simple actions such as return, show, set, add or break;
use indented blocks for longer branches.

## AI edits

Read the current model and its revision through `alpha model fingerprint file.alm`.
A patch (`.patch`) has a header `P1 fingerprint` followed by edits:

```text
P1 aa0abe126e6713a3
(= 5 p (@ FACTORIAL 7))
```

- `(= ID opcode arguments...)` replaces a leaf instruction while preserving its ID.
- `(+ ID opcode arguments...)` inserts a new leaf after the anchor in its own block.
  Anchor 0 appends to the main body. IDs are assigned automatically.
- `(- ID)` deletes a statement, including its subtree if it has one.

Patches are atomic: a stale revision, missing ID, invalid format, invalid block
or failed compiler validation prevents the output document from being written.
Function or block-header editing currently requires a direct model edit or the
English editor; patch v1 only replaces and inserts leaves. The fingerprint is
a deterministic FNV-1a revision marker, not a security signature.

`alpha model render file.alm file.alpha` retains IDs as trailing comments:
`# @id 5` and `# @alpha-next 6`. Keep these markers when changing human code and
import it again; new instructions receive new IDs. The unannotated
`alpha model view file.alm` is for reading only (importing that clean view allocates
new IDs). A model runtime error identifies the instruction ID, which can be
looked up in the annotated English output. Keep annotations on the first physical line of a multiline instruction. CHOOSE case labels are part of the CHOOSE header; each statement in a case body has its own ID.

## Limits and compatibility

This implementation covers Alpha Core, not the separate Alpha Web domain.
Existing v0.3/v0.4 model files and portable files remain supported. New `j` import declarations preserve a stable ID and appear before functions/statements; module calls use `@` like ordinary functions. Direct model/English edits can change imports, but P1 leaf patches cannot. New map and control
keywords (MAP, ASSERT, FAIL, CHOOSE, WHEN) are reserved; existing user-defined
functions with names of newly added builtins must be renamed. Contextual
builtin names such as VALUES can still be ordinary variable names.
Core IR v1 retains old tags and appends new ones; older runtimes reject
files that use new capabilities and opcodes.
Input size, nesting, scope, arity, instruction and runtime limits apply.
The language intentionally uses constrained English rather than interpreting
unrestricted natural-language intent. The catalog is extensible but does not
pretend that dictionary words all have executable meanings.

Compact representation and targeted patches are intended to reduce AI context
and generated code. Actual token savings depend on the model tokenizer, task and
catalog context and have not been benchmarked.

Version 0.6 host operations use `$` IDs 36–45. Their input/output contracts are available in `model catalog --module host --json`; runtime needs a separate caller policy and optional adapter. No credentials or grants are embedded in the model.

Version 0.7 adds `alpha ai guide`, `ai inspect ADDRESS`, `ai validate model FILE` and `ai patch MODEL PATCH NEW_MODEL` for a compact discovery/editing workflow; see [AI discovery](ai-discovery.md). A1/P1 and IR v1 remain unchanged.
