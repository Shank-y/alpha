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

### M — user-declared local record collections

Alpha can compile bounded generic schemas instead of requiring a fixed business
module. For example:

```text
Create a local event register with Name, RSVP (choices Yes or No), and Fee (money).
Add, edit and remove records, search by Name and show total Fee.
```

A `tracker`, `register`, `directory`, or `list` needs a subject and 2–6 distinct
named fields. Types are text (default), email, whole number (nonnegative), money
(exact cents), or `choices` with 2–8 distinct values. Quotes around field names
preserve them as literal labels. Choose a declared search field or an explicitly
numeric total, not an inferred or external formula. Each collection starts empty;
the shared runtime implements add, edit/save/cancel, and remove by stable record
ID, with validation before committing changes. Search does not change totals.
Records are bounded to 40 per collection, subject to the existing page resource
limits. No persistent storage, network, host grants or cross-user uniqueness are
implied. Existing fixed schemas remain the default for familiar record requests;
explicit parenthesized types can request a custom schema instead.

The prospective [M fixture](../benchmarks/phase-m-generic-records.json) was frozen
before implementation. The L baseline rejected all 12 valid requests and safely
rejected all eight negatives. M passed all 12 actual multi-event VM requests and
safely rejected eight negatives; the [result report](../benchmarks/phase-m-results.json)
records the exact scope. These are authored, bounded tasks—not a claim that every
English instruction is supported. Additional regression tests exercise quoted
labels, independent generic collections, invalid drafts, and the real browser
preview with typed choices, exact-cent totals, filtering and stable edits.

### N — typed sorting and explicit CSV for user-declared records

Add `sort by <declared field> ascending` or `sort by <declared field> descending`
to a generic record request to select one sort field and initial direction.
The runtime offers that field's ascending/descending modes and insertion order.
Whole numbers and money use numeric comparison (money uses exact cents); text,
email, and choice labels compare case-insensitively. Equal keys preserve insertion
order. Filters and sorting do not mutate the collection or change its full total.

An explicitly requested `export CSV` or `download CSV` generates a local
`records.csv` download button, not an automatic action or storage grant. The
file includes the declared headers and every committed record in insertion order,
regardless of the current sort or search filter. Values are quoted, embedded
quotes doubled, and ASCII/fullwidth spreadsheet formula prefixes neutralized.
Unsupported NUL characters or an export above the conservative 16,000-character
limit make the export unavailable with an explanation while retaining all records;
removing or editing records can restore the export. The browser's download-only
sandbox grant is present only on explicitly authorized generated previews.

The frozen [N fixture](../benchmarks/phase-n-generic-order-export.json) records 12
prospective multi-event requests and 8 negative boundary requests. The
[baseline](../benchmarks/phase-n-baseline.json) rejected all 12 valid requests;
N [results](../benchmarks/phase-n-results.json) record all 12 correct and 8/8
negative rejections. This measures the authored scope, not arbitrary English.

### O — read-only computed columns for local records

Explicitly declare one derived column from two already-declared numeric fields:

```text
Create a local invoice register with Item, Qty (whole number) and Price (money).
Add, edit and remove records, calculate Value as Qty times Price,
sort by Value descending, show total Value and export CSV.
```

The supported operations are `plus`, `minus`, and `times`. Addition and
subtraction require matching whole-number or money types; multiplication requires
at least one whole-number operand. All currency math is integer cents; negative
results are supported without rounding. The column name must be distinct, and
both operands must refer to actual typed input fields. Unknown fields, chained
formulas, division, and ambiguous money-times-money are rejected. The computed
value is not an editable input or stored duplicate: it is recomputed from the
committed row, exposed to the table, numeric sorting, totals, and explicitly
requested CSV. Textual CSV formula prefixes remain neutralized while validated
numeric negative values retain their exact sign. Record, view and CSV limits
continue to apply.

The frozen [O fixture](../benchmarks/phase-o-derived-columns.json) contains 12
multi-event computed-column requests and eight boundary negatives. N
[baseline](../benchmarks/phase-o-baseline.json) rejected all 12 valid requests;
O [results](../benchmarks/phase-o-results.json) record all 12 correct and all eight
negatives rejected. Additional checks cover signed currency export, the numeric
maximum and 40-row capacity, stored input integrity, and the real browser. These
are deterministic typed contracts, not unrestricted natural-language arithmetic.

### P — date, checkbox, and explicit optional record fields

User-declared schemas also support `Date (date)`, `Confirmed (checkbox)` and
`Notes (optional text)`; optional email/date fields use `(optional email)` and
`(optional date)`. Dates use validated ISO `YYYY-MM-DD` Gregorian calendar dates
including leap-year checks, not relative clock-based dates. Checkboxes dispatch
booleans through native controls and store a deterministic Yes/No record value.
Optional text/email/date fields may be empty; nonempty values are still validated.
The first identifying field cannot be optional. Other field types and count
limits are unchanged. Date sorting is chronological through ISO ordering; blank
optional dates precede nonblank dates in ascending order. Optional values are
included as empty CSV cells rather than omitted from rows.

