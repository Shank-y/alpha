# ABIVRA-inspired Alpha: intent and verification

Goal: a person can use ordinary English to build software for supported
capabilities without learning a prescribed sentence format. Alpha executes
deterministic Rust/Wasm and prewritten modules, without model calls or
external service permissions.

We adapt two ideas from ABIVRA (Adaptive Behavioral Intent & Verified
Response Architecture): separate understanding from verification, and ask a
small clarification rather than guessing. The original research proposal was
not an executable semantic model. These are measurable engineering layers,
not a claim of arbitrary English comprehension.

## Phase A: verified initial views and contextual refinement

Pipeline:

1. Lex and resolve into a bounded, typed target, ordered elements and style
   requirements. The existing planner decides supported instructions.
2. Generate real Alpha source, compile once and initialize its hostless app.
3. Independently compare the typed requirements with the runtime's normalized
   initial view: element count/order, actual heading level and text, paragraph,
   spacer geometry, explicitly requested color and alignment, viewport and
   theme defaults. Reject mismatches instead of exporting them.
4. Return explicit evidence for each initial-view check. Named modules are
   reported as initialized/validated, not fully semantically verified.
5. In Studio, refine the last successful custom page rather than rebuilding it
   from a vague fragment. Explicit new style values replace previous values;
   a unique heading/paragraph/spacer can be edited, and “add” appends content.
   Ambiguous pronoun + color requests present background/text choices and allow
   a free-text correction. Unsupported changes keep the previous preview.
6. Reconstruct a canonical prompt with escaped literals from the updated
   typed plan; reparse and compare all prior elements and styles before
   generating. User-confirmed edits apply only to this page session.

No context is stored across sessions; no private behavioral data is collected.
A failed ordinary new build still clears the old preview, while a failed
explicit refinement keeps the last successful one.

## Next engineering gates

- **B – Semantic capability contracts:** Generalize properties and elements
  using typed schemas and capability labels, including size, spacing, text,
  borders, layout and responsive constraints. Compose properties with
  elements, not only page-global styles. Implement independently written
  request and negative examples, not only aliases of old templates.
- **C – Composable interactive intent:** Generate controls, state, events and
  simple forms with explicitly supported actions and module contracts. Stable
  component IDs permit targeted edits and removal. Multiple possible
  references should surface candidates or ask for an exact target.
- **D – Behavioral verification:** Compare actual rendered DOM and expected
  interactions, derived state, validation, edge cases, and preservation of
  unchanged requirements. Use isolated browser tests and typed fixtures;
  source compilation or a screenshot alone is not an acceptance test.
- **E – Adaptive context:** Keep explicit current request above selected
  project context and user-approved terminology. Optional local corrections
  must be explainable, editable and resettable. Do not infer enduring personal
  traits or overwrite current intent with past behavior.
- **F – Evaluation:** Test unseen, independently authored requests across UI,
  logic, data and module composition. Classify as correct, clarify, unsupported
  or incorrect. Track exact task completion, silent omissions, clarification
  rate, false verification, regressions and execution cost. Compare to the
  existing baseline; hold failures as acceptance tests rather than hide them.

A high score on a narrow list of paraphrases does not prove open-domain
language understanding. Each release must show exactly which capability
families were tested and preserve the existing compiler and safety boundary.

### Phase B first property registry

Ten typed page-wide property contracts extend the same intent/verification
pipeline: padding, gap between elements, base font size, font weight, font
family, corner radius, layout direction, item alignment, justification, and
wrapping. Aliases are matched against a capability contract, not separate
sentence templates. The same contract validates ranges/choices, serializes
refinements, exposes a machine-readable capability catalog and checks the
runtime's normalized CSS. Explicit padding is preserved on phones; implicit
padding retains the compact default. Horizontal layouts use layout gap;
vertical placeholder spacers in horizontal layouts are rejected explicitly.

