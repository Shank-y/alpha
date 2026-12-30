# Alpha P9 — controlled host capabilities (v0.6)

Alpha Core is still offline and dependency-free when built without features.
It recognizes ten append-only host operation IDs (36–45), checks their arity and
argument/result types, and denies execution by default. The Rust embedding
interface `core::host::Host` and `core::execute_with_host` let a host implement
the operations without changing the compiler. The optional `host` feature
provides a practical file/JSON/CSV, HTTP and SQLite implementation. No AI model
or external service is needed to compile Alpha.

## Try the fictional file workflow

From the repository root:

```sh
cargo run --locked --features host -- run examples/host/inventory.alpha --host-policy examples/host/policy.json
```

It reads the bundled fictional stock CSV and creates a JSON report in the
example directory. Total packets are 25. If you run the same example again,
it fails safely rather than overwriting `report.json`. Remove or move the
*example* result yourself before a deliberate rerun. Without `--host-policy`,
execution fails with a host-capability denial even with the feature enabled.

The same caller-selected policy is accepted by `run`, `model run` and `execute`.
`build`, `check`, `model import` and `model build` validate but do not perform
host operations. An `.alc` or `.alm` file never contains the policy, credentials,
or a permission grant. It only references operations and program-supplied aliases.

## Policy format

Save a JSON policy in a directory controlled by the person launching Alpha.
It is trusted configuration, not input to be supplied by an untrusted Alpha
program. Paths are relative to the policy directory. Aliases are unique and
consist of ASCII letters, digits, hyphens or underscores.

```json
{
  "formats": true,
  "files": [
    {"alias": "stock", "path": "stock.csv", "mode": "read"},
    {"alias": "report", "path": "report.json", "mode": "create"}
  ],
  "http": [
    {"alias": "stock_api", "url": "https://api.example.com/stock", "method": "GET"},
    {"alias": "submit", "url": "https://api.example.com/orders", "method": "POST", "bearer_env": "ALPHA_TEST_TOKEN"}
  ],
  "database": [
    {"alias": "stock_query", "path": "stock.db", "mode": "query", "sql": "SELECT sku, qty FROM stock WHERE sku=?1"},
    {"alias": "stock_update", "path": "stock.db", "mode": "execute", "sql": "UPDATE stock SET qty=?1 WHERE sku=?2"}
  ]
}
```

The example API domains are placeholders, not working credentials. Database
files and schema must already exist. Parts omitted from the policy are denied.
There is no wildcard or unrestricted filesystem/directory, shell or code access.
Keep secrets out of the policy and Alpha program; `bearer_env` names an explicit
host environment variable for an HTTPS endpoint, not its value. The optional
`allow_loopback_http: true` is intended for a numeric local test endpoint only,
with no token; plaintext external endpoints are rejected. HTTP redirects and
implicit environment proxy settings are disabled. Exact GET/POST method grants
are distinct. A returned HTTP status is not proof of a completed transaction;
callers must check it. No retry or transactional guarantees across side effects.

## Ten operations

| ID | Operation | Input → output | Grant |
|---:|---|---|---|
| 36 | `HOST_READ_TEXT` | alias text → UTF-8 text | file read |
| 37 | `HOST_WRITE_TEXT` | alias text, content text → bytes written | create a new file only |
| 38 | `HOST_PARSE_CSV` | CSV text → list of maps (text cells) | formats |
| 39 | `HOST_PARSE_JSON` | JSON text → Alpha value | formats |
| 40 | `HOST_TO_JSON` | Alpha value → JSON text | formats |
| 41 | `HOST_HTTP_GET` | alias text → map of `status`, `body` | exact GET endpoint |
| 42 | `HOST_HTTP_POST` | alias text, JSON text → map of `status`, `body` | exact POST endpoint |
| 43 | `HOST_DB_QUERY` | alias text, list of bound params → list of maps | named SELECT only, read-only connection |
| 44 | `HOST_DB_EXECUTE` | alias text, list of bound params → rows affected | named INSERT/UPDATE/DELETE/REPLACE only |
| 45 | `HOST_TO_CSV` | rows list, column-name list → CSV text | formats |

```text
Let response is host_http_get("stock_api")
Assert response.status is 200, "Stock service unavailable"
Let rows is host_parse_json(response.body)
Show length(rows)
Let results is host_db_query("stock_query", ["rice"])
Show results[0].qty
```

All ten operations use `$ ID` in the compact model, and preserve their signatures
with existing IR opcodes. Find one using `alpha model catalog --inspect 43 --json`
or retrieve all using `--module host`. The original `operations` array remains
35 pure Core operations; P9 adds `host_operations` with types and required grants.
The 16 source-backed P8 library operations are unchanged. Older runtimes can
still execute artifacts that do not use the new host operation tags; they
reject unknown tags in P9 host bytecode.

JSON preserves booleans, null/Nothing, signed i64 integers, finite decimal
numbers, text, lists and maps. Duplicate object keys and out-of-range integers
fail. CSV text is literal, not automatically converted to numbers; quoted
commas/newlines are parsed correctly. The serializer uses explicit columns and
scalar fields. Do not open untrusted CSV text as spreadsheet formulas without
applying an appropriate spreadsheet-specific safety policy.

## Security and bounds

- Deny all runtime host calls by default; optional adapter requires explicit
  caller policy and each alias/method/mode. No network or files are opened by
  compilation or validation. No production credentials or data were used.
- Paths must be relative and remain under the canonical policy directory. Parent
  traversal, symlinks and non-regular files are rejected; creation uses
  `create_new` and refuses existing files. Use a trusted local directory with no
  concurrent hostile filesystem modifications; this is not an OS sandbox for
  adversarial co-tenants. Explicitly isolate real deployments at the OS level.
- SQLite statement text is fixed by the policy (one statement without semicolons),
  not passed by Alpha. Parameters are bound, not concatenated. Read-only and
  write grants use separate modes and existing databases; no ATTACH, DDL, raw SQL
  from programs or binary/blob result conversion. Time and result bounds apply.
- Host operations have a 32-call default budget (`--max-host-calls` can lower it),
  1 MiB body/text limit, 1,000 row and 128 column limit, bounded HTTP timeouts,
  database busy and progress limits; Core validates returned values as well.
- Writes/POSTs require explicit grants and can have external consequences even
  if a later instruction fails. No cross-operation rollback or confirmation UI
  is provided. Restrict the policy to the minimum required permissions.

This is the initial host bridge; arbitrary SDK/package loading, native GUI,
XLSX parsing, Postgres/MySQL connectors, OAuth flows, hosted servers and external
production integrations are not claimed. The Rust host trait is the extension
point. New backends should enforce their own permission and resource model.


## Public-beta trust boundary

Native policy files, granted directories and trusted executables are operator
controlled. Relative paths and symlinks are rechecked at use time, but these
checks are not a race-proof filesystem sandbox if another local user can
modify approved directories concurrently. Public browser programs must not
receive native host permissions. Granted HTTP origins must be trusted; direct
and JSON-decoded credential echoes are denied, but arbitrary transformed
secrets cannot reliably be detected. See [security policy](../SECURITY.md).
