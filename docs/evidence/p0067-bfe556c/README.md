# P006.7b — Execution PASS, performance NOT_ESTABLISHED

Frozen candidate bfe556cc54385dece4c6b2fcf27286b420c4c1ca, comparator blob 9232adb759e11f45cf7f14b9d8b30aeae04d7b05. [Windows/Linux](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49331870326) passed. [A/B attempt 1](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49331872471) passed regression 39/39 and all eight paired jobs. Summary job 151808443489 failed only at the registered performance assertion after preserving evidence. No retry or gate change.

Rehashed all nine ZIPs against [GitHub digests](artifacts.json) and verified internal manifests. Independent re-execution yielded identical [summary](p0067-summary-a1/summary.json), SHA-256 fbb1cfbf7ee1d8585f9b3ab761cbb44e7604cd29ac62842d2203f9d2425be418. From the repository root:

```sh
cargo run --locked --manifest-path tools/Cargo.toml --bin verify-p0067 -- --root docs/evidence/p0067-bfe556c/ab --sha bfe556cc54385dece4c6b2fcf27286b420c4c1ca --run 49331872471 --attempt 1 --output /tmp/p0067-summary.json
cmp /tmp/p0067-summary.json docs/evidence/p0067-bfe556c/p0067-summary-a1/summary.json
```

- Full budget: 1,353 paired positions, 2,706 calls. No avoidable bounded losses or >2s calls. Old/new median 1111.867/1114.534 ms, p95 both 1700.003 ms, maxima 1700.005/1700.012 ms. Same move on 1,350. Cases 139 (53→117, depth 11→10), 188 (139→143, 8→7), 277 (127→110, 9→10) differed near deadline with neither move flagged.
- Fixed work: 1,022 eligible cases × 3. All 3,066 scores, moves, node and qnode counts match. Aggregate 1.005078× misses 1.03×. Median 1.004449× passes 1.0×. 7/8 faster, shard 4 ratio 0.982963× within the 5% slowdown limit.
- Isolated none/one/multiple classification ratios 1.804×/1.326×/3.189× do not establish a material PVS gain. No promotion. Keep the pre-experiment engine, 1700 ms, one worker, unchanged lockfile. No tournament, strength claim, physical UAT, merge or release.
- Proposed P006.8: profile exclusive PVS and quiescence costs on the frozen pre-experiment baseline before selecting another optimization. Calibrate instrumentation overhead and retain equal-work correctness gates.
