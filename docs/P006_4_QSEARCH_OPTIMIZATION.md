# P006.4 — Quiescence candidate-generation experiment

Status: **EXACT_HEAD_CI_PASS / FIXED_WORK_EQUIVALENCE_PASS / PERFORMANCE_SCREEN_PASS / P006.5_STRENGTH_PENDING**.

## Evidence and scope

P006.3b at tested `445512883ae1f802afc6706aaaf061b095d5f08f` passed all 244 diagnostic cases; [final evidence](evidence/P006.3b-final-4455128.md). PVS including quiescence consumed 96.30% of aggregate traced turn time; qnodes were 91.10% of counted strategic nodes. These are measured stage/node shares, not measured exclusive qsearch time or allocation profiles. Source inspection shows the prior qsearch ranks and pushes all nearby moves, then discards most quiet candidates. This experiment tests a narrower hypothesis; it does not assert that the allocation/ranking work explains all of PVS cost.

- Old source comparator: exact traced engine blob `e8fe59a6cd95a7895a3755736978e58b6d3d0dfe` at `445512883ae1f802afc6706aaaf061b095d5f08f`, copied byte-for-byte into examples/support/engine_p0063.rs.
- P006.3b evidence parent: `bd0dceb787c433f11bac0b62462544018518ad78`. Original tournament and diagnostic branches remain isolated. Frozen board, Cargo.lock and all application/UI settings unchanged.
- Keep all exact own double-hole shortcuts and opposing double-hole builders in original board-index order. Rank/allocate only forcing moves in the first scan; if an opposing builder exists, visit the same four radius-four line slices around the first builder for quiet moves. Deduplicate the first builder, preserve full metadata and deterministic Search::order tie-break. Stand-pat, qsearch recursion, pruning, proof algorithms, deadlines, worker policy and move evaluation unchanged.
- Differential oracle is the original generate-then-retain implementation. Compare candidate set, full rank/forcing/critical fields, builder list and final deterministic ordering on all 244 historical prefixes for both sides, targeted quiet/own-fork/opponent-builder/edge positions, and 96 seeded boards for both sides. Synthetic boards test scan equivalence, not legal-game strength. All prior tactical regressions retained. No hardcoded answer moves.

## Acceptance
- Normal locked Windows/Linux CI at exact head, headless differential regression, four paired diagnostic shards, summary and artifact integrity. Independently recheck results and preserve raw evidence.
- Same process/runner/board, single worker, 1700 ms, fresh ordering cache, AB/BA order; both full-turn engines use telemetry. Verify legality, short positive proof claims, root pruning, qnode/node accounting, wall target <=2000 ms. Deadline-dependent results may vary; do not require full-turn equality.
- All 174 eligible historical positions, three fixed-depth-four repetitions each, alternating order within a case. Require 522/522 exact score, move, nodes and qnodes matches, including repeat determinism. Timings record the sum per case; fresh TT for each iteration, no tactical scheduler. Fixed-work evidence does not prove full-turn speedup or strength.
- Predeclared descriptive performance screen: aggregate fixed-work old/new >=1.03x, median case ratio >=1.0x, at least three of four shards >1.0x, no shard elapsed slowdown >5%. If not met, retain experiment only, do not promote; investigate repeatable bottlenecks rather than selecting favorable samples. A passed screen is not a confidence interval. No timing claim before actual artifacts.
- Strength and physical gates still open; follow with fresh paired strength evaluation versus appropriate frozen baselines on additional diverse openings, actual desktop UAT and Ollama/fallback before any merge or release. No default parallel search, no budget or Cargo.lock changes.

## Final acceptance

See [final evidence](evidence/P006.4b-final-ac6feb3.md). All predeclared performance gates passed at ac6feb3. No strength or physical promotion acceptance.
