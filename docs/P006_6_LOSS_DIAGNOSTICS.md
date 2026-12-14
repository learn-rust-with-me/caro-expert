# P006.6a — Controlled loss diagnostics

Status: **EXACT_HEAD_CI_PASS / LOSS_DIAGNOSTIC_PASS / NO_REPRODUCIBLE_BOUNDED_TACTICAL_DEFECT**. Parent 6590922111fa43d8fee3565b9c4ff208625b46cb, P006.5b full execution acceptance but P000 strength NOT_ESTABLISHED. See [frozen evidence](evidence/P006.5b-final-403b06b.md). This is not a repeat of the failed strength tournament and does not reopen or weaken its preregistered thresholds.

- Freeze production engine/board/Cargo.lock and 16 exact archived CSVs from run 49318472932, attempt 1. Include all 72 losses, 1353 candidate decisions (665 P000, 688 P0063), not just losing last moves. Historical candidate telemetry preserved.
- 8 shards, two single-worker 1700ms traced replays per prefix (2706 total), fresh ordering cache each trial, no forced historical move, no policy patch. Retain every result, including differing moves. Compare direct historical and replay bounded tactics using an independent direct-window oracle for opponent next-turn win in <=3 plies and all legal alternative moves. A bounded escape only disproves the specific <=3 loss, not strategic safety. An available own <=3 proof not selected is a missed short opportunity, not proof of a weaker move. Record repeatable versus one-trial observations separately.
- Reuse audited P006.4 root, packed threat and qsearch differential, short proof (1/3/5) and defensive pruning checks. Longer proofs explicitly unverified. Root probes, attempted/completed depth, scores, aspiration retries, qnodes/nodes and measured stage times, independent replay checks, full trace and SHA-256 manifest. Never treat node share as exclusive elapsed share. Deadline-dependent results need not match each other or the historical move. Normal locked Windows/Linux CI and dedicated regression required. No timing/strength assertions until real artifacts.
- Acceptance: 1353/1353 cases, 2706/2706 traced trials, correct pins and manifests, legality/mandatory wins/blocks, root/proof/trace invariants, all wall targets <=2s. Analyze all flagged cases. If a repeatable bounded tactical error is found, isolate and test on a new branch; if only bottleneck measured, design equal-work controlled optimization; if no reproducible defect, record that. No cherry-picked strength reruns, no production promotion, no physical UAT, no merge or release.

Workflow .github/workflows/p0066.yml; artifact naming includes run attempt. Historical strength result stays frozen.

## Final result

See [P006.6b final evidence](evidence/P006.6b-final-f4d55aa.md). All diagnostic gates pass; PVS measured bottleneck, no bounded defect observed. Strength remains NOT_ESTABLISHED. P006.7 controlled experiment next.
