# Stockroom — a full-stack Alpha language trial

A fictional warehouse, **not Carbwell**. UI, business logic, validation,
handler functions, seed data and workbook generation are authored in Alpha.
The existing compiler's Rust/Wasm runtime, generic DOM adapter, SQLite and
native XLSX host implement platform facilities. JSON declares narrowly scoped
host grants and routes; Python only prepares the local workspace and starts
the runtime. No real accounts, business records, remote services or paid APIs.

## Run it

Install Rust with the wasm32 target and Python 3. From this branch's root:

```sh
rustup target add wasm32-unknown-unknown
python3 examples/inventory-app/launch.py
```

Visit http://127.0.0.1:8765. The launch command prints randomly generated
local manager and observer passwords, unless hashes were supplied as environment variables. The manager can add or edit products, receive
and dispatch units and generate a spreadsheet; the observer can only read.
Sign out before switching accounts. Browser tokens live in runtime memory, not browser storage. The server stores only hashes, with an hour expiry and sign-out revocation. Randomly generated local credentials change on restart; configured hashes preserve sessions.

Data is stored in target/inventory-demo/inventory.sqlite. Six fictional
products are seeded without replacing existing records. Excel, PDF and CSV are direct browser downloads. No publicly exposed server is implemented in the local launcher.

## Real-world gap found

v0.15's browser requests supported anonymous APIs, while the server already
supported bearer sessions. This branch adds opt-in exact-route session modes
in the **generic** Alpha browser adapter (not hand-written app logic).
Login uses the declared POST /session/password endpoint to verify the configured username and Argon2id hash,
keeps the returned opaque token in adapter memory and strips it from the
Alpha event; declared authenticated requests receive that token. Logout
revokes it and clears runtime memory. Session-enabled bundles reject
persistent browser state. The login input is ephemeral Alpha state and
masked, not a general password manager. This is a localhost demo, not
production security or a complete account-management service.

The mobile dashboard uses three summary tiles, responsive product cards, search and activity history. Stock updates use one checked SQLite transaction for quantity plus unique
movement ledger entry; duplicate references or insufficient stock roll back.
There is a 100-product prototype limit. Fresh browser sessions read the
persisted database, and users should refresh before retrying after a failure.

## Hardening branch: hosted-backend preparation

The revised local demo uses operator-managed Argon2id password hashes, expiring
revocable opaque sessions with SQLite token-hash storage, and actual direct
browser XLSX, PDF (bounded printable ASCII report) and CSV downloads. Reports
are generated from Alpha's rows/text by the generic server encoder, so
repeated exports do not need to write a server-side file. PDF is not an
arbitrary layout renderer. CSV text cells are escaped against spreadsheet
formula injection. No passwords or session tokens are returned to Alpha server
handlers. Browser tokens remain in runtime memory, not local storage.

For an isolated managed PostgreSQL database (including Supabase's PostgreSQL),
review and run schema-postgres.sql as the schema owner only. Give a separate
runtime database role only the needed table privileges. Configure
ALPHA_STOCKROOM_DATABASE_URL (TLS required) and the two password hash
environment variables. Use the server-postgres and host-postgres policies;
the same Alpha frontend and business logic work with the remote database.
Session rows are stored as token hashes and survive server restarts with the
same credential hashes. Changing an identity's verifier invalidates old
sessions. Use a single shared database and synchronized system clocks.
The server rate limiter is per-process; a production ingress needs robust
distributed rate limiting, TLS, identity-provider onboarding/MFA/reset and
independent security review.

Example container preparation (not a live deployment, reviewed TLS ingress
required, never point at Carbwell or another existing database):

    docker build -f examples/inventory-app/cloud/Dockerfile -t alpha-stockroom .
    docker run --rm --env ALPHA_STOCKROOM_DATABASE_URL --env ALPHA_INVENTORY_MANAGER_HASH --env ALPHA_INVENTORY_VIEWER_HASH -p 127.0.0.1:8080:8080 alpha-stockroom

Supply secrets without printing them, using your own secret manager.
The container uses a generic Caddy reverse proxy on PORT, with Alpha still
bound exclusively to loopback. The proxy expects a platform TLS terminator
in a cloud deployment. A free serverless host that cannot run this container
needs an appropriate serverless adapter; we have not deployed it there.
