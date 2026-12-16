# P010.4 — Distribution readiness disposition

Decision: BLOCKED (internal audit only). Scope: frozen P008 package artifacts 16857644345 and 16858296275; accepted app dfc26332c9934bc8fd761e3bb1a03fd6e092e85a. Evidence: [P010.4b.1](evidence/P010.4b.1-remediation.md).

| Gate | State | Required next evidence |
|---|---|---|
| P008/P009 technical verification | PASS | Preserve original bytes |
| P010.1 inventory, P010.2 scan execution, P010.3c notice and graph technical acceptance | PASS | Preserve exact-head evidence |
| P010.4 original recovery execution | PASS | 18 candidates, independent upstream text hashes reconciled |
| P010.4b.1 corrected recovery and matrix | CI_PENDING | Fresh CI and artifact verification |
| hexf-parse 0.2.1 | TEXT_MISSING | Source/CC0 declaration corroborated, exact separate text absent |
| iced_tiny_skia 0.14.1 | OPEN | Exact revision inaccessible; authenticated provenance required |
| Third-party license alternatives / full terms | REVIEW_REQUIRED | Review per identity; no branch selected |
| Embedded fonts and other resources | REVIEW_REQUIRED | 5 exact binary/font hits, verify font-specific notices; Iced Icons provenance unresolved; remaining assets not automatically excluded |
| Root authorization | NOT_DECLARED | Owner decision, not selected here |
| RustSec | REVIEW_REQUIRED | lru feature graph excluded; ttf-parser active, maintenance risk; no historical binary reachability proof |
| Native dependency/yank/signing/attestation | UNVERIFIED | Separate evidence |
| Actual operator/provider/physical performance | DEFERRED | No fabricated results or request to repeat |
| Public distribution | BLOCKED | All applicable gates and authorization |

This report is a readiness decision, not a release approval or legal opinion. No source or Cargo.lock changes, package rebuild, master merge or release.
