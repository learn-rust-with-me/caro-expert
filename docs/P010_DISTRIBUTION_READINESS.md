# P010 — Independent distribution-readiness audit

Status: P009_REMAINING_UAT_DEFERRED / P010.1_INVENTORY_TECHNICAL_PASS / P010.2_AUDIT_EXECUTION_PASS / SECURITY_REVIEW_REQUIRED / P010.3C_TECHNICAL_PASS / P010.4B2_TECHNICAL_AUDIT_PASS / P010.4C_STATIC_PROVENANCE_PASS_WITH_OPEN_RIGHTS / P010.4D_STATIC_REPLAY_ACCEPTED / P010.4E_NATIVE_STATIC_AUDIT_ACCEPTED / P010.4F_RELOCATION_AND_SCAN_ACCEPTED / DISTRIBUTION_BLOCKED.

The user explicitly deferred further operator steps on 2026-12-15. P008.2b package technical PASS and P009.2b harness technical PASS remain valid; actual Windows process evidence is retained, not equivalent to GUI UAT. All unexecuted operator, provider, performance and profiling gates remain deferred/unverified. P010 is the next independent technical plan selected from the existing P008/P009 license and distribution blockers; not an authorization to distribute.

## P010.1: Frozen dependency inventory

Scope: exact accepted application `dfc26332c9934bc8fd761e3bb1a03fd6e092e85a`, package run 49496358146 attempt 1, packaging head `53dbe31517e7b5b7e60859946e7fe6a073b27f91`. No changes to application, Cargo.lock, package bytes, master or release. Reuse original artifacts 16857644345 and 16858296275.

- Verify both original packages using the previously accepted P009 package verifier; no binary launch.
- Parse raw canonical Cargo.lock, verify all eight frozen source digests, compare exact dependency identities (name/version/source), reject inconsistent shared metadata and duplicate rows. Inventory includes root app and is not a complete binary SBOM.
- Preserve exact reported license strings without silently selecting OR branches, interpreting legacy slash expressions as valid SPDX, or claiming obligations satisfied.
- Produce a per-identity report with platform membership and review flags. All notice reviews remain NOT_RUN; release status must stay BLOCKED.
- Dedicated Linux audit workflow plus ordinary locked Windows/Linux CI; inspect full exact-head logs and independently download/hash the inventory artifact. Local report uses the previously independently verified P008 lock identity extraction; CI will reparse raw canonical Git lock bytes.

P010.1 exact-head final acceptance: [evidence](evidence/P010.1-final-ea66bd9.md) and [machine-readable summary](evidence/p010-ea66bd9/final.json). Both workflows and 3/3 jobs PASS; independently verified original artifact bytes and identities.

## P010.2: Security and provenance audit

After P010.1 exact-head acceptance, run a dated RustSec advisory scan against the exact frozen lock; record scanner version, advisory DB revision, full machine-readable results, and separate affected, informational and unverified items. Check crate source provenance, native runtime dependency inventory and CI action pins. Do not silently ignore or fix findings by modifying the frozen dependency lock; isolate any justified remediation on a new candidate. An advisory scan is not a proof of absence of vulnerabilities.

P010.2 candidate workflow: `.github/workflows/p010-security.yml`. Scanner cargo-audit 0.23.0 (upstream release 2026-11-10); RustSec advisory DB pinned to `e38d1f9528843c0beafa140dfd9f646e74728dec` (2026-12-15). No advisory ignores, target/severity filters, or lock changes. Verify all 370 downloaded registry crate archive SHA-256 values versus frozen Cargo.lock; static imports and ELF version requirements from exact original binaries, never launch. Preserve full scanner JSON, stderr, scanner version/digest, DB revision, source/registry and CI static reports; findings require disposition rather than an automatic security PASS. The scan is time-scoped; historical build attestations, clean-machine dynamic closure, system package vulnerability scan, license/notice review, complete yanked-status verification and all deferred actual UAT are unverified. No original package rebuild.

