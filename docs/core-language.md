# Alpha Core language specification — v0.6 baseline with later extensions

Alpha is a structured, declarative and procedural English-style language. The general-purpose core is separate from the experimental web grammar. It describes programs, not one preconfigured output.

For the v0.8 additions (schemas, defaults, callable references, restricted recovery and local projects), see [Phase 1 foundation](phase1-foundation.md). The v0.6 baseline below remains compatible.

## 1. Lexical rules and declaration context

- Command words are ASCII case-insensitive and resolved through the original five-bit binary word identity dictionary. Identifiers begin with an ASCII letter or underscore and continue with letters, digits or underscores. Identifiers are uppercased internally. Core reserved words cannot be ordinary identifiers; contextual builtin names remain usable as variables but are reserved as function names; web-domain words such as NAME or COLOR remain usable in core identifier positions. TEXT is contextual: a type, a conversion function or a web component.
- Quoted text preserves case, whitespace and Unicode. Double quote, backslash, newline, carriage return and tab escapes are supported. Comments start with `#` outside quoted strings.
- A program normally uses one instruction per line; expressions can continue across lines inside matched parentheses, brackets or braces. Trailing commas are accepted in lists, maps and call arguments. An optional `PROGRAM "name"` or `PROGRAM NAME "name"` may appear at the beginning. A supplied name is quoted text or an identifier.
- Indent nested blocks with spaces. Sibling instructions use the same indentation. Top-level instructions and function declarations begin at column zero. Empty blocks are not accepted. There is no mandatory semicolon or END marker.
- Unknown actions and ambiguous or incomplete instructions return line-numbered errors. An ordinary English word in the spelling corpus does not acquire computational behavior automatically.

### Standard library imports

`Import "std/math"` declares a bundled source-backed library module and must
appear after the optional program header, before functions or statements. See
[the standard library guide](standard-library.md) for signatures, dependency
resolution, and compatibility. Imported functions use the same call syntax,
checking and runtime resource bounds as ordinary Alpha functions; there are no
runtime file or package loads. IMPORT remains a contextual identifier.

## 2. Values and declarations

| Type | Example | Semantics |
|---|---|---|
| INTEGER | 42, -7 | Checked signed 64-bit integer |
| NUMBER | 42, 3.5 | Integer or finite IEEE-754 double |
| TEXT | "Welcome नमस्ते" | Unicode string |
| BOOLEAN | TRUE, FALSE | Strict logical value |
| LIST | [1, "two", TRUE] | Immutable, heterogeneous sequence |
| MAP | {"name": "Alpha", "count": 2} | Immutable, heterogeneous values with unique TEXT keys |
| NOTHING | NOTHING | Explicit absence of value |
| ANY | LET X = 7 | Any of the above |

```text
INTEGER COUNT = 1
NUMBER PRICE BE 4.5
LET MESSAGE AS TEXT IS "Welcome"
VARIABLE ACTIVE TO TRUE
CONSTANT LIMIT AS INTEGER = 10
LET ANY_VALUE = [1, 2]
SET COUNT TO COUNT PLUS 1
COUNT = COUNT + 1
ADD 4 TO COUNT
SUBTRACT 2 FROM COUNT
```

LET and VARIABLE are equivalent mutable declarations; CONSTANT disallows reassignment. Type-first declarations are mutable. `LET X = value` uses ANY, not inference to an immutable type. The compiler rejects provably incompatible annotated assignments, function arguments and return values; dynamic values are checked at execution. Untyped bindings remain fully dynamic. NUMBER can hold either an integer or decimal, so a NUMBER-to-INTEGER conversion is checked at runtime unless the value is provably non-integer. Unknown names, duplicate declarations, invalid constant assignment, and statically identifiable call arity errors are rejected during compilation.

Declarations are visible from their declaration onward within their lexical scope. A nested block may shadow an outer name; assigning that name then assigns the nearest binding. Loop body declarations are initialized anew on each iteration. Values are immutable; setting a variable replaces its binding. Indexed updates create a new value along the path, so aliases remain unchanged. A constant cannot be changed through an indexed path. The function body has its own scope and cannot implicitly capture main-program variables; pass those values as arguments.

### Maps and nested updates

```text
Let itemdata is {"sku": "rice", "variants": [{"size": 1, "stock": 12}]}
Let snapshot is itemdata
Set itemdata.variants[0].stock to 20
Set itemdata["active"] to true
Show itemdata.variants[0].stock, snapshot.variants[0].stock
```

Map keys are TEXT expressions, case-sensitive and unique; duplicate keys are errors.
Map iteration, KEYS and VALUES use sorted key order for deterministic results.
Dot access is shorthand for a lowercase text key: `itemdata.Stock` means
`itemdata["stock"]`. Use brackets for other keys or computed indices.
Indexing is strict: missing keys and out-of-bounds indices fail. GET returns
NOTHING for a missing key or a nonnegative out-of-range index, but rejects
incorrect key/index types. SET supports nested mutable bindings, evaluates
the index expressions once, and creates a missing final map key. An intermediate
missing key is an error. List updates require an existing zero-based index.
Text is not assignable through a path.

