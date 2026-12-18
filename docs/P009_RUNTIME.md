# P009 — Package-pinned runtime operator acceptance

Status: P008_PACKAGE_TECHNICAL_PASS / P009_HARNESS_TECHNICAL_PASS / REMAINING_OPERATOR_UAT_DEFERRED / LINUX_ACTUAL_UAT_NOT_RUN.

P008 tested packaging head `53dbe31517e7b5b7e60859946e7fe6a073b27f91`, run 49496358146 attempt 1, accepted app `dfc26332c9934bc8fd761e3bb1a03fd6e092e85a`. The operator harness only uses these immutable accepted original Actions ZIP bytes, never rebuilds or downloads a different candidate. Internal authorized testing only. No root LICENSE / redistribution clearance. No merge, release, or P006.8c re-run.

## Operator procedure

1. Download the original native artifact ZIP from [run 49496358146](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49496358146). Use Windows artifact 16857644345 or Linux artifact 16858296275. Keep the ZIP intact.
2. From the repository root with Rust installed, run the operator with the original ZIP path.

```sh
cargo run --locked --manifest-path tools/Cargo.toml --bin p009-operator -- ./p008-linux-x64-a1.zip
```

On Windows use the path to the Windows ZIP. Append `--verify-only` to check the package without launching. Linux desktop testing requires a graphical X11 or Wayland session and the application's native runtime libraries.

3. Complete the manual checklist while the app is open, close normally, fill `operator.md` in the printed P009-evidence-* directory. Attach screenshots/video, raw timing samples and real provider versions as available. Review logs for personal paths or secrets, then ZIP the evidence folder and return it. Process start/exit is not proof of GUI rendering or actual model interaction. A real safe fallback is not proof of a model-generated move.
4. For detailed cases and quantitative methodology follow [P000 desktop UAT](P000_DESKTOP_UAT.md) and [P007 provider UAT](P007_AI_PROVIDER.md). Existing active-frame p95 <=33 ms, synchronized click-to-visible p95 <=50 ms, strict Expert <=2000 ms and same-machine baseline comparison remain separate gates. Harness records no invented frame/engine timings. Use NOT_MEASURED when evidence unavailable. Real Ollama and real OpenAI-compatible service tests remain separately required.

## Technical acceptance and runtime gates

- Harness validates pinned original ZIP size/hash, inner archive/hash/sidecar, all pinned member manifests, frozen app/lock digests, binary hash and fresh extraction before any launch. Native OS and x64 checked for launch. No app source edits.
- CI downloads original artifacts using explicit IDs, tests verify-only on Windows/Linux and rejection of byte-tampered and missing input; these are technical regression checks only. CI must pass exact head before operator handoff. Artifacts expire 2027-01-14 UTC; preserve originals for authorized testing. No silent fallback to new artifact.
- Actual Windows/Linux clean-machine GUI, loader dependency closure, real provider success/fallback/cancellation, responsiveness and baseline comparison remain NOT_RUN until operator evidence and independent review. No simulated UAT.
- License/third-party notices, redistribution and signing are separate gates. No release.

## P009.2 audit

Original CI 49499900487 and 49499900642 both PASS at `036e999e717d564c8a878d0995b03801885a7a2f`; expanded audit reproduced incorrect static PASS on extraction-directory failure. Tooling-only correction delays PASS until extraction and evidence copies are rehashed. Revised 4/4 regression cases passed locally with each original package; native exact-head Windows/Linux CI still required. See [audit evidence](evidence/P009.2-audit-036e999.md). Operator handoff remains pending until both revised workflows pass. Package pins and app source unchanged.

## P009.2b final and P009.3 first submission

[Final technical acceptance](evidence/P009.2b-final-51d00bc.md): exact `51d00bcb50033206243f59b283eddfd2703c304a`, both workflows complete PASS; no need to rebuild the accepted packages. [Initial Windows operator review](evidence/P009.3-windows-initial.md): package pins and five metadata files match, process exited zero, no manual observations yet. Do not equate process exit with rendering or gameplay. The Windows .cmd launcher may fail discovery even if Python is installed; use `py -3.12 .\\p009-operator.py .\\p008-windows-x64-a1.zip` from the extracted kit when Python 3.12 is available. Exact launcher failure cause unconfirmed. Complete existing checklist for observed cases and attach real evidence; test only missing cases. Linux desktop, providers, timings and clean-machine closure pending.

## Operator deferral — 2026-12-15

User explicitly requested skipping remaining operator steps to continue the next plan. Retain P009.3 initial Windows process/metadata evidence without changing any manual gate to PASS. Windows interactions, Linux GUI, real providers, clean-machine closure, responsiveness and paired comparison remain NOT_RUN/NOT_MEASURED or unverified as appropriate. P006.8c remains deferred. P010 may independently audit distribution readiness without changing accepted source, Cargo.lock or package bytes. No merge or release; no further operator request during this independent work.
