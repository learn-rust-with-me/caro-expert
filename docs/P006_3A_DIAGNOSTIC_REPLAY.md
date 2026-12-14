# P006.3a — Tactical Diagnostic Replay & Search Telemetry

Status: **SOURCE_IMPLEMENTED / EXACT_HEAD_CI_AND_DIAGNOSTIC_RUN_PENDING**.

## Frozen references
- P006.2 tested SHA `ee023f6ba0c4308a3afe222cff4df87a95a4a4a5`; immutable evidence/corpus commit `614414570e8ee84cc8c82828e1356e751ed75926`. Original candidate branch remains frozen for the pinned tournament workflow. This work uses `candidate/p0063a-diagnostics`.
- Rechecked documentation-only parent CI [49261236240](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49261236240): both Windows/Linux jobs successful, 174 test executions per OS, 80/80 benchmark samples <=2000 ms; master documentation CI [49261293338](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49261293338) 2/2 successful, 27 tests per OS, 16/16 samples <=2000 ms. Retrieved all four job logs. No inference of results for the new source.
- Frozen old engine copy is exact blob `3e6a276195f3b17b0a9af903ffbed7831cfa8562`. Board and lock pins unchanged; no new dependency, UI policy, rule, budget, depth, worker or renderer change.

## Diagnostics
- Reconstruct all 244 candidate-to-move prefixes of the 20 historical losses from the 4 raw P006.2 shard CSV files; replay all 40 games for legality and terminal outcome. No hand-picked moves as expected optimal answers.
- Independent coordinate-window check of immediate wins, unique blocks, per-direction four/open-three pattern definitions, root retention of all critical moves where no immediate threat dominates, and quiescence immediate-win/double-hole mate semantics at horizon. A tactical pattern is not by itself a proof.
- Opt-in turn telemetry: VCF/VCT elapsed, nodes, positive proof move/length, observed stop reason; defensive probe order and per-root result/time/nodes; initial and retained root lists; PVS elapsed, depth attempted/completed, aspiration retries, last completed score, strategic/tactical/qnode counts. UNKNOWN or unprobed is not safe. Longer proofs (>5) are not independently certified.
- Independent direct five-cell oracle verifies short positive proof claims through five plies, enumerating all legal defender replies for a non-forcing first attack. Verifies defense probe claims on the post-move board. Root screening must remove only positive-proven losing candidates if another candidate remains, not unknowns; if all proved losing, retain the original root list. A qsearch score is not a proof.
- Full turn A/B: same position, same process, fresh ordering cache for each engine, alternating AB/BA order within each of four shards, 1700 ms single-worker each. Compare actual legal move/depth/proof/node/timing but do not require time-limited move equality. Additional fixed-depth 3 PVS comparison on positions without immediate winning holes, fresh TT, exact score/move/node/qnode match required. Fixed-work bypasses tactical scheduler; not a full-turn overhead estimate.
- Each shard has 61 cases; workflow records exact SHA, source blobs, hardware/toolchain, raw output. Summary checks case coverage, provenance, node and proof accounting, root pruning and candidate wall-clock target. Python only used in CI evidence tooling.

## Acceptance
Run locked Windows/Linux CI, headless regression, four replay shards, summary; inspect complete logs and raw artifacts and measure stage costs. No new algorithmic change in this diagnostic source; telemetry can perturb timing. P006.4 requires reproducible tactical error or measured bottleneck and separate controlled before/after experiment. Longer VCT/VCF trees and arbitrary qsearch pruning correctness are not proven by this audit. A diagnostic replay is not a new tournament, Elo estimate, physical UAT or promotion. Maintain all gates and frozen branches, no merge, no release.
