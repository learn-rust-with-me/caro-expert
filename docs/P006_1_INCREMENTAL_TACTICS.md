# P006.1 incremental tactics experiment

Parent: `4fb87af40843996454664175e3bd39c3e5191863`. The parent P006 tournament remains tied to its SHA and must not be relabeled as evidence for this code.

Changes: replace full-board seed scans with incremental line counts; derive exact winning-hole masks from packed five-cell windows, update four lines on play, restore on undo, deduplicate by board index. No rule, time, depth, proof semantics, renderer, application or dependency changes.

Correctness gate: exact-head locked tests/build, exhaustive ternary lines, randomized play/undo differential, crossing-hole test, all P001/P002 proof regressions. Benchmark single and optional parallel modes with existing identical corpus. Measurements across different CI runners are descriptive only. Before promotion compare parent and experiment on same CPU, power settings, compiler and openings, rerun full-budget paired self-play and real desktop UAT. Do not infer strength or frame latency from source changes.

Status: SOURCE_IMPLEMENTED / CI_PENDING. No promotion, no default parallel activation.