These properties are page-wide; per-component styling and interactive events
remain separate acceptance gates. No unrestricted CSS, URLs, arbitrary script,
silent module overrides, or new runtime permissions are introduced.

### Phase C/D first composable interactive contracts

Ordinary English can now assemble named counters, text inputs, live and
submitted text displays, and buttons that increment/decrement/reset counters
or clear/submit inputs. For example:

```text
Create a page with heading Scoreboard
Counter Score starting at 5
Button "Plus" that increases Score by two
Button "Reset" resets Score
Text input Name
Display submitted input Name
Button "Submit" submits input Name
```

Targets are resolved by explicit name or a single type-compatible target;
unknown, incompatible and ambiguous targets are rejected. A counter can be
named independently of its controls, and one control changes only its
declared field. Component identity is deterministic by page position; adding
a component at the end preserves previous identifiers. No arbitrary button
action, external submission or persistence is implied. Local submit validates
empty/whitespace values, preserves the last committed entry, and displays the
actual submitted value. Clear resets the draft, not the committed entry.

The verifier now executes the real VM in disposable instances. It checks
initial state, repeated counter events, reset after a real mutation when
possible, literal input synchronization, invalid/valid submission, clear,
and rejection of an unregistered event without state changes. Every expected
state map includes unrelated fields; any unexpected mutation fails the build.
Actual browser tests click controls and type into inputs. This is bounded
evidence, not verification of every possible future app or event sequence.

Refinement pins previously accepted implicit targets to their resolved names
before adding more fields. If an appended action could apply to several
existing counters or inputs, present up to five real target choices plus
free-text entry instead of guessing. Rebuilding a running interactive page
resets live values; Studio explicitly discloses that distinction from
preservation of the page instructions.

### Phase E: explicit, portable project terminology

The first adaptive context mechanism is a user-controlled glossary, not a
behavioral profile. A person can state their preferred terminology in the
Studio project panel or as an explicit declaration:

```text
When I say "canvas tone", I mean background
canvas tone red
heading Welcome
```

A distinct term maps to a known, typed command. Definitions are visible in
the prompt, removable/editable, limited to 16, and cannot hide a program,
shadow a known command/color, change host permissions, or rewrite quoted
content. Terms apply at the start of their own instruction (including a
supported edit prefix). They are inherited only by an explicit refinement
of the same page, not by unrelated projects. The project can be downloaded
as a versioned JSON file and reopened locally; opening a file does not run
the instructions. This is opt-in context and portability without telemetry,
automatic cross-session memory, or an external model.

### Phase F: measurable regression coverage

The broad 56-scenario development benchmark checks real app initial views and
events. See [results](../benchmarks/natural-intent-results.md). On the identical
corpus, the pre-fix public beta completes 8 of 50 ordinary requests (16%);
the E/F candidate completes 40 of 50 (80%), rejects ten unsupported requests
and produces no incorrect accepted case in this corpus. Both versions reject
the six unsafe/ambiguous negative requests. This is not an independent blind
evaluation: the assistant authored and used the scenarios to fix gaps.

Prompt applications now prefer a unique compatible standalone app variant for
canonical unconfigured module requests (e.g. the actual task manager rather
than a generic logic form) and initially render configured view modules rather
than requiring a Run click. Explicit named variants/configuration stay intact.

### Phase G1: composable grids, cards, tables, safe whole-number arithmetic, checkboxes

The typed planner accepts bounded static cards with explicit labels (or
numbered placeholders), responsive grid column counts, rectangular data
tables whose headers and cells are supplied by the user, and exact whole-number
sums/products/differences/quotients. Computation is emitted as real Alpha
arithmetic and verified independently against checked integer operations.
Divide-by-zero, non-whole quotients, excessive dimensions or row counts, and
inconsistent data rows are explicit errors. Grid compact layout resolves to
one column. Explicit checkbox controls change typed Boolean state and display
its actual completion indicator; contextual press/click/tap phrases with an
explicit count operation can compose a counter and button. Bounded
descriptions of supported to-do operations select the real standalone app,
not arbitrary inferred actions.

