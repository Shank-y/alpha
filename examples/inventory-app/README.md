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
local manager and observer access keys. The manager can add or edit products, receive
and dispatch units and generate a spreadsheet; the observer can only read.
Sign out before switching accounts. Session tokens live in runtime memory,
not browser storage, and expire after an hour or a server restart.

Data is stored in target/inventory-demo/inventory.sqlite. Six fictional
products are seeded without replacing existing records. Excel export creates
target/inventory-demo/stock-report.xlsx; it never overwrites a prior export.
Move that file elsewhere before generating another snapshot. No browser
download route or publicly exposed server is implemented.

## Real-world gap found

v0.15's browser requests supported anonymous APIs, while the server already
supported bearer sessions. This branch adds opt-in exact-route session modes
in the **generic** Alpha browser adapter (not hand-written app logic).
Login uses the declared POST /session endpoint to exchange a credential,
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
