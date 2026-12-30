# Natural-language Alpha: sequential prototype gates

Target: write prompt-like English and obtain a working app, without runtime AI.
This bounded deterministic interpreter must never claim arbitrary English
understanding. The existing Core/Model language and current public beta remain
unchanged until a separate release is approved.

1. Lexical foundation: bounded clauses, literal-preserving tokens, contextual
   command aliases and typo repair, unit conversion, diagnostics.
2. Typed intent planning: explicit supported page elements, ordered content,
   styles, and precise constraints. First acceptance prompt:
   `create A page\nheading\nalpha works\nthan space 4 cm\nthan alpha is good sub heading`.
3. Module planning: resolve the catalog using exact names/aliases only,
   generate supported apps and safely combine compatible view/logic modules.
   Never grant host permissions implicitly.
4. Compile and preview: deterministically emit real Alpha, validate through
   the existing compiler and render in the browser-local Wasm runtime.
5. Clarification: reject conflicting, ambiguous or unsupported instructions
   with an actionable line-specific diagnostic; do not silently drop requests.
6. Acceptance tests: systematic wording variations, browser desktop/mobile,
   regression, failure cases, host denial, resource limits; report measured
   coverage and unresolved requirements, not universal understanding.

At phase 1 only, this is a lexical foundation, not an end-user prompt compiler.

## Phase 2 supported intent (after local verification)
- Page/website/landing page and explicitly named module targets.
- Prefix/suffix headings and subheadings, separated heading text, paragraphs,
  explicit gaps in CSS units, common command spelling variants.
- Background/text colour, alignment, dark/light theme and module title.
- Semicolons/newlines and recognized inline connectors. Quoted text is literal;
  entirely lowercase unquoted heading labels receive title/sentence casing.
- Unknown clauses, conflicting styles, incomplete headings, multiple target
  applications and unsupported custom module/page mixes report diagnostics.
- The typed plan is not yet a runtime application; Phase 4 connects it to the
  real Alpha compiler. Exact module resolution is added in Phase 3.

## Phase 3 module scope
Named module prompts resolve all existing catalog addresses/aliases and unique
exact titles; unknown or ambiguous targets never silently choose a lookalike.
Standalone browser-compatible logic/view/app modules use the existing checked
module generator with title, theme, and exact typed configuration keys.
Explicit compositions combine compatible logic/view modules using the existing
module composer. Browser prompt mode rejects native host adapters and bundles;
standalone applications are not silently merged, and arbitrary extra page style
overrides/config options are rejected instead of ignored.

## Phase 4: real compiler workflow
Studio now exposes Natural instructions (offline) and a first acceptance
example. Build app runs the real prompt frontend and Alpha compiler in Wasm,
returns generated Alpha Core source and opens the isolated preview. Convert
generates the checked Alpha source for editing. CLI:
`alpha prompt check INPUT`, `alpha prompt compile INPUT NEW_OUTPUT`, and
`cargo run --features browser -- prompt build INPUT WASM NEW_HTML`.
No user-authored JavaScript/HTML is synthesized; typed views render through the
existing validated app ABI. No network or host grant is added.

## Phase 5: recoverable diagnostics
An explicit unquoted "then" separates instructions even when the next
instruction is unsupported. Quote literal text containing connectors. Unknown
or ambiguous module names list bounded candidate addresses, without selecting
one. Configuration and style conflicts report their originating line. A
failed Studio build closes the old preview rather than showing a previous
successful app as the result of a failed request. The editor starts in natural
instruction mode with the exact example; structured/compact modes remain
selectable and tested.

## Phase 6 acceptance gate

The integration suite `tests/prompt_acceptance.rs` exercises a 400-case
cross-product of supported create verbs, page targets, heading spellings and
spacing variants. Each renders the identical checked Alpha program for the
same intent. Separate cases cover all native host and bundle names, resource
limits, invalid or conflicting instructions, fractional lengths, Unicode and
inert markup-like literals. The browser suite checks desktop and phone-sized
Chromium and WebKit, the exact requested 151 CSS px spacer and calculator
results, literal text, rejected instructions, no leftover failed preview and
no external requests. These are bounded grammar checks, not an assessment of
arbitrary natural-language comprehension, LLM token savings, physical-device
compatibility or hosted integrations.

## Next acceptance standard: independent everyday English

A user should not need to learn a command syntax for supported operations.
A regression reported from real use is `Background\nRed`. A style-only
page must render even with no heading; the colour must fill the viewport,
not just a card. A typed property recognizer accepts labels and values on
separate lines, reordered phrases, polite requests, standard named colours,
hex values, text colour, alignment and theme, while keeping explicit
conflicts and unsafe or unsupported requests diagnosable. A missing foreground
or background may receive a high-contrast default, but explicit colours remain
subject to the renderer's contrast rule.

Future acceptance gates should use independently written unseen prompts,
not just permutations of the same template: page layouts, components,
events, data flows, module composition and incremental changes. Report
actual success and clarification rates per domain. Arbitrary unrestricted
English-to-software remains a research goal; the deterministic runtime
cannot honestly guarantee every possible request.
