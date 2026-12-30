# Phase 4 — backend and integrations (Alpha v0.11 developer preview)

Alpha's optional native server feature is an Axum/Tokio HTTP host that executes
the same checked Rust Core VM. It explicitly binds loopback only. It is a
development integration runtime, not a production identity provider, cloud
deployment, TLS termination, or an arbitrary package loader.

## First test

```sh
cargo run --locked --features server -- server check core examples/server/demo.alpha examples/server/demo.json
cargo run --locked --features server -- server serve core examples/server/demo.alpha examples/server/demo.json 127.0.0.1:8080
curl http://127.0.0.1:8080/hello/Alpha
curl -H 'Content-Type: application/json' -d '{"amount":2,"enabled":false}' http://127.0.0.1:8080/echo
```

A trusted JSON configuration grants exact named public Alpha handlers and
routes for GET/POST/PUT/PATCH/DELETE; path segments may be :param. Reject
overlapping routes, undeclared methods, repeated query keys, invalid/oversized
JSON, duplicate JSON keys and out-of-range signed integer values. Each Alpha
handler accepts request MAP and returns MAP with status INTEGER, body JSON
value and optional approved headers (etag, retry-after). Requests include
method/path/params/query/body/identity/request_id/config; raw HTTP auth and
secrets are never passed to Alpha. Optional body_schema and response_schema
use Core record/enum/list/map contracts. Structured failures redact internal
details, default response is JSON/no-store/nosniff. A user-provided handler is
not automatically a remote/public service.

## Security and asynchronous boundaries (B02–B04, B06–B08, B12, X03/X04)

* Bounded concurrent request permits, async body I/O and HTTP/WebSocket
  service, body and handler timeouts. VM cancellation is checked at resource
  charges. A running host operation is bounded by its own timeout; timeout or
  cancellation cannot reverse side effects that have already committed.
* A route may grant a relative host policy file explicitly. Otherwise it has
  no external host access. Server-only bearer identity grants reference env
  aliases, not literal credentials. Roles are checked before execution.
  Optional sessions (config sessions: ttl_seconds 60–3600, max_sessions
  1–1024) allow POST /session exchanging a configured bearer credential for a
  random opaque bearer token and DELETE /session revocation. Tokens are hashed
  in process memory; sessions expire and vanish on restart. No raw token is
  passed to Alpha. External production authentication/TLS and durable session
  services require a separately reviewed adapter.
* Nonsecret scalar config aliases must be named in each route's config list.
  HTTP bearer and DB connection credentials stay inside the host environment.
* GET /health, GET /metrics and optional audit:true emit aggregate or
  structured request metadata, not body/path/query/token contents. This is
  loopback-only; do not expose it directly on the Internet.
* Explicit multipart_fields accepts only configured unique fields and bounded
  bytes. Text fields become TEXT; approved file metadata becomes a MAP with
  filename, content_type, bytes and data_base64. Reject path traversal and
  unsupported MIME. No automatic disk writes, extraction, or file execution.
* GET route websocket:true allows a bounded JSON WebSocket conversation with
  the same handler contract, role/session rechecked per message and loopback
  Origin guard. At most 128 messages and bounded connection lifetime/idle
  timeout. No arbitrary binary messages. HTTP mutation replay is not applied
  to WebSocket messages.

## Database safety (B05, B09)

Caller-held host policies can declare migrations:
```json
{"migrations":[{"alias":"schema-v1","path":"stock.sqlite","statements":["CREATE TABLE stock(sku TEXT PRIMARY KEY,qty INTEGER NOT NULL CHECK(qty>=0))"]}]}
```
The existing SQLite file is explicitly selected. Run
`alpha database migrate POLICY schema-v1` with --features host. Allowed
operator-only statements are CREATE TABLE/INDEX and ALTER TABLE; the runtime
records exact applied statements in a ledger, rejects conflicting reuses,
and rolls back atomically on failure. Foreign-key enforcement and bounded
SQLite execution are enabled. No migration command is granted to Alpha source.

Named transactions use a configured alias, existing DB path and ordered
steps of mode/query or execute and SQL. Optional expected_rows on each write
enforces conditional stock updates. `host_db_transaction("sale", [[3,"rice"],["order1","rice",3]])`
binds one parameter list per step. BEGIN IMMEDIATE + rollback ensures a
failed step leaves the prior stock intact. Use unique order IDs and database
constraints for durable idempotency across requests and process restarts.

Remote PostgreSQL is included in server or separate optional remote-db
feature. The policy declares postgres_pools with alias, url_env, bounded
max_connections 1–8, and postgres statements with alias, pool, mode and SQL.
The same HOST_DB_QUERY/HOST_DB_EXECUTE call works through separate named
grants, prepared parameters and bounded typed results. Read transactions
are read-only; server requires TLS with OS certificate verification unless
numeric loopback plaintext is explicitly granted for fictional tests
(sslmode=disable). Use least-privilege database roles and SQL limiting large
values. No production database or credential was accessed.

