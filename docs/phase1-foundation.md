# Phase 1 — Language foundation and safety (v0.8)

This is the first implementation of the expanded eight-phase roadmap, not
the earlier P1–P10 foundation's phase numbering. Alpha Core and Web remain
separate. The twelve checklist entries are addressed at a bounded v1 level:

| Entry | Implementation and boundary |
|---|---|
| C02 | Structural record, optional fields, enum and union contracts, checked against values. Schemas are ordinary immutable Alpha values, not nominal class declarations. |
| C03 | Reusable list/map element schemas, schema parameters, and conservative broad type inference for literal contracts. Full static parametric generics and automatic deep inference are not implemented. |
| C04 | Canonical user-function references carried as TEXT, explicit list/map invocation, checked argument types. No arbitrary eval, builtin invocation through names, lexical closures or captured state. |
| C05 | Explicit result maps and recovery of deliberate FAIL/assertion when using TRY_INVOKE. Runtime budgets, invalid values and host errors are still fatal; no automatic side-effect rollback. |
| C06 | Explicit locked local modules with namespaced public functions and source-private helpers. No runtime file import or remote package retrieval. |
| C07 | Trailing scalar defaults for direct function calls, named invocation with all required arguments. Dynamic calls intentionally require all arguments (defaults are statically lowered); no variadics. |
| T02 | Nine new operations get append-only numeric IDs and exact offline discovery contracts; old 113 addresses remain stable. |
| T03 | Project manifest, deterministic local source resolution and source/toolchain/bundled-module change lock. Lock uses FNV-1a for accidental change detection, not supply-chain security. |
| T05 | Offline manifest-based project test runner, existing ASSERT/FAIL and cross-format fixtures; no browser/server runner until those domains exist. |
| T07 | Source, compact model and portable IR equivalence tests; flattened local project model allocates stable IDs within the linked document, not independent module identities. |
| T12 | Versioned language/project/lock formats; append-only operations preserve earlier artifacts. |
| X02 | Trusted Rust ExtensionHost, exact name@version grant, checked primitive argument/result contracts and denied default. No arbitrary native library loader, privilege escalation or CLI extension registry. Trusted adapter owns external work limits. |

## Structural contracts and recoverable results

```text
Let order_schema is {"record":{"sku":"TEXT","qty":"INTEGER","status":{"enum":["new","done"]},"notes":{"union":["TEXT","NOTHING"]}},"optional":["notes"]}
Let order is require_schema({"sku":"rice","qty":7,"status":"new"}, order_schema)
Let checked is check_schema([order], {"list":order_schema})
If checked.ok
    Show checked.value[0].qty
Otherwise
    Show checked.error
```

Primitive schema names are ANY, INTEGER, NUMBER, TEXT, BOOLEAN, LIST, MAP,
NOTHING. NUMBER accepts integers. Schema maps have one kind: `list` with
element schema, `map` with value schema (text keys), `union` with up to eight
alternative schemas, `enum` with up to 64 scalar alternatives, or `record`
with named field schemas and optional `optional` list. Unknown/duplicate
optional fields, malformed schemas, extra record fields, resource exhaustion
and invalid inputs fail closed. Missing optional fields differ from a present
NOTHING unless that value is permitted. Schema checks are depth/work bounded.
`CHECK_SCHEMA` returns `{"ok":BOOLEAN,"value":ANY,"error":TEXT|NOTHING}`;
`REQUIRE_SCHEMA` returns the original value or fails. These are boundary
contracts: if you modify a value later, validate it again. Passing a schema as
a function argument enables reuse for different element/record types.

```text
Function total with qty as Integer, price as Integer default 10 returns Integer
    Return qty times price
Function reject_order
    Fail "Invalid order"
Let operation is function_ref("total")
Show total(7)
Show invoke(operation, [7,12])
Show invoke_named(operation, {"price":10,"qty":7})
Show try_invoke("reject_order", []).error
```