The frozen [P fixture](../benchmarks/phase-p-date-checkbox-optional.json) includes
12 valid multi-event tasks and 8 boundary negatives, all rejected by the O
baseline except the expected safe negatives. P [results](../benchmarks/phase-p-results.json)
record 12/12 valid and 8/8 safe rejections from actual local runtime events.

### Q — conditional counts over committed records

A local record app may declare one summary count matching a specific choice
or checkbox value:

```text
Create a local support register with Name and Status (choices Open or Closed).
Add, edit and remove records, search by Name and show count of records where Status is Closed.
```

The count is calculated over all committed records (not just search matches),
updates after saved edits, additions and removals, and does not count draft rows.
Only a declared choice or Yes/No checkbox value is supported; unknown fields,
unknown values, numeric comparisons, negation and compound conditions are
rejected instead of silently ignored. Existing totals, sorting and explicit CSV
remain independent. The frozen [Q fixture](../benchmarks/phase-q-conditional-counts.json)
contains 12 multi-event valid prompts and eight boundary negatives. The P
[baseline](../benchmarks/phase-q-baseline.json) rejects all 12 valid prompts;
the Q [results](../benchmarks/phase-q-results.json) record 12 correct and eight
safe rejections.

### R — declared choice and checkbox filters

A local record app can expose one distinct typed exact-match filter:

```text
Create a local support register with Name and Status (choices Open or Closed).
Add and edit records, filter by Status and search by Name.
```

The filter's select offers only the declared choices (or Yes/No for a
checkbox), plus All values (no filter). It combines with named search and
sorting without changing stored rows. After an edit, a row may disappear
from the current filter, but clearing the filter shows all committed rows.
Existing totals, conditional counts and explicit CSV export remain over
all committed records, not only visible rows. Unknown or unsupported
filter fields, duplicate filter declarations, ambiguous conditions and
colliding control labels are rejected; undeclared select events are rejected.
The frozen [R fixture](../benchmarks/phase-r-typed-filters.json) has 12
multi-event valid cases and eight boundary negatives. Q
[baseline](../benchmarks/phase-r-baseline.json) rejects all 12 valid requests;
R [results](../benchmarks/phase-r-results.json) record all 12 correct and
eight safe rejections.

### S — inclusive date-range filters

A local record app can expose a date range for one declared date or optional
date field. This composes with exact choice/checkbox filtering and named search,
without changing the underlying committed rows.

```text
Create a local appointment register with Name, Visit (optional date) and
Confirmed (checkbox). Add and edit records, filter by Visit date range,
filter by Confirmed and search by Name.
```

The equivalent phrasing `filter by date range for Visit` is also supported.
The From and To controls are native date inputs, both bounds inclusive and
independently optional. When a bound is active, blank record dates are excluded;
with both bounds empty, all rows (including optional blank dates) are included.
Invalid Gregorian or reversed bounds show an explicit Invalid date range
status with no matching rows, not a deletion or silently widened query. Clearing
both restores the original records. Totals, counts and explicit CSV export
continue to cover all committed records; sorting and search operate on the
visible subset. Unknown/non-date fields, duplicate ranges, colliding control
labels and unsupported tails are rejected. The frozen
[S fixture](../benchmarks/phase-s-date-range.json) contains 12 valid scenarios
and eight boundary negatives; the R [baseline](../benchmarks/phase-s-baseline.json)
rejects all 12 valid cases, and S [results](../benchmarks/phase-s-results.json)
record 12 correct and eight safe rejections.

### T — concise static metric dashboards

A short, everyday instruction can now create a responsive dashboard from
explicit name/value pairs without the longer named-card construction:

```text
Create a dashboard showing Orders: 1,250, Revenue: ₹2,500.75, Status: "On track"
```

Use a colon or equals sign, comma/and separators, or one metric per line after
a dashboard declaration. Explicit numeric values (including signs, currency,
percentages and conventional comma grouping) and quoted text are displayed
literally. One to twelve distinct metric cards are laid out in a responsive grid
(up to four columns on wide screens, one column in the compact view). Titles
and values remain paired in each card. Duplicate/missing labels or values,
unquoted behavioral or external requests and malformed numeric groupings are
rejected; no API, invented data, persistence or computed metric is implied.
The frozen [T fixture](../benchmarks/phase-t-concise-dashboard.json) has 12
valid requests and eight boundary negatives; all 12 were rejected on the
[baseline](../benchmarks/phase-t-baseline.json), and the implemented
[results](../benchmarks/phase-t-results.json) report all 12 correct and eight
safe rejections. The fixture is unchanged: ordered nested node assertions
match requested fields exactly and ignore only renderer-added metadata.

