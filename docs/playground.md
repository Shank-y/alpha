# Alpha Studio — public browser beta

[Open Alpha Studio](https://alpha-studio-beta-none-dbe5.vercel.app/) without login or install. It is a static browser-local tool, not server-hosted execution. The
reviewed candidate CI artifact `alpha-browser-playground-preview` contains
the compiled static files and build-info.json. Extract it to a new directory
and serve it from that directory using Python:

```sh
python -m http.server --bind 127.0.0.1 8080
```

No Rust is needed to try a prebuilt artifact; GitHub may require sign-in.
Verify the reviewed commit and artifact manifest first. If building from source,
follow the pinned build steps below from the versioned release branch `release/v0.16.0-beta.1`:

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
python3 scripts/build_playground.py
python3 -m http.server --bind 127.0.0.1 --directory target/playground 8080
```

Open `http://127.0.0.1:8080`. The static output is self-contained, with no
backing server execution, backend credentials, AI API or database. The hosted browser beta serves this same static tool; CI packages remain limited preview downloads.

## Use Alpha Studio

Write readable Alpha or compact A1 model, add inputs (one per line), validate
without running, execute to see output and diagnostics, or convert between the
two authoring forms using Alpha's actual semantic model. Stop destroys the
worker, including during startup; the next command starts a fresh worker.
Download your source explicitly before choosing another example or generating
a new module: these actions replace the editor. Code is not saved to browser
storage. Start with the [first 10 minutes guide](first-steps.md).

Search the 168-entry catalog by name, exact address or alias. Inspect a
module's defaults and requirements; configure recognised JSON fields and
choose a title/theme. Generate authentic stored Alpha source into the editor.
Single-source host modules may be generated but cannot execute a native host
operation here; multi-file bundles need the installed CLI. The UI does not
invent operations, credentials or integration behavior.

For example, generate calculator, change its title/theme, then click Build &
preview. The Rust compiler creates the exact native Alpha app bundle with the
matching browser Wasm runtime; the generic DOM adapter renders it in an opaque
sandboxed frame. The code and generated HTML can be downloaded separately.
The preview's native host, APIs, storage and platform access are all absent.

## Boundaries

- The compiler/VM/module catalog execute in a dedicated disposable browser
  worker using the actual Rust/Wasm implementation. Source is limited to
  256 KiB, request JSON to 1 MiB, 32 inputs of 16 KiB each, 250,000 VM steps
  and 64 KiB printed output. Native host calls are unavailable.
- Matching compiler and preview-runtime Wasm binaries have a 128 MiB maximum
  linear memory (checked by the actual Wasm memory growth test). Worker startup
  has a 15-second timeout and commands have an 8-second timeout.
- Preview HTML is generated only from checked Core or model code, not pasted
  HTML or arbitrary JS. Its iframe sandbox allows scripts and controlled form
  events, but not same-origin privileges, popups, navigation or downloads.
  Both outer and generated app CSP deny form submissions; generated app CSP
  denies network because there are no API grants. App preview VM events have
  normal Core limits and a capped Wasm memory; the iframe is not a separate
  wall-clock worker and can be closed. Do not interpret this as a general
  arbitrary HTML sandbox or a production hosting service.
- Browser code uses DOM text, native controls and editor values; only the
  escaped/checked compiler-generated app document goes into sandboxed srcdoc.
  No arbitrary server execution, provider tokens, persistent login or
  upload of user code are introduced.
- Configuration round-trips preserve the declared numeric field contract,
  including decimal-capable fields whose JSON defaults are whole numbers.

Desktop acceptance exercises actual Wasm compile/run, model conversion,
diagnostics, denied host calls, infinite-loop bounds, real calculator module
generation/configuration, interactive preview, form actions, export and
stop/restart, and the Wasm memory ceiling. On phone-sized viewports (700 CSS pixels or narrower), Code, Modules and
Results are separate workspace sections, with large labeled navigation controls.
Run and validate open Results, conversion stays in Code, and generated module
source returns to Code. Build & preview opens Results and scrolls to the app.
The source editor and inputs are locked during an active request, and Stop is
available in Results. Program state stays in memory when switching sections;
explicitly download source before leaving or replacing your work. Browser zoom
is not disabled. The viewport does not prove physical device compatibility.

Local Chromium touch emulation tested 390×844 and 320×640 viewports, including
real code, module selection, calculator preview, download, stop/reset and
keyboard section navigation, and viewport switching (including 667×375
landscape) without page horizontal overflow. Hosted Chromium and
WebKit checks are required for the exact integrated release candidate. No
physical handset or screen reader has been independently verified. See the [release gates](public-beta-release.md) for public-network verification.
