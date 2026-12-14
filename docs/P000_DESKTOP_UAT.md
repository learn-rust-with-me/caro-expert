# P000.3 — Desktop performance acceptance

Status: physical UAT NOT_RUN; GUI frame time and click-to-visible latency NOT_MEASURED until real operator evidence is supplied.

## Baseline and candidate

- Baseline before responsiveness patch: `156cdddc679836323568f64ea6a1d182bc981ccf`.
- Candidate source: `0ced54215b8bc760e0c5885faa5468e1db50a781`.
- Use the current master commit for the candidate run; the operator harness and CI hardening do not change the candidate Rust source. Record actual full HEAD for every run.
- Expert-only: 12 ply maximum, 1700 ms configured search budget, strict benchmark target 2000 ms wall-clock per sample. Keep the same CPU, power mode, display, compiler, renderer and lockfile for the paired test.

## Windows — one command for automated evidence and app launch

From a clean current master checkout:

```powershell
git pull --ff-only origin master
$sha = (git rev-parse HEAD).Trim()
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\Measure-Desktop.ps1 -ExpectedCommit $sha -Launch
```

The harness verifies the expected clean checkout, records toolchain/hardware information, runs locked tests/build and strict Expert benchmark, hashes Cargo.lock and the executable, and optionally launches the release app. It writes a unique evidence directory under the system temporary directory even when a command fails. The generated report is not a desktop UAT verdict. Fill `operator.md` with actual observations, then share the directory (ZIP if desired). Review files before sharing; tool output can include local paths. Do not upload secrets or unrelated system data.

For a controlled comparison, create a clean baseline worktree outside the candidate checkout and invoke the candidate script with explicit baseline path/SHA:

```powershell
git worktree add --detach ..\caro-baseline 156cdddc679836323568f64ea6a1d182bc981ccf
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\Measure-Desktop.ps1 -RepoPath ..\caro-baseline -ExpectedCommit 156cdddc679836323568f64ea6a1d182bc981ccf -Launch
```

## Manual test sequence

1. Two-player mode: hover across empty cells, occupied cells, leave/reenter the board, play and undo. Verify hover and last-move highlight never lag behind or become stale.
2. Expert: play at least 30 midgame turns across games. Move the pointer, interact with the panel, and resize while the bot thinks. Record cold first search separately from warm searches. Check that only the latest job can play after undo, reset or mode change.
3. Test wins/highlights, coordinate entry, side swap and two-player mode. For Ollama test reachable model and unavailable endpoint separately; the 25-second HTTP timeout is not the Rust Expert deadline.
4. Measure active-interaction frame intervals using an available frame/presentation capture tool; do not count idle time as a rendering failure in an event-driven UI. Report tool, capture duration, number of valid samples, p50/p95/p99 and raw data. If unavailable, use NOT_MEASURED.
5. Measure click-to-visible using a synchronized input/presentation trace or high-frame-rate recording with identifiable input marker. Report method, sampling rate, sample count, uncertainty and p95. A recording without an input marker cannot establish click latency.
6. Compare paired observations against baseline and attach evidence. Targets: active frame interval p95 <= 33 ms, click-to-visible p95 <= 50 ms, strict engine benchmark <= 2000 ms per sample. A passing benchmark does not establish UI smoothness. If latency remains high, retain P000 and profile before changing rendering backend or adding search workers.

Linux: use `cargo test --locked --all-targets`, `cargo build --locked --release`, and `cargo run --locked --release --example expert_bench -- --strict` from the pinned clean checkout; record system/toolchain, lock/executable hashes, outputs and the same manual observations. The Windows harness does not perform Linux GUI UAT.

## Evidence policy

Never infer PASS from launching the executable or from a CI build. The automated status covers commands run by the harness only. Attach raw logs and measured data, distinguish CI from actual hardware, and leave unsupported measurements NOT_MEASURED. P001 remains blocked until P000 acceptance is established.
