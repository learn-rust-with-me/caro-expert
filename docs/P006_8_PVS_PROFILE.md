# P006.8a — Exclusive PVS / Quiescence cost attribution

Status: **EVIDENCE_CI_PASS / NATIVE_SYMBOL_CALIBRATION_PASS / ACTUAL_OPERATOR_BLOCKED / LAUNCHER_READY / NO_SUPPORTED_PATCH**.

P006.7 measured 1.00508x aggregate fixed-work speedup, below the 1.03x gate, despite isolated query improvements. Stop speculative hot-path patches. This phase measures exclusive CPU cost before choosing another optimization. It is not a P006.7 retry, strength tournament or promotion.

## Frozen inputs
- Branch candidate/p0068-pvs-profile starts at a722e481a9ebca5658d616e54b5a68cf6a8db4da (P006.6b with independent proof audit). Engine 9232adb759e11f45cf7f14b9d8b30aeae04d7b05, Board 0ae2d67fd24059df387801155d4df5136fa69e2d, Cargo.lock f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8, Cargo.toml cd0ef076810998195c2aade6ad77c8f2f268ae0f. Production files byte-identical. Do not carry the rejected hole-classifier patch.
- Freeze all 1353 decisions from 72 losses, P006.5 tournament 49318472932 attempt 1; keep prior corpus pins. Single-worker, 1700ms, 12 strategic/24 tactical ply, unchanged TT, ordering and proof policy. Headless diagnostic example only, no dependency changes.
- Eight shards by case ID modulo eight. Fixed-work calibration: all 1022 positions without immediate holes for either color, depth 4, three repeats per arm, original 60-second fail-closed diagnostic watchdog (not production deadline). Require exact four-tuples and cross-check against archived P006.7 old tuples. Full-budget profiling: all 1353 positions with one call per position per arm, cold ordering cache, same 1700ms deadline; preserve every trace.

## Measurement
1. Build baseline-only native control and symbol/frame-pointer build with same release optimization/LTO flags. First compare native versus symbol control for exact tuples and flag overhead. Then profile-symbol control versus sampled same binary on same runner. Alternate AB/BA by case ID; prewarm immutable tables; clear ordering cache before each call. Record CPU/OS/kernel/rustc/profiler version, affinity, raw wall and process CPU, binary SHA-256, exact run/attempt and per-file manifests. Separate fixed-work and full-turn datasets.
2. Primary approach: Linux on-CPU sampling, perf record -e cpu-clock -F 499 --call-graph fp, with debug/inline stack resolution. Probe perf_event_open first. Retain raw perf.data and symbolized stacks. Sensitivity check at 199Hz for all eight shards, predeclared and separate from primary. Pair/profile in same runner, not across CPU models. If permissions deny access, record BLOCKED plus error; prepare a separate Linux operator harness, no privilege escalation or weakened host security, no invented timings. Host availability is unverified.
3. Exclusive leaf buckets: play/undo; rescore/line_score/line_tactics; threat lookup; q_candidates; ordered/root generation; ordering/sort; winning-hole query; TT lookup/storage; evaluation; deadline/cancellation; allocator; other/unresolved. Assign each sample once. Use resolved ancestor or inline frames for PVS vs qsearch context; retain unresolved where attribution fails. Separate setup and VCF/VCT/defense. Report denominator, sample weights/counts, per-shard shares and frequency sensitivity; do not sum inclusive percentages or equate qnode share with CPU time.
4. Calibration gates: all fixed tuples equal, full artifact/pin coverage, no illegal or missed mandatory moves, no avoidable bounded loss, no full-budget turn >2000ms. Fixed-work symbol/control and sampler-on/off aggregate and median overhead each <=5%, no shard >10% slower. Full-turn choices may differ under deadline. Calibration failure retains evidence and blocks target selection. Do not change the search budget.
5. Attribution gates: complete all eight shards, >=1000 usable on-CPU samples per shard and >=10000 total, >=85% attributable (report unresolved in denominator). Fixed-work and full-budget reported separately, primary/sensitivity frequencies reported separately. Inadequate resolution or sample count is NOT_ESTABLISHED, not a reason to cherry-pick samples.

## Next decision
Only propose a separate remediation branch when calibrated full-turn evidence identifies a hot bucket with >=10% of attributable PVS/qsearch samples overall, top-three in >=6/8 shards and supported by both frequencies. Also show its share of all samples, and an Amdahl-based conservative potential >=1.03x end-to-end gain; CPU sample shares are estimates, not exact causal wall time. If no bucket qualifies, report no supported patch.