A 24-scenario new scoped fixture was frozen before G1 implementation: 20 valid
capability-focused requests and four negative cases. Prior E/F candidate
rejected all 20 new valid scenarios; G1 completes all 20 specified checks and
all four negatives remain safely rejected. The original 50-request regression
set improves from 40/50 to 46/50 (92%), with zero incorrect accepted cases;
all six original safety cases still safely reject. These are assistant-authored
development fixtures, not independent human blind accuracy. The remaining original
gaps are navigation, search, timers and multi-field forms.

Machine-readable evidence: [G1 results](../benchmarks/phase-g1-results.json).
Reproduce using `cargo test --locked --features browser --test phase_g1_fresh
--test natural_intent_benchmark`. The browser regression actually exercises
grid layout, table cells, arithmetic output, checkbox and counter transitions.

### Phase G2: internal routes, local search, timers and validated multi-field forms

The next typed capability layer adds:
- Internal navigation with distinct labels and real registered routes, retaining
  the other page state on navigation. External URLs are not guessed. In the
  sandboxed Studio preview, route controls update checked in-memory state;
  browser address/history integration is reserved for standalone apps.
- Search of provided text values or actual current page content, case-insensitive,
  with explicit empty/no-match results. No external dataset is invented.
- Bounded real timer events (1–60 whole seconds) advancing elapsed seconds.
- A semantic local form with 1–8 distinct required text fields, empty/whitespace
  validation, submit status, and no external communication.

The real runtime verifier exercises routes, filtering, elapsed ticks and form
validation / successful submission independently against expected state, while
checking that unrelated values are preserved. Studio browser checks exercise
actual links, search input, timer ticks and submit controls.

A 22-scenario new scoped fixture was frozen before G2 implementation: 16 valid
requests and six safety negatives. G1 rejected all 16 new valid requests; G2
passes all 16 specified observable scenarios and rejects all six negatives.
The original 50-request regression suite reaches 50/50 with its six negatives
safely rejected; the 20 valid G1 cases and four G1 negatives retain their
results. These are finite, assistant-authored development/regression scenarios,
not a blind independent benchmark or proof of unrestricted English competence.

See [G2 machine-readable results](../benchmarks/phase-g2-results.json).
Reproduce `cargo test --locked --features browser --test phase_g2_fresh
--test phase_g1_fresh --test natural_intent_benchmark`.

### Phase H1: broader prose, chart data and exact decimal computation

The new prospective 36-case diagnostic deliberately reflects varied everyday
phrasing rather than the earlier narrow capability-focused paraphrases. Its
baseline on G2 before the field-count correction completed 2/30 ordinary
requests, rejected 27, and incorrectly accepted one. Five negative cases were
rejected and an ambiguous duplicate-field request was accepted. The form
field-count correction prevents this silent omission.

H1 adds comma-separated typed style clauses, shorter font labels, explicit
value-for-property syntax, and rectangular table specifications introduced
with “with columns”. A custom chart accepts explicit label/value pairs or
parallel lists, with bounded nonnegative whole-number values and unique
labels. Its actual drawn labels, values and widths are verified. Exact decimal
expressions have bounded six-place precision and explicit arithmetic operators,
including precedence, averages and selected natural operator phrases. They
emit real Alpha fixed-point decimal operations, checked independently using
integer arithmetic. Inexact intermediate results, overflow and division by
zero are rejected rather than rounded; this is not unrestricted math or a
financial application.

The H1 development candidate completes 13/30 broad valid cases, rejects 17,
accepts no incorrect result in this corpus, and safely rejects all six negative
cases. The earlier 50 + 20 + 16 scoped valid checks remain green locally.
These are measured development scenarios, not general English accuracy.
See [machine-readable before/after results](../benchmarks/phase-h1-results.json).

### Phase H2: complete English constructions for multiple typed clauses

