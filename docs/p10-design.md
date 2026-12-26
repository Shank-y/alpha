# Alpha P10 — design brief (26 Dec 2026)

Prakshat's goal: an AI that encounters Alpha for the first time should easily
find the exact capability it needs after reading a small guide. It should not
need to guess syntax, scan a large vocabulary or repeatedly read all documents.
Even a repeatable 10% improvement in total AI development cost is worth testing.
This is a design target, not a measured achievement.

## Approach

1. A short AI entry guide describes the two authoring formats, capability
   discovery, the compiler and validation/edit workflow. Avoid loading the full
   manual when a small section is enough.
2. A shallow hierarchical capability tree divides work into meaningful tasks:
   e.g. Core → Data → Collections or Host → Files → Read. For web, Page →
   Components → Header or Navigation. Core and the existing web grammar are
   separate; do not claim unsupported combined UI + runtime features.
3. Give each branch and leaf a **stable Alpha address** (illustrative example:
   `HOST.FILE.READ_TEXT`), directly retrievable by ID. These addresses are not
   AI token IDs or embedding vector positions. They work across models and
   should stay stable as the catalog grows. Cross-link related branches and
   introduce aliases without silently reassigning old IDs.
4. Allow optional exact search/keywords to find an address; embeddings may assist
   with discovery, but do not depend on a specific model's representation.
   Search returns only bounded candidate summaries, then inspection returns the
   exact operation name, arity, types, required imports/permissions, a valid
   example and relevant constraints. Prefer a few lookups to a very deep tree.
5. Return structured deterministic compiler diagnostics. Reject invented
   capabilities and invalid parameters. Use the compact semantic model and
   fingerprinted patches to modify only what needs changing. Provide small
   known-good recipes for common workflows rather than generated guesswork.

## Acceptance and benchmark

Use fictional tasks spanning calculations, collection processing, authorized
file/API/database automation and basic static web pages. Test a newcomer agent
with only the quick guide: discover, inspect, author, validate, patch and run the
same program. Record accuracy, hallucinated operation count, lookup depth,
context + output + tool-result + retry tokens and time. Compare with the same
model doing comparable tasks in English Alpha, compact Alpha, Python or JS.
A flat search remains useful when the relevant branch is unclear. P10 should
make the workflow usable; P12 is the formal comparative measurement. No
performance or savings claim until measured under matched conditions.

## Implementation status

P10 v0.7 implements this brief with a stable address directory, bounded lexical
search, checked source/compact examples, structured validation, safe patch output
and deterministic newcomer-client tests. See [the executable workflow](ai-discovery.md).
The 10% target remains a benchmark hypothesis, not a result. A real independent
AI comparison remains for P12.