P010.2 final exact-head acceptance: [final evidence](evidence/P010.2-final-73d8fdf.md) and [machine-readable summary](evidence/p010-73d8fdf/final.json). Audit execution PASS, all 370 registry checksums matched in CI, independent full lock/report and package verification PASS. RustSec snapshot: zero vulnerability-class entries, two unresolved informational findings (ttf-parser unmaintained, lru unsound); both are present in the two inventories, actual compiled feature reachability is NOT_ESTABLISHED. Preserve frozen application, lock and package bytes. Follow-up: feature-specific dependency graph and remediation feasibility, remaining 58 mutable workflow refs, registry yank and native-system advisory checks. No unverified security clearance. P010.3 may independently collect and review notice material without claiming distribution eligibility.

## P010.3: License and notice review

Review actual upstream license/notice files and bundled resources for each potentially distributed dependency; decide and document applicable license branches and required notices. The project owner must choose the root project license or other distribution authorization. Do not invent a license, choose GPL alternatives automatically, or assume metadata alone proves clearance. Build a notice bundle only after verifying source material and scope.

P010.3 implementation: [protocol](P010_3_NOTICE_AUDIT.md), tools/p010-notices.py and .github/workflows/p010-notices.yml. Collect original locked archive legal-text candidates (274 registry identities) and immutable content index, obligation-review matrix, native feature trees for two unresolved RustSec advisories; use P008 builder version, no app build. Full SHA ref hardening replaces 58 occurrences on candidate only. CI and independent verification pending. No legal clearance implied.

P010.3b original artifact technical notice collection verification complete: [audit evidence](evidence/P010.3b-audit-3c847d2.md). Feature-report parser defect reproduced and corrected, six archived-tree local replays passed. Native feature exclusion evidence for lru and selected ttf-parser are not historical binary proof. 20 missing-text identities and 11 resource-review identities remain open. Corrected CI and fresh artifact acceptance required, no unconditional legal or security clearance.

## P010.4: Readiness disposition

Internal audit may finish even while actual runtime and profiling are deferred; public distribution, signing and release remain blocked until the outstanding gates and owner authorization are satisfied. Preserve all original evidence and distinguish PASS, BLOCKED, DEFERRED, and NOT_RUN. Do not merge master or release.

[Local inventory evidence](evidence/P010.1-local-inventory.md)

P010.3 initial workflow-definition repair: [evidence](evidence/P010.3-first-workflow-failure.md). No actual collection claim until corrected run is verified.

## P010.4a recovery candidate

See [evidence and scope](evidence/P010.4a-recovery.md). P010.3c technical acceptance complete; actual upstream recovery and resource obligations remain open. Distribution BLOCKED.

## P010.4b.1 targeted remediation

[Evidence](evidence/P010.4b.1-remediation.md) and [readiness report](P010_4_READINESS_REPORT.md). Original recovery execution PASS, 18/20 text candidates rehashed against exact upstream paths; hexf source/declaration corroborated but named text missing; iced_tiny_skia commit inaccessible. Five exact binary-font memberships confirmed. Corrected recovery and full-resource byte-search CI pending. No legal clearance, distribution BLOCKED.

## P010.4b.2 final technical acceptance and transition to P010.4c

[Independent evidence](evidence/P010.4b.2-final-audit.md) · [readiness report](P010_4_READINESS_REPORT.md). The frozen exact-head `baa0569ecbbcd867c493c8845a49bd8e36b53f41` passed all six GitHub Actions jobs (three workflows, run attempt 1), 8/8 targeted and 13/13 notice regression groups, and 392/392 Rust tests on each OS. Four original current-workflow artifact ZIPs and both historical accepted P008 package artifact ZIPs were downloaded, rehashed and CRC-checked; all ten original package manifest file hashes matched. Full-byte-span SHA-256 confirms all five previously verified font inclusions at their exact offsets. The 274-row obligation CSV digest is `93dcd2ea11de50511a3ab8846a9aad34e8522b70c1141d1521fae91865291c90`; no license alternative is selected or legally cleared.