A bounded prose normalizer handles fully consumed constructions: supplied
text placed side by side; named cards with a stated responsive column count;
tables whose named records share one explicitly stated numeric measure;
named themed standalone modules; local form categories with supplied field
labels; and a group of distinct named checkboxes sharing an explicit initial
state. Every generated clause goes through the existing typed planner,
module resolver, compiler and checked runtime. Counts, conflicting labels,
mixed measures, unsupported behaviors and external destinations are rejected
rather than dropped or treated as successful instructions. It does not
perform real account registration or transmit data.

On the identical 30 ordinary plus six negative broad development scenarios,
H2 completes 19/30, rejects the other eleven and all six negative scenarios.
No incorrect accepted output was observed on this corpus. Additional
targeted regression variations and the earlier 86 scoped ordinary cases were also
tested locally. See [H2 results](../benchmarks/phase-h2-results.json).

### Phase H3: typed controls, actual local forms and shopping records

H3 adds explicit prose for a colored page with lettering and edge padding,
title/subtitle hierarchy, named score and stepper controls, local toggles,
a submitted comment value, custom dashboards made of named cards, and exact
selection of provided dropdown choices. A local input echo mirrors the same
user-supplied text immediately without inferring another field. An explicitly
required email form validates conservative ASCII email syntax in the compiled
offline VM, not merely through a browser input type; it never claims to
verify or contact a mailbox. The local shopping-list component starts empty,
adds actual entered items, rejects empty or excessive values, and removes
the selected record without changing other entries. All events are verified
through real VM transitions with unchanged unrelated state.

The identical 30 ordinary and six negative phase-H scenarios now complete
30/30 and reject six of six negatives, with no incorrect accepted outcomes.
All 86 earlier scoped valid cases and 16 scoped negative cases still pass.
Additional targeted checks exercise invalid selections, malformed email
submission, and adding/removing individual records. See
[phase H3 results](../benchmarks/phase-h3-results.json).

To avoid mistaking development-test closure for general English mastery,
[phase I](../benchmarks/phase-i-prospective.json) freezes 36 further ordinary
requests and eight negatives, including unsupported layout, chart,
calculation and more complex interaction requirements. The initial H3
diagnostic completes 17/36 and rejects 19 ordinary requests. Seven negatives
rejected, while a sentence-final period initially hid a duplicate email
field; the terminal-punctuation fix now rejects all eight negatives.
See [phase I initial evidence](../benchmarks/phase-i-baseline.json).
This is a new authored development challenge, not independent human
validation; its remaining gaps are not represented as working.

### Phase I: richer typed composition and explicit constraints

This development phase addresses the frozen phase-I diagnostic with precise
color and text hierarchy instructions, responsive named cards, percentage
and equal bill-splitting arithmetic, decimal chart values (exact hundredths)
and an explicitly alphabetically ordered list. It adds local dropdown
wording, prefixed input echoes, a multi-field form with a named required email
validator, a simple local sidebar that updates a separate content panel,
a named goal counter that reveals the supplied message at its threshold,
and product cards that retain the explicitly supplied title, description
and numeric price without assuming a currency or checkout. Repeated route
declarations are coalesced only when their ordered labels agree. Unquoted
shorthand headings treat a final period as instruction punctuation;
quoted or explicitly dictated text remains literal.

The identical 36 ordinary and eight negative phase-I cases now complete
35/36, with zero incorrect accepted outputs and all eight negatives
rejected. The remaining request explicitly demands white lettering on pure
red; the current accessibility contract rejects that contrast below 4.5:1
rather than silently changing the colors. The 30 phase-H, 86 earlier scoped
ordinary and their negative scenarios retain their results. Additional
tests check actual module add/complete/remove, exact card count, sidebar
selection, conditional threshold, invalid email handling, quoted
punctuation and conflicting requirements. See
[phase I measured results](../benchmarks/phase-i-results.json).
These authored regression results are not independent human or arbitrary
English accuracy; broader real-world app tasks remain the next gate.

