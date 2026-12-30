# Alpha AI discovery and validation — v0.7 (P10), extended in v0.8

Alpha provides an offline, deterministic discovery layer, not a model, a new
embedding scheme or a prompt-based interpreter. A first-time AI client can read
one small guide, browse a relevant branch, search a short query, inspect an exact
address, validate code and apply a revision-checked patch. Every operation is
bound to actual compiler/runtime capabilities, and every Core example returns
an actual compiler-generated compact example.

## 1. Discover only what you need

All `alpha ai` replies are JSON, including failed commands. Run directly with
`cargo run --locked -- ai ...` or a built `alpha` executable:

```sh
alpha ai guide
alpha ai browse ALPHA
alpha ai search "group count" --limit 4
alpha ai inspect LIBRARY.DATA.GROUP_COUNT
alpha ai inspect HOST.FILE.READ_TEXT
```

The short guide contains one working compact program and a patch template. The
root includes Core, Library, Host, Web, Recipe, App and Module branches;
use the live guide and browse response for the definitive set. Browse returns only
immediate children and supports pagination (`--limit N` in 1–20, `--offset N`).
Search uses deterministic, case-insensitive word/prefix matching against exact
metadata, aliases/keywords, short descriptions and examples. It ranks an exact
address or name highest, then relevant matches; at most eight summaries are
returned by default, with a hard maximum of twenty. If a result is ambiguous,
inspect it or browse its branch instead of guessing. Unmatched queries return
no candidates. Nothing relies on vector embeddings; an embedding system can
optionally find a candidate address but cannot authorize or execute a capability.

`inspect` finds a branch or leaf using its exact stable, case-insensitive Alpha
address (or a numeric native/host operation ID). It returns the actual name,
kind, dialect, parameter names/types, arity, return type, required import,
required host permission, example, compiler-generated compact example (Core
only), constraints and related addresses. Grammar/recipe entries intentionally
have no callable arity. Alpha addresses are not model token IDs or physical
embedding locations. Treat them as stable keys into a versioned catalog.

Example hierarchy:

```text
ALPHA
├─ CORE
│  ├─ CORE.MATH.SUM             ($ 3 ...)
│  └─ CORE.DATA.GET             ($ 16 ...)
├─ LIBRARY
│  └─ LIBRARY.DATA.GROUP_COUNT  (@ DATA_GROUP_COUNT ...)
├─ HOST
│  ├─ HOST.FILE.READ_TEXT       ($ 36 ...)
│  └─ HOST.DB.QUERY             ($ 43 ...)
├─ WEB
│  └─ WEB.PAGE.LAYOUT.HEADER    (Web grammar)
└─ RECIPE
   └─ RECIPE.HOST_REPORT        (fictional workflow)
```

The original v0.8 catalog had 22 branch addresses and 100 leaf addresses.
Later updates add app contracts, developer tools and the 168 reusable modules.
Use the live catalog for current counts and exact contracts. The original `model catalog` is still
available. The new address directory is indexed when initialized and exact
lookup does not require AI to inspect or copy the full catalog. The search
also distinguishes the existing static Web grammar from general-purpose Core;
the separate Core/Wasm App path now supports dynamic UI.

## 2. Validate without running

```sh
alpha ai validate core program.alpha
alpha ai validate model program.alm
alpha ai validate web website.alpha
alpha ai validate portable program.alc
```

An explicit format prevents guessing the domain. For text formats, `-` reads
UTF-8 source from standard input. Success returns `ok: true`, format, validation
metadata and `executed: false`. Failure returns a nonzero exit code and JSON
with `ok: false`, diagnostic code, line or model instruction ID (when known),
compiler message and actionable next step. Typical codes include
`UNKNOWN_OPERATION`, `UNKNOWN_MODULE`, `CONTRACT_ERROR`, `NAME_CONFLICT`,
`STALE_PATCH`, and `INVALID_PROGRAM`. These are deterministic classifications
of actual compiler errors, not fabricated fixes. Validation does not execute
host operations or grant permissions, even if the source requests a write.

## 3. Make precise edits, then validate again

```sh
alpha model import program.alpha program.alm
alpha model fingerprint program.alm
alpha ai patch program.alm edit.patch changed.alm
alpha ai validate model changed.alm
alpha model run changed.alm
```

Use the returned fingerprint and existing stable instruction IDs as described in
[the semantic model guide](semantic-model.md). `ai patch` validates before it
creates the output. A stale revision or invalid edit leaves the original
unchanged and creates no output; an existing destination is refused. Success
reports old and new fingerprints. Changes to non-leaf declarations still need a
full model/English edit. The wrapper does not run the result. Use a separate
explicit host policy if the intended run has external side effects.

## 4. Newcomer-client acceptance tests

The integration suite checks the stable address manifest, every example against
the actual compiler, compact-model round trips, exact addresses, bounded search,
web/core separation and invalid/stale patches. A deterministic newcomer-client
fixture reads the guide, searches for a grouped count, inspects the contract,
generates and validates a program, applies a deliberately invalid patch to see
structured feedback, corrects it and runs the result. It also discovers a
host permission and a Web header without requesting the complete catalog.
These checks exercise the interface; they do not establish that all independent
LLMs will succeed or prove a token-saving percentage.

P12 will compare matching task sets and models under the same accuracy bar,
including input/output tokens, tool results, lookup latency, retries and
execution correctness. A repeatable ten-percent reduction is a target, not a
claim. Do not infer actual token consumption from JSON byte length alone.

## 5. Maintaining stable addresses

- Do not reassign, remove or silently change the meaning of an existing address.
  Add another address/alias for a future distinct operation; native IDs remain
  append-only. `tests/fixtures/ai-addresses-v1.tsv` records released names,
  parents, operation types and numeric IDs/imports. New entries are allowed.
- Native contracts derive actual IDs, names and arities from the executable
  catalog; library signatures come from source modules; host types and grants
  come from the host signature table. Add a checked example, constraints and
  useful aliases when adding a capability.
- Keep the tree shallow, add cross-links to related operations and use exact
  inspection rather than embedding-specific hardcoded token IDs. The address
  index can be consumed via JSON by different models or tool integrations.
- Keep Core, Host and static Web domains distinct. Do not document nonexistent
  functionality. AI discoverability is built into Alpha's CLI, not yet native
  support in any commercial chat or editor.

### A small retrieval-size observation (not a benchmark)

On this version, the JSON guide (1,068 bytes), `search "group count" --limit 4`
(567 bytes) and exact `LIBRARY.DATA.GROUP_COUNT` inspection (736 bytes) totaled
2,371 bytes, versus 9,088 bytes for the complete flat operation catalog. These
are serialized output bytes for one example, about 74% fewer bytes, not a
measurement of AI token consumption, success rate, latency or overall savings.
An agent may need further lookups or code context; P12 must measure all of that.

## v0.8 additions

See [Phase 1 foundation](phase1-foundation.md) for exact contracts and commands. Nine new addresses preserve previous IDs. The 74% historical discovery-byte observation was measured on v0.7, not v0.8.
