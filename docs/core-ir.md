# Alpha Core IR v1 (.alc)

A platform-neutral, verified stack instruction format. The original English five-bit encoding identifies source keywords; the IR instead records executable operations and typed values. No native addresses, executable host code or textual source is stored.

## File layout

All fixed-width integers are little endian. Lengths and indices are unsigned u32 except the u16 IR version and u8 tags. A string is u32 byte length followed by UTF-8 bytes.

```text
8-byte signature "ALPHAC01"
u16 version = 1
string program name
function main
u32 function count
function[function count]
```

A function encodes:

- String name, u32 parameter count, u8 return type, u32 local slot count.
- Each slot: string name, u8 type, u8 constant flag (0/1). The first parameter-count slots are parameters.
- u32 instruction count.
- Each instruction: u32 nonzero source line, u8 opcode and opcode-specific operands.

Type tags: 0 ANY, 1 INTEGER, 2 NUMBER, 3 TEXT, 4 BOOLEAN, 5 LIST, 6 NOTHING, 7 MAP.

Constant value tags: 0 NOTHING, 1 signed i64, 2 finite IEEE-754 f64, 3 string, 4 boolean u8 (0/1). List and map values are built by MakeList / MakeMap, not embedded as constant payloads.

| Opcode | Decimal tag | Additional operands |
|---|---:|---|
| Push | 0 | tagged value |
| Load | 1 | u32 slot |
| Declare | 2 | u32 slot |
| Store | 3 | u32 slot |
| Pop | 4 | none |
| Unary | 5 | u8 (0 negate, 1 not) |
| Binary | 6 | u8 binary tag |
| Index | 7 | none |
| MakeList | 8 | u32 operand count |
| CheckRepeat | 9 | none |
| AssertBoolean | 10 | none |
| Jump | 11 | u32 instruction index |
| JumpIfFalse | 12 | u32 instruction index |
| JumpIfTrue | 13 | u32 instruction index |
| Call | 14 | u8 call kind, target, u32 arity |
| Print | 15 | u32 count |
| Return | 16 | none |
| MakeMap | 17 | u32 pair count (consumes two operands per pair) |
| SetPath | 18 | u32 nonempty path length (root, keys, new value → new root) |
| Dup | 19 | none (duplicate top operand) |
| Fail | 20 | none (consume diagnostic text and terminate) |

Binary tags in order 0–10 are add, subtract, multiply, divide, modulo, equal, not equal, greater, greater-or-equal, less, less-or-equal. Tag 13 is membership (IN). AND, OR and missing-value fallback are never serialized as binary operations; the compiler lowers them to short-circuit branches.

Call kind 0 targets a u32 user-function index; kind 1 targets a u8 builtin. Builtin tags equal the stable catalog ID minus one (0–44 as of v0.6 (0–34 native, 35–44 host)). The authoritative list is in `src/core/ir.rs` and exposed via `alpha model catalog --json`. Tags 0–12 are unchanged from v0.3. The new reader accepts previous v1 files; old readers reject unknown tags/opcodes.

## Verification

The decoder rejects unsupported versions, bad tags, oversized files/counts, invalid UTF-8, truncated fields, trailing bytes, non-finite constants, invalid slot/function/jump indexes, invalid arities, repeated declaration opcodes, stores to constant slots, and inconsistent operand-stack height at reachable branches. A function return must consume exactly one frame-local operand. Parameters are preinitialized; other locals are initialized by Declare. The VM independently enforces runtime initialization and declared types.

Format limits: 32 MiB file, 1 MiB per string, 1,000,000 total instructions, 1024 user functions, 64 parameters, 4096 slots per function, 256 operands per Print/MakeList, 256 pairs per MakeMap, 1–64 keys per SetPath, and 16,384 verified operands per frame. Runtime limits are separate and configurable. Host operations 36–45 use existing Call tags and require an explicitly supplied host. Default execution denies these calls; the portable file contains no permission grants.

```sh
alpha build examples/algorithms.alpha algorithms.alc
alpha verify algorithms.alc
alpha ir algorithms.alc
alpha execute algorithms.alc
```

Version 0.5 resolves bundled library imports into ordinary user functions before encoding. The serialized IR v1 needs no new opcode or runtime library lookup. This version serializes only Alpha Core, not the older web IR. A native compiler or additional platform backend can consume this semantic representation in the future without requiring source syntax to be tied to a particular machine. Cross-platform compatibility beyond Rust's target support has not been independently tested in this release.
