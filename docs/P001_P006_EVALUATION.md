# P001–P006 experimental evaluation

Baseline: `174c920a1eb9321ef1a03da05cef7256d3232223` (P000 exact-head CI PASS; physical UAT NOT_RUN). This branch is an experiment and not approved to replace master. The baseline engine in `examples/support/engine_v02.rs` is copied from the pinned SHA, with only test removal and budget-entry visibility adapted for the comparator. Both engines use the same board implementation. Cargo.lock and the application UI are unchanged.

## Commands

```powershell
cargo test --locked --all-targets
cargo run --locked --release --example expert_bench -- --strict
cargo run --locked --release --example expert_bench -- --strict --parallel
$env:GITHUB_SHA = (git rev-parse HEAD).Trim()
cargo run --locked --release --example self_play -- --pairs 1 --budget-ms 25 --max-plies 12 --seed 42
cargo run --locked --release --example self_play -- --pairs 20 --budget-ms 1700 --max-plies 225 --seed 42
```

The first self-play command is a short CI smoke test; do not interpret it as a strength measurement. The second is a full paired experiment and can take substantial CPU time. Record exact SHA, OS/CPU, toolchain, power settings, raw CSV and seed. Run parallel mode separately (`--parallel`) only on hardware with at least two available logical CPUs; the current P005 prototype uses private tables and different root order, not a shared-table Lazy SMP algorithm. UI always uses sequential engine. Parallel statistics report selected-lane nodes, not aggregate nodes. Do not enable parallel by default until measured responsiveness and strength improve.

## Acceptance conditions

- P001/P002: all exact-head tests pass; validate positive proofs, opponent win/counter-four refutations, cancellation, undo restoration, critical candidate preservation and benchmark positions. VCT attacker is selective; absence of proof is UNKNOWN. Only tactical positive proofs may set proven_plies.
- P003: compare paired fixtures, verify quiet-only reductions, aspiration full re-search and legal moves; do not claim strength gain from depth alone.
- P004: old TT entries have zero depth and are only ordering hints. Retain one global reusable fixed-size allocation; transient concurrent searches can allocate their own tables. Profile allocations/latency and investigate worker queue/warm-up only if justified.
- P005: measure both modes under same deadline and same physical UI interaction workload. Private-table prototype is not full Lazy SMP. Leave default sequential until gate is passed.
- P006: each opening is played twice, swapping candidate color. A capped game is not a draw; do not calculate a score if any pair is censored. Bootstrap is over paired scores, descriptive only; seeded openings may repeat and time-based searches are nondeterministic. Use enough diverse pairs, record all outcomes, do not publish an Elo claim from this smoke suite.
- All phases: strict 2-second target on target hardware, actual desktop frame/click latency, no regression from P000. CI timing on shared runners is informative; benchmark corpus is not exhaustive.

Status at implementation: NOT_ACCEPTED; exact-head CI, full tournament and physical operator measurements pending. No merge, release or default parallel activation.

## CI fixture correction and bounded full-budget pilot

Windows run 49250789086: 36 tests and release build passed, but the extra quiet-midgame fixture already contained a five-in-a-row. A separate reference check identified move 9 (index 144). Replace it with three fixtures verified by direct directional win scanning; the Rust example now validates all fixtures during cargo test. The Linux candidate CI additionally runs a full-budget pilot: two pairs, four games, seed 42, 1700 ms per turn, full board cap, 35-minute step limit. The raw tournament report, exact SHA, toolchain and CPU evidence are uploaded if generated. Partial or failed pilot output is not a completed tournament; two pairs cannot establish robust strength or justify promotion.