Outstanding: `hexf-parse` has exact source and CC0 declaration but no separate named legal text; `iced_tiny_skia` exact revision is inaccessible (HTTP 422); Iced Icons includes Fontello-origin glyphs with no per-glyph manifest/license; Fira Sans/Cantarell notices and other original resources require obligation review. Historical binary reachability for lru remains unproven; ttf-parser maintenance warning remains REVIEW_REQUIRED. Native OS closure, yanked versions, license authorization, signing/attestation and actual deferred UAT are not established. **P010.4b.2 technical audit accepted as scoped; public distribution BLOCKED.** Parent commit passed CI; documentation commit is not itself a new original-artifact acceptance. No source, Cargo.lock, original P008 package, engine configuration or default worker changes.

### P010.4c next: Fontello glyph provenance and remaining obligation closure

Recover an exact Iced-Icons Fontello configuration, original icon-set origins and individual glyph copyright/attribution/license conditions before distribution. Independently investigate exact upstream `iced_tiny_skia` revision and source-declared `hexf-parse` legal terms without substituting versions or generic texts. Complete 37-resource production/test/example inclusion disposition with actual linked-binary evidence or explicit REVIEW_REQUIRED, native imports and font notices, and a 274-identity clearance/exception ledger reviewed by an authorized owner. Separate technical pass from legal clearance. Never invent a root license, waive real-runtime gates, merge main/master or release.

## P010.4c — Glyph provenance and native static evidence (2026-12-16)

[Independent detailed evidence](evidence/P010.4c-provenance-audit.md) · [readiness disposition](P010_4_READINESS_REPORT.md). Verified documentation parent head `22aa0071b1e7d293d1ad2f7ebc4d80ef8b585d72` with ordinary exact-head GitHub Actions run `49706185946` attempt 1, 2/2 jobs PASS (Windows/Linux 392 Rust tests per OS). This CI does not imply P010 legal clearance.

At the exact Iced upstream `0.14.0` tag, `graphics/fonts/Iced-Icons.ttf` has Git blob `f6b5a4edf585e8118f8fd28644719be0beacb1a7` (5700 bytes). Hashing `blob 5700\\0` and the 5700 actual bytes independently extracted from original P008 Windows binary at offset `5636224` proves equality to that source Git blob; Unicode cmap shows seven glyph codepoints. The upstream renderer unconditionally includes the font via `include_bytes!`. The actual Fontello per-glyph author/license mapping and generated config/license archive remain OPEN; MIT of Iced cannot automatically cover external icon glyphs.

Rechecked CRC, sidecars, the ten original manifest member hashes, five positive full-byte-span asset matches, and 274 original unique obligation records; 11 source packages contribute 37 tracked resource records (11 paths named test/example, still not proof of exclusion). The 69 negative full-resource comparisons are original-CI reported but not independently re-run with all original crate asset bytes locally. ELF DT_NEEDED and version requirements (max GLIBC_2.39), Windows PE DLL imports (including VCRUNTIME140.dll), and import-library build-input role were inspected without executing binaries. Native dynamic and licensing closure remain REVIEW_REQUIRED.

hexf source identity and CC0 declaration remain corroborated; official CC0 standard legal code located, but no named legal file in the exact revision. iced_tiny_skia exact revision remains inaccessible (Git ref failure, API 422). 274-row local enriched obligation ledger keeps all license selections NOT_SELECTED, clearances NOT_ESTABLISHED, and exceptions NOT_AUTHORIZED. lru 0.16.4 historical reachability and active ttf-parser 0.25.1 maintenance status remain REVIEW_REQUIRED. Root authorization remains NOT_DECLARED. **P010.4c static technical findings accepted as scoped, license/provenance closure remains OPEN and distribution BLOCKED.**

