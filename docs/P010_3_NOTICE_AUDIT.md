# P010.3 — Third-party license material and feature audit

Status: NOTICE_COLLECTION_TECHNICAL_PASS / FEATURE_PARSER_TECHNICAL_PASS / NOTICE_CLEARANCE_NOT_ESTABLISHED / SECURITY_REVIEW_REQUIRED / DISTRIBUTION_BLOCKED.

Base evidence commit `1e42d233a10b30776cf64fe01571e93626a0bacb`, previous audit exact `73d8fdfa33e3ebec9ed6e058f76fdd31d790e8c9`. P010.2 audit execution PASS, not a security clearance. Root license not declared; no selection of project license or license alternatives. Original packages 16857644345 and 16858296275 from 49496358146 attempt 1 and all eight frozen Git source pins stay unchanged.

## Acceptance scope

- Reuse the pinned P009 package verifier and P010 inventory; parse canonical Cargo.lock. CI fetches actual upstream registry crate archives via cargo fetch --locked and independently rehashes each of the 274 inventory registry crates against its locked SHA-256. No source build for this audit. The local environment cannot resolve static.crates.io and has no cargo; full upstream file collection and native feature resolution must be evidenced by CI.
- Enumerate named LICENSE/NOTICE/COPYING/COPYRIGHT/OFL/PATENTS/UNLICENSE/third-party candidates and declared license-file paths within verified crate tar streams; reject traversal/duplicate paths and checksum mismatch; do not extract symlinks or follow them. Record nonregular/oversize and missing or discrepant evidence rather than claiming complete clearance. Preserve original text bytes and Cargo.toml in content-addressed blobs with a per-identity index. Deduplication never loses original path attribution. A named file can be a reference, not a license grant. Review source headers, nested assets, actual license terms and dependencies beyond the inventory separately. Not a complete SBOM.
- Produce machine-readable notice-index.json, license-obligation-matrix.csv, raw indexed text/manifest blobs and README in a private CI artifact. Matrix records review categories, not legal conclusions; every identity remains NOT_ESTABLISHED and OR alternatives remain NOT_SELECTED. Missing files and flags are review findings, not a reason to invent a license. Verify all indexed bytes and refuse unindexed blobs.
- Native Windows/Linux CI runs exact P008 rustc/cargo versions (1.100.1, full version text compared with original BUILD.json), locked offline cargo metadata and tree for normal, normal+build and normal+build+dev edges; save features and inverse paths for lru 0.16.4 and ttf-parser 0.25.1. Distinguish resolved graph membership from historical compiled/linked code and actual execution. Keep both RustSec findings open pending relevant code path and mitigation review. No exploit reproduction, dependency change or app rebuild.
- Resolve five mutable upstream action refs to full commit SHA; replace 58 references in nine historical workflow files on this candidate branch only. Exact line mapping in [pin evidence](evidence/p0103-action-pins.json). The four already-used pins match P010.2; download-artifact v4 resolves to d3f86a106a0bac45b974a628896c90dbdf5c8093. All five upstream commit API responses reported verified commits. Preserve workflow behavior, triggers, permissions and historical runs; no historical benchmark or UAT rerun. Verify zero mutable literal refs in current tree. This is not action code attestation; mutable runner/OS/toolchain infrastructure and older checkout credential practices remain review items.
- After exact-head ordinary CI and three dedicated audit jobs finish, download original artifact ZIPs separately and independently rehash and validate all rows/text bytes/feature reports against the pins. Only then mark collection/graph execution PASS. Legal obligation review, root authorization, actual UAT, security findings and release remain blocked until independently dispositioned.

## Next

P010.3b independent collection acceptance and manual license text/exception/asset review. Do not modify frozen app or Cargo.lock, rebuild accepted packages, merge master, or release.

## First workflow repair

[Failure evidence](evidence/P010.3-first-workflow-failure.md): run 49594105493 failed before any job, identified unsupported runner context at job env; corrected step-local CARGO_HOME. Full new exact-head CI required. Previous evidence commit CI 49592403535 completed 2/2 PASS, 392 tests/OS.

## P010.3b independent review

[Audit evidence](evidence/P010.3b-audit-3c847d2.md): original exact head CI 5/5 PASS; 274 identities, 496 unique blobs, 274 CSV records independently reconciled; 20 missing-text and 11 resource-review identities. Native graph lru absent and ttf-parser present for both targets; actual Linux ANSI marker contamination repaired and replayed against six real archived trees. New full CI and independent fresh artifact review required. No P010.4 final readiness claim until corrected technical acceptance.

P010.3c corrected artifact verification complete; see [P010.4a evidence](evidence/P010.4a-recovery.md).
