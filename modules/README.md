# Alpha reusable module catalog (in development)

The two researched 100-item lists are preserved in roadmap.tsv and beginner.tsv.
Exactly 32 beginner entries map to existing module IDs. The 168 canonical
entries all retain their original list IDs and aliases; the 200 raw entries are
accounted for. A planned entry is intentionally NOT executable.

## Usage

    alpha module search calculator
    alpha module inspect MODULE.CALCULATOR
    alpha module create calculator calculator.alpha --title "My calculator" --theme dark
    alpha app build core calculator.alpha PATH_TO_ALPHA_WASM calculator.html

Use --config CONFIG.json for a checked partial override of the module defaults.
The CLI generates new Alpha source and refuses to overwrite an existing file.
It does not invoke an AI, use the network, or add host permissions by itself.
The reusable function source is available via alpha module source ID; logic
entries can be generated as an interactive app with --app. A typed manifest
can compose multiple ready logic/view entries into one Alpha page.

Example manifest:

    {"title":"Utilities","theme":"light","modules":[{"id":"calculator","config":{"a":8,"b":2,"operation":"multiply"}},{"id":"temperature-converter","config":{"value":0,"from_unit":"C","to_unit":"F"}}]}

Use alpha module compose manifest.json app.alpha. Standalone interactive
apps and host-policy recipes have separate execution contracts and are not
silently composed into a single page. The catalog distinguishes planned,
ready logic/view, standalone apps and host-backed recipes.

Run alpha module check to validate stored source and execute fixtures.
When compiled with browser features, it also validates generated initial app
views. AI may look up an exact module ID and use the pre-authored code rather
than regenerating the whole application. Real AI token savings must still be
measured. This is a developer-preview module system, not production security
or a guarantee that every app is deployable.

## Entry types and verification

- Logic/view modules provide actual Alpha functions with typed sample
  configuration and expected runtime results. Interactive scalar forms are
  created from those functions; structured lists/maps can be customized in
  the JSON configuration. Standalone browser apps have pre-authored event
  handlers, and a title/theme or explicitly supported fields can be changed.
- Host modules execute the actual Alpha host builtin or exact versioned
  extension alias; without a caller permission policy they fail. All 21
  have checked request/response fixtures; local CSV, text-file and XLSX
  recipes also exercise the actual file/format adapter. OAuth, account
  enrollment, MFA, password reset, email, payment and remote APIs require
  a trusted configured provider. They do not silently simulate successful
  live actions. Never put real passwords, codes or keys in generated source.
- Multi-file bundles create a new directory, for example
  alpha module create login my-login. Follow its README; Alpha's existing
  real server auth/role/session runtime implements the backend. Other bundles
  prepare upload endpoints, migrations, HTTP APIs, PDF downloads, project tests
  and a cloud-container recipe. Selecting a deployment bundle does not deploy.
- Composition combines ready logic and view modules into one generated
  page; independent stateful apps or host policies are not arbitrarily
  joined. The module API exposes these boundaries instead of inventing
  support. Full production account lifecycle, media services and paid
  integrations need explicit choices and separate review.

Alias presets preserve user intent without duplicating canonical capabilities:
temperature-converter starts in Celsius/Fahrenheit, number-sorter disables
filtering, and to-do, notes, cart, survey, expense and poll aliases generate
interactive variants using their underlying reusable functions. The mini-inventory,
todo-api and blog-crud aliases generate separate functional backend bundles.
These are named entry points to existing canonical modules, not additional IDs.
