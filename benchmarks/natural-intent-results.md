# Natural English scenario benchmark – 30 Dec 2026

Fixed corpus of 56 scenarios, 50 ordinary build requests and six explicit safety/ambiguity negatives. Each ordinary request has observable view requirements and, where specified, real VM events. The corpus uses independently phrased scenarios rather than a cross-product of one template. It was authored by the development assistant and used to identify/fix gaps, so it is a development regression set, **not** an independent human blind holdout or a universal English-language accuracy claim. The baseline and candidate were run in separate Rust build directories against the identical final fixture.

Baseline: `cf26534e394768cc71a8fd47303e7622cf449e97` (pre-fix public beta). Candidate: ABIVRA E/F branch.

| Domain | Ordinary prompts | Baseline correct | Candidate correct | Candidate rejected | Candidate incorrect |
|---|---:|---:|---:|---:|---:|
| page | 12 | 2 | 12 | 0 | 0 |
| layout | 12 | 0 | 9 | 3 | 0 |
| interactive | 12 | 0 | 8 | 4 | 0 |
| module | 6 | 3 | 5 | 1 | 0 |
| data | 6 | 3 | 4 | 2 | 0 |
| terminology | 2 | 0 | 2 | 0 | 0 |
| **Total** | **50** | **8 (16%)** | **40 (80%)** | **10** | **0** |

All six negative cases were safely rejected in both versions. The baseline had three valid tasks that compiled but did not satisfy the specified observable checks, plus 39 explicit rejections. The candidate has ten rejected ordinary requests and no incorrect accepted case in this corpus. Completion is measured, not inferred from successful compilation.

## Remaining coverage gaps

The ten rejected prompts are:
- L08: Use a three column grid with six cards
- L09: Add navigation menu links Home and About
- L10: Put a search box labelled Search on the page
- I05: When I press the button Like, increase the count of likes
- I09: Add a checkbox named Done that toggles a completion indicator
- I10: Create a page with a timer that counts every second
- I12: Create a contact form with inputs Name and Email and a submit button
- M05: Build a to-do app where users add and delete tasks
- D02: Build a table with two rows Alice and Bob
- D05: Write an app that shows the total of 12 and 18

Next: implement capability families that resolve these gaps (not a special case for each sentence); then freeze another unseen set before the next changes. Test ambiguity, wrong output, multi-step interactions, typography, layout and data independently.

Reproduce: `cargo test --locked --features browser --test natural_intent_benchmark -- --nocapture`. Machine-readable results are in natural-intent-results.json.

Fixture SHA-256: `64bcd11406dcec8a98363ba95efa451a9f4628dde7e8609b9167c7975d6a7856`.