### P010.4d — Source-of-Glyph License, Runtime Native Closure and Owner Decision

Next: recover the **original** source-license/attribution mapping for seven Iced Icons glyphs, independently corroborate CC0/hexf and inaccessible iced_tiny_skia source history without inventing substitutes, resolve ring compiled-object and Windows import-library attribution plus font OFL notices, and document actual native dependency closure on eligible Windows/Linux operator hosts. Preserve the exact 274-by-37 evidence matrix with explicit remaining gaps and require the authorized owner to decide project root and any license alternatives separately. Do not repeat deferred operator P009.3 or profiling P006.8c, change frozen application/lock/packages, merge or release.

## P010.4d — Static replay accepted, distribution BLOCKED

At `c6bad67bff3510daa42ec3b4b3991c3c9efdb69c` both [ordinary CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49711537777) and [independent audit](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49711537947) succeeded, attempt 1. All 74 resource comparisons replayed. Two Linux Fiat symbol bodies match the locked assembly with branch protection. GLIBC_2.39 is weak, with a highest global GLIBC reference of 2.35. The existing Windows review host resolved 282 direct imports. No clean-machine acceptance. Six Font Awesome catalog candidates and one Iced logo candidate have measured outline support. Rights remain OPEN. No yanked entries among 370 registry records at collection. Legal clearance NOT_ESTABLISHED, security REVIEW_REQUIRED.

[Evidence](evidence/P010.4d-static-audit.md) · [274 obligations](evidence/p0104d/obligations.csv) · [37 resources](evidence/p0104d/resources.csv) · [Next P010.4e](evidence/p0104d/continue.md)

## P010.4e — Static audit accepted, distribution BLOCKED

At `4ecb6abeb39a9b38541a47fc110206d7fca0b0c3`, [Windows and Linux CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49716091624) and [static inspection and verification](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49716091641) passed on attempt 1. The two original P008 packages and all 74 resource comparisons were verified. Of 108 ring executable sections, 35 match in full. Another 38 Linux and 12 Windows sections match only after excluding relocation fields. The exact Cantarell font and its upstream OFL text were located. Fira Sans terms and rights for all seven Iced glyphs remain OPEN. Host signatures do not establish clean runtime or security clearance. Legal clearance NOT_ESTABLISHED, security REVIEW_REQUIRED.

[Report](evidence/P010.4e-native-rights.md) · [CI and job logs](evidence/p0104e/ci.json) · [274 obligations](evidence/p0104e/obligations.csv) · [37 resources](evidence/p0104e/resources.csv) · [41 object candidates](evidence/p0104e/ring-notices.csv) · [Next P010.4f](evidence/p0104e/continue.md)

## P010.4f — Native references and full-lock review

**Static audit accepted. Public distribution BLOCKED.** Technical commit `d4a9e963bda9a09a4cb36e2d6b6d478f3efcb224` passed [CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49721948560) and [independent replay](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49721948557). The pinned [security scan](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49720581190) covered all 371 lock identities. Two informational warnings remain under review. No yanked records among 370 registry entries on 16 December 2026. The two original P008 packages, 74 resource comparisons and 108 ring sections were verified. Of 1,339 relocation fields, 1,280 address checks matched. For the other 59 only referenced constant bytes were confirmed. The Cantarell notice passed an offline text check. Fira's exact Iced introduction is known. Seven glyph rights and distribution authorization remain open. Legal clearance NOT_ESTABLISHED. No UAT, merge or release.

[Report](evidence/P010.4f-target-audit.md) · [Run and job register](evidence/p0104f/ci.json) · [Security](evidence/p0104f/security.json) · [274 identities](evidence/p0104f/review.csv) · [Native checks](evidence/p0104f/relocations.csv) · [Next P010.4g](evidence/p0104f/continue.md)