### U — titled dashboards with independent responsive cards

Give the dashboard an explicit title without placing the heading inside the
card grid:

```text
Create a dashboard called "Inventory Today" showing Stock: 80,
Pending: 12, Status: "On track" in 2 columns
```

Use called, named, or titled, followed by the title; showing or with metrics
introduces the same literal metric pairs as T. A named multiline dashboard
can also supply one metric per subsequent line. Choose 1–4 columns explicitly
at the end, or let the compiler derive up to four wide-screen columns from the
card count. The outer page remains a normal column with the full-width heading
above a nested grid; the compact view always uses one column. One to twelve
distinct metrics are allowed. The compiler emits bounded append statements for
the nested grid rather than weakening expression limits for a 12-card case.
Invalid columns, duplicate/missing names or values, malformed or unsupported
instructions are rejected. The frozen [U fixture](../benchmarks/phase-u-titled-dashboard.json)
had all 12 valid prompts rejected by T in the [baseline](../benchmarks/phase-u-baseline.json);
U [results](../benchmarks/phase-u-results.json) show all 12 correct and all
eight boundary negatives rejected. No live data, storage or host access is implied.

### V — ordinary compound page sentences

A single short sentence can describe multiple independent text elements:

```text
Create a page with a heading "Welcome", a subtitle "Start here",
and a paragraph "Read this first."
```

For a single sentence, use comma or and separators and quote each literal.
Page, website, web page, landing page and site targets recognize explicit
headings/titles/headlines, subtitles/subheadings, and paragraphs/text in order.
Literal text, punctuation, casing and Unicode are preserved, including words
such as "and" inside quotes. The generated page contains separate typed
elements, not one combined string. Missing/empty text and unsupported tails
are rejected rather than being mistaken for page content. Known additional
instructions after explicit connectors are still processed by the checked
planner. No runtime AI, remote publishing, storage or network grant is implied.

The frozen [V fixture](../benchmarks/phase-v-compound-page-content.json) includes
12 compound page tasks and eight negative requests. The
[U baseline](../benchmarks/phase-v-baseline.json) had zero correct positives:
six rejected and six incorrect; seven negative requests unexpectedly compiled
(as content, not evidence of external execution). The
[V results](../benchmarks/phase-v-results.json) record 12 correct and eight safe
rejections. These authored cases measure only this bounded language contract.

### W — semantic page sections from named content

Build a complete, ordered static page with short instructions:

```text
Create a website called "Carisma" with sections About: "From farm to plate",
Products: "Potato and rice", Delivery: "Across India"
```

A page title is optional. Page, website, web page, landing page and site
targets support with/containing/showing sections, in a single line or a
section list on subsequent lines. Each of 1–12 distinct section names is
paired with a quoted paragraph (up to 1024 UTF-8 bytes). The title, when
provided, is a separate H1; every section is a real semantic section node
with an H2 and text body. The compiler verifies the exact structure, labels,
body text and order. Content is inert text, not markup or executable code,
and can be retained while refining page style. Missing/blank bodies,
duplicate names, excess sections, malformed requests and unsupported tails
are rejected. There is no invented text, live data, permission or network
access. This is a structured static page, not automatic multi-page routing.

The frozen [W fixture](../benchmarks/phase-w-static-page-sections.json)
contains 12 valid and eight negative prompts. V [baseline](../benchmarks/phase-w-baseline.json)
rejected all 12 and safely rejected all eight negatives. The
[W results](../benchmarks/phase-w-results.json) show all 12 correct and all
eight negatives rejected, including a 12-section page; separate runtime
tests cover the 1024-byte bound and preservation during style revision.

### X — broader ordinary-English diagnostic and wording repairs

A fresh 30-case [authored holdout](../benchmarks/phase-x-broad-holdout.json)
across six domains measured actual VM outcomes before modifying the compiler.
The [W baseline](../benchmarks/phase-x-baseline.json) had 2 of 24 intended
local outcomes correct, 21 rejected and one incorrect; six designated
negative cases safely rejected. Rather than infer unrestricted natural
language understanding from targeted grammar fixtures, this diagnostic
exposes the remaining gaps.