## 3. Expressions

Operators, in precedence order from strongest to weakest:

| Level | Symbolic | English |
|---|---|---|
| Call, index, grouping | `F(1)`, `A[0]`, `(A+B)` | `CALL F(1)`, `CALL F WITH 1` |
| Numeric negation | `-X` | `MINUS X` |
| Multiplicative | `*`, `/`, `%` | TIMES, MULTIPLY BY, DIVIDED BY, DIVIDE BY, MODULO |
| Additive | `+`, `-` | PLUS, MINUS |
| Comparisons | `==`, `!=`, `>`, `>=`, `<`, `<=`, `IN` | IS, EQUAL(S) [TO], IS NOT [EQUAL TO], ABOVE, BELOW, GREATER THAN, LESS THAN, AT LEAST, AT MOST (optionally prefixed by IS) |
| Logical negation | `!X` | NOT |
| Conjunction | `&&` | AND |
| Disjunction | `||` | OR |
| Missing-value fallback | `??` | OR DEFAULT |

Binary operators associate left to right within a level except right-associative missing-value fallback. `X IN C` checks list membership, a map key or a text substring. `X OR DEFAULT Y` (or `X ?? Y`) evaluates Y only when X is NOTHING; false, zero and empty values are preserved. Write chained comparisons as explicit conjunctions. Logical operators require BOOLEAN and short-circuit; there is no truthiness conversion. Numeric integer addition/subtraction/multiplication/modulo remain integers with overflow checking. Division yields NUMBER (double). Decimal or mixed arithmetic uses finite IEEE-754 arithmetic. Mixing large integers with decimals may round; exact integer-versus-decimal comparisons avoid converting the integer to a rounded double. Division by zero and invalid type combinations produce diagnostic errors. Addition also concatenates two TEXT values or two LIST values. Equality compares numeric values across numeric types, or structurally compares lists and maps (including numeric equivalence inside them); ordering works only for two numeric or two TEXT values. Indexes are zero-based integers; TEXT indexing counts Unicode scalar values rather than grapheme clusters.

An integer literal supports -2^63 through 2^63-1. Decimal literals have digits on both sides of a decimal point. Scientific notation is not a source literal form yet; NUMBER can convert compatible numeric text.

## 4. Control flow and output

```text
IF COUNT IS AT LEAST 10 THEN
    SHOW "Enough"
ELSE IF COUNT IS ABOVE 5
    SHOW "Some"
OTHERWISE
    SHOW "Few"

REPEAT 3 TIMES
    ADD 1 TO COUNT

WHILE COUNT IS BELOW 20
    ADD 1 TO COUNT

FOR EACH ITEM IN [1, 2, 3]
    IF ITEM IS 2
        CONTINUE
    PRINT ITEM
```

THEN and the final TIMES in REPEAT are optional. REPEAT evaluates its count once and requires a nonnegative INTEGER. WHILE reevaluates its BOOLEAN condition. FOR EACH evaluates its collection once and binds a fresh item in the loop scope: list values, sorted map keys or Unicode text characters. FOR name FROM start TO end [STEP amount] includes the endpoint when reached and supports negative steps; the default step is 1, zero is invalid, and the range must fit the configured list-size limit. BREAK and CONTINUE target the nearest loop. PRINT, SHOW and DISPLAY accept one or more comma-separated expressions, separated by spaces in output, followed by a newline.

### Choice, validation and failure

```text
Choose order.status
    When "new"
        Show "Process order"
    When "paid"
        Show "Ready for dispatch"
    Otherwise
        Fail "Unknown status"

Assert order.quantity above 0, "Quantity must be positive"
For n from 5 to 1 step -2
    Show n
```

CHOOSE evaluates its selector once, then executes the first matching WHEN
using ordinary equality. OTHERWISE is optional and last. Each branch has
its own scope. There is no fallthrough. A simple IF action can appear on the
same line as its condition, with an optional following indented OTHERWISE.
ASSERT requires BOOLEAN; its optional TEXT message after a comma is evaluated
only on failure. FAIL raises an explicit TEXT diagnostic and ends execution.
The v0.8 foundation adds restricted recovery of explicit failure/assertion
through checked result contracts; it is not a general catch for every runtime
error. See [Phase 1 foundation](phase1-foundation.md). Use safe lookups and
explicit result values for recoverable outcomes.

## 5. Functions

```text
FUNCTION TOTAL WITH PRICE AS NUMBER, QUANTITY AS INTEGER RETURNS NUMBER
    RETURN PRICE TIMES QUANTITY

FUNCTION FACTORIAL(N AS INTEGER) RETURNS INTEGER
    IF N IS BELOW 2
        RETURN 1
    RETURN N TIMES FACTORIAL(N - 1)

PRINT CALL TOTAL WITH 10, 5
PRINT FACTORIAL(6)
```

