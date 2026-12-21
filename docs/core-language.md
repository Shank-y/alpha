# Alpha Core language specification — v0.2

Alpha is a structured, declarative and procedural English-style language. The general-purpose core is separate from the experimental web grammar. It describes programs, not one preconfigured output.

## 1. Lexical rules and declaration context

- Command words are ASCII case-insensitive and resolved through the original five-bit binary word identity dictionary. Identifiers begin with an ASCII letter or underscore and continue with letters, digits or underscores. Identifiers are uppercased internally. Core reserved words cannot be ordinary identifiers; web-domain words such as NAME or COLOR remain usable in core identifier positions. TEXT is contextual: a type, a conversion function or a web component.
- Quoted text preserves case, whitespace and Unicode. Double quote, backslash, newline, carriage return and tab escapes are supported. Comments start with `#` outside quoted strings.
- A program is one instruction per line with optional `PROGRAM "name"` or `PROGRAM NAME "name"` at the beginning. A supplied name is quoted text or an identifier.
- Indent nested blocks with spaces. Sibling instructions use the same indentation. Top-level instructions and function declarations begin at column zero. Empty blocks are not accepted. There is no mandatory semicolon or END marker.
- Unknown actions and ambiguous or incomplete instructions return line-numbered errors. An ordinary English word in the spelling corpus does not acquire computational behavior automatically.

## 2. Values and declarations

| Type | Example | Semantics |
|---|---|---|
| INTEGER | 42, -7 | Checked signed 64-bit integer |
| NUMBER | 42, 3.5 | Integer or finite IEEE-754 double |
| TEXT | "Welcome नमस्ते" | Unicode string |
| BOOLEAN | TRUE, FALSE | Strict logical value |
| LIST | [1, "two", TRUE] | Immutable, heterogeneous sequence |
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

LET and VARIABLE are equivalent mutable declarations; CONSTANT disallows reassignment. Type-first declarations are mutable. `LET X = value` uses ANY, not inference to an immutable type. Assignment to a declared type or passing into a typed parameter is checked at execution. Unknown names, duplicate declarations, invalid constant assignment, and statically identifiable call arity errors are rejected during compilation.

Declarations are visible from their declaration onward within their lexical scope. A nested block may shadow an outer name; assigning that name then assigns the nearest binding. Loop body declarations are initialized anew on each iteration. Values are immutable; setting a variable replaces its binding. The function body has its own scope and cannot implicitly capture main-program variables; pass those values as arguments.

## 3. Expressions

Operators, in precedence order from strongest to weakest:

| Level | Symbolic | English |
|---|---|---|
| Call, index, grouping | `F(1)`, `A[0]`, `(A+B)` | `CALL F(1)`, `CALL F WITH 1` |
| Numeric negation | `-X` | `MINUS X` |
| Multiplicative | `*`, `/`, `%` | TIMES, MULTIPLY BY, DIVIDED BY, DIVIDE BY, MODULO |
| Additive | `+`, `-` | PLUS, MINUS |
| Comparisons | `==`, `!=`, `>`, `>=`, `<`, `<=` | IS, EQUAL(S) [TO], IS NOT [EQUAL TO], ABOVE, BELOW, GREATER THAN, LESS THAN, AT LEAST, AT MOST (optionally prefixed by IS) |
| Logical negation | `!X` | NOT |
| Conjunction | `&&` | AND |
| Disjunction | `||` | OR |

Binary operators associate left to right within a level. Write chained comparisons as explicit conjunctions. Logical operators require BOOLEAN and short-circuit; there is no truthiness conversion. Numeric integer addition/subtraction/multiplication/modulo remain integers with overflow checking. Division yields NUMBER (double). Decimal or mixed arithmetic uses finite IEEE-754 arithmetic. Mixing large integers with decimals may round; exact integer-versus-decimal comparisons avoid converting the integer to a rounded double. Division by zero and invalid type combinations produce diagnostic errors. Addition also concatenates two TEXT values or two LIST values. Equality compares numeric values across numeric types, or structurally compares lists; ordering works only for two numeric or two TEXT values. Indexes are zero-based integers; TEXT indexing counts Unicode scalar values rather than grapheme clusters.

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

THEN and the final TIMES in REPEAT are optional. REPEAT evaluates its count once and requires a nonnegative INTEGER. WHILE reevaluates its BOOLEAN condition. FOR EACH evaluates its LIST once and binds a fresh item in the loop scope. BREAK and CONTINUE target the nearest loop. PRINT, SHOW and DISPLAY accept one or more comma-separated expressions, separated by spaces in output, followed by a newline.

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

Functions are top-level and may be declared before or after calls. Parameter annotations and RETURNS are optional (default ANY). Duplicate names and parameters are rejected. Annotated functions returning INTEGER, NUMBER, TEXT, BOOLEAN or LIST must have a syntactically guaranteed return on every branch; use an explicit final RETURN when a loop is involved. Return types are checked at runtime. RETURN without a value and falling off an ANY/NOTHING function return NOTHING. Top-level RETURN ends a program and supplies a return value to its host.

`F(arg1, arg2)` and `CALL F(arg1, arg2)` are equivalent. `CALL F WITH arg1, arg2` consumes comma-separated expressions until the end of the current expression boundary; use parentheses for unambiguous nested calls or calls inside compound comma-separated expressions. `CALL F` calls a zero-parameter function. A standalone CALL discards its return value. Recursion and mutual recursion are supported within the VM call-depth limit.

## 6. Builtins and host boundary

| Builtin | Result |
|---|---|
| INPUT() | Next host-provided TEXT input; error on exhaustion |
| LENGTH(value) | Number of list elements or Unicode scalar values |
| RANGE(start,end) | Integers from start inclusive to end exclusive; empty when end ≤ start |
| SUM(list) | Checked numeric sum |
| APPEND(list,item) | New list with item appended; original unchanged |
| ABS(number) | Checked absolute value |
| UPPERCASE(text), LOWERCASE(text) | Unicode-aware text conversion |
| TEXT(value) | Display form of a value |
| NUMBER(value) | Numeric value or parsed numeric text, finite |
| INTEGER(value) | Exact signed 64-bit integer or parsed integer text |

The host supplies INPUT values explicitly and receives output and a returned value. No arbitrary filesystem, process, network, database or browser access is part of Core v0.2. Every source and compiled execution uses the same runtime interface. CLI examples use repeated --input flags; the runtime does not silently prompt or access the internet.

## 7. Execution and diagnostics

The parser resolves context into an AST. The compiler validates scopes, variable names, constant assignment, calls and returns, then emits typed Core IR and verifies its jumps, slots and operand-stack shape. The VM uses explicit frames, checked arithmetic and strict typed bindings. It collects output in memory; errors return diagnostics rather than committing partial output to the CLI. Defaults bound execution work, call depth, stack, value size/depth and output. This is an initial safety model, not a claim of a complete sandbox or security audit.

The [Core IR format](core-ir.md) allows compiled program execution without source. The grammar and format are versioned experimental specifications and can evolve with documented compatibility decisions.
