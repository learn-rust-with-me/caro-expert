# P006.7a — Capped distinct winning-hole experiment

Status: **EXECUTION_PASS / PERFORMANCE_NOT_ESTABLISHED**. Parent 628715b7aeab9cb9971f95db26f818906ac14cb5; P006.6b completed with no reproducible bounded <=3 tactical error, PVS 96.193% aggregate wall, qnodes 90.081% of nodes. P006.5 strength NOT_ESTABLISHED remains frozen. No causal per-function profiling is claimed; this is a specific hot-path hypothesis.

- Frozen baseline engine blob 9232adb759e11f45cf7f14b9d8b30aeae04d7b05 (source ac6feb398c1d3580d5f0801d4ef320e15ba10caf); candidate engine blob 1001badd788d06f1385aef24d52529441b8ac6a9. Board and Cargo.lock unchanged. Single worker, 1700ms, same search/deadline/ordering/depth/TT/proof policy.
- Replace full deduplicated winning-hole Vec enumeration in PVS/quiescence only with None/Single(q)/Multiple classification. Return early after two distinct holes; crossing duplicates are not multiple. Preserve depth-zero ordering and all mandatory-block logic. Tactical proof search retains original enumeration. Independent direct-window equivalence on both sides of 1353 loss positions, original randomized/undo tests and crossing fixture. Existing P006.4/P006.6 tests retained.
- All 1353 positions: one full-budget call per engine, fresh ordering caches, alternating AB/BA order on same runner, 2706 total calls. Mandatory win/block, legality and opponent-next-turn <=3 danger/escape-count oracle. No candidate avoidable bounded loss and no wall >2000ms for either engine.
- For every position without immediate winning holes for either side: 3 repeated same-run fixed-depth-4 PVS pairs, exact score/move/nodes/qnodes and repeat determinism, fresh TT; log both raw tuples and timings. This measures equal-work PVS, not full-turn time or strength. Separate same-position query microbench for both colors, 2048 calls per engine, black_box, classify none/one/multiple, exclude Position construction; diagnostic only, not a promotion gate.
- Preregistered performance screen: aggregate fixed-work old/new >=1.03, median per-case ratio >=1.0, >=6/8 shards faster, no shard new elapsed >1.05*old. All 8 shards and normal CI required. Preserve raw data even if screen fails; no cherry-picked reruns. Source change remains experimental until evidence. No strength retest or claims, no physical UAT, no merge or release.
- Artifact manifests and same run/attempt checks; final reviewer independently rehashes ZIP bytes and recomputes gates.

Workflow .github/workflows/p0067.yml. [Final A/B evidence](evidence/p0067-bfe556c/README.md). No strength retest.

## Independent final acceptance

[Independent review](evidence/p0067-bfe556c/INDEPENDENT_REVIEW.md): execution gates verified, aggregate 1.0050775563x misses 1.03x. Archive commit CI passed. Preserve this branch as a rejected performance experiment. The [P006.8 protocol](P006_8_PVS_PROFILE.md) starts from the frozen baseline lineage, without the experimental classifier.