Output: 70, 84, 70, Invalid order. Defaults must be compatible scalar literals
and follow required parameters. Positional direct call omission is lowered to
ordinary IR calls with full arity. A compact parameter default is grouped, e.g.
`[(QTY:i 7)]`. Existing A1 parameter syntax remains valid. Invocation accepts
only declared public user function names; it cannot dispatch to native or
host builtins. Function references are validated canonical name strings,
not authorization tokens. INVOKE_NAMED accepts case-insensitive exact names;
no omitted/unknown/duplicate arguments. TRY_INVOKE catches an explicit FAIL
or failed ASSERT, never budget/type/host failures. It does not rollback
output or external operations. RESULT_OK and RESULT_ERROR can be used to
return ordinary recoverable outcomes with no failure.

## Locked projects

A caller selects a trusted local project manifest. Only declared local .alpha
files may be read, bounded to 128 sources and 4 MiB total. Paths are relative,
contain no traversal or symlinks, and are checked under the canonical root.
This is not an operating-system sandbox against hostile concurrent filesystem
modifications. Each module has only imports and functions. `local/stock`
exports `STOCK_*` (case-normalized); a function starting PRIVATE_ is rewritten
within the module and not usable through name dispatch or other source
modules. Encapsulation is a language convention, not a security boundary.
Flattened models contain linked definitions.

```
ALPHA_PROJECT 1
entry main.alpha
module local/stock stock.alpha
test stock-test.alpha
```

The bundled example already has a committed lock. From this checkout:

```sh
cargo run --locked -- project check examples/project/alpha.project
cargo run --locked -- project test examples/project/alpha.project
cargo run --locked -- project run examples/project/alpha.project
cargo run --locked -- project model examples/project/alpha.project project.alm
cargo run --locked -- project build examples/project/alpha.project project.alc
cargo run --locked -- model run project.alm
cargo run --locked -- execute project.alc
```

Expected project output 70. For a new project, run `alpha project lock MANIFEST` first. Lock creation refuses existing files; after reviewing
an intentional change, move the old lock and regenerate. Normal build/run/check
refuse stale/missing locks. All project tests execute offline using standard
VM limits and no host. Project-specific source-file diagnostics currently
identify the file while parsing, but linked compile diagnostics retain original
line numbers without full multi-file source maps. The flattened compact model
is a self-contained edit target; do not attempt to patch source module files
using its generated IDs. Dependency authenticity/remote package management
remain a future developer-tools task.

## Trusted extension grants

For embedding Rust hosts, use `core::host::ExtensionHost::new(&mut base_host)`
and register a versioned name (e.g. `sample.double@1`), parameter Type list, result
Type and callback. Registering is the caller's explicit authorization. Alpha
can only request `host_extension_call("sample.double@1", [5])`. Unknown alias,
version, argument shape, callback errors and type mismatch fail. Ordinary CLI
host policy cannot load or invoke these extensions; a trusted embedding
application must register them. Base file/HTTP/SQLite permissions are unchanged.
The VM validates budgets and returned values; the callback must bound its own
work and handle actual external resources safely.

## Compatibility and next steps

IDs 1–45 retain their meaning; additions 46–54: CHECK_SCHEMA, REQUIRE_SCHEMA,
RESULT_OK, RESULT_ERROR, FUNCTION_REF, INVOKE, INVOKE_NAMED, TRY_INVOKE,
HOST_EXTENSION_CALL. Older IR v1 readers reject unknown operations, while
unchanged previous programs remain valid. Compiler version v0.8 keeps Core IR
v1 and compact A1 (older readers reject new parameter group). The project
manifest and lock use version 1; incompatible changes require version changes.
All previous fixtures and new source/model/portable tests must pass. These
are initial scopes for Phase 1, not unrestricted language parity; interface
closures, full static generics, nominal types, generalized exception catching,
secure distributed packages and true frontend are later work.
