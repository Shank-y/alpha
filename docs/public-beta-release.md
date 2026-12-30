# Alpha public beta — sequential release gates

This documents the sequential public-beta workstream, not a claim that Alpha is production-ready.
The starting point is the tested module library (45d07650a38f9c5670fed18e6bfd25a7f1c570a4).
Mobile usability is the final milestone, after the whole system is audited and usable.

## 1. Foundation audit and corrections (passed; deeper security work in gate 2)

- [x] Establish repeatable test baseline at the exact candidate commit: default, host,
  browser and server feature sets, formatting, lint, locked build, all 168 module fixtures,
  prior source/compact/portable compatibility, Linux and Windows.
- [x] Exercise malformed and boundary inputs at the lexer, parser, semantic model, bytecode,
  CLI and browser ABI; make invalid programs produce diagnostics, not panics.
- [x] Review actual core, host and module semantics against the docs and earlier
  capability audit. Fix substantive mismatches before expanding the interface.
- [x] Confirm the declared Rust 1.80 baseline against the *locked* dependencies; raise the
  supported minimum honestly if required, with an explicit minimum-version job.
- [x] Keep original 200 research entries reconciled and all 168 canonical modules
  executable; audit catalog extensibility, alias collision checks and behavior contracts.
- [x] Freeze and document public interface compatibility policy; see [support matrix](release-support.md).

Initial source review: the Core VM already meters instructions, call depth, stack,
value size, output and host calls. Browser ABI currently accepts compiled bytecode,
not raw source; the browser playground must call the actual compiler and VM, not
translate Alpha into hand-written JavaScript. Core and legacy static Web grammar are
different paths. The catalog currently requires exactly 168 rows/200 originals,
so extension needs a deliberate compatibility design. README and Core specification
have historical version/scope wording; reconcile from tested behavior. CI covers
Linux, Windows, browser Wasm, server/PostgreSQL and native exports; audit macOS and
minimum toolchain coverage separately. Do not mistake the previous CI result for
testing future changes.

## 2. Production safety and reliability (passed at scoped beta boundary)

- [x] Audit resource accounting across compilation, data operations and execution;
  exercise bounded failures, malformed inputs, recursion, oversized values and loops.
- [x] Review dependency advisories and locked supply chain; document unresolved risk.
- [x] Confirm default-deny and explicit grants for every host capability; no permission
  available to untrusted browser code. Test traversal and authorization boundaries.
- [x] Review browser rendering, escaping, network, storage and session isolation;
  review authentication, secret handling and provider contracts separately.
- [x] Explicitly distinguish prototype and provider-backed features from hardened,
  independently tested release features. No guarantee of a sandbox for arbitrary
  native programs or production credentials.

## 3. Distribution and installation (passed at candidate scope)

- [x] Reproducible versioned CLI packages for supported Windows/Linux/macOS targets;
  platform-specific build and checksums, safe installation/uninstallation, smoke tests
  in clean runners. Do not imply code signing or notarization unless actually done.
- [x] CI build/test release candidate, artifact manifests, rollback and verification.
- [x] Offline source/compact program execution and module create/run from released
  binaries without installing Rust, subject to supported platform requirements.

## 4. Desktop and web experience (passed at candidate scope)

- [x] Real browser-local Alpha compiler/VM, editable source, inputs, output, diagnostic
  location, stop and reset. Isolated worker execution, limits and no network access
  to user programs by default; no arbitrary untrusted server execution.
- [x] Search, inspect and configure module catalog; generate genuine Alpha source
  and run supported modules. Clearly label native/server/provider-only features.
- [x] Safe isolated app preview and export; no fake JavaScript implementation.
- [x] Run actual desktop browser acceptance tests.

## 5. Human and AI onboarding (passed at candidate scope)

- [x] Straightforward setup/readme, examples, language reference and support matrix;
  exact AI capability IDs, schema and validate/repair flow.
- [x] Independent fresh-client walkthrough using no assumed repo familiarity.
- [x] Clear license, contribution, bug/feedback and vulnerability reporting paths.
- [x] Verify full release-candidate regression suite and security acceptance gates.

## 6. Final mobile and launch verification (scoped beta)

- [x] Responsive browser editor and module flow, keyboard/touch, readable diagnostics,
  accessibility checks, small viewport performance and real device check where available.
