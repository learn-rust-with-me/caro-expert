# P006.2 — Extended tournament and controlled cache A/B

## Frozen sources and experimental protocol

- P000 opponent: `174c920a1eb9321ef1a03da05cef7256d3232223`, adapted snapshot in examples/support/engine_v02.rs, blob `14e9997f2b4b446eb57b77964a3ce697bbcce159`.
- P006 pre-cache comparison: `4fb87af40843996454664175e3bd39c3e5191863`, exact engine blob `d6135d9ff01535141445d4906bbfb100f2f400bb` in examples/support/engine_p006.rs.
- P006.1 candidate: `fb17bc77cf5db40c1e754be76e0cc515cec20229`, engine blob `3e6a276195f3b17b0a9af903ffbed7831cfa8562` (unchanged by P006.2 tooling).
- Same Board blob `0ae2d67fd24059df387801155d4df5136fa69e2d`, lock blob `f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8`, Freestyle 15×15, single worker, 12 strategic ply, 24 tactical ply cap, 1700 ms per move.
- 20 fixed opening boards, each played twice, one as X and one as O. Generated before games with seed 42, 32-bit LCG (1664525, 1013904223), X starts at center and remaining 3/5/7 cells sampled without replacement from central 5×5; reject terminal/immediate-win positions and duplicates under all eight board symmetries. This is a finite synthetic opening suite, not a representative human-game sample. No selection based on results.
- Four Linux shards of five opening pairs; both colors of a pair on the same runner, order alternates by pair. Warm immutable tables for both engines before timing; reset candidate's ordering cache between games. Full 225-ply cap. Capture raw move indices, per-move wall microseconds, search depths/proofs, nodes, result, source identifiers, CPU and toolchain. No parallel engine activation.
- Separate same-process fixed-depth A/B: four search positions × five repeats at depth six, alternating AB/BA; warm both, fresh table for each sample, exact score/move/node/qnode equality required, report median per-case and aggregate elapsed ratio. No tactical root pre-screen; this measures the PVS/quiescence hot path, not full-turn performance. 
- The dedicated headless workflow uses rustc edition 2024 / opt-level 3 / thin LTO / one codegen unit on the same source modules (no GUI dependencies); normal CI separately runs Cargo locked tests/build and full-budget benchmark. Python is used only as an independent evidence replay checker in CI, not as application runtime.

## Acceptance

Independent replay validates every move, opening, terminal result, pair and color, source hash and per-move timing trace; require all 40 results (no caps) and no candidate move exceeding 2s on CI. Report win/loss/draw, score, 10,000-resample paired descriptive bootstrap interval, side-specific results, candidate/baseline p50/p95/p99/max move time and depth/proof distributions. Do not treat interval as an Elo estimate or prove superiority from a single synthetic suite. A/B equal-work result and strength result refer to their exact sources; no comparison across unpaired machines as causal evidence. No promotion until physical Desktop UAT, same-hardware responsiveness and required strength review; P005 still opt-in prototype.

Workflow: .github/workflows/p0062.yml, artifacts p0062-cache-ab, p0062-games-0..3, p0062-summary. If a shard fails or a cap occurs, no completed 40-game acceptance; inspect raw evidence and rerun exact source. 
