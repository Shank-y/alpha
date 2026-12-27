# Initial dependency audit — 2026-12-27

Source: RustSec advisory database, checked with cargo-audit 0.23.0 against
the candidate Cargo.lock. The scan is risk inventory, not proof that every
advisory is reachable through Alpha. No public rollout while this is unresolved.

| Locked dependency | Advisory IDs | Initial route |
|---|---|---|
| calamine 0.26.1 | RUSTSEC-2026-0628, RUSTSEC-2026-0436 | Patched reader (>=0.39.0) or constrain/replace import feature; verify XLSX and reject unsupported formats. |
| libsqlite3-sys 0.30.1 | RUSTSEC-2026-0459 | Update bundled SQLite via compatible rusqlite dependency to libsqlite3-sys >=0.39.0. |
| postgres-protocol 0.6.8 | RUSTSEC-2026-0179, RUSTSEC-2026-0180 | Update to >=0.6.12 and test real isolated PostgreSQL. |
| quick-xml 0.31.0 and 0.37.2 | RUSTSEC-2026-0194, RUSTSEC-2026-0195 | Update both locked versions to patched >=0.41.0 through parent dependencies or replace XML parsing paths. |
| rkyv 0.7.46 | RUSTSEC-2026-0235 | Check whether this optional/transitive feature is built; upgrade/remove if reachable. |
| tokio-postgres 0.7.13 | RUSTSEC-2026-0178 | Update to >=0.7.18, then test database paths. |
| zip 2.4.2 | RUSTSEC-2026-0548, RUSTSEC-2026-0545, RUSTSEC-2026-0367, RUSTSEC-2026-0368, RUSTSEC-2026-0369, RUSTSEC-2026-0429 | Upgrade to >=9.0.5 or replace restricted archive reading; examine extraction/encryption reachability and parent deps. |
| chrono 0.4.39 | RUSTSEC-2026-0543 (unmaintained warning) | Assess date implementation and maintenance risk. |
| tokio 1.43.0 | RUSTSEC-2025-0023, RUSTSEC-2026-0386 (unsound warnings) | Upgrade compatible runtime and run server checks. |

For each advisory, verify patched versions against the registry, exact enabled
feature tree and whether the vulnerable API is called. Update in testable
dependency batches, preserving compatible behavior. A justified, documented
non-reachable finding is not the same as a patched dependency. If security
updates require a newer Rust toolchain, explicitly revise the supported minimum
and CI instead of pinning vulnerable libraries merely to retain Rust 1.80.
Re-run audit on the exact release candidate and record all remaining risks.

Audit source: https://rustsec.org/advisories/


## Remediation checkpoint

- Replaced old dependency pins with calamine 0.39.0, zip 9.1.0, quick-xml
  0.42.0, rust_xlsxwriter 0.107.0, rusqlite 0.44.0 (bundled libsqlite3-sys
  0.41.0), postgres 0.19.15 (tokio-postgres 0.7.19, postgres-protocol 0.6.13),
  tokio 1.55.0 and rust_decimal 1.43.0 (old optional rkyv removed).
- Confirmed active server/browser dependency tree previously had no rkyv
  execution feature; lockfile was nevertheless upgraded to remove it.
- Alpha's workbook reader uses Xlsx only, scans bounded members by index and
  never calls archive extraction APIs. Upgrades were applied despite the
  narrower reachable paths of several original advisories. Added explicit
  rejection of encrypted/symlink/ambiguous archive entries.
- The patched workbook and SQLite packages require Rust 1.89, so the source
  build minimum and CI were updated to 1.89.0; the locked combined check
  passed using that exact toolchain.
- Re-scan against the same fetched RustSec database: zero vulnerability records,
  one maintenance warning (RUSTSEC-2026-0543 chrono). Chrono currently supplies
  deterministic date and RFC3339 operations with no system clock/timezone feature.
  Evaluate migration and preserve exact date semantics before marking the
  maintenance risk resolved. Do not treat this warning as an active vulnerability.

Further public release safety gates and hosted end-to-end checks are required.
