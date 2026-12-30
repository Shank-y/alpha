# Broad everyday-prompt diagnostic (phase X)

This corpus was authored prospectively after the W candidate, before running
the new diagnostic or altering the compiler. It includes 24 intended local
outcomes across six domains and six rejection/ambiguity cases. It is not an
independent human study or a representative statistical sample.

Each case compiles natural language, builds an actual checked Rust VM app,
and tests specified view nodes, properties, and control events. Labels used
in event assertions are the expected controls; a different but equivalent
interaction may require separate manual review. A rejection is not success
for a valid request; an incorrect compiled result is distinct from rejection.
Unexpected acceptance of a negative prompt is a language-boundary defect,
not proof that an external action happened. The diagnostic intentionally
records gaps without failing on them; any repaired capability gets its own
strict regression and browser tests.

Run:
```sh
cargo test --locked --features browser --test natural_intent_benchmark phase_x_broad_holdout -- --nocapture
```

Fixture SHA-256: b02e781639c2d35aec027640a120964d02428f1ad6b1bbb94b6260650276b1f2.
