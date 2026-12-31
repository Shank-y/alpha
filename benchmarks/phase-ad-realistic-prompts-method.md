# AD realistic wording diagnostic

48 prospective prompts: 36 intended outcomes (including one explicit contrast
boundary and one new capability) and 12 designated negatives. Write these
before examining parser productions or changing implementation, based on ordinary
product-review use cases. This is a new model-authored diagnostic, not an
independent-human, statistical, or real-user sample. Keep all checks frozen.
Evaluate each with the existing VM semantic/event observer; separately report
exact correct, rejected, incorrect accepted and unsupported/unsafe acceptance.
For the red/white contrast boundary a safe rejection is a deliberate accessibility
limit, not equivalent to generating the requested result. Do not relax contrast
or host permissions to improve a score. A new capability is not a wording defect.
Use baseline results to identify cross-cutting issues and fix silent incorrect
acceptance first; do not claim full natural-language understanding from this set.
