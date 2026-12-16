# P010.4 — Distribution readiness disposition

Decision: BLOCKED (internal audit only). Scope: frozen P008 package artifacts 16857644345 and 16858296275; accepted app dfc26332c9934bc8fd761e3bb1a03fd6e092e85a. Evidence: [P010.4b.1](evidence/P010.4b.1-remediation.md); [P010.4b.2 independently checked original artifacts](evidence/P010.4b.2-final-audit.md).

| Gate | State | Required next evidence |
|---|---|---|
| P008/P009 technical verification | PASS | Preserve original bytes |
| P010.1 inventory, P010.2 scan execution, P010.3c notice and graph technical acceptance | PASS | Preserve exact-head evidence |
| P010.4 original recovery execution | PASS | 18 candidates, independent upstream text hashes reconciled |
| P010.4b.2 corrected recovery, CI and matrix | PASS | Original head baa0569, six exact-head job logs PASS, 4 original audit ZIPs rehashed/CRC PASS, 274 CSV rows rehashed; no legal clearance implied |
| hexf-parse 0.2.1 | OPEN | Source/CC0 declaration corroborated, exact separate text absent |
| iced_tiny_skia 0.14.1 | OPEN | Exact revision inaccessible; authenticated provenance required |
| Third-party license alternatives / full terms | REVIEW_REQUIRED | Review per identity; no branch selected |
| Embedded fonts and other resources | REVIEW_REQUIRED | 5/5 recorded positive original-binary font spans independently verified; 11 resource identities and 37 records remain under review, Iced Icons glyph provenance unresolved; no-match does not prove exclusion |
| Root authorization | BLOCKED | Owner decision, not selected here |
| RustSec | REVIEW_REQUIRED | lru feature graph excluded; ttf-parser active, maintenance risk; no historical binary reachability proof |
| Native dependency/yank/signing/attestation | REVIEW_REQUIRED | Separate evidence |
| Actual operator/provider/physical performance | DEFERRED | No fabricated results or request to repeat |
| Public distribution | BLOCKED | All applicable gates and authorization |

P010.4b.2: six original CI jobs PASS at run attempt 1 (Build 49698254926, Notice/Feature 49698254914, Recovery 49698254920); 8/8 targeted and 13/13 notice regression groups PASS; 392 Rust tests per OS PASS. Original P008 package artifact IDs 16857644345 and 16858296275 rehashed with valid outer ZIP CRC, inner package SHA-256 and complete MANIFEST file hashes. Of 20 upstream recovery identities, 18 have original exact-revision text candidates (not necessarily complete terms), hexf remains source/CC0 declaration corroborated but named text OPEN, and iced_tiny_skia exact commit OPEN (Git remote not our ref and REST 422). All 274 matrix rows remain NOT_SELECTED/NOT_ESTABLISHED. Full original-resource negative-byte-search independent replay and complete per-glyph licensing remain REVIEW_REQUIRED. Source commits for upstream samples are recorded, but not all 76 samples were independently re-fetched. No local Rust compilation was performed; CI logs are directly inspected evidence. Documentation-only commits after original exact-head require their own CI check.

This report is a readiness decision, not a release approval or legal opinion. No source or Cargo.lock changes, package rebuild, master merge or release.