Functions are top-level and may be declared before or after calls. Parameter annotations and RETURNS are optional (default ANY). Duplicate names and parameters are rejected. Annotated functions returning INTEGER, NUMBER, TEXT, BOOLEAN, LIST or MAP must have a syntactically guaranteed return on every branch; use an explicit final RETURN when a loop is involved. Return types are checked statically where provable and otherwise at runtime. Explicit FAIL terminates a control path. RETURN without a value and falling off an ANY/NOTHING function return NOTHING. Top-level RETURN ends a program and supplies a return value to its host.

`F(arg1, arg2)` and `CALL F(arg1, arg2)` are equivalent. `CALL F WITH arg1, arg2` consumes comma-separated expressions until the end of the current expression boundary; use parentheses for unambiguous nested calls or calls inside compound comma-separated expressions. `CALL F` calls a zero-parameter function. A standalone CALL discards its return value. Recursion and mutual recursion are supported within the VM call-depth limit.

## 6. Builtins and host boundary

The executable capability registry is the source of truth. Run
`alpha model catalog` or `alpha model catalog --json`. The first 13 IDs keep
their v0.3 meanings and each new ID is append-only.

| ID | Builtin | Result |
|---:|---|---|
| 1 | LENGTH(value) | Text scalar count, list length or map size |
| 2 | RANGE(start,end) | Integer list, start inclusive/end exclusive |
| 3 | SUM(list) | Checked numeric sum |
| 4 | APPEND(list,item) | Copy with new item appended |
| 5 | ABS(number) | Checked absolute value |
| 6–7 | UPPERCASE(text), LOWERCASE(text) | Unicode-aware text conversion |
| 8 | INPUT() | Next host-provided TEXT; error on exhaustion |
| 9 | TEXT(value) | Display form |
| 10 | NUMBER(value) | Finite number or parsed numeric text |
| 11 | INTEGER(value) | Exact signed integer or parsed integer text |
| 12 | PRODUCT(list) | Checked numeric product; empty product is 1 |
| 13 | SEQUENCE(start,end) | Inclusive ascending integer range |
| 14–15 | KEYS(map), VALUES(map) | Ordered keys/values by sorted key |
| 16 | GET(collection,key) | Safe lookup or NOTHING if missing |
| 17 | CONTAINS(collection,item) | Membership like IN |
| 18 | REMOVE(collection,key) | Copy without map key or existing list index |
| 19 | MERGE(map,map) | Copy of merged maps, right wins |
| 20 | SLICE(collection,start,end) | List/text slice with exclusive end |
| 21 | SPLIT(text,separator) | List of substrings; separator nonempty |
| 22 | JOIN(text-list,separator) | Text joining list of text values |
| 23 | TRIM(text) | Strip outer whitespace |
| 24 | REPLACE(text,search,replacement) | Replace all nonoverlapping matches; search nonempty |
| 25 | REVERSE(list-or-text) | Reverse values or Unicode scalars |
| 26 | SORT(list) | Stable ascending numeric or text sort |
| 27 | TYPEOF(value) | Type name |
| 28 | SPAN(start,end,step) | Inclusive signed nonzero-step integer range |
| 29 | ITEMS(collection) | Iteration list: list values, map keys or text scalars |
| 30–32 | FLOOR(number), CEIL(number), ROUND(number) | Signed integers; round ties away from zero |
| 33 | POWER(base,exponent) | Checked nonnegative integer powers; otherwise finite decimal |
| 34 | QUOTIENT(integer,integer) | Checked integer division toward zero |
| 35 | FIND(collection,item) | First matching zero-based list/text index or NOTHING |

All collection operations preserve the original value. SLICE requires
nonnegative bounds within the collection and start ≤ end. REMOVE of a missing
map key leaves the map unchanged. SORT rejects mixed nonnumeric/text inputs;
numeric comparison remains exact across integer/decimal types. FIND and
text indexing use Unicode scalar indices, not display grapheme clusters.
Collection construction, text expansion and sorting respect runtime limits.

The host supplies INPUT values explicitly and receives output and a returned value. No arbitrary filesystem, process, network, database or browser access is part of Core v0.6. Ten optional host capabilities require explicit caller authorization and an adapter; see [host capabilities](host-capabilities.md). Every source and compiled execution uses the same runtime interface. CLI examples use repeated --input flags; the runtime does not silently prompt or access the internet.

## 7. Execution and diagnostics

The parser resolves context into an AST. The compiler validates scopes, variable names, constant assignment, calls and returns, then emits typed Core IR and verifies its jumps, slots and operand-stack shape. The VM uses explicit frames, checked arithmetic and strict typed bindings. It collects output in memory; errors return diagnostics rather than committing partial output to the CLI. Defaults bound execution work, call depth, stack, value size/depth and output. This is an initial safety model, not a claim of a complete sandbox or security audit.

The [Core IR format](core-ir.md) allows compiled program execution without source. The grammar and format are versioned experimental specifications and can evolve with documented compatibility decisions.