This pass improves common quoted page hierarchies ("big title", "smaller
title", "above a paragraph"), contact-form field requests, named dropdowns
with an explicit initial choice, checklists, local search fields, percentages,
compact arithmetic and explicit colon-delimited bar chart data. Separate
complete color sentences use the existing contrast and conflict guards.
These constructions use the existing checked, local runtime; no AI
inference, remote submission or storage is enabled.

The [new results](../benchmarks/phase-x-results.json) are 11/24 correct,
13 rejected, zero incorrect accepted, and all six designated negative
requests rejected. The fixed corpus includes one mistaken expected color
combination (white on light blue), now explicitly rejected for inadequate
contrast; the original fixture is unchanged. A separate regression verifies
a valid navy/white color combination. This is not a population estimate or
a claim of general English understanding. Generic app phrasing, named
sections in prose, and further local interaction patterns remain gaps.

### Y — everyday record declarations and exact symbolic formulas

Custom local record collections can now be described as a subject-first
collection ("staff directory") or collection-first ("register of plants"),
and the fields can follow a sentence or a separate explicit `Fields`
clause. A bare declaration must explicitly be local or offline. For example:

```text
Build a simple local staff directory.
Fields Name and Department.
Add and search by Name.
```

A typed local invoice register may specify one calculated field with a
symbolic formula:

```text
Create a local invoice register with Customer, Quantity (number),
Price (money), calculated Total = Quantity * Price.
Add records and show total Total.
```

The bounded record grammar accepts `number` as an alias for a nonnegative
whole number (0–999,999), not arbitrary decimal precision. Use `money` for
exact two-decimal currency values. The derived-field grammar still supports
only two declared numeric fields, one `+`, `-` or `*` operation, and the
existing type rules. Division, arbitrary code, unsupported or unknown
fields, duplicate definitions, and external requests are rejected. Literal
labels are not evaluated. Rows, calculations, sorting/filtering and edits
still operate only in the checked local app; no persistence or networking
is implied.

The frozen [Y fixture](../benchmarks/phase-y-record-declarations.json) has
12 positive and eight negative cases. The [X baseline](../benchmarks/phase-y-baseline.json)
rejected all 12 intended outcomes and safely rejected all eight negatives.
[Y results](../benchmarks/phase-y-results.json) show 12 exact correct outcomes
and eight safe rejections, with real local record events. The unchanged
broader X diagnostic now succeeds on 14 of 24 intended outcomes (up from
11); all six designated safety negatives still reject. This is authored
coverage, not a claim about arbitrary English.

### Z — local content tabs from everyday instructions

Reuse the existing `MODULE.TABS` app, with an explicit starting selection
and 2–12 distinct supplied labels and literal content bodies:

```text
Create tabs named "About" and "Contact".
About shows "We make tea"; Contact shows "Call our shop".
Start on Contact.
```

Alternatively, use explicit pairs such as `Create tabs with About: "Our
story", Contact: "Call us". Start on About.`. If no initial selection is
stated, the first supplied tab is selected. The order of declared labels is
preserved even when the bodies are described in another order.

The existing module defaults remain compatible. A configured tab request
receives a requirement-specific check of the initial selection, all exact
labels, literal body, active disabled control and each real local VM
selection transition; the build does not silently alter the compiled app's
initial state. These are local button-group tabs, not a claim of full ARIA
tab semantics or multi-page routing. The module is standalone, not a
composable or refinable custom page. Unknown, duplicate, empty or missing
labels/bodies, unsupported actions and invalid initial choices are rejected.
No external actions, persistence, data invention or runtime AI are used.

The frozen [Z fixture](../benchmarks/phase-z-local-tabs.json) includes 12
positive and eight negative cases. The [Y baseline](../benchmarks/phase-z-baseline.json)
rejected all 12 positive cases and safely rejected all eight negatives.
[Z results](../benchmarks/phase-z-results.json) show all 12 specified actual
VM outcomes correct and eight safe rejections. The original broader X
diagnostic now succeeds on 15 of 24 intended outcomes, with six designated
negative rejections and no incorrect accepted result. This is an authored
test set, not a representative measure of arbitrary English.

### AA — ordinary visual page wording

The existing checked page primitives now accept concise natural combinations:
`Page title "My Diary" and make it centered with 24px padding.`,
`I need a simple black page with the words "Good morning" in white.`,
`Build a website called "Tea House" with an About section saying "Fresh tea"
and a Menu section saying "Chai and snacks".`, and
`Display three separate cards: Revenue 500, Cost 200 and Profit 300.`.

This is a bounded grammar layer: literal content is quoted, page colors and
lengths are checked, section names must be distinct, and the supplied card
count must equal the number of distinct label/value pairs. Cards accept
explicit literal numbers or quoted text; no inferred data or arithmetic.
Unsafe actions, unsupported tails and inaccessible contrast still reject.
These requests reuse semantic headings, sections and responsive metric cards.

The [prospective AA fixture](../benchmarks/phase-aa-page-wording.json)
was frozen before parser changes. The [Z baseline](../benchmarks/phase-aa-baseline.json)
rejected all 12 positive cases and all eight designated negatives safely.
[AA results](../benchmarks/phase-aa-results.json) pass all 12 positive
actual VM checks and eight safe rejections. The unchanged broader X diagnostic
now succeeds on 19 of 24 authored intended outcomes (15 before AA), with
five rejected, six designated safety negatives rejected and no incorrect
accepted result. The inaccessible contrast example remains rejected.

### AB — local price arithmetic, counters and task lists

Everyday requests now use the existing checked exact arithmetic and local
state contracts without requiring the user to know component syntax:

- `Make a calculator for the price of 3 things at 19.50 each.` displays
  the exact supplied arithmetic result (58.5), not an invented shopping
  catalog or an editable general calculator. Nonnegative whole quantities
  0–1,000,000, numeric unit prices up to six decimals, and the bounded
  exact-arithmetic result range apply.
- `Build a counter starting at 0, with a button named "Add one". Each press
  should increase by 1.` creates a heading, separate live numeric value,
  and button with an explicit 1–1,000 increment/decrement. The existing
  named counter presentation and action contracts remain compatible.
- `I want a local to-do list. Add tasks and remove them.` reuses the
  bounded list component, starts empty, adds literal text and removes
  an identified item. No persistence, completion status or remote sync is
  implied; typed task-record declarations still use the custom record app.

The [frozen AB fixture](../benchmarks/phase-ab-local-actions.json) has 12
positive and eight negative cases. The [AA baseline](../benchmarks/phase-ab-baseline.json)
rejected eleven intended outcomes and incorrectly accepted one (missing
the explicitly named counter button); all eight negatives safely rejected.
[AB results](../benchmarks/phase-ab-results.json) pass all 12 exact VM
outcomes and eight safe negative cases. Benchmark event lookup now uses
a node's actual accessible label where present, matching the browser
renderer; the frozen fixtures are unchanged and the corrected observer
was used for both baseline and candidate. The broader X diagnostic now
succeeds on 22 of 24 authored intended outcomes, with two rejected
(including the inaccessible contrast case), six designated negatives
safely rejected and zero incorrect accepted results. This is development
coverage rather than a representative measurement of arbitrary English.

### Explicit local reveal (AC)

`A button "Reveal" that shows "Hello" when clicked, hide the text initially.`
creates a named local control and a literal message that is absent before the
first click. A repeated click keeps the same single message visible; no network,
remote storage, arbitrary script, or toggle behavior is implied. The compiler
checks initial state and both event outcomes using the real VM; rendered text
stays literal even when it resembles markup.

The [frozen AC diagnostic](../benchmarks/phase-ac-local-reveal.json) contains
12 intended outcomes and eight negatives. [Baseline](../benchmarks/phase-ac-baseline.json)
rejected all 12 intended outcomes and safely rejected the eight negatives.
[AC results](../benchmarks/phase-ac-results.json) pass 12/12 intended VM outcomes
and reject all eight negatives. The unchanged X authored development corpus
now passes 23/24 intended outcomes with one deliberate inaccessible-contrast
rejection and all six designated negatives safely rejected. These limited
authored diagnostics are not estimates of arbitrary English success.

### Broader realistic wording and composition (AD)

A fresh, preregistered [48-prompt development diagnostic](../benchmarks/phase-ad-realistic-prompts.json)
exposed serious generalization gaps beyond the previously exercised corpus. Its
[AC baseline](../benchmarks/phase-ad-baseline.json) had one exact success, 30
rejected intended outcomes and five incorrect accepted outcomes among 36;
all 12 designated negative cases rejected. This is an authored internal
stress test, not a representative estimate of actual users.

The compiler now requires literal quoted heading/paragraph content to be
fully accounted for. Unparsed instructions cannot be silently folded into
quoted display text. In an explicitly styled page, unquoted `text white`
means a foreground colour; `text "white"` still displays the literal word.
Contrasting foreground/background combinations are checked by the renderer;
`Background\nRed` works while explicit red with white text is rejected for
insufficient contrast, rather than silently substituting black.

A bounded composition parser consumes each complete visual atom, with
validated named page titles, headings, paragraph lines, explicit sections,
counted cards, colour and padding phrases and exact charts; separators are
only accepted if both clauses resolve. Supported price requests accept
quantity-first and price-first wording, keeping existing exact arithmetic
bounds and rejecting additional action tails. No remote action or runtime AI.

[Raw AD results](../benchmarks/phase-ad-results.json): 16 exact successes, 19
rejections and one strict observer mismatch. The chart in AD35 renders the
correct Jan/Feb/Mar data as 4.00/9.00/5.00, while the frozen observer expected
4/9/5. A separate test checks those exact displayed values without modifying
the frozen input or raw results: 17 semantically verified, no observed
silently incorrect accepted cases on this corpus. All 12 negative cases
remain rejected. The original X corpus remains 23/24 correct, one deliberate
contrast rejection and all six designated negative cases safe. The 19
remaining AD rejections include one intentionally inaccessible colour pair,
one new toggle capability, and many local interaction/record combinations
that still need work. Do not claim unrestricted English coverage.

### Composable local action wording (AE)

Flexible, completely parsed statements now support an explicit initial
counter and named increment/decrement button across sentences or semicolons;
local add/remove checklist, task list and to-do synonyms; one-shot reveal
wording in message-first order; and counted named tabs with supplied text and
explicit existing initial tab. Local counter, reveal and task-list atoms can
also be composed with a named visual page. The same typed, verified state
contracts are used; no persistence, external actions, arbitrary handlers or
new toggle behavior is inferred.

The [frozen AE diagnostic](../benchmarks/phase-ae-composable-actions.json)
[baseline](../benchmarks/phase-ae-baseline.json) rejected all 12 intended
outcomes, with eight negatives safely rejected. [AE results](../benchmarks/phase-ae-results.json)
verify all 12 exact initial and repeated-event outcomes, and all eight negatives
remain safely rejected. The unchanged broader [AD diagnostic observed at AE](../benchmarks/phase-ae-realistic-results.json)
now reports 24 exact successes, 11 rejected intended outcomes and the same
AD35 strict chart-format observer discrepancy independently verified as correct
(25 semantically verified out of 36 intended outcomes). All 12 designated
negatives safely reject; no other incorrect accepted output observed. This
remains a model-authored development set, not a generalization or user success
rate. Remaining gaps include flexible record declarations, dynamic formulas,
multiple explicitly named independent counters and the separate toggle behavior.

### Flexible local record wording (AF)

The typed local-collection grammar now understands named sheets, logs and
managers, a collection for/of a named subject, local “keep track of” phrasing,
explicit field lists and “where I can enter” declarations. It accepts fully
bound action inflections and introducers, find-by/search aliases, explicit
aggregate wording, and declared columns that equal two existing typed fields
using a supported operator (including “multiplied by”). The existing exact
whole/money arithmetic, local edit/delete/search/date-range behavior, checked
field references, bounded row count and verification are unchanged. Unquoted
subject and derived-column boundaries reject unrelated operations; quoted
labels remain literal. A bare table is still a display table, not a record app.

The [frozen AF workflow diagnostic](../benchmarks/phase-af-flexible-records.json)
[baseline](../benchmarks/phase-af-baseline.json) produced 1 exact success of
12 intended examples, 11 rejections and eight safe negatives.
[AF results](../benchmarks/phase-af-results.json) verify 12/12 exact VM
workflows and all eight designated negatives remain rejected. Additional
checks cover deleted/edited values and invalid or external action tails.
The unchanged [broader AD corpus at AF](../benchmarks/phase-af-realistic-results.json)
has 29 exact successes, six rejections and the same separate verified AD35
chart formatting mismatch (30 semantically verified out of 36 intended,
12/12 designated negatives safely rejected). Remaining gaps are dynamic
calculator fields, named independent counters, toggle and seeded attendance
behavior, plus deliberate low-contrast rejection. This is authored diagnostic
evidence, not an independent human-use accuracy measure or unrestricted English.

### Natural interactive calculator phrasing (AG)

The bounded calculator grammar now recognizes explicit order and discount
families, requires two distinct known inputs, supports alternate field order
and fully consumed calculation phrases, including product and explicit
multiplication. It selects the pre-existing checked local widgets, preserving
exact monetary arithmetic, bounded integer quantity and 0–100 percent
discount, and rejecting fractional-cent results requiring a rounding policy.
No arbitrary formulas, code execution, external calls or persistence.

[Prospective AG diagnostic](../benchmarks/phase-ag-dynamic-calculators.json):
[baseline](../benchmarks/phase-ag-baseline.json) rejected all eight intended
examples; [results](../benchmarks/phase-ag-results.json) verify eight of
eight exact interactive outcomes and all six negatives safely rejected.
[Unchanged broader AD observations](../benchmarks/phase-ag-realistic-results.json)
show 30 raw exact successes, four rejections, and two observer discrepancies:
the previously verified chart decimal formatting (AD35) and AD18, whose
stated intent is final discount price, correctly displayed by the existing
widget as “Final price: 90” rather than the frozen observer's “Total: 90”.
Additional tests verify the actual final price and rejection of external or
ambiguous operations. Thus 32/36 intended outcomes semantically verified,
all 12 negatives safely rejected. Remaining gaps include a deliberately
rejected low-contrast pair, named independent counters, seeded attendance
and toggle semantics. This diagnostic is model-authored, not user accuracy.

### Independent counters and seeded attendance (AH)

Explicit count declarations now bind two to four named independent counters
to distinct named local buttons with bounded signed initial values and steps.
All declared targets must receive at least one valid action, and an action
cannot refer to an unknown target. Counter labels can be quoted exact literals;
the actions are the existing typed counter transitions. Local attendance list,
sheet and tracker descriptions can specify literal student/person names before
or after a checkbox and present-count instruction. Names are distinct; each
checkbox starts false, updates independently and recomputes the count.

[AH diagnostic](../benchmarks/phase-ah-independent-controls.json)
[baseline](../benchmarks/phase-ah-baseline.json) rejected all eight intended
workflows; [results](../benchmarks/phase-ah-results.json) verify eight of eight
initial/repeated-event outcomes and all six negatives safely reject.
[Unchanged AD observations at AH](../benchmarks/phase-ah-realistic-results.json)
now have 32 raw exact successes, two rejections and two previously explained,
separately verified observer discrepancies (AD18 discount label and AD35
chart decimals), hence 34 of 36 semantically verified, all 12 designated
negatives safely rejected. The two remaining rejections are deliberate
inaccessible contrast and unsupported toggle. Model-authored diagnostics are
not general accuracy claims. No persistence, external effects or arbitrary
handlers are inferred.

### Reversible local visibility (AI)

A typed local-toggle component accepts an explicit named button, literal
message and initial hidden or visible state. It alternates a bounded Boolean
state on each click, removes hidden content from the view, and exposes an
optional validated Boolean expanded property as aria-expanded in both the
browser and disabled SSR fallback. Several independent toggles can coexist;
the earlier one-shot reveal remains idempotent and unchanged. Quoted message
markup is inert literal text, not HTML. This is visibility, not security or
secret storage, and never permits arbitrary execution, network or persistence.

The [prospective AI fixture](../benchmarks/phase-ai-visibility-toggle.json)
[baseline](../benchmarks/phase-ai-baseline.json) rejected all eight intended
examples. [AI results](../benchmarks/phase-ai-results.json) verify eight
of eight repeated local toggle workflows plus all six safe negatives.
[Unchanged AD diagnostic](../benchmarks/phase-ai-realistic-results.json)
has 33 exact successes, two separately verified observer discrepancies
(AD18 discount label, AD35 chart decimal formatting), and the one
deliberately rejected inaccessible contrast pair AD01. All 12 designated
negatives safely reject, and all 35 feasible intended outcomes are semantically
verified on this authored diagnostic. This is not a representative user
success rate or evidence of unrestricted natural-language understanding.
Fresh wider and independently authored tasks should drive further evaluation.

### Whole-prompt quantity relations (AJ, first generalization increment)

The frozen 40-prompt [fresh workflow suite](../benchmarks/phase-aj-fresh-workflows.json)
exposed a genuine gap: all 32 intended prompts were rejected by the prior
compiler, as were its eight designated negatives. The prior AD diagnostic
is not evidence of independent generalization.

A bounded, whole-prompt relational normalizer now extracts operand facts,
compatible units and rates, count factors and explicit result relations.
It emits exact existing arithmetic expression trees, not precomputed display
text. It verifies all tokens are consumed, preserves an explicit output
unit, refuses inconsistent periods, mixed units, duplicate fact names,
negative or zero-count denominators, over-range or inexact results and
external-action tails. Supported relation families are named cost totals,
rate × count with matching periods, equal bill splits and proportion-to-percent.
It does not infer missing amounts, change units, round repeating decimals,
understand arbitrary noun vocabulary or parse arbitrary narrative.

[Quantity scenarios](../benchmarks/phase-aj-quantity-relations.json)
were frozen before implementation; the [baseline](../benchmarks/phase-aj-quantity-baseline.json)
rejected all 14 intended prompts and all 12 negative controls.
The [candidate results](../benchmarks/phase-aj-quantity-results.json)
verify all 14 intended numeric results and all 12 negative rejections;
[original workflow observations](../benchmarks/phase-aj-workflow-results.json)
verify AJ05–08 while 28 intended prompts remain rejected, with eight
negative controls rejected. The fresh set is model-authored and is now a
development diagnostic, not a measurement of user accuracy.

### Static page sentence roles (AK)

The prospective [content-role fixture](../benchmarks/phase-ak-content-roles.json)
tests 12 ordinary page requests and 12 negative controls. Its [baseline](../benchmarks/phase-ak-baseline.json)
found zero correct intended outputs, 11 rejections, and one incorrect accepted
view that put multiple section instructions inside a heading. One negative
request was misleadingly accepted: its upload instruction became visible
paragraph text; no upload or network effect occurred.

The bounded static-page role normalizer recognizes explicit page context,
title, heading, subheading, paragraph, named section and typed styling.
It segments unquoted sentence boundaries and structural content connectors,
associates each named section with its literal body, preserves substantive
punctuation, and reuses existing strict color, layout, contrast, and bounds
validation. The page topic is context rather than generated copy. It does
not invent content, infer an interactive application, publish a site, or
execute arbitrary instructions. A separately phrased external action must
not be absorbed into unquoted content; exact quoted text remains literal.

[AK results](../benchmarks/phase-ak-results.json) verify all 12 intended
views, all 12 designated negative rejections and the prior absorbed-action
case. [Original broader workflow observations](../benchmarks/phase-ak-workflow-results.json)
now verify five of 32 first prompts (AJ01 and AJ05–08), with all eight
negative controls rejected. This is an authored diagnostic, not an estimate
of overall English accuracy.

### AL: named local calculator roles
The [prospective 24-case fixture](../benchmarks/phase-al-calculator-roles.json)
was frozen before the new grammar. The [unchanged baseline](../benchmarks/phase-al-baseline.json)
rejected all 12 intended and all 12 negative scenarios. A bounded full-clause
planner now binds named editable operands to a typed sum, difference, product,
equal share, fixed percentage or compatible-unit conversion. Each change
recomputes an actual local result; the independent view verifier checks field
identity, state isolation, invalid input and recovery. Inputs support 1–6 whole
digits and at most three decimal digits, nonnegative; a result can be negative
for differences. Fixed tax/discount rates are 0–100% with two decimal places.
Split requires positive whole people; a quotient beyond six exact decimal
places is reported rather than rounded. Integer-scaled arithmetic avoids
floating-point value loss; conversion is restricted to compatible length
or mass units. No inferred network, uploaded measurements, card charges,
arbitrary formula code or silently ignored action tails.

[Scoped results](../benchmarks/phase-al-results.json): 12/12 intended
interactive workflows, 12/12 negative rejections; larger exact-numeric bounds
and invalid recovery are separately tested. [Original workflow diagnostic](../benchmarks/phase-al-workflow-results.json)
now 9/32 intended outcomes, 8/8 negative rejections. These are development
examples, not a measure of unrestricted English accuracy.

### AM: editable records with named roles
[The 24 frozen natural-language scenarios](../benchmarks/phase-am-record-roles.json)
were measured against the [unchanged baseline](../benchmarks/phase-am-baseline.json):
all 12 intended requests rejected, as did all 12 negative requests.
Compositional sentence/field roles now bind a local record collection to the
existing typed record engine. Explicit labels and common unambiguous field
roles (date, amount, whole count, and checked status) yield editable records;
search by a person name resolves only a unique declared person field, and
numeric sorting binds a named field. Conditional count and sum bind an explicit
checkbox (no totals over unknown fields). Average uses committed numeric rows;
no rows displays No records, and non-exact division explicitly displays
rounding to two decimals (nearest-even). The separate verifier calculates
expected aggregates from committed row values, including after edit/removal.
All state is local to the current app session, with no inferred persistence
or external access. Unsupported tails reject rather than being silently used
as fields. Additional typed-schema and existing record paths remain supported.

[Measured outcomes](../benchmarks/phase-am-results.json): 12/12 scoped intended
workflows with real typed events and table/state observations; 12/12 negative
rejections. [Original diagnostic](../benchmarks/phase-am-workflow-results.json)
15/32 intended and 8/8 negative rejections. Model-authored development examples,
not unrestricted-English accuracy.

### AN: explicit local interaction roles
The [24 frozen examples](../benchmarks/phase-an-interaction-roles.json)
initially returned [0/12 intended and 12/12 negative rejections](../benchmarks/phase-an-baseline.json).
Fully matched declarative interaction clauses now bind literal identities and
explicit role references to existing named reveal toggles, independent
counters, checkbox counts and tab modules. Declared cardinalities and
distinct controls must agree; tab body declarations may be reordered, but
the selected tab must exist. New typed two-sided card and quiz contracts
generate local Alpha state and event handlers; exactly one card side is
rendered, and feedback is replaced based on a declared choice rather than
an inferred answer. Every event is checked against independent expected
state and view; all state is local to the current run. Unspecified actions,
contradictory references, arbitrary JavaScript and external effects are
not inferred. Explicit literal content and supported bounded English patterns
are required; this does not implement arbitrary natural language.
[Scoped semantic observations](../benchmarks/phase-an-results.json):
12/12 intended workflows, 12/12 negatives rejected; additional bounded
cardinality and reordered association tests. The unchanged [original
workflow diagnostic](../benchmarks/phase-an-workflow-results.json)
now has 21/32 intended outcomes and all eight designated negatives rejected.
These model-authored examples are development tests, not representative
English accuracy measurements.
