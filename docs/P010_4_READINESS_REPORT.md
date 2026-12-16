# P010.4 — Distribution readiness disposition

Decision: BLOCKED (internal audit only). Scope: frozen P008 package artifacts 16857644345 and 16858296275; accepted app dfc26332c9934bc8fd761e3bb1a03fd6e092e85a. Evidence: [P010.4b.1](evidence/P010.4b.1-remediation.md); [P010.4b.2](evidence/P010.4b.2-final-audit.md); [P010.4c font/native static audit](evidence/P010.4c-provenance-audit.md).

| Gate | State | Required next evidence |
|---|---|---|
| P008/P009 technical verification | PASS | Preserve original bytes |
| P010.1 inventory, P010.2 scan execution, P010.3c notice and graph technical acceptance | PASS | Preserve exact-head evidence |
| P010.4 original recovery execution | PASS | 18 candidates, independent upstream text hashes reconciled |
| P010.4b.2 corrected recovery, CI and matrix | PASS | Original head baa0569, six exact-head job logs PASS, 4 original audit ZIPs rehashed/CRC PASS, 274 CSV rows rehashed; no legal clearance implied |
| hexf-parse 0.2.1 | OPEN | Source/CC0 declaration corroborated, exact separate text absent |
| iced_tiny_skia 0.14.1 | OPEN | Exact revision inaccessible; authenticated provenance required |
| Third-party license alternatives / full terms | REVIEW_REQUIRED | Review per identity; no branch selected |
| Embedded fonts and other resources | REVIEW_REQUIRED | 5/5 full positive spans verified; exact Iced 0.14.0 font Git blob SHA-1 matched; 7/7 Unicode glyph codepoints identified with per-glyph copyright/license still OPEN; 37 asset records (11 test/example by pathname only); P010.4d independently replayed all 69 negative contiguous comparisons, transformed code remains in scope |
| P010.4e native code and font sources | STATIC_AUDIT_PASS | Cantarell terms located. Fira and glyph rights, complete native attribution and notice delivery remain open |
| P010.4f independent replay and security scan | TECHNICAL_PASS | 1,280 address comparisons and 59 content-only checks. Two active review items in the full-lock scan. Lyon, svg_fmt, icon and Fira terms require review |
| Root authorization | BLOCKED | Owner decision, not selected here |
| RustSec | REVIEW_REQUIRED | lru feature graph excluded; ttf-parser active, maintenance risk; no historical binary reachability proof |
| Native dependency/yank/signing/attestation | REVIEW_REQUIRED | P010.4e confirmed GLIBC_2.39 WEAK, local Windows provider signatures and 0/370 yanked at snapshot. Native rights, clean hosts, OS advisories, signing and attestation remain open |
| Actual operator/provider/physical performance | DEFERRED | No fabricated results or request to repeat |
| Public distribution | BLOCKED | All applicable gates and authorization |

P010.4b.2: six original CI jobs PASS at run attempt 1 (Build 49698254926, Notice/Feature 49698254914, Recovery 49698254920); 8/8 targeted and 13/13 notice regression groups PASS; 392 Rust tests per OS PASS. Original P008 package artifact IDs 16857644345 and 16858296275 rehashed with valid outer ZIP CRC, inner package SHA-256 and complete MANIFEST file hashes. Of 20 upstream recovery identities, 18 have original exact-revision text candidates (not necessarily complete terms), hexf remains source/CC0 declaration corroborated but named text OPEN, and iced_tiny_skia exact commit OPEN (Git remote not our ref and REST 422). All 274 matrix rows remain NOT_SELECTED/NOT_ESTABLISHED. Full original-resource negative-byte-search independent replay and complete per-glyph licensing remain REVIEW_REQUIRED. Source commits for upstream samples are recorded, but not all 76 samples were independently re-fetched. No local Rust compilation was performed; CI logs are directly inspected evidence. Documentation-only commits after original exact-head require their own CI check.

## P010.4c precise new static scope (2026-12-16)