For a later candidate, keep independent tactical and exact fixed-work score/move/node/qnode gates, all 1353 paired positions, 1.03x aggregate / >=1.0 median / >=6/8 faster / no shard >5% slower, locked Windows/Linux CI and independent artifact hashes. Do not weaken thresholds, rerun strength selectively or promote. Physical UAT, strength and release gates remain pending. No master merge or release. Profiler code, calibration and execution remain pending until real evidence.

## Staged implementation preflight (not an acceptance gate)

`examples/p0068_profile.rs` reconstructs the frozen corpus and independent direct-window oracle, lists eligibility and accepts fixed/full requests over a persistent stdin/stdout worker. Native and symbol builds use the same release optimization flags. `tools/src/bin/p0068-preflight.rs` checks eight deterministic first-eligible cases (one per shard), three paired fixed-work repeats each and one full call per arm per case. `.github/workflows/p0068-preflight.yml` verifies production blobs, runs regression/driver tests and records an unprivileged perf availability probe, binary hashes, environment and evidence manifest. A blocked probe is explicitly recorded, not remedied by changing host permissions. This limited smoke only checks the driver path; it does not satisfy the preregistered coverage, archived tuple cross-check, full overhead or attribution gates. Full profiling and operator harness remain pending. No source engine change.

## Preflight acceptance and execution harness

Run 49443357544 attempt 1, P006.7 evidence-only head a531119b5b1faad1a797295b1f4422afbdbbe19b, and run 49443421075 attempt 1, P006.8 protocol-only head 605e70cc80f4164c4787c6f12843b17deb3ed0fd, each passed 2/2 Windows/Linux jobs (387 and 348 test executions per OS respectively; full logs inspected). Newer preflight head 9d2250cad038a02eb5bab35414a569edba4281d3: CI 49448236903 2/2 PASS (383 test executions per OS); preflight 49448236918 1/1 PASS, 35 tests, 24 fixed smoke pairs and 16 full smoke calls. Actual perf probe **BLOCKED**: cpu-clock:u cannot be opened, perf_event_paranoid=4. Artifact 16837675069, GitHub-reported ZIP SHA-256 eb42dff7fb47697f60a11b101332c2ca6d7310f67ee4550a14d1da5baa0b8f68; original ZIP not yet independently rehashed here. No calibration or profiling acceptance follows from smoke.

The full native-symbol CI now has eight shards, three repeats on all 1022 eligible cases and one full turn per arm on all 1353 cases. It records raw engine wall/process-CPU and monotonic windows; verifies the eight exact archived P006.7 old-tuple blobs without carrying its code; pins production files, same release flags and one CPU affinity per pair. The separate summary job downloads original ZIPs, checks advertised SHA-256, independently replays the corpus/oracle and exact archived tuple equality, and recomputes overhead from raw rows. No cherry-picked reruns. Median overhead is the median of per-position three-repeat total ratios; aggregate and per-shard gates use engine wall time, with process CPU ratios separately reported. This is the native-vs-symbol calibration stage only, not sampler acceptance.

For a 64-bit Linux host that already permits unprivileged perf (no sudo/sysctl/setcap): checkout the exact candidate commit and run `bash tools/p0068-operator.sh EXPECTED_HEAD /absolute/new/evidence-directory`. The operator reruns native-symbol calibration on that same host, then pairs the same symbol binary with sampling off/on at 499 and 199 Hz, separately for fixed and full turns. Whole-worker perf recordings are kept; only samples inside the measured engine monotonic windows enter denominators, excluding setup outside calls and post-search oracle. Raw perf.data, symbolized stack text, binaries, manifest, clocks and host metadata retained. Unresolved leaf/context and tactical/setup stage ambiguity are reported, never filled from inclusive time; unresolved stages cannot support a target. Attribution uses count and period-weight gates, both frequencies separately; candidate selection uses a stated conservative 25% hypothetical bucket cost reduction (not a measured gain) and the smaller all-sample share across frequencies. Parser and operator path require real perf evidence before acceptance; unsupported stack formatting, missing raw frequency metadata, lost samples or denied permissions fail closed. The independent operator verifier re-symbolizes original perf.data and checks the stack digest on the recording host. Tactical samples are reported as a combined proof-search phase unless the context is resolved; ambiguous setup/stage samples remain unresolved. Full-turn decisions can vary under deadline; no engine change or promotion.


## P006.8b — Final native/symbol disposition (tested 3e728ccf4821164342ca7f84e5ac759e53e0839c)