## Reliable work (B11, B13, X03)

* A mutation route may set idempotent:true. Require Idempotency-Key, compare
  canonical path/query/body scoped to identity and route, replay small prior
  responses, reject mismatched or in-flight duplicates. At most 256 keys;
  no silent eviction. This process-local replay cache is deliberately not
  durable. Use a unique database order ID/transaction for cross-restart
  protection. A failure after an external side effect cannot be safely
  automatically retried.
* HTTP GET grant may enable retry_get (one bounded retry for transport or
  selected transient statuses). No automatic POST retries or redirects.
  Optional page_parameter and limit_parameter permit HOST_HTTP_PAGE(alias,
  cursor, limit) only on approved GET URLs, escaped query values and bounded
  1–1000 limit. No arbitrary runtime URL.
* Configured sdk entries map exact versioned alias to existing approved GET
  or POST grant; HOST_EXTENSION_CALL delegates without arbitrary loading.
  Existing trusted Rust ExtensionHost continues typed registrations.
* Named durable SQLite queues: queues grants alias/path/max_jobs (1–1000),
  max_attempts (1–10), lease_seconds (1–300), retry_delay_seconds (0–3600).
  Explicit `alpha database queue-init POLICY ALIAS` initializes inside an
  existing approved file. HOST_JOB_ENQUEUE(alias,id,payload) uses durable
  idempotency; HOST_JOB_CLAIM(alias) atomically leases a due job; COMPLETE,
  RETRY (receipt) and CANCEL (job ID) are bounded. A lease is recovered after
  expiry; retry attempts are capped; terminal records retain job keys.
  Cancellation cannot undo a worker's prior external side effect; workers
  should use idempotent DB transactions. No automatic external execution or
  arbitrary shell commands.

## Explicit full-stack boundary (B07)

`alpha app build core SOURCE WASM OUTPUT --api POLICY` grants exact same-origin
method/path aliases from a separate JSON manifest. Without this option, no
browser network permission is enabled. A typed request view node
(key,action,endpoint,payload) runs once while present. It sends a bounded
JSON response as an Alpha event value {status,body,error}; strict parsing
preserves exact signed integers and rejects duplicate keys. Unknown aliases,
remote origins, redirects, raw URLs, and credentials are not allowed in this
transport. Browser requests have size/time limits and no automatic retry.
User-owned servers must validate every request regardless of client code.
Build examples/server/client.alpha with examples/server/client.api.json,
then set trusted server config client_html to that generated relative HTML.
The server serves it at / under the same loopback origin. A browser cannot
read the server env, file host policy, database secret or bearer grants.

## Test scope

Phase 4 acceptance uses fictional HTTP services, SQLite migration and
concurrent stock transactions, expiring/revocable session grant, multipart
traversal rejection, durable leased jobs, GET pagination/SDK retry, strict
JSON and actual WebSocket, and a Chromium test of the genuine same-origin
Alpha frontend and backend with ungranted endpoint denied. Hosted CI uses a
fresh PostgreSQL service container with fictional credentials for prepared
queries/writes. No production database, account, public hosting or token
benchmark is implied.

AI discovery: SERVER, HOST.DB.TRANSACTION, HOST.JOB, HOST.HTTP.PAGE,
APP.STATE.API, RECIPE.HTTP_SERVER and RECIPE.HTTP_CLIENT.

## Real-world inventory demonstration (separate developer preview)

See [Stockroom](../examples/inventory-app/README.md) for a complete fictional
full-stack trial. A trusted app API policy can opt in per endpoint with
`"session":"login"` (exact POST /session), `"session":"authenticated"`
(exact non-session path), or `"session":"logout"` (exact DELETE /session).
The login request takes a TEXT credential, the adapter exchanges it using the
existing Authorization header and retains the opaque returned token in its
local memory, not in an Alpha response or persistent storage. Only the
declared authenticated aliases receive that token. Logout clears it even if
revocation fails. The login control uses masked `input_type:"password"`.
Never persist access keys; session-enabled bundles reject --storage.
This is a local developer-preview transport, not production identity or TLS.


## Hardening follow-up

See [Stockroom hardening](stockroom-hardening.md) for operator-managed Argon2id password sessions, direct XLSX/PDF/CSV downloads, remote PostgreSQL transactions and session storage, and the isolated container and provider recipes. The legacy loopback bearer examples above are still supported.

### Session isolation in the public-beta candidate

The browser adapter assigns each session transition a new in-memory generation.
Starting a login or logout invalidates the previous browser session and cancels
its outstanding protected requests; an old response, failure or download must
not mutate the new identity. A request key whose endpoint or body changes
supersedes the in-flight request, while an unchanged key is not automatically
retried. Clear old pending controls before switching accounts and use a new
action/key for intentional retries. Cancellation cannot undo an operation the
server already accepted; protected writes still require server authorization,
transactions and idempotency. Session-enabled apps remain local-storage denied.