- Documentation exact-head `22aa0071b1e7d293d1ad2f7ebc4d80ef8b585d72`: ordinary CI [49706185946](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49706185946) attempt 1 PASS, jobs `153115309928` (Windows) and `153115310381` (Linux), 392 Rust tests per OS. This is distinct from previous six-job P010.4b.2 acceptance. No new P010 recovery artifact for documentation head.
- Git tag `iced-rs/iced` `0.14.0` contains `graphics/fonts/Iced-Icons.ttf` with Git blob SHA-1 `f6b5a4edf585e8118f8fd28644719be0beacb1a7`; recomputed exact Git blob hash from original binary's 5700 contiguous bytes matches. Upstream `graphics/src/text.rs` unconditionally embeds it; seven Unicode glyph codepoints mapped. Missing original Fontello generated `config.json`/`LICENSE.txt` and precise glyph author/licensing remain OPEN.
- Independent review re-opened original P008 packages (CRC, sidecars, all ten manifest file hashes) and original recovery report, rehashed all five positive resource byte-spans. Native static imports examined directly: Linux `libgcc_s.so.1`, `libm.so.6`, `libc.so.6`, `ld-linux-x86-64.so.2`; highest GLIBC version observed `GLIBC_2.39`; Windows PE DLL names include `VCRUNTIME140.dll`. This is not a dynamic dependency closure.
- 37 resource-review records preserved, with eleven test/example path names only, and 69 negative byte match results not independently replayed from actual source archive bytes in this review. Ring code generation, native .lib role and font notices remain REVIEW_REQUIRED. The extended independent local 274-row obligation ledger has all legal choices NOT_SELECTED and clearances NOT_ESTABLISHED; see [P010.4c evidence](evidence/P010.4c-provenance-audit.md).
- hexf authoritative CC0 legal code available at Creative Commons, but no separately named exact-upstream legal file; not substituted into recovery. iced_tiny_skia commit still unresolved HTTP 422. Root authorization still BLOCKED. Public distribution still BLOCKED.

This report is a readiness decision, not a release approval or legal opinion. No source or Cargo.lock changes, package rebuild, master merge or release.

## P010.4d — Static replay accepted, distribution BLOCKED

At `c6bad67bff3510daa42ec3b4b3991c3c9efdb69c` both [ordinary CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49711537777) and [independent audit](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49711537947) succeeded, attempt 1. All 74 resource comparisons replayed. Two Linux Fiat symbol bodies match the locked assembly with branch protection. GLIBC_2.39 is weak, with a highest global GLIBC reference of 2.35. The existing Windows review host resolved 282 direct imports. No clean-machine acceptance. Six Font Awesome catalog candidates and one Iced logo candidate have measured outline support. Rights remain OPEN. No yanked entries among 370 registry records at collection. Legal clearance NOT_ESTABLISHED, security REVIEW_REQUIRED.

[Evidence](evidence/P010.4d-static-audit.md) · [274 obligations](evidence/p0104d/obligations.csv) · [37 resources](evidence/p0104d/resources.csv) · [Next P010.4e](evidence/p0104d/continue.md)

## P010.4e — Static audit accepted, distribution BLOCKED

At `4ecb6abeb39a9b38541a47fc110206d7fca0b0c3`, [Windows and Linux CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49716091624) and [static inspection and verification](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49716091641) passed on attempt 1. The two original P008 packages and all 74 resource comparisons were verified. Of 108 ring executable sections, 35 match in full. Another 38 Linux and 12 Windows sections match only after excluding relocation fields. The exact Cantarell font and its upstream OFL text were located. Fira Sans terms and rights for all seven Iced glyphs remain OPEN. Host signatures do not establish clean runtime or security clearance. Legal clearance NOT_ESTABLISHED, security REVIEW_REQUIRED.

[Report](evidence/P010.4e-native-rights.md) · [CI and job logs](evidence/p0104e/ci.json) · [274 obligations](evidence/p0104e/obligations.csv) · [37 resources](evidence/p0104e/resources.csv) · [41 object candidates](evidence/p0104e/ring-notices.csv) · [Next P010.4f](evidence/p0104e/continue.md)

## P010.4f — Native references and full-lock review

**Static audit accepted. Public distribution BLOCKED.** Technical commit `d4a9e963bda9a09a4cb36e2d6b6d478f3efcb224` passed [CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49721948560) and [independent replay](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49721948557). The pinned [security scan](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49720581190) covered all 371 lock identities. Two informational warnings remain under review. No yanked records among 370 registry entries on 16 December 2026. The two original P008 packages, 74 resource comparisons and 108 ring sections were verified. Of 1,339 relocation fields, 1,280 address checks matched. For the other 59 only referenced constant bytes were confirmed. The Cantarell notice passed an offline text check. Fira's exact Iced introduction is known. Seven glyph rights and distribution authorization remain open. Legal clearance NOT_ESTABLISHED. No UAT, merge or release.

[Report](evidence/P010.4f-target-audit.md) · [Run and job register](evidence/p0104f/ci.json) · [Security](evidence/p0104f/security.json) · [274 identities](evidence/p0104f/review.csv) · [Native checks](evidence/p0104f/relocations.csv) · [Next P010.4g](evidence/p0104f/continue.md)
