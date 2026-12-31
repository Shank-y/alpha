# Interactive browser applications (Phase 2, Alpha v0.9)

Alpha can now build a single-page interactive app from Core source, a compact
semantic model or a checked portable bytecode file. All application logic runs
in the same Rust VM compiled to WebAssembly. The fixed browser adapter renders
the validated view and forwards UI events. No application-specific JavaScript
is authored, no server or application network access is required.

## Quick start

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown --lib --features browser
cargo run --locked --features browser -- app check core examples/apps/tictactoe.alpha
cargo run --locked --features browser -- app build core examples/apps/tictactoe.alpha target/wasm32-unknown-unknown/release/alpha_lang.wasm game.html
```

Open game.html in a browser. The board, rules, opponent, status, and reset are
written in Alpha. The game no longer pre-generates 215 static pages.

Run the notebook example with the same build command, replacing the source
with examples/apps/notebook.alpha, output with notebook.html, and adding
`--storage`. Use a local web server for reliable browser storage, since file
URL storage behavior differs by browser. All files are local; no remote
hosting is required.

The calculator example (examples/apps/calculator.alpha) demonstrates numeric fields, explicit integer validation and read-only derived output.

The FORMAT argument is core, model or portable. Build the model with
`alpha model import`, portable with `alpha build`. All three forms share
identical Core semantics. The old static website compiler remains supported.

## Contracts

* APP_INIT returns MAP: create the initial state.
* APP_UPDATE(state as MAP, event as MAP) returns MAP: complete next state.
  An event has action (TEXT), kind (TEXT), key (TEXT), value (ANY checked
  by control), and params (route parameter map, empty for other events). Unknown and disabled controls fail. Payload on a button or
  form comes from the Alpha node; browser inputs cannot override it.
* APP_VIEW(state as MAP) returns MAP: typed node tree. The runtime validates
  state, view and routes before committing. Failed updates leave previous
  state/view intact. Core host access is denied.
* Optional APP_ROUTES returns LIST of unique route IDs. State has route
  TEXT and handles action "route". Link nodes navigate only to declared
  routes, including browser back/forward. Optional state.route_params is a bounded map of text values; handle the event params explicitly, and use URL hashes such as #notes?tab=work. Link nodes may include params; invalid parameters are rejected.
* Optional APP_VALIDATE(state as MAP) returns BOOLEAN. Required for
  explicitly enabled --storage. Corrupt or incompatible state is rejected.
  Storage uses a program-specific namespace; it is not encrypted or an
  authentication boundary. Never save secrets. No storage without opting in.

## Node vocabulary

| kind | additional fields |
|---|---|
| column, row, section | children LIST of nodes; optional label and stable key |
| heading, text | text TEXT |
| status | text TEXT; optional status (ready/loading/error/empty) |
| button | key, label, action; optional payload, disabled and Boolean expanded |
| form | key, label, action, children; optional payload and disabled |
| submit | key, label, optional disabled; inside form only |
| input | key, label, action; value TEXT, optional input_type (text/number/email/search), required, readonly, error, disabled |
| checkbox | key, label, action; value BOOLEAN, optional disabled |
| select | key, label, action, value TEXT, options LIST of maps with label and value TEXT, optional disabled |
| link | key, label, route, optional params MAP of TEXT and disabled |

Control keys are unique ASCII IDs. Use ordinary Alpha functions to make
reusable components, conditionals to select views, and loops to display
lists. No raw HTML, unsafe URLs, arbitrary event JavaScript, network actions,
or nested forms. Text is rendered as text, not markup. Numeric values stay
in the VM; serialized snapshots are transferred as opaque strings to retain
exact signed 64-bit values.

## AI discovery

Use `alpha ai browse APP`, `alpha ai inspect APP.STATE.CONTRACT`,
`alpha ai inspect APP.VIEW.FORM` and `alpha ai inspect RECIPE.INTERACTIVE_GAME`.
Then validate with `alpha app check core|model|portable INPUT`, build, and
run browser checks. Catalog examples use the same normal Core syntax.

## Acceptance scope

F01/F02: shared Core runtime in browser, live state and events.
F03/F04: conditional and keyed repeat rendering; typed reusable functions with explicitly scoped state maps.
F05: text/numeric controls, checkbox/select, buttons and submit. F06: validated fields, loading/error/empty status nodes, disabled/readonly and retained focus.
F11: opt-in storage and validation. F12: declared navigation and history; URL parameters use the app route contract.
X05: single-file HTML bundle, real app examples and browser tests.

Phase 2 is a bounded interactive developer preview, not a complete web
framework. Phase 3 covers richer styling, responsive layout controls, motion,
and accessibility/design improvements; server deployment, authentication,
CSS customization, networking and larger application workflows are later phases.
