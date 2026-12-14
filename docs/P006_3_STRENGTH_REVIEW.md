# P006.3 — Strength and Performance Review

Reference: [P006.2 accepted experiment](evidence/P006.2-final-ee023f6.md). Exact tested head `ee023f6ba0c4308a3afe222cff4df87a95a4a4a5`, baseline `174c920a1eb9321ef1a03da05cef7256d3232223`. Status: **DESCRIPTIVE_REVIEW_COMPLETE / ROOT_CAUSE_AND_STRENGTH_ACCEPTANCE_PENDING**.

## Strength and color

| Metric | Result |
|---|---|
| W/L/D/cap | 19/20/1/0 |
| Score | 48.75% |
| Candidate X | 17 W / 2 L / 1 D; 87.5% |
| Candidate O | 2 W / 18 L / 0 D; 10% |
| Paired 95% bootstrap | 38.75–58.75% |
| Pairs | 2 swept, 2 lost both, 15 split, 1 loss+draw |

The suite is heavily first-player biased (synthetic, central 4/6/8-stone openings, X to move). Color swaps control opening within pairs, not external validity. The four-game 75% pilot is not a reliable estimate. No improvement in strength established; interval includes 50%. Do not claim non-inferiority either without a predeclared margin and sufficiently powered design.

| Pair | X result | O result | Paired score |
|---:|---|---|---:|
| 1 | loss (118 plies) | loss (29 plies) | 0 |
| 2 | win (37 plies) | loss (23 plies) | 0.5 |
| 3 | win (37 plies) | loss (27 plies) | 0.5 |
| 4 | win (29 plies) | loss (25 plies) | 0.5 |
| 5 | win (29 plies) | loss (21 plies) | 0.5 |
| 6 | win (19 plies) | loss (17 plies) | 0.5 |
| 7 | draw (225 plies) | loss (57 plies) | 0.25 |
| 8 | win (35 plies) | loss (37 plies) | 0.5 |
| 9 | win (29 plies) | loss (23 plies) | 0.5 |
| 10 | win (49 plies) | win (72 plies) | 1 |
| 11 | win (9 plies) | loss (9 plies) | 0.5 |
| 12 | win (25 plies) | loss (23 plies) | 0.5 |
| 13 | win (39 plies) | loss (49 plies) | 0.5 |
| 14 | win (19 plies) | loss (17 plies) | 0.5 |
| 15 | win (13 plies) | loss (13 plies) | 0.5 |
| 16 | win (21 plies) | loss (21 plies) | 0.5 |
| 17 | win (19 plies) | loss (19 plies) | 0.5 |
| 18 | loss (44 plies) | loss (31 plies) | 0 |
| 19 | win (61 plies) | loss (23 plies) | 0.5 |
| 20 | win (35 plies) | win (88 plies) | 1 |

## Search and latency

| Metric | Candidate | P000 baseline |
|---|---:|---:|
| Timed moves | 640 | 640 |
| p50 ms | 1285.5765 | 251.2865 |
| p95 ms | 1700.004 | 1700.002 |
| p99 ms | 1700.006 | 1700.003 |
| max ms | 1700.062 | 1700.186 |
| >2000 ms | 0 | 0 |
| Aggregate reported node count | 301531381 (strategic + tactical) | 262517443 |

Candidate median is ~5.12x baseline for this finite tournament; p95/p99 near deadline. Timing is descriptive, mixed runners and different actual move sequences. Not an isolated causal A/B or GUI benchmark. Candidate depth histogram: 0:222, 5:1, 6:2, 7:9, 8:19, 9:54, 10:101, 11:103, 12:129. 418 moves completed positive strategic depth; 129 reached 12. Baseline: 0:152, 1:29, 3:17, 5:13, 7:15, 9:11, 10:9, 11:73, 12:321. Depth 0 includes shortcuts/proofs/no completed iteration and is not a failure by itself. Node conventions differ; qnodes are included in strategic nodes and not emitted separately in game CSV. Cannot infer relative search efficiency or qnode totals from aggregate nodes.

Candidate positive proof plies (count): 1:19, 3:19, 5:16, 7:11, 9:10, 11:6, 13:3, 15:4, 17:4, 19:3, 21:1, 23:3. Total 99; all occurred in candidate wins. 38 one/three-ply claims independently checked on the actual board (immediate win or two distinct next-turn winning holes without opponent immediate win); longer proof trees not available and not independently certified. Game outcomes alone cannot prove soundness of every branch. SearchKind (Immediate/VCF/VCT/PVS) not in the trace; VCF vs VCT effectiveness, qnodes, tactical nodes split, actual root candidate eliminations, per-stage deadlines and proof failure reasons are NOT_MEASURED in this tournament.

## Loss replay / tactical findings

All 20 losses retained as complete move traces in [raw evidence](evidence/P006.2-final-ee023f6.md). 244 candidate decisions across losses. Pair 1 X (118 plies), pair 18 X (44 plies) and pair 6/11/14/15 O (17/9/17/13 plies) are particularly useful for controlled diagnostic replays. The O losses dominate; pair 11 is an opening where X wins in both colors in 9 plies, not proof that a defensive move existed.

Independent local audit enumerated every candidate decision (640): zero missed immediate own wins, zero missed unique mandatory blocks when no own win. For all 244 losing-game decisions, enumerated the conservative immediate/fork/single-forced-block VCF subset up to five plies after the played move and, if exposed, all legal alternatives. No case found where the played move permitted a win in this subset but another legal move avoided that subset. This does NOT prove optimal defense, full VCF/VCT absence, or that any position is game-theoretically lost. Double-three/four-three defenses need exhaustive defender checks and longer proofs; no unsupported root cause assigned.

Source review: search_turn spends capped 140 ms VCF, 240 ms VCT, then 160 ms defensive pre-screen (20 ms / 2500 nodes per root probe, depth 9), with unknown retained. This can consume budget before PVS; candidate PVS depth and timing are consistent with a possible opportunity, not attribution. Selective root width, defense probe coverage, qsearch evaluation and LMR/aspiration are hypotheses. Next: instrument loss replay and root stages, retain raw legal traces, build bounded deterministic tactical differential regressions; compare defense scheduling and pruning only when controlled diagnostics identify a concrete deficiency. No engine optimization committed on this evidence alone; do not hardcode positions or change deadlines/worker/lockfile.

## Roadmap

P006.3a diagnostic replay/corpus + telemetry: next. P006.4 targeted remediation only after a reproducible tactical failure or measured bottleneck. P006.5 consolidated candidate exact-head CI, controlled A/B, predeclared paired strength comparison on additional diverse openings. P007 AI provider, P008 packaging, P009 runtime/release readiness. Physical P000 UAT, frame p95 <=33 ms, click p95 <=50 ms, cancel/reset/mode change, actual Ollama and fallback remain open. No production promotion, default parallel search or release.