- [x] Verify actual mobile/desktop onboarding, first program and module-generated app
  from a shareable, isolated preview. Distinguish viewport simulation from physical
  device testing.
- [x] Report supported platforms/features and real limits; no actual AI token-savings
  claim without a controlled benchmark.
- [x] Review exact tested release candidate, get maintainer approval for main merge
  and public rollout. Preserve existing branches; no changes to other projects.

Record evidence, commit IDs and CI runs here or in linked stage reports as each gate
passes. A gate that needs a real provider, a device or release authorization stays
open until that evidence is available; no silent substitution or blanket production
readiness claim.


### Foundation checkpoint 2026-12-27

- Baseline: 141 local tests passed with locked server/browser features on Rust
  1.101.0. Rust 1.80.0 locked server/browser check also passed; CI now has a
  dedicated minimum-toolchain check. Native and hosted CI remain separate evidence.
- CLI source/model/patch and portable/Wasm reads now enforce bounded sizes before
  decoding/compilation (1 MiB UTF-8, 32 MiB portable, 4 MiB Wasm); AI validation
  reports oversized input as a structured diagnostic. Module configuration reads
  are bounded to 64 KiB. The legacy Web parser also enforces a 1 MiB source limit.
- Regression tests cover oversized source, portable and configuration inputs,
  malformed syntax and depth, deterministic bytecode truncation and mutations,
  and a bounded nonterminating loop. These are targeted tests, not a complete
  fuzzing/security audit. Full local server/browser regression and lint passed.
- Still open: richer malformed-input
  testing, docs compatibility matrix, hosted and default/other feature runs,
  then the separate production safety gate.


- Catalog address namespace now rejects case-insensitive collisions across IDs,
  names and aliases and preserves all 368 initial public lookup addresses using an
  append-only reference manifest. Exact 200 original research IDs remain required;
  new modules can be added without pretending to have old research origins.
- Roadmap and onboarding now distinguish the integrated v0.15 main from the
  separate module-bearing release candidate. Core spec marks the earlier
  exception-recovery limitation as a historical baseline.


