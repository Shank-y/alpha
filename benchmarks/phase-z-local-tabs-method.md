# Prospective local content tabs diagnostic (phase Z)

Freeze 12 authored positive and eight negative requests before compiler
changes. The intended result is a deterministic local tab/button selector
with 2–12 distinct literal labels, a paragraph body for each and one
chosen initial tab (first in order if omitted). Two request forms are tested:
explicit label/body pairs and named labels followed by their individual
content declarations. Exact selection state, active disabled control, each
selected body and absence of unselected bodies are checked through actual
VM event dispatch. This does not claim complete ARIA tab semantics.
Literal text remains inert. No external navigation, remote submission,
storage, inferred body, extra content or execution is requested.

Prefer reusing the existing pre-authored MODULE.TABS app if its typed
configuration can safely express initial selection; do not duplicate
functionality or silently grant host permissions. The diagnostic is an
authored targeted measure, not an independent-user study or population
estimate. Unexpected negative acceptance is a language-boundary concern,
not proof of an external action.

Run `cargo test --locked --features browser --test natural_intent_benchmark phase_z_local_tabs_diagnostic -- --nocapture`.