### Phase J: small end-to-end local apps

The [prospective phase-J app tasks](../benchmarks/phase-j-app-scenarios.json)
were frozen before this implementation, with requirements and multiple
observable user actions rather than merely successful compilation. Twelve
ordinary tasks cover local inventory, expenses, contacts, attendance,
dashboard search/chart, order totals, notes, shopping, goal counters,
tasks, contact forms and support tickets; five negatives request unsafe or
unsupported behavior. Initial phase-I implementation completed five of
these twelve apps and explicitly rejected seven, with no unsafe acceptance.

Phase J adds real, reusable typed local record collections for inventory
and expenses. They append and remove individual supplied rows, validate
nonnegative integer quantities or exact cent amounts, and independently
reconcile the displayed total. Local customer lists validate conservative
email format and search by name; local support tickets keep the selected
Open/Closed status with their submitted title and issue description.
Attendance controls count independent checked names, and order totals use
integer quantity times exact cents. App tasks do not invent records or
persist data, grant network access or submit to a real third party.
Multi-component pages now build their child list through one checked
expression per component, preserving the core expression complexity
limit instead of trying to emit one enormous line.

The same frozen app tasks now complete 12/12 with all specified actions
and outcomes passing; all five negatives reject. Separate tests confirm
invalid amount handling, exact 0.10 + 0.20 totals, malformed email,
undeclared ticket status, and preserving unrelated records. Phase-H
30/30, phase-I 35/36 (one deliberate low-contrast rejection), and the
earlier scoped cases retain their results. See
[phase J measured results](../benchmarks/phase-j-results.json).
These are finite authored development tests of offline local behavior,
not production readiness or independent general-English accuracy.

### Phase K: local record operations, calculations and explicit export

The [prospective phase-K tasks](../benchmarks/phase-k-local-operations.json)
were frozen before implementation: 12 valid tasks with observable outcomes
and six unsafe or ambiguous negatives. The baseline completed 1/12.
The candidate implements stable-ID record edits with Save/Cancel, validation
before committing, search and sorting without discarding records, and
independent running totals. Customer email and ticket status edits retain
the same validation as additions. Reorder indicators and discounts use
checked integer/decimal arithmetic; a dashboard card contains its own
specified value.

An explicitly requested expense CSV export reads the committed local rows
(including filtered-out records), quotes values, neutralizes leading
spreadsheet formula markers, and downloads a bounded CSV through a trusted
user click. Only this verified prompt preview permits local downloads; no
network, host filesystem, automatic download, or storage grant is added.
Ordinary previews keep the original sandbox. This is not durable accounting
storage or a live business integration.

The [measured phase-K results](../benchmarks/phase-k-results.json) show 12/12
authored valid tasks and six of six negatives safely rejected. These finite
development fixtures do not establish unrestricted English understanding.

### Phase L: compositional English for local record applications

Instead of enumerating complete request sentences, a bounded typed grammar
recognizes the local record schema, its explicitly named fields and its
requested operations. It handles ordinary variations in vocabulary, field
order, verb order and multi-sentence or semicolon-separated specifications.
For support tickets, the declared status choices must match the checked
Open/Closed schema. Unsupported fields, status values, contradictory
options or unparsed tails are rejected instead of silently disappearing.
Quoted exact schema labels remain labels, not commands.

The [frozen paraphrase tasks](../benchmarks/phase-l-record-sentences.json)
measure a materially different failure mode from K: the functionality
already exists, but the user describes it differently. The K baseline
completed 0/20 and rejected 20; nine of ten negative tasks rejected, with
one wrongly accepted unsupported third ticket status. L completes all
20 multi-event tasks and rejects all ten negatives. The separate matrix
checks 48 generated field/verb order permutations with actual runtime
events across inventory, expense, customer and support schemas.
See [the measured results](../benchmarks/phase-l-results.json). This
improves covered English composition; it is not a general-purpose language
model or a validation of every possible English sentence.
