# P006.7b independent final review — 2026-12-15 (UTC+7)

**EXACT_HEAD_CI_PASS / EXECUTION_PASS / PERFORMANCE_NOT_ESTABLISHED / NO_PROMOTION.**

The original P006.7b archive was already present at abf97cb3fbdb3802420f4d9800a9a1954b5c16c8. This supplement independently validates attempt 1, not a rerun. Preserve the archive and reject the experimental patch for promotion.

## CI
- [49331373982](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49331373982) and [49331839627](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49331839627), evidence head 628715b7aeab9cb9971f95db26f818906ac14cb5: 2/2 jobs each, 348 tests per OS.
- [49331870326](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49331870326), candidate bfe556cc54385dece4c6b2fcf27286b420c4c1ca: 2/2 jobs, 387 tests per OS.
- [49331872471](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49331872471): 39/39 regression and independent 1353-case corpus check; 8/8 paired jobs; summary job 151808443489 failed only the preregistered performance assertion, after execution and evidence success.
- Additional archive [49333998192](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49333998192) at abf97cb: 2/2 jobs, 387 tests per OS.
- All 18 completed logs reviewed: 17 success, 1 registered performance failure. Across four normal CI runs 320/320 samples <=2000 ms, max 1700 ms. No technical failure requiring a fix.

## Independent evidence
Rehashed all 9 original ZIPs against API metadata and upload logs; verified CRC, exact member sets, internal SHA-256 manifests and run/attempt/head. A separate Python integer-bitboard five-cell-window verifier replayed all 160 archived P006.5 games from 16 original ZIPs, reconstructed 72 losses and 1353 chronological decisions, checked all paired rows, legality, mandatory win/block, <=3-ply bounded danger, exhaustive escape counts when flagged, fixed tuples and both-color hole classes. Recomputed summary exactly matches CI. This was data verification, not a new Rust search or certification of long proofs.

Summary SHA-256 fbb1cfbf7ee1d8585f9b3ab761cbb44e7604cd29ac62842d2203f9d2425be418; blob 1fbfc762d751528de91fcd876a7e77fae077b2a1. ZIP-derived eight CSV blobs match repository archive (shards 0-7):
967bf9a7f231c89d5d68b41b716141516c5b1a7a
129de79608a3f9d8d12016c2d6698bef3cec221d
2bb192b4f9d33c237cb313b694753327d807a7a4
b2f0fd8243ee00f051cdc7599e87147ac39c6492
bfd3aa46502fb29b4bc31fa33238048beb704458
cb55379e3524684098127c10a5ba05f726f093b9
cf5e0fb62de7c1768445a334d21b3c9f5a38322c
6aa34bdce21361472d31a1937f7cdd42d88802f3

## Gates
| Gate | Actual | Verdict |
|---|---|---|
| Corpus / full calls | 1353 / 2706 | PASS |
| Fixed-work depth 4, 1022 positions x 3 | 3066 identical score/move/node/qnode tuples | PASS |
| Aggregate old/new >=1.03 | 1.0050775563 (73.798984183s / 73.426158728s) | NOT_ESTABLISHED |
| Median ratio >=1.0 | 1.0044485053 | PASS |
| Faster shards >=6/8 | 7/8 | PASS |
| No shard >5% slower | shard 4 +1.7332% elapsed | PASS |
| Avoidable bounded losses | 0/0 | PASS |
| Full calls >2000ms | 0/2706 | PASS |

144 danger flags per engine, but zero bounded escapes for those positions. Not 144 avoidable errors. 1350/1353 same moves; changed cases 139,188,277 near deadline with no bounded danger in either choice.

| Metric | Old | New |
|---|---:|---:|
| Full-turn wall sum (s) | 1264.855168 | 1263.611126 |
| p50 ms | 1111.867 | 1114.534 |
| p95 ms | 1700.003 | 1700.003 |
| max ms | 1700.005 | 1700.012 |
| Strategic nodes | 961886705 | 963960672 |
| Qnodes | 867601728 | 869585150 |

Fixed-work elapsed saved 0.50519%, required 2.91262% for 1.03x. Full-turn summed wall -0.09835%, p50 +0.23987%, nodes +0.21561%, qnodes +0.22861%. Fixed-work qnodes 90048381/90883122 (99.0815% of nodes for one engine across all repetitions), not exclusive CPU time.

| Micro class | Position-color samples | Queries per engine | Speedup | Mean old/new ns |
|---|---:|---:|---:|---:|
| None | 2375 | 4864000 | 1.804000x | 2.5775/1.4287 |
| Single | 259 | 530432 | 1.325743x | 49.0102/36.9681 |
| Multiple | 72 | 147456 | 3.188557x | 50.3351/15.7862 |

Microbench distribution at historical roots is not search-node distribution; timings include black_box/loop and cache effects. Same runner within each pair, three CPU models across shards. No exact causal attribution of PVS cost. Keep original engine blob 9232adb759e11f45cf7f14b9d8b30aeae04d7b05, reject experimental 1001badd788d06f1385aef24d52529441b8ac6a9. Board 0ae2d67fd24059df387801155d4df5136fa69e2d, lock f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8. No rerun, promotion, strength retest, merge, release or physical UAT. See [P006.8 protocol](../../P006_8_PVS_PROFILE.md).
