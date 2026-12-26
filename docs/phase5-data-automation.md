# Phase 5 — data, mathematics and automation (Alpha v0.12)

This developer-preview milestone delivers bounded first versions of the nine
audited capabilities C08/C09/B10/X01/X10–X12/X16/X17. The pure operations use
the same Core semantics in native, model, portable and WebAssembly targets.
Optional filesystem/office operations are caller-authorized host capabilities.

## Pure computations

* DATE_OP(operation,value,argument): add_days, days_between, weekday (ISO
  Monday=1), unix_seconds (explicit RFC3339 timezone), rfc3339 (UTC).
  No ambient wall-clock reads. Calendar operations are checked.
* DECIMAL_OP(operation,a,b,scale): fixed-point decimal text; add/sub/mul/div
  with scale 0–18 and midpoint-nearest-even rounding; compare returns -1/0/1.
  Parse ordinary decimal strings, reject overflow/division by zero. This is
  finite 96-bit decimal precision, not arbitrary precision. Scientific
  approximate calculations below use f64 instead.
* BYTES_ENCODE(value, encoding) produces a checked MAP containing a bytes
  LIST of 0–255 integers; utf8/hex/base64/list. BYTES_DECODE converts back.
  BINARY_PACK(format,value), BINARY_READ(buffer,offset,format): i16/u16,
  i32/u32,i64/u64 with le/be explicit byte order, signed Alpha INTEGER
  output and bounds. Unsigned values above signed i64 are rejected.
  BITWISE(op,a,b) supports and/or/xor/not/shl/shr/ushr with checked shift
  count 0–63 and 64-bit two's-complement semantics. This is an explicit
  checked byte-buffer contract rather than a new raw-pointer type.
* GRAPHEMES splits extended Unicode grapheme clusters. REGEX_FIND and
  REGEX_REPLACE use bounded Unicode regex engine with byte offsets, captures
  and explicit replacement expansion, not arbitrary executable expressions.
  Pattern <=256 bytes, input <=64 KiB, bounded output and match counts.
* Import std/flow for typed declared callbacks: FLOW_MAP, FLOW_FILTER,
  FLOW_REDUCE, FLOW_SLICE. These use existing function_ref/invoke contracts
  and deterministic iteration.
* TENSOR_CREATE(shape, data): rank 1–6, checked shape product and <=32768
  finite numeric items. TENSOR_OP(op,left,right): elementwise add/sub/mul/div,
  vector dot, matrix transpose/matmul, and pivoted square linear solve
  (<=64). Operations are resource charged. Numerical kernels reject
  non-finite results, singular systems and integer inputs not exactly
  representable in f64; use decimal text for money.
* STATS(op,data,argument): mean, median, sample variance/stdev, interpolated
  quantile, rolling_mean (window), linear_regression (matching x and y lists),
  deterministic sample (seed/count map). Seeded sampling is reproducible,
  not cryptographic.
* TABLE_OP(op, rows, contract): select columns, filter_eq by key/value, group_sum
  (text group + numeric field), inner join (right rows/right_key/left_key)
  retaining distinct left/right records. Bounded lists and resource budgets.
  BAR_CHART(labels, values, title) returns escaped standalone SVG text for
  positive/zero finite numeric values. It does not execute HTML or script.

Examples:

```sh
cargo run --locked -- run examples/data/science.alpha
```

## Permissioned files and spreadsheets

Caller policy file grants have mode "read", "create", or new "replace".
Replace is separate from read/create. HOST_REPLACE_TEXT(alias,expected,new)
compares exact previous UTF-8 content, writes a temporary sibling, syncs it
and atomically renames after rechecking the previous contents. It rejects
conflicts and does not provide general deletion. The process serializes
its own swaps; external writers must coordinate to avoid races.

HOST_CSV_PAGE(alias,zero_based_offset,count) processes a page of row maps,
returning {rows,next}; next is NOTHING at completion. HOST_REGEX_PAGE(alias,
pattern,line_offset,count) scans a page of bounded UTF-8 lines, returning
matching rows and the next scanned offset. Explicit read grant only, input
files <=64 MiB, no more than 1000 rows/lines per page, bounded results.
These are memory-bounded sequential pages (later offsets rescan earlier data),
not a distributed dataframe engine.

HOST_XLSX_READ(alias,sheet,{row,col,rows,columns}) reads a zero-based
rectangular range, with scalar cells and literal formula text; no macro or
formula evaluation, external link fetching, or data execution. Preflight ZIP
entry count, compressed/expanded sizes and worksheet coordinates, reject
unsafe XML DTD, macro/external link members and oversized sparse coordinates.
Current safe bounds: rows <=4096, columns <=128, requested cells <=4096;
workbooks up to 16 MiB compressed, 32 MiB expanded.

HOST_XLSX_WRITE(alias,sheet,list_of_rows) creates a new workbook only, never
overwrites existing files. Strings, including leading "=" strings, are
written as literal text rather than formulas. Large exact integers beyond
15 decimal digits are written as strings to avoid spreadsheet precision loss.
Writing supports ordinary scalars, <=32768 cells and bounded text/output.
Office COM and spreadsheet formula calculation engines are outside this
developer-preview scope.

### Complete fictional report

```sh
mkdir -p target/alpha-report
cp examples/data/sample.csv examples/data/policy.json target/alpha-report/
cargo run --locked --features host -- run examples/data/report.alpha --host-policy target/alpha-report/policy.json
```

This pages through a fictional inventory CSV, computes totals and creates
separate Excel and SVG reports. It prints Total: 16. Re-run in a new directory
or explicitly remove the prior test outputs because create-only is intentional.
No private spreadsheets or production data are used.

## Discoverability and acceptance

The Alpha AI catalog contains append-only exact IDs for each operation, std/flow
and the runnable science/stream report recipes. Rust native tests verify
date/decimal edge cases, endian, full Unicode grapheme behavior, regex
rejection, tensor shapes, singular/ill-conditioned solves, reproducible
sampling, numerical regression, table joins, escaping, callback flow, file
replacement conflicts, paged rows, real Excel roundtrips, literal formulas
and malicious worksheet bounds. CI runs the complete prior server/browser
regression and real Wasm data calculation plus fictional report artifacts.
No comparison to Python, R or MATLAB performance has yet been measured.