- Corrected nonnegative list/text indexes outside a 32-bit target's addressable
  range to behave consistently across native and Wasm (GET returns NOTHING;
  strict indexes report out of range). Added an explicit native/Wasm parity
  fixture and local boundary test. Local native and Wasm outputs matched exactly ("NOTHING NOTHING").
  148 full local tests and lint passed. All seven hosted checks passed for exact
  foundation commit 29662b8c0988e940dfddaae4e17ad0c2d72ea125: [run 52077653268](https://github.com/Shank-y/alpha/actions/runs/52077653268).


### Initial dependency safety scan (stage 2 preparation)

RustSec cargo-audit 0.23.0 scanned the locked dependency set on 2026-12-27.
The report contains 17 vulnerability records (including advisory IDs repeated
for multiple locked versions) and three informational warnings. Some may be
unreachable or disabled by features, but no record is silently suppressed.
Resolve or document the actual affected code path and restriction before
release. See [dependency triage](release-dependency-triage.md).


### Dependency remediation checkpoint

The next candidate upgrades the locked workbook, SQLite, PostgreSQL, Tokio and
decimal dependency families; the declared Rust source-build minimum is now
1.89.0 because patched workbook/SQLite libraries require it. The old foundation
baseline remains verified at 1.80.0. Archive preflight rejects symbolic links,
encrypted entries, ambiguous case-insensitive duplicates and external-link names;
SQLite setup now fails if required limits or deadline cannot be applied.

The same RustSec database scan of the updated lockfile reports **zero vulnerability
records and one unmaintained-library warning (chrono)**. This is not a claim of
zero security risk. Further runtime, permission, browser and auth hardening,
precise warning triage, and the new candidate's hosted checks remain open.

Local dependency checkpoint verification: all 149 combined server/browser
tests passed on stable Rust (including archive preflight fixtures); lint passed.
Rust 1.89.0 locked combined check passed, browser Wasm rebuilt at 2,252,660
bytes and native/Wasm index parity matched. Hosted CI and live isolated
PostgreSQL/container coverage for the updated dependencies remain pending.

### Browser session isolation checkpoint

Real Chromium acceptance now covers a superseded credential request using the
same control key and a delayed protected response from a former identity.
Session transitions invalidate older protected responses/failures/downloads;
reused request keys with changed endpoints or payloads cancel the old request.
The fictional Stockroom manager/observer, durable sessions, stock rollback and
actual report downloads were rechecked end to end. API/platform policy reads
and granted server configuration/client-bundle reads are bounded before
parsing or allocation. The initial dependency CI run reported a hosted Rust
Clippy style mismatch after the minimum-version change (Rust 1.100 vs local
1.101); the candidate corrects the affected integer-divisibility checks.
Hosted regression remains required. No production authentication certification
or external provider binding is claimed.

### Resource accounting and credential-input checkpoint

Regex execution now charges bounded pattern/input work before compiling the
expression, and checks aggregate capture bytes/items before copying capture
results into the VM. Regression includes nested capture amplification with
fictional input. The password-hash CLI rejects over-limit input before hashing
and requires exactly one line, so truncation or multiple lines cannot silently
create a hash for a different value. No credentials are logged or passed to
an external system in these tests.


### Native host and Wasm isolation checkpoint

All 25 catalogued host operations deny execution in English source, compact
model and decoded portable representations without explicit grants. Fixture
tests verify symlink substitution at use time (including denied create outside
the policy directory), bounded files and exact alias/mode/URL/statement grants.
The HTTP adapter rejects literal or JSON-decoded credential echoes, using
fictional header values; it cannot reliably detect arbitrary transformations.
The Wasm ABI clears old app state before attempted replacement, even if new
bytecode fails to decode; direct Node/Wasm acceptance confirms the previous
app is inaccessible and Core host execution remains denied. SSR user markup is
inert escaped text. The new [security policy](../SECURITY.md) explicitly scopes
trusted local policies, hostile concurrent filesystem races, external provider
and authentication review, per-process rate limiting and public preview
isolation. Stage 2 is a reviewed beta boundary, not a production certification.

Prior exact commit 6d80ffcb84dfec64985fac5de65b6b0e0e43bacb passed all seven
hosted jobs ([run 52079245803](https://github.com/Shank-y/alpha/actions/runs/52079245803)).
The new checkpoint passed 155 combined tests plus the additional SSR regression,
lint and direct Wasm boundary test locally; exact hosted CI remains required.

Exact security checkpoint 5d3334a8d6230ea750eb6059bda178dcac9e1ec6 passed all
seven hosted jobs, including the real browser, isolated PostgreSQL/container,
minimum-toolchain and Linux/Windows jobs
([run 52080332762](https://github.com/Shank-y/alpha/actions/runs/52080332762)).
Stage 2 is closed at the documented public-beta scope; the playground's own
isolation and the public rollout gate remain separate requirements.

### Distribution checkpoint (0.16.0-beta.1)

The release candidate version is bumped without changing main or existing
public releases. Version-pinned project locks are explicitly refreshed for the
fictional sample, while package compiler metadata accepts a safe prerelease
suffix and still enforces the exact compiler on installation. Existing compact
and portable compatibility tests remain in the suite.

Local Linux x86-64 pinned Rust 1.89.0 release build and matching browser Wasm
successfully generated two byte-identical 7.5 MiB candidate ZIPs from the same
inputs. The manifest contains the native target, exact source commit/toolchain,
file SHA-256/size, original MIT license and 237 dependency records with their
actual license notices. Fresh-directory smoke verified archive pin and internal
tamper rejection, existing-directory preservation, source/compact/portable
outputs, actual pre-authored module generation, Wasm page generation and pinned
project installation/tests. 157 combined local Rust tests and lint passed.
This local artifact is not a public release; the five exact target-specific
hosted builds and advisory job must complete before the distribution gate closes.

The first exact hosted distribution run (52081392847) passed Windows and both
Linux native targets. The macOS packaging step uncovered two framework crates
whose registry archives omit the workspace notice. Their exact upstream source
commit was retrieved and its original notice preserved with the canonical
Apache-2.0 text (an explicitly offered alternative). The fallback is pinned to
both exact crate identities and verifies the VCS metadata and text digests.
The upstream Apple SDK caveat is preserved for public-release review; these
candidate packages do not include Apple SDK files. The corrected exact hosted
matrix still needs to pass before Stage 3 closes.

The corrected exact checkpoint `1b37075a3d737fd6f69d5b201fa5f89446bd0595` passed all eleven jobs ([run 52083241455](https://github.com/Shank-y/alpha/actions/runs/52083241455)), including all five native targets and their clean-install smoke checks. Stage 3 closes at candidate scope; this is not a public release or macOS redistribution clearance.

### Desktop playground checkpoint

The independent desktop playground checkpoint was integrated after the distribution gate. See [playground capabilities and boundaries](playground.md). Local Chromium testing verified real Wasm compilation, execution, diagnostic and module workflows, sandboxed calculator and form interaction, download, stop/restart, and memory limits. The integrated candidate must pass hosted tests before the onboarding gate, and mobile remains the final stage.


The desktop-specific GitHub job in run [52086402806](https://github.com/Shank-y/alpha/actions/runs/52086402806) passed against integrated commit `91b3c2042765b2d736e8fe59b6680348647783ba`. All twelve hosted jobs for that integrated commit subsequently passed, including five clean-install archives, server, dependency audit, Windows host and browser tests. Stage 4 closes at candidate scope.

### Human and AI onboarding checkpoint

The first-10-minutes guide now explains the three realistic entry routes, source and compact forms, calculator generation/export, actual AI contract lookup and repair, feedback reporting and the unsupported features. Historical catalog count and browser descriptions were corrected; the source checkout command selects the candidate branch. A clean-directory deterministic newcomer test against the real CLI passed locally: first readable program and compact conversion, compact guide example, bounded module lookup, exact module generation and validation, structured unknown-operation error and exact contract repair. The same walkthrough is added to native package smoke tests. This is not an independent human/user or LLM benchmark. Exact integrated CI is still required.


### Final mobile compatibility checkpoint

The desktop architecture stays unchanged on large viewports. The phone
workspace uses visible Code, Modules and Results controls with labeled
regions, 44px touch targets, readable editor inputs, responsive preview, and
explicit Stop. Run/validate open Results, module generation returns to Code;
conversion leaves the edited source in Code. Input editing is locked during
active requests to avoid stale or overwritten source. No browser or VM
permissions were added. Local Chromium touch emulation passed at 390×844 and
320×640, including actual Wasm compilation, source/model conversion,
diagnostic, pre-authored calculator with decimal input, real HTML export,
stop/restart, keyboard section navigation, and viewport switching including
667×375 landscape. The desktop regression passed locally.
The candidate adds hosted Chromium and WebKit mobile-emulation acceptance.
Physical phone and assistive-technology testing remain unverified, and the
public sharing/merge gate requires maintainer approval.

The exact onboarding candidate `aa37fc347aa3b39b48e45e43a41460f8bc1b8050` passed all 12 hosted jobs ([run 52089791482](https://github.com/Shank-y/alpha/actions/runs/52089791482)), including fresh-directory human/AI CLI walkthroughs from all five platform-specific verified archives. Stage 5 closes at candidate scope. The separately saved mobile checkpoint is now integrated for the final hosted regression and mobile-emulation tests; no public rollout or main merge has occurred.


### Approved browser release checkpoint (2026-12-28)

The maintainer approved the merge and free public browser launch. All 12 hosted
jobs passed for exact code commit `aab29d2c5db8ca735cbbcd0dbde1c33950cce3be`
([run 52096062306](https://github.com/Shank-y/alpha/actions/runs/52096062306)).
The final hosted Chromium and WebKit mobile viewport tests passed, including
actual compiler and calculator behavior, export, stop/restart and resize.
Main was fast-forwarded to that exact commit; the original side branches remain.

[Public Alpha Studio](https://alpha-studio-beta-none-dbe5.vercel.app/) is a
separate free static deployment from that source. It was fetched without a
login, its build manifest reported that commit and Rust 1.89.0, and the live
desktop browser ran the initial program (Hello, Alpha! and 10), discovered the
calculator, generated a dark titled app, computed 8.5 × 2 = 17 inside the
isolated iframe, and downloaded the generated HTML. A public-network mobile
browser canary is included with the release documentation checks. Physical
phone/screen reader tests and independent LLM benchmarks remain unverified.
Desktop ZIPs are unsigned CI previews, not durable public installers.