Attempt 1 only. [Final evidence](evidence/P006.8b-final-3e728cc.md); [digests, independent audit and measurements](evidence/p0068-3e728cc/independent.json). All 12 jobs across 49478266155, 49478266065 and 49478266181 completed successfully. The independent audit rehashed 10 original ZIPs, verified 173 manifest entries and 16 recorded binary files, reconstituted all 72 lost games with a separate 5-window bitboard oracle and checked all 6132 fixed-work tuple rows against eight pinned archived blobs, plus 2706 full turns. Native/symbol fixed-work overhead gates PASS (aggregate 0.982886877, median 0.990225637, worst shard 1.007517731). Zero avoidable bounded losses, illegal/missed mandatory moves or wall times >2s. Full calibration remains PENDING_SAMPLER, not PASS. GitHub hosted cpu-clock permission blocked in preflight and all eight shards. The audit environment lacks a perf executable (an unprivileged x86_64 cpu-clock perf_event_open probe succeeded, but this is not a sampled recording). No permission changes; no sampler runs or attribution invented.

## P006.8c — operator handoff

On a separate 64-bit Linux host with pre-existing unprivileged perf capability, a working perf executable, Rust and Cargo, use a separate checkout of **3e728ccf4821164342ca7f84e5ac759e53e0839c**. Do not use a documentation-only commit as the tested SHA. First check `command -v perf` and run the actual protocol probe below as the normal operator user. If the probe fails, retain its output as BLOCKED; do not run sudo or modify perf_event_paranoid, capabilities or host security. Only if it succeeds, run the existing harness on the same host, with a fresh output directory outside the repo:

```bash
tools_dir="$PWD/tools"
cargo build --release --locked --manifest-path "$tools_dir/Cargo.toml" --target-dir "$tools_dir/target" --bin p0068-run
git fetch origin candidate/p0068-pvs-profile
git worktree add --detach ../p0068-tested 3e728ccf4821164342ca7f84e5ac759e53e0839c
cd ../p0068-tested
command -v perf
probe="$(mktemp -d)"
perf record -e cpu-clock -F 499 --call-graph fp --clockid mono -o "$probe/probe.perf.data" -- "$tools_dir/target/release/p0068-run" --probe-work > "$probe/probe.log" 2>&1
# Only proceed on exit code 0; preserve the probe log.
bash "$tools_dir/p0068-operator.sh" 3e728ccf4821164342ca7f84e5ac759e53e0839c "$HOME/p0068-operator-$(date -u +%Y%m%dT%H%M%SZ)"
```

The harness independently repeats native/symbol on the operator host; do not combine hosted CI measurements with operator sample arms. Keep all output, including failures, complete shard manifests, binaries and raw perf.data. No promotion until sampler overhead and attribution gates pass, both frequencies separately; if parser or stage resolution is inadequate, record NOT_ESTABLISHED. No supported engine patch at this checkpoint.


## P006.8c — Simplified Ubuntu launcher and actual environment gate

[Evidence CI and blocker report](evidence/P006.8c-operator-blocked.md). Evidence commit `4995a865aa4e4f1b1bc16f57c802e78cc7a43d80` run [49485871971](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49485871971) passed both OS jobs (383 tests each). Current Linux audit environment has no perf or rustc, cannot resolve github.com directly, and unprivileged x86_64 CPU-clock sampling-event opens at both frequencies returned errno 13 (EACCES). Earlier successful syscall-only observation must not be interpreted as sampling permission. Repository self-hosted runner inventory endpoint was not accessible; no authorized eligible remote host was confirmed. No sampling experiment started, no reruns and no host security changes.

Run [P0068c-operator.sh](../tools/P0068c-operator.sh) from the repository root as a normal user. Keep the Rust tools crate alongside the launcher. Prerequisites: 64-bit Linux, Cargo, a working perf, Git, Rust toolchain and standard shell utilities; no automatic installation or security changes. Use the quick probe before the full run:

```bash
bash tools/P0068c-operator.sh --probe-only
# Only if REAL_PERF_PROBE_PASS_ONLY:
bash tools/P0068c-operator.sh --full
```

The launcher checks real cpu-clock perf recordings at both frequencies, preserves raw probe data and logs, checks actual symbolized records, and in full mode checks parser/re-symbolization with the local Rust verifier before launching the Rust harness against the pinned driver. No engine or profiler source changes; checkout is detached at 3e728ccf4821164342ca7f84e5ac759e53e0839c. All artifacts, including partial failure evidence, are packaged under HOME with a file manifest and tar.gz SHA-256 sidecar. The separate checkout and original evidence directory remain available for on-host re-symbolization. Send both printed archive and sidecar, even on failure; do not rerun only successful/failed shards to assemble acceptance. Review host metadata before sharing. The launcher passed bash syntax/help and the actual non-root missing-perf fail-closed packaging path; the successful recording and full engine profiling paths remain untested. A probe-only exit 0 is not calibration or attribution acceptance. P006.8b remains accepted only for native/symbol flag calibration; P006.8d awaits complete actual operator evidence and independent review.
