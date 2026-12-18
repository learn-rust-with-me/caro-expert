# Caro Expert

Ứng dụng desktop Rust + Iced 0.14 cho cờ Caro Freestyle 15×15. Chơi với Engine Rust, AI Provider hoặc người chơi thứ hai. Giao diện Neon Arena dùng Tiny-Skia. Chạy từ mã nguồn bằng `cargo run --locked --release`.

## CARO 1.2.2

[Tải DEB cho Ubuntu 24.04 amd64 hoặc EXE cho Windows x64](https://github.com/learn-rust-with-me/caro-expert/releases/tag/v1.2.2) · [CARO trên Snap Store](https://snapcraft.io/caro-expert)

Tab **Nước đi** có lịch sử đầy đủ, cuộn để xem các nước cũ và bốn nút **Trước**, **Dừng**, **Chạy**, **Sau** để phát lại ván. [Ghi chú phát hành](RELEASE-NOTES.md)

## CARO 1.2.0

[Tải bản Windows và Linux x64](https://github.com/learn-rust-with-me/caro-expert/releases/tag/v1.2.0) · [Hướng dẫn chạy và thay đổi trong phiên bản này](RELEASE-NOTES.md)

- **Thư viện ván.** Nhập tên rồi chọn **Lưu ván**. Mỗi lần lưu tạo một bản riêng trong thư mục `games` cạnh `display.json`. Chọn ván theo tên, thời điểm bắt đầu (UTC) và số nước rồi bấm **Mở ván**. Ván từ 1.1 vẫn xuất hiện trong danh sách, dùng thời điểm sửa tệp làm ngày tham chiếu.
- **Gợi ý khi xem lại.** Lùi đến một nước rồi bấm **Gợi ý nước đi**. Bot Rust phân tích cho bên đến lượt tại thời điểm đó và hiển thị hàng, cột, độ sâu thực đạt. Kết quả hết hiệu lực khi chuyển nước, đổi độ sâu hoặc trở về hiện tại.
- **Đánh giá engine.** Chạy `tools/depth-match.ps1` trên Windows để đo sáu khai cuộc, đổi màu với hai đối thủ (24 ván, 1.200 ms/lượt). Chạy `python tools/summarize-depth-match.py target/depth-match-1.2/results.csv` để tổng hợp p50/p95, độ sâu, thắng–hòa–thua và danh sách ván cần phân tích lại.

Nhánh `master` hợp nhất 13 nhánh candidate và `main`. Trên nền P011, bạn có thể chỉnh độ sâu tìm kiếm của bot Rust từ 1 đến 20 ply. Bot mặc định dùng 12 ply, ngân sách 1.200 ms và một worker. [Giấy phép Apache-2.0](LICENSE) áp dụng cho mã của dự án. Các thành phần bên thứ ba có điều khoản riêng.

Các gói P008 và báo cáo P010 dưới đây thuộc bản cũ. Việc kiểm tra trên desktop thực tế và rà soát quyền phân phối, bảo mật cho bản 1.2.0 vẫn chưa hoàn tất.

- [Kết quả kiểm tra giao diện P011](docs/evidence/P011.2c.1-pixels-e9853c1.md) và [kiểm thử desktop](docs/P000_DESKTOP_UAT.md)
- [Hồ sơ phân phối P010](docs/P010_4_READINESS_REPORT.md) và [các mục còn mở](docs/evidence/P010.4f-target-audit.md)
- Kiểm tra mã nguồn bằng `cargo test --locked --all-targets` và `cargo build --locked --release`.

## Kế hoạch phát triển tiếp theo

Mốc bắt đầu phát triển là `master` tại `7ea4862`. Tag `v1.0` trỏ tới `e5f1cd1`. Bản trên `master` đã có hai giao diện với cách đặt quân cố định, chế độ toàn màn hình, chấm đỏ trên quân cuối ở bàn Cổ điển và bộ chọn 1–20 ply. Phiên bản đang phát triển là `1.1.0`.

| Thứ tự | Công việc | Tiêu chí hoàn thành |
|---|---|---|
| 1. Ổn định bản hiện tại | Sửa bộ đếm đang hiển thị `n??c` thành `nước`. Kiểm tra trên desktop thao tác đổi giao diện giữa ván, hoàn tác nước có chấm đỏ và tạo ván mới khi bot đang nghĩ. | Bộ đếm đúng ở cả hai bố cục, đổi giao diện giữ đúng bàn và lượt, kết quả tìm kiếm của ván cũ không xuất hiện trong ván mới. Kiểm thử logic đạt và CI Windows/Linux của commit sửa lỗi thành công. |
| 2. Đo hiệu quả engine 20 ply | So bản hiện tại với `v1.0` trên cùng máy, cùng khai cuộc và cùng ngân sách 1.200 ms. Chạy thêm các cặp đấu 12 ply và 20 ply trên cùng bản, đổi màu sau mỗi ván. | Có bảng thời gian trả nước p50/p95, độ sâu thực đạt, kết quả thắng–hòa–thua và các thế bỏ sót nước thắng hoặc chặn bắt buộc. Dùng kết quả để chọn điểm tối ưu tiếp theo. |
| 3. Đóng gói bản phát hành | Đồng bộ phiên bản Cargo, tag dự kiến và ghi chú phát hành. Tạo gói Windows/Linux từ cùng commit. Rà soát các mục quyền phân phối và bảo mật còn mở cho gói mới. | Chạy được cả hai gói trên máy đích, thử bot offline và đường dự phòng khi Ollama mất kết nối. Ghi SHA-256 từng gói và đối chiếu với đúng commit trước khi gắn tag. |
| 4. Xem lại và lưu ván trong 1.1.0 | Xem lại toàn bộ lịch sử bằng các nút đầu, lùi, tiến, cuối và trở về ván đang chơi. Sau đó bổ sung lưu và mở ván cục bộ. | Khi xem lại, bàn cờ và dấu nước cuối khớp với lượt đang xem. Mở lại ván khôi phục đúng chuỗi nước, bên đang đi và kết quả. |

### Triển khai bản 1.1.0

Thanh lịch sử có bốn nút **Đầu**, **Lùi**, **Tiến**, **Hiện tại**. Trong khi xem lại, lượt bot tạm dừng. **Lưu ván** ghi ván hiện tại vào `game.json` cùng thư mục với `display.json`. **Mở ván** kiểm tra toàn bộ chuỗi nước trước khi thay ván đang chơi. Mỗi lần lưu thay thế bản lưu trước.

Trên Windows, chạy `tools/depth-match.ps1` để đối chiếu 20 ply với 12 ply và engine của tag v1.0 ở cùng ngân sách. Kết quả từng nước nằm trong `target/depth-match/results.csv`. Trên Windows hoặc Linux x64, chạy `python tools/package-candidate.py` từ một commit sạch để tạo gói nội bộ và SHA-256. [Ghi chú bản ứng viên](RELEASE-NOTES.md)

## Lịch sử các nhánh và kết quả kiểm thử

Các trạng thái, chỉ dẫn và giới hạn bên dưới được ghi tại từng commit trước khi hợp nhất. Các kết luận về giấy phép gốc trong hồ sơ P010 chỉ áp dụng cho phiên bản được kiểm toán khi đó.

## P011.2c — Neon Arena UI

**P011.2b_TECHNICAL_PERFORMANCE_PASS_AT_0c869d6 / P011.2c_XVFB_TECHNICAL_PASS_AT_93ee5de; physical visual UAT NOT_RUN.** Native Iced refresh based on user reference: navy/blue panel system, cyan X and magenta O, cached neon marks, responsive square 15×15 grid, amber latest move, real match status, opponent/provider controls and coordinate input. [Design and acceptance](docs/P011_NEON_ARENA_UI.md). This branch is separate from frozen P010 audit and does not invalidate or replace previously accepted packages. Engine, provider, Cargo.toml and Cargo.lock unchanged. No merge or release.

## P011.2c.1 — Pixel checks across resets

At `e9853c1`, the Engine panel uses the player's color on handoff. The result keeps the search stats and move on one line. Across two modes, 68/68 pairs matched outside the count band and 68/68 clean/probe pairs matched in full. Both desktop CI jobs passed 404 tests each. On Xvfb the original 60-sample p95 was **20.4118 → 13.7288 ms**, below 25.51475 and 50 ms. The separate compact-counter comparison was slower at **13.6636 → 16.9091 ms**. See the review for all nine comparisons and the small differences against a fresh repaint. Physical UAT remains open.

[Pixel review and screenshots](docs/evidence/P011.2c.1-pixels-e9853c1.md) · [Runs and hashes](docs/evidence/p011-pixels/runs.json) · [Next steps](docs/evidence/p011-cost/next.md)

## P011.2c.1 — Visual refinement cost

The frozen stable-heading and refinement builds show higher first-X detection latency in both modes after refinement. Timestamped reads at 1 ms polling still separate many paired observation intervals. Private probes measured additional right-panel damage, clip work and text repaint. Moving the count next to its label at `b3147a7` removed its separate damage rectangle and brought the original 60-sample p95 to **10.2380 ms** against **13.4560 ms** baseline, below 18.4560 ms and 50 ms. Linux and Windows passed 403 tests each. The visual artifact validates 24 exact hover restoration pairs and minimum-size scrolling. The original counter pixel failure remains archived. [Cost review](docs/evidence/P011.2c.1-cost-b3147a7.md)

## P011.2c — Visual refinement on Xvfb

[Independent review](docs/evidence/P011.2c-refinement-93ee5de.md) · [measurements, hashes and frame checks](docs/evidence/p011-93ee5de/acceptance.json) · [original evidence ZIP](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49715047883/artifacts/16962785064)

At `93ee5de`, the scroll thumb clears the controls, including at 900×620. The coordinate field and action fit above the fold. Wheel input reaches the history below. The panel shows a compact Expert badge and six recent moves in two columns. Four amber corners mark the latest move. Hover stays in one cell and restores exactly at all three sizes. Windows and Linux passed 403 tests each. All 184 archived PNGs and 160 timings were checked. **Original p95 was 13.4670 ms baseline and 13.5280 ms candidate**, within 50 ms and 18.4670 ms. Only 60 observations count toward this gate.

The direct, separate 20-sample comparison against the stable heading build showed **10.1777 → 13.5279 ms** p95 (+3.3502 ms). Nine of ten candidate observations were slower. Preserve this finding alongside the passing gate. It measures the combined visual changes on one host. More information is needed to identify an individual cost.

### Development plan

1. Compare incremental and full repaint on the saved strips. Measure the cost of the Engine handoff, reset and next move separately. Preserve previous failures and the original acceptance schedule.
2. Confirm high-DPI layout and native input on Windows and Linux. Cover keyboard coordinates, scroll, all modes, undo, reset, swap and the winning line. Record real active-frame intervals, physical latency and human visual review separately. No desktop sign-off yet.
3. Keep the frozen P010 audit and original package bytes intact. No merge or release.

## P011.2b — Engine first move accepted on Xvfb

[Attribution and direct renderer measurements](docs/evidence/P011.2b-first-move-ceb616a.md) · [controlled repair and acceptance](docs/evidence/P011.2b-first-panel-0c869d6.md) · [raw measurements and artifact hashes](docs/evidence/p011-0c869d6/acceptance.json)

At `ceb616a`, the Engine thinking heading wrapped and displaced the panel. The isolated probe recorded a median 26 damage rectangles and 870 clip adjustments against 5 and 163 with two players. At `0c869d6`, a compact Engine heading preserved the explicit thinking status and stopped this displacement. Windows and Linux passed 401 tests each. Original first-X p95 was **13.7755 ms baseline and 10.3801 ms candidate**, passing both 50 ms and 18.7755 ms. The four diagnostic groups remain separate. The frozen-cache comparison alone improved 39.0909 → 10.0497 ms. All 16 strict hover pairs were identical. Earlier failures remain recorded.

## P011.2b — CI-host runtime attribution (historical)

[Independent review](docs/evidence/P011.2b-attribution-24123e5.md) · [24123e5 data](docs/evidence/p011-24123e5/audit.json) · [376b223 data](docs/evidence/p011-376b223/audit.json) · [d42020a data](docs/evidence/p011-d42020a/audit.json)

The first two attempts remain incomplete. Coordinate edits lost event evidence at `24123e5`. The 120 ms post-hover image still showed the entire overlay at `376b223`. Both harness repairs preserve failed observations and the strict zero-pixel requirement. At `d42020a`, ordinary CI and the separate diagnostic completed. Independently reviewed 90 first moves, nine untraced dense lanes, nine intrusive lanes, 4,320 instruction samples and 216 coordinate edits. First-move p95 was 16.4464 / 42.0385 / 39.0436 ms for original / overdraw / cache. Bounded cache improved the dense-board comparison against overdraw. At that stage the Engine first-move gap remained unexplained. The original `86d826b` run failed at 28.645 ms against 14.674 ms. No diagnostic sample enters acceptance.

Earlier entries below record the history of each experiment. Their pending actions are superseded by the current plan above.

P011.2: [preflight evidence](docs/evidence/P011.2-preflight-e788730.md). Added real X11 framebuffer screenshot/latency evidence on Linux with exact original accepted baseline, paired 30 positions per variant, three resize sizes, actual hover/move/reset and independent evidence verifier. No physical UAT, FPS or candidate visual acceptance until actual evidence is reviewed.

P011.2b: [first-attempt failure and remediation evidence](docs/evidence/P011.2b-first-attempt-5a9b1fc.md). Ordinary exact-head CI 2/2 PASS, 394 tests per OS. Visual run 49516235330 failed at baseline startup: dynamically loaded XKB X11 library missing/unloadable. Add `libxkbcommon-x11-0` to the technical runner, verify SONAME and required symbols before build, and retain complete startup stderr on failure. New exact-head workflow pending; no screenshot or paired latency acceptance yet. Original packages, UI application source, engine and Cargo.lock unchanged in this remediation.

P011.2b remediation: [exact-head failure and detector repair evidence](docs/evidence/P011.2b-remediation-291ddcf.md). Ordinary CI 2/2 PASS (394 tests per OS); XKB runtime 4/4 symbols PASS. Visual run 49517496880 rendered the baseline and the actual Neon Arena candidate, but the legacy bounding-box detector incorrectly included same-RGB pixels from the side panel. Baseline lane 0 completed (15 samples, five screenshots); candidate failure screenshot reviewed independently. Corrected detector requires 15 regular bands per axis and all 225 empty cell interiors, preserving the original exact-RGB, square and density gates. Local regression 8/8 and exact archived screenshot replay 4/4 PASS. New exact-head CI and full paired runtime evidence remain pending. No change to application source, Cargo.lock, frozen P010 or original accepted packages.

P011.2b render integrity: [exact-head review and resize remediation](docs/evidence/P011.2b-grid-detector-bee14ce.md). Ordinary CI 2/2 PASS (394 tests/OS), 8/8 detector regressions and 4/4 old archive replays PASS. Actual candidate render at 1200×840 and 900×620 passed; resize to 1408×1056 revealed real cyan overpaint outside the changed cell, consistent with Tiny-Skia unclipped widget shadow rendering (not a detector false negative). Keep exact RGB gates, reject the corrupted archived screenshot, eliminate custom widget shadow blur and retain cyan borders/board mark halos. Full fresh A/B/B/A still required; candidate binary retained solely as an internal CI evidence member for independent execution. Added full-grid checks after hover/reset. Engine/provider/Cargo.lock, original packages and frozen P010 unchanged. No distribution or physical UAT clearance.

P011.2b final rendering integrity: [independent exact-head evidence](docs/evidence/P011.2b-rendering-c346b4e.md) and [summary JSON](docs/evidence/p011-c346b4e/final.json). Exact head `c346b4e0d4fff440111bd1dbfad2cad1e0ae043e`, ordinary run 49524261937 and visual run 49524261707: 3/3 jobs PASS, 395 tests per OS, 20/20 verified screenshots, 72/72 full-grid checks, all 60 first-move observations. Former cyan overpaint not reproduced. Performance proxy FAIL (candidate p95 232.867 ms vs 13.605 ms baseline, 17.12x; target <=50 ms AND <=18.605 ms in this run). Independently reproduced slow hover on verified candidate binary and sampled main-thread raster gradient symbols. Targeted solid large surface fills, retain small gradients/mark halos; fresh original baseline acceptance plus separately scoped frozen gradient candidate A/B/B/A diagnostic pending. No P011.2c visual refinement, physical UAT, or distribution approval until appropriate gates. Frozen P010, original packages, engine/provider/Cargo.lock unchanged.

P011.2b performance remediation review: [final evidence](docs/evidence/P011.2b-performance-8171fc6.md) · [machine-readable summary and raw samples](docs/evidence/p011-8171fc6/final.json). Exact head `8171fc6ea3e19315582b92ca692c9cfea1081875`: ordinary/visual CI 3/3 PASS, 396 tests per OS, independent ZIP/40 PNG digests, 80/80 samples, 104 empty-grid checks. Same-run gradient ablation p95 229.712 → 68.211 ms (-70.31%), but original acceptance baseline 13.749 vs candidate 70.823 ms (required <=18.749 AND <=50 ms): FAIL. Four actual 1408×1056 empty screenshots retain 164 cyan-like edge pixels despite passing center checks. Local exact-binary probe reproduces residual UI latency; candidate mask raster samples support reducing repaint area. Candidate-only repair: no duplicate full-window background quad, static grid/label cache persists across moves, piece/hover geometry uses bounded live paths, filled hover border instead of stroke; stronger whole-grid pixel and pinned replay checks. Full fresh original gate and separate 20-sample solid→bounded-damage A/B/B/A pending. Numeric gate explicitly fails CI after capturing diagnostics if exceeded; upload remains always. No P011.2c yet; frozen P010, original packages, rules, engine, provider and Cargo.lock unchanged. No physical UAT or release.

P011.2b bounded damage: [failure disposition and actual local reproduction](docs/evidence/P011.2b-bounded-damage-745528f.md). Exact head `745528f43631ed757ab0f05e3cd5020300616a5d`: Windows/Linux CI 2/2 PASS, 397 tests per OS; 6/6 archived hover-edge replays PASS; visual run 49591972322 failed strict whole-board restoration before candidate timing. Verified original artifact, eight declared PNGs, baseline-only 15 samples. All three candidate sizes rendered without cyan residual. CI comparison and exact-binary local reproduction (5/5 adjacent hover sequences) identify 78 differing lattice pixels, max RGB channel delta 2. Do not relax equality. Candidate-only raster repair uses snapped opaque lattice strips and a three-logical-pixel hover guard; preserve static grid cache, bounded piece geometry, 60+20 sample schedules and all numeric gates. New archived exact-difference replay and actual before/after ROI snapshots allow independent restoration verification. Physical scale factors other than tested 1x and late-game/dense-board performance remain unverified. P010 has independently advanced its documentation, audit tooling and workflows; this UI repair does not modify that branch. Frozen P010 application/lock and original packages unchanged. No P011.2c, UAT or release until required evidence.

P011.2b Raster Edge: [final evidence](docs/evidence/P011.2b-raster-edge-c3de0a3.md) · [machine-readable summary and raw samples](docs/evidence/p011-c3de0a3/final.json). Exact head `c3de0a33ad7ef5186ba46061260bd736ed16169b`: Windows/Linux 2/2 PASS (398 tests per OS); independently verified 80/80 latency samples, 40 full-window captures, eight restoration PNGs, 104 empty-grid checks and 68 strict trace checks. Four before/after ROI pairs identical byte-for-byte, zero changed pixels. Same-run solid→raster p95 68.420→42.602 ms (-37.73%). Original acceptance p95 baseline 13.700 vs candidate 42.549 ms: absolute <=50 PASS, relative <=18.700 FAIL; numeric CI step correctly fails. Small local timing samples did not consistently reproduce the CI gap. Source inspection and click sampling justify testing redundant masked paint, not a proven residual root cause. Isolate removal of the opaque left-panel fill behind the opaque canvas; retain border and cached nonoverlapping navy margin strips, right panel unchanged; dark theme gutter around canvas is a deliberate visual tradeoff. Fresh 60-sample acceptance, existing 20 solid-reference diagnostic and new 20 same-host raster-reference diagnostic, strict restoration unchanged. No P011.2c until full performance gate passes. Frozen P010, engine, provider, Cargo.lock and original packages unchanged; no physical UAT, merge or release.

## P011.2b — bounded cache experiment

[Board overdraw evidence](docs/evidence/P011.2b-overdraw-50f920f.md). Original numeric gate still fails. Independently audited 100 samples, 60 screenshot hashes and dimensions, 16 restoration images, eight exact pairs and 8100 empty centers. Source inspection identifies repeated construction of unchanged piece geometry on redraw. Experiment: cache the occupied-cell union using Iced draw_with_bounds, clear on snapshot changes, retain existing static grid and hover paths. This is not a measured bottleneck attribution: cached union damage may increase move cost. Retain all original acceptance/replay gates and existing diagnostic groups; add separate 20-sample pinned overdraw reference A/B/B/A. No local Rust compile or new profiling measurement claimed. Physical UAT, dense-board performance and DPI remain unverified. No merge or release.

P011.2b bounded cache remediation: [exact-head independent evidence](docs/evidence/P011.2b-bounded-cache-86d826b.md) · [120 raw measurements and audit JSON](docs/evidence/p011-86d826b/final.json). At `86d826b936044ae9a616fb95e70b6d62a3a0c33d`, ordinary Windows/Linux 2/2 PASS (400 tests/OS); visual run 49671696480 all observations and ablations completed, numeric gate FAIL. Independently verified original ZIP and references, 80 captures, 32 played X/O count checks, 10,800 empty centers, 24 restoration images and 12 exact zero-pixel pairs, 14 archived replays. Baseline 9.674 vs candidate 28.645 ms p95: absolute <=50 PASS, relative <=14.674 FAIL. Isolated overdraw-to-cache p95 28.646→28.843 ms (+0.69%, 3/10 faster); no demonstrated cache benefit. Local exact-binary profiling did not consistently reproduce CI gap; mask_u8 appears but no causal residual bottleneck established. Actual local Xvfb winning line, undo, populated resize and reset pass; not physical UAT. Next CI-host runtime attribution on pinned binaries before further renderer remediation. No P011.2c yet, no engine/provider/lock/P010 changes, no merge/release.

## P011.2b — CI-host runtime attribution (implementation, diagnostic-only)

Dedicated [workflow](.github/workflows/p011-attribution.yml), [harness](tools/p011-runtime-attribution.py) and [verifier](tools/verify-p011-attribution.py). Input pins: original P008 Linux archive 16858296275; frozen overdraw 16908862557; bounded cache 16942741842. All archive and ELF binary digests are checked before execution; original manifest checked with frozen P009 verifier. The prior failed numeric acceptance at 86d826b is unchanged.

One Ubuntu 24.04 Xvfb runner executes six balanced permutations (5 fixed positions per variant per block, 90 first-move observations total; no tracing). Three balanced cyclic blocks each for separate untraced and intrusive dense lanes, actual two-player fixture 64 then 72 stones, no terminal line, per-position color checks, empty/occupied hover, strict before/after pixel equality and coordinate-input panel edits. Timing is first visible X/O ROI, not display scanout. Record raw untraced measurements, stage windows and main-thread /proc schedstat and context-switch deltas. Separate parent-only ptrace IP samples with ELF PT_LOAD mapping and raw addresses; symbol counts are not CPU-time fractions. If tracing is denied or incomplete, preserve explicit status and raw partial samples; do not substitute invented measurements. Full-frame changed pixels/bounding boxes are visible-difference observations, NOT renderer damage bounds. Exact cache hit/miss, invalidation time, mask and mark raster durations are unavailable from immutable binaries without suitable instrumentation; use stage-specific samples only as evidence to design a later isolated probe, not as proof of a causal hotspot. Coordinate field edits use fixed dwell and no latency assertion due to caret blink. No changes to renderer, engine, provider, Cargo.toml, Cargo.lock, P010, accepted packages or existing 120-sample acceptance workflow. No cherry-picked reruns; no P011.2c, physical UAT, merge or release. The completed independent review is linked at the top of this document.

P011 attribution preflight: [first-attempt failure and targeted harness remediation](docs/evidence/P011.2b-attribution-preflight-160a48f.md). Run 49701333208 stopped before runtime because shallow checkout lacks prior commit object; independently matched original 172-byte failure artifact (head.txt only). Pin the exact source tree and Cargo blobs instead. Actual local original 72-stone fixture verified; 112-pixel adjacent-hover residual in frozen original reference is preserved as diagnostic, not a candidate gate failure. Both Neon variants must still restore exactly. Explicit X11 input focus corrected local no-keyboard-input failure; preserve actual typed-field evidence. No new CI latency samples, no causal bottleneck established. See the later attempts and status above.

## Caro Iced v0.2.0 — Đấu AI

Ứng dụng desktop mẫu độc lập bằng Rust + Iced 0.14.0. Không sử dụng trình duyệt, Python hay JavaScript lúc chạy. Renderer Tiny-Skia CPU, bàn cờ Canvas, giao diện tiếng Việt. Bản P000 đã qua CI build/test Windows/Linux; kiểm thử desktop thực tế vẫn chưa thực hiện.

## EXPERIMENTAL DEVELOPMENT BRANCH — P001–P006

This candidate branch is isolated from the P000 physical UAT gate on master. It is not a release, and cannot replace the accepted P000 source until evidence supports it. P001/P002 source port: VCF/VCT, selective attacker/exhaustive defender, defensive pre-screen, tactical candidate retention, threat quiescence, killer/history ordering, expanded corpus and nine tactical regression tests. The screenshot fixture covers only the visible crop. The pre-cache P006 candidate passed run 49251549824; see master evidence. The 12-ply strategic / 24-ply tactical maximum and 1700 ms budget are configuration, not guaranteed depth or speed. UNKNOWN is not safe or losing; heuristic mate scores are never proof. No dependency, UI renderer, lockfile, rule or application-mode changes.

### Candidate checkpoints P003–P006 (implementation pending CI and measurement)

| Phase | Source implementation | Acceptance |
|---|---|---|
| P001 | VCF/VCT, defensive proof screen, threat quiescence | Exact-head CI PASS; physical/strength gates remain |
| P002 | Tactical regression corpus including screenshot and remote counters | Exact-head regression CI PASS; expand loss corpus |
| P003 | Conservative quiet LMR, full aspiration retry, killer/history/countermove | Pending paired strength and latency comparison |
| P004 | One reusable bounded TT allocation; old entries ordering-only (depth=0), no stale bound cutoff | Pending regression and profiling; warm-up/queue changes remain conditional |
| P005 | Opt-in two-lane shared-deadline search, private TTs, no UI activation | Prototype only; not full shared-TT Lazy SMP, not approved to enable |
| P006 | Color-swapped equal-budget self-play against pinned P000 engine, fixed seeded openings, cap distinct from draw, paired descriptive interval | 40 games complete, strength superiority not established |

Candidate CI correction: run 49250789086 Windows passed 25/25 library + 11/11 application tests and release build, but benchmark failed on the newly added quiet-midgame fixture because move 9 already won. Replaced it with three independently checked nonterminal fixtures (16, 22, 28 stones), added a unit test validating every benchmark fixture and immediate-win absence in quiet cases. Exact-head CI must be rerun. Added an automatic Ubuntu-only P006 full-budget pilot (2 color-swapped pairs, 1700 ms, max 225 plies, seed 42) with evidence artifact; this is a small descriptive pilot, not strength acceptance. 

No production promotion. P000 CI passed; physical UI evidence is still missing. P001–P006 source work is isolated on this branch by design and does not waive acceptance gates. Candidate still uses a single Expert setting, 12 strategic ply, 1700 ms turn budget. A selective mate score is not a certificate. See [candidate evaluation protocol](docs/P001_P006_EVALUATION.md).

### P006.1 — Incremental tactical cache experiment

Parent `4fb87af40843996454664175e3bd39c3e5191863` remains pinned for its full-budget tournament. This separate branch tests a semantics-preserving hot-path change: cache per-line four-seed flags and exact winning-hole masks, update only the four lines touched by a move, restore on undo, and deduplicate winning holes in board-index order. The old four-seed query scanned all packed lines, and winning-move enumeration scanned all empty cells and looked up threats. The new seed query is O(1); exact winning holes are read from line masks. Neither proof semantics, LMR policy, search budgets, nor default worker count are changed.

New tests: exhaustive 9,840 short ternary lines, 2,048 randomized play/undo states against independent directional scans, and crossing-hole deduplication, plus existing cache/reference tests. Exact-head CI passed at fb17bc7; controlled paired runtime measurement required before claiming a speedup.

### P006.1 — Exact-head CI PASS

Run [49252444487](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49252444487): 2/2 jobs, 81 test executions per OS, 80/80 benchmark samples <=2000 ms (worst 1700 ms). Full-budget pilot was skipped on this branch; smoke is not strength evidence. [CI evidence](docs/evidence/P006.1-cache-ci-fb17bc7.md).

### P006.2 — Extended tournament / A-B evaluation

**Checkpoint: P006.3a — P006.2_CI_AND_TOURNAMENT_PASS / STRENGTH_REVIEW_DESCRIPTIVE_COMPLETE / DIAGNOSTIC_REPLAY_NEXT.** Engine and Cargo.lock frozen. New dedicated workflow runs four five-pair shards (40 full-budget games total) plus a same-run fixed-depth comparison with exact pre-cache source. Independent replay of every recorded move and per-move timings; aggregated result only after all four shards. [Protocol](docs/P006_2_EXTENDED_TOURNAMENT.md). Results: 19W/20L/1D, 48.75%, paired 95% interval 38.75–58.75%; no superiority established. Both engines 640 timed moves, zero >2s. Normal CI 174 test executions per OS, 80/80 benchmark samples <=2s. All six artifacts independently rehashed; all 40 games replayed. [Final evidence](docs/evidence/P006.2-final-ee023f6.md), [strength review](docs/P006_3_STRENGTH_REVIEW.md). P006.3a: diagnostic loss replay/telemetry before any engine patch. P006.4 targeted remediation only if justified; P006.5 consolidated acceptance; P007/P008/P009 provider/packaging/runtime. Physical UAT still required; no promotion or default parallel activation.

### P006.3a — Tactical diagnostic replay and search telemetry

**Active checkpoint: P006.3b — EXACT_HEAD_CI_PASS / 244_CASE_DIAGNOSTIC_PASS / P006.4_QSEARCH_EXPERIMENT_NEXT.** Branch `candidate/p0063a-diagnostics`, parent `614414570e8ee84cc8c82828e1356e751ed75926`. Parent documentation CI 49261236240 and master documentation CI 49261293338 both 2/2 PASS. Implemented all 244 historical loss decisions, independent short-proof/root/horizon checks, opt-in stage and root-probe telemetry, same-run full-turn A/B versus frozen source and equal-work PVS comparison. [Protocol and acceptance](docs/P006_3A_DIAGNOSTIC_REPLAY.md). No engine policy change. Exact-head CI 49262731978 and diagnostic run 49262732122 both PASS (2/2 and 6/6), 210 tests per OS, 80/80 benchmark samples <=2s; 244/244 cases, 174/174 exact fixed-work matches, 2828/2828 root probes, 1548 short claims independently verified, 146 longer claims unverified. PVS 96.30% aggregate traced time, qnodes 91.10% of strategic nodes (not time). [Final diagnostic evidence](docs/evidence/P006.3b-final-4455128.md). P006.4: isolated qsearch candidate-generation experiment; preserve scheduler, proof semantics, frozen source, physical UAT/strength gates. No merge or release.

### P006.4 — Quiescence candidate-generation experiment

**Active checkpoint: P006.4b — EXACT_HEAD_CI_PASS / FIXED_WORK_EQUIVALENCE_PASS / PERFORMANCE_SCREEN_PASS / P006.5_STRENGTH_PENDING.** Tested `ac6feb398c1d3580d5f0801d4ef320e15ba10caf`: normal CI 2/2, diagnostic 6/6, 247 test executions per OS, 244/244 full turns, 522/522 exact fixed-work tuples, 1.24149x aggregate and 1.24725x median speed ratio, all 4 shards faster. All five ZIPs independently rehashed. [Final evidence](docs/evidence/P006.4b-final-ac6feb3.md). P006.5: diverse predeclared opening suite and paired equal-budget strength tournament versus frozen comparators. Physical UAT and strength promotion remain pending; no merge or release.

### P006.5 — Diverse Opening & Paired Strength Tournament

**Active checkpoint: P006.5b — EXACT_HEAD_CI_PASS / 160_GAME_EXECUTION_PASS / STRENGTH_NOT_ESTABLISHED / P006.6_LOSS_DIAGNOSTIC_NEXT.** Tested `403b06b904246d12cc046985e1b823a7b363964d`: normal CI 2/2, 310 tests per OS, 80/80 benchmark samples <=2s; tournament regression 105/105 and 16/16 shards, 160/160 games independently replayed, 17/17 ZIP hashes and manifests verified, 6587 timed turns <=2s, zero immediate tactical violations. P0063 43W/36L/1D, score 54.375%, interval 47.5–61.25%, PASS; P000 42W/36L/2D, score 53.75%, interval 46.25–61.875%, strength NOT_ESTABLISHED. Workflow intentionally failed only the preregistered strength assertion; no selective rerun. [Final evidence](docs/evidence/P006.5b-final-403b06b.md). P006.6: controlled replay of all 1353 decisions in 72 losses before any search policy change. No promotion, physical UAT, merge or release.

### P006.6 — Controlled loss diagnostics

**Active checkpoint: P006.6b — EXACT_HEAD_CI_PASS / LOSS_DIAGNOSTIC_PASS / NO_REPRODUCIBLE_BOUNDED_TACTICAL_DEFECT / P006.7_PVS_HOT_PATH_EXPERIMENT_NEXT.** Exact f4d55aa: 14/14 CI jobs, 348 test executions per OS, 38/38 dedicated regression, 1353 loss decisions and 2706/2706 traced replays, 9/9 ZIP hashes, 33230/33230 root probes, zero avoidable bounded losses, zero missed short opportunities, zero >2s. PVS 96.193% wall, qnodes 90.081% of strategic nodes; 1528 long claims unverified. [Final evidence](docs/evidence/P006.6b-final-f4d55aa.md). P006.7 controlled capped distinct-winning-hole query experiment; no strength retest or production promotion. No merge or release.

### P006.7b — Final performance disposition

**EXECUTION_PASS / PERFORMANCE_NOT_ESTABLISHED / NO_PROMOTION.** Exact bfe556cc54385dece4c6b2fcf27286b420c4c1ca: 1353 historical positions, 2706 full-turn calls, 3066/3066 identical fixed-work tuples, 9/9 original artifact ZIP hashes and manifests independently verified. Aggregate 1.0050776x < registered 1.03x; summary job intentionally failed performance assertion only. Preserve the rejected experiment at [independent final audit](https://github.com/learn-rust-with-me/caro-expert/blob/a531119b5b1faad1a797295b1f4422afbdbbe19b/docs/evidence/p0067-bfe556c/INDEPENDENT_REVIEW.md). Do not cherry-pick its engine patch.

The [benchmark](examples/p0067_hole_scan.rs) keeps both engines under `examples/support`. The application retains the P006.4 engine used by P006.8 and P011. [Protocol](docs/P006_7_HOLE_SCAN.md) · [Independent review](docs/evidence/p0067-bfe556c/INDEPENDENT_REVIEW.md).

### P006.8b — Native/symbol calibration acceptance

**Current active checkpoint: EXACT_HEAD_CI_PASS / NATIVE_SYMBOL_CALIBRATION_PASS / HOSTED_PERF_BLOCKED / OPERATOR_PROFILE_PENDING / NO_SUPPORTED_PATCH.** Tested `3e728ccf4821164342ca7f84e5ac759e53e0839c`: [CI 49478266155](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49478266155) 2/2 PASS, 383 tests per OS; [preflight 49478266065](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49478266065) 1/1 PASS, 35 tests; [calibration 49478266181](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49478266181) 9/9 PASS. All 12 job logs inspected; 10/10 original ZIP hashes and 173 manifest entries independently verified; 72 losses, 1353 positions, 1022 eligible fixed positions, 3066 paired comparisons (6132 exact archived tuples), 2706 full turns, 0 illegal/missed mandatory moves, 0 avoidable bounded losses, 0 >2s. Fixed-work symbol/native wall ratios 0.982886877 aggregate, 0.990225637 median, worst shard 1.007517731 (registered gates PASS). These are flag overhead measurements, not engine improvement. Frozen engine/board/lockfile unchanged. Hosted perf blocked in all 8 shards and preflight; local audit host had no perf executable, although the unprivileged cpu-clock syscall opened. No actual sampler evidence or bottleneck selected. [Protocol](docs/P006_8_PVS_PROFILE.md) · [Final acceptance](docs/evidence/P006.8b-final-3e728cc.md) · [Independent digests and metrics](docs/evidence/p0068-3e728cc/independent.json). **P006.8c status:** evidence commit CI 49485871971 2/2 PASS (383 tests/OS). Hosted perf remains blocked; current non-root Linux sampling-event probes at 499/199 Hz both returned EACCES and perf/rustc are absent. Operator launcher delivered, syntax and actual blocked-path archive verified; actual operator profiling still BLOCKED pending an eligible host. Use [Ubuntu launcher](tools/P0068c-operator.sh) from a normal user: `bash P0068c-operator.sh --probe-only`, then `--full` only if the real probes pass. Tested engine/driver stays at the exact source above. [P006.8c blocker evidence](docs/evidence/P006.8c-operator-blocked.md). No cherry-pick, engine patch, strength retest, merge or release.

### P007.2 — AI provider technical acceptance (candidate)

**Active development checkpoint: P007_TECHNICAL_PASS / REAL_PROVIDER_UAT_PENDING / P008_PACKAGING_NEXT.** On 2026-12-15 the operator explicitly deferred P006.8c actual execution to continue the roadmap. P006.8b native/symbol acceptance remains valid; P006.8c actual sampling, P006.8d attribution and P006.9 conditional engine remediation remain NOT_RUN / NOT_ESTABLISHED, never PASS. No profiling inference or strength promotion. Branch `candidate/p007-ai-provider` is based on `f017765ff9abb2c17641d55efde8609538e13f78`; original P006 branch and master are not merged or changed. Evidence/launcher CI [49488166011](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49488166011), attempt 1, passed 2/2 jobs, 383 tests per OS, logs inspected. Frozen engine, board and dependency blobs are unchanged.

P007.1 adds a provider selector (Ollama and local OpenAI-compatible Chat Completions), HTTP timeout presets 5/10/25 s (default 25), strict candidate validation, safe URL guard, fallback and socket-based contract tests. The three gameplay modes remain; default offline Rust Expert remains single-worker 12 ply / 1700 ms. Endpoint authentication and hosted OpenAI service integration are explicitly out of scope. No real Ollama or compatible-server UAT has run. See [P007 AI Provider](docs/P007_AI_PROVIDER.md). Exact-head `dfc26332c9934bc8fd761e3bb1a03fd6e092e85a`: [CI 49489477219](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49489477219), attempt 1, 2/2 jobs PASS, 392 test executions per OS (11 provider tests per OS, 9 net new), both locked builds PASS and recorded benchmark maximum 1700 ms. Full logs reviewed; no CI repair or rerun. [Final acceptance](docs/evidence/P007.2-final-dfc2633.md) · [Machine-readable evidence](docs/evidence/p007-dfc2633/technical.json). P008 candidate packaging may proceed separately; real model and desktop UAT remain NOT_RUN.

### P008.1 — Windows/Linux candidate packaging

**Historical P008.1 checkpoint: P007_TECHNICAL_PASS / P008_FIRST_ATTEMPT_INDEPENDENT_FAIL / EOL_FIX_CI_PENDING / RUNTIME_UAT_PENDING.** Separate branch `candidate/p008-packaging`, based on P007 final evidence `6e1682db82fbe16ee6444a1f6f5aab94cb6fe9ce`; accepted application source `dfc26332c9934bc8fd761e3bb1a03fd6e092e85a` remains byte-identical. [P008 packaging plan](docs/P008_PACKAGING.md). Produce native x64 Windows ZIP and Ubuntu 24.04 GNU/Linux tar.gz, exact source/run metadata, SHA-256, per-file manifests, dependency metadata, native loader report and independent archive audit. GitHub Actions internal candidate artifacts only, not installer/public release. Project root LICENSE is absent and third-party redistribution clearance is not established; do not redistribute. Real provider and desktop UAT remain NOT_RUN. P006 profiling deferred by user; no engine remediation/merge/release. First exact-head `0b1c6bb2c98f10d7256bc5f917f7152f2d975380`: ordinary CI [49494400775](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49494400775) 2/2 PASS (392 test executions/OS); package run [49494400889](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49494400889) attempt 1 native 2/2 PASS, independent FAIL (`lock SHA-256 mismatch`). Both original artifacts preserved. Confirmed Windows CRLF checkout bytes account for the lock and QUICKSTART digest differences. Added LF checkout attributes and raw Git blob checks before/after build, canonical independent verification and real Git EOL regression; no app source or lock blob changed. [First-attempt evidence](docs/evidence/P008.2-first-attempt-0b1c6bb.md). Full new-head attempt required; no mixing old/new artifacts. P009 was conditional on technical package PASS; see final acceptance below.

### P008.2b — Final package technical acceptance

**Accepted P008 checkpoint: P008_PACKAGE_TECHNICAL_PASS / P009_RUNTIME_UAT_PENDING / NO_RELEASE.** Exact `53dbe31517e7b5b7e60859946e7fe6a073b27f91`, ordinary CI [49496358034](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49496358034) 2/2 PASS (392 tests/OS, worst recorded Expert benchmark 1700 ms); packaging [49496358146](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49496358146) 3/3 PASS, 8 verifier tests/OS including Git EOL regression. All 5 job logs fetched and reviewed; 3/3 original ZIPs independently rehashed, 2/2 inner archives and binary headers/hashes, 10 manifest entries, 491 dependency identity memberships and 8 frozen source digests verified. No old artifacts mixed. [Final evidence](docs/evidence/P008.2b-final-53dbe315.md) · [Machine-readable audit](docs/evidence/p008-53dbe315/technical.json). P009 may now prepare a package-pinned operator harness, without rebuilding application or marking runtime UAT PASS. Physical desktop, real providers, license and redistribution gates remain pending. No merge/release.

### P009.1 — Runtime operator harness (candidate)

**Historical P009.1 checkpoint: P008_PACKAGE_TECHNICAL_PASS / P009_ORIGINAL_CI_PASS / P009_EVIDENCE_STATUS_FIX_CI_PENDING / ACTUAL_RUNTIME_UAT_NOT_RUN.** Isolated branch candidate/p009-runtime from P008 final evidence `9ba263008a842ab1e73549ab92cd2a0278b3534b`. Standalone Python standard-library [operator harness](tools/p009-operator.py) verifies accepted original Actions ZIP, inner archive and binary/manifests/frozen pins, extracts to a fresh temporary directory, optionally launches the native app and collects process logs and a manual checklist. No rebuild, no admin, no new Rust dependency. [Operator instructions](docs/P009_RUNTIME.md). Dedicated CI verifies actual pinned P008 artifacts and rejects tampered/missing inputs, never launches GUI. Physical desktop/provider/performance and distribution gates remain pending; no merge/release.

### P009.2 — Exact-head audit and evidence-status fix

Original exact `036e999e717d564c8a878d0995b03801885a7a2f`: [CI 49499900487](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49499900487) 2/2 PASS, 392 tests/OS; [harness 49499900642](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49499900642) 2/2 PASS, 3/3 cases/OS. Independent rehash of the same three P008 ZIPs and all eight frozen Git blob pins passed. Additional local technical I/O-failure injection exposed premature `static_verification=PASS` before extraction. Fixed tooling only; local Linux audit of both original packages with revised evidence and four-case suites passed 4/4 each. Full new exact-head ordinary CI and Windows/Linux harness CI required before final handoff. [Audit and remediation evidence](docs/evidence/P009.2-audit-036e999.md). No rebuild of accepted operator packages, no UAT simulation, no merge/release.

### P009.2b — Final harness technical acceptance

**P009_HARNESS_TECHNICAL_PASS.** Exact `51d00bcb50033206243f59b283eddfd2703c304a`: [CI 49502617874](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49502617874) 2/2 PASS, 392 tests/OS, locked release builds, recorded worst Expert wall 1700 ms; [harness 49502617962](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49502617962) 2/2 PASS, 4/4 cases/OS including extraction-failure status and retained evidence digest checks. All four full job logs reviewed. Frozen source and Cargo.lock unchanged, three original P008 ZIP hashes rechecked. [Final technical evidence](docs/evidence/P009.2b-final-51d00bc.md).

### P009.3 — Actual Operator Testing

**P009 checkpoint (operator deferred 2026-12-15): WINDOWS_PROCESS_EXIT_ZERO_REPORTED / REMAINING_OPERATOR_UAT_DEFERRED / LINUX_ACTUAL_UAT_NOT_RUN / NO_RELEASE.** Initial Windows operator evidence reports package verification PASS, actual process exit code 0 after 75.89 s, no stdout/stderr. Independently matched 5/5 metadata files to original accepted Windows package; no operator checklist entries completed. GUI, gameplay, provider and performance gates remain pending. [Initial Windows evidence review](docs/evidence/P009.3-windows-initial.md). The operator explicitly deferred the remaining manual steps on 2026-12-15 to continue development. Preserve the initial Windows report; no unexecuted UAT or timing gate is PASS. Next independent technical work: P010 distribution-readiness audit on `candidate/p010-distribution-readiness`; no package rebuild or P006.8c repeat. No merge/release.

### P010.1 — Frozen dependency and distribution-readiness audit

**Historical P010.1 local checkpoint: P009_REMAINING_UAT_DEFERRED / P010.1_LOCAL_INVENTORY_PASS / EXACT_HEAD_CI_PENDING / DISTRIBUTION_BLOCKED.** Separate branch `candidate/p010-distribution-readiness`. Original accepted package run 49496358146 attempt 1: 223 Windows + 268 Linux dependency memberships; union 275 identities (274 third-party plus app), 216 common, no metadata conflict, all third-party records declare a license string. Root license absent, notice review and advisory scan NOT_RUN. Local technical inventory and rejection checks passed against the preserved original packages and previously verified lock identity extraction. [P010 plan](docs/P010_DISTRIBUTION_READINESS.md) · [Local inventory evidence](docs/evidence/P010.1-local-inventory.md). Exact-head raw Git lock and artifact CI required; then security and notice review. No app source/lock/package modifications, no new operator steps or release.

### P010.1 final acceptance and P010.2 candidate

**Historical P010.2 implementation checkpoint: P010.1_INVENTORY_TECHNICAL_PASS / P010.2_SECURITY_PROVENANCE_CI_PENDING / DISTRIBUTION_BLOCKED.** Exact P010.1 head `ea66bd957633085020dce4afd17a78cef2c2b39a`: ordinary CI [49512441975](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49512441975) 2/2 PASS, inventory [49512442023](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49512442023) 1/1 PASS, all three logs reviewed; independently downloaded inventory and both original P008 packages, 275/275 inventory identities match the frozen 371 lock identities. [Final evidence](docs/evidence/P010.1-final-ea66bd9.md) · [Machine-readable summary](docs/evidence/p010-ea66bd9/final.json). P010.2 adds a dated RustSec snapshot audit, all 370 registry archive checksum checks, static PE/ELF inspection and CI action inventory; findings and technical failures remain separately classified. New audit workflow uses read-only permissions and full action SHA pins; ordinary CI and inventory refs hardened using observed action commits. Original application, lock and accepted packages unchanged. No P009.3/P006.8c repetition, no UAT simulation, no merge/release.

### P010.2 — Final audit execution acceptance

**Historical P010.2 checkpoint: P010.1_INVENTORY_TECHNICAL_PASS / P010.2_AUDIT_EXECUTION_PASS / SECURITY_REVIEW_REQUIRED / P010.3_NOTICE_REVIEW_NEXT / DISTRIBUTION_BLOCKED.** Exact `73d8fdfa33e3ebec9ed6e058f76fdd31d790e8c9`: ordinary CI [49514215908](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49514215908) 2/2 PASS (392 tests/OS), inventory [49514215972](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49514215972) 1/1 PASS, security [49514216073](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49514216073) 1/1 PASS. Both P010 heads' seven full job logs reviewed; five original ZIPs rehashed, 275 inventory and 371 lock identities independently reconciled, all 370 CI registry archive checks MATCH; raw lock digest unchanged. RustSec 0.23.0, pinned database 1650 advisories: zero vulnerability-class entries, two open warnings (ttf-parser 0.25.1 unmaintained and lru 0.16.4 unsound). No reachability or clearance conclusion. Native static evidence and 58 legacy mutable action references recorded. [Final audit evidence](docs/evidence/P010.2-final-73d8fdf.md) · [Machine-readable evidence](docs/evidence/p010-73d8fdf/final.json). Next: P010.3 notice review plus explicit open security follow-up; no dependency changes or package rebuild without separate authorization, no P009.3/P006.8c repeat, no master merge or release.

### P010.3 — Locked crate notice and feature audit

**Current checkpoint: P010.3_NOTICE_COLLECTION_TECHNICAL_PASS / FEATURE_PARSER_REPAIR_CI_PENDING / NOTICE_CLEARANCE_NOT_ESTABLISHED / SECURITY_REVIEW_REQUIRED / DISTRIBUTION_BLOCKED.** New [P010.3 protocol](docs/P010_3_NOTICE_AUDIT.md), actual checksum-pinned upstream legal text collection and indexed obligation-review CSV, native exact-P008-toolchain feature graphs for lru and ttf-parser, and 58 historical action ref replacements with verified full commit SHA [mapping](docs/evidence/p0103-action-pins.json). No change to frozen app, Cargo.lock or accepted P008 packages. Local network and Rust tooling unavailable; actual notice collection and feature graphs require dedicated native CI and independent artifact verification. First workflow run [49594105493](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49594105493) failed before jobs; corrected unsupported job-level runner context. [Failure/repair evidence](docs/evidence/P010.3-first-workflow-failure.md). No notice clearance or dependency-remediation claim, no historical UAT rerun, merge or release.

### P010.3b — Independent audit and feature-parser repair

Exact head `3c847d2b1ba3b47514a84b5819793c4255774b2a`: [49594320363](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49594320363) and [49594320475](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49594320475) 5/5 jobs PASS, all five logs reviewed. All three original audit artifacts and two original P008 packages independently rehashed; 274/274 checksum records, 496/496 blobs, 746 references, 274 CSV rows and all eight frozen source Git blobs match. 254 identities have nonempty named legal candidates; 20 missing-text and 11 resource-review identities remain open. 58 pin replacements independently match; 74/74 literal uses refs now pinned. Native graph shows lru absent, ttf-parser selected/compiled; historical binary reachability not established. Detected actual ANSI-contaminated feature tokens in original report. Fixed tooling only, local replay 6/6 actual archived trees + 3/3 targeted cases PASS; require new exact-head CI and fresh artifacts, no mixed attempts. [Audit evidence](docs/evidence/P010.3b-audit-3c847d2.md) · [Machine-readable evidence](docs/evidence/p010-3c847d2/audit.json). P010.4 remains gated; distribution blocked.

### P010.3c / P010.4a — Technical acceptance and upstream recovery

P010.3c exact b95285e818919fd01c32984e55fcaecb1fe8a3aa: runs 49599285592 and 49599285643, 5/5 jobs PASS, 13/13 regression groups, three ZIPs and 496 blobs independently rehashed, six clean feature trees verified. P010.4a recovery implementation uses locked crate VCS metadata and exact upstream revisions; 20 missing-text and 11 resource identities remain OPEN pending actual recovery evidence. [Evidence](docs/evidence/P010.4a-recovery.md). Distribution BLOCKED. No root license selection or source/lock/package changes.

### P010.4b.1 — Targeted recovery remediation

Original exact 43c83b86b3841b3721e1231bc6ecc10655bc58ff: 6/6 jobs PASS across ordinary, notice/feature and recovery CI. Independent recovery artifact validation: 24/24 text references, 7/7 blobs, 11 exact upstream revision/path hashes, 20 recovery identities, 11 resource identities, 37 resources. hexf-parse source mapping fixed with matching upstream SHA-256 and CC0 declaration, but named text missing; iced_tiny_skia exact commit API 422, OPEN. Exact font byte spans confirmed for Fira Sans and Iced Icons on both platforms and Cantarell on Linux. New recovery checks, binary full-resource search and 274-row matrix plus eight regression cases, fresh exact-head CI required. [Evidence](docs/evidence/P010.4b.1-remediation.md) · [Readiness report](docs/P010_4_READINESS_REPORT.md). Distribution BLOCKED; no root license or alternatives selected.

## Kế hoạch lịch sử ngày 2026-12-14

**Historical P000 checkpoint: FINAL_CI_PASS / PHYSICAL_UAT_PENDING. Current active development: P010.4b.1 targeted recovery remediation CI pending; P010.3c technical acceptance PASS; original notice collection technical gate passed, full notice clearance unestablished; P010.1 inventory and P010.2 audit execution PASS, security review required and distribution blocked. P009.2b technical acceptance PASS; P009.3 remaining operator observations explicitly DEFERRED, not PASS. Full runtime UAT remains unestablished.**

Nhánh P000 lịch sử: `master` (mã ứng dụng); P007 làm việc trên nhánh ứng viên riêng, không merge master/main. Baseline trước patch: `156cdddc679836323568f64ea6a1d182bc981ccf`. Giữ nguyên Cargo.toml, Cargo.lock, Iced 0.14, luật Freestyle 15×15, Expert duy nhất, MAX_DEPTH=12, BUDGET_MS=1700 và ba chế độ chơi. Không tự xác nhận CI/UAT chưa chạy.

### P000 — UI responsiveness

- [x] P000.1: Cache geometry trong Canvas State; invalidation theo toàn bộ bàn cờ, last move, winning line và kích thước (Iced Cache). Hover là overlay riêng; yêu cầu redraw khi ô hover đổi.
- [x] P000.2: Chuyển forced/candidate evaluation của Ollama khỏi async executor; serialize công việc CPU nặng bằng mutex trên blocking pool, bỏ tác vụ đã hủy trước/sau khi vào gate; giữ generation guard.
- [x] Thêm 5 regression tests cho cache, hover, cancellation và serialization. Bước cargo test đã thành công trên Windows/Linux trong run ứng viên (xem trạng thái bên dưới).
- [x] P000.3: Nghiệm thu CI exact-head `174c920a1eb9321ef1a03da05cef7256d3232223`, run [49249726603](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49249726603): 2/2 jobs PASS, 27/27 tests mỗi OS, locked release build, PowerShell syntax Windows PASS, 16/16 benchmark samples ≤2000 ms (worst 1700 ms mỗi OS). Đã đọc job logs. [Final CI evidence](docs/evidence/P000.3-final-ci.md).
- [x] Chuẩn bị operator harness Windows `tools/Measure-Desktop.ps1`, hướng dẫn [P000 Desktop UAT](docs/P000_DESKTOP_UAT.md) và CI dùng `--locked` + kiểm tra cú pháp PowerShell. Chưa thực thi harness trên máy thật.
- Candidate source SHA `0ced54215b8bc760e0c5885faa5468e1db50a781`, run [49249090974](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49249090974), quan sát lúc cập nhật: validate (windows-latest): tests success, release success, benchmark success, job success; validate (ubuntu-latest): tests success, release success, benchmark success, job success. Kiểm tra lại job logs khi có; không ghi kết quả benchmark chưa đọc. Commit bổ sung chỉ thay đổi docs/tooling/CI, không thay Rust source hay Cargo.lock.
- [ ] Desktop UAT release: 30+ lượt trung cuộc, hover liên tục, reset/undo trong khi AI nghĩ, resize, đổi chế độ và Ollama fallback. So sánh trên cùng máy/cùng thế cờ với baseline; ghi CPU/GPU, renderer, frame time p50/p95/p99, click-to-visible latency, cold/warm search latency. Mục tiêu p95 frame time ≤33 ms, click-to-visible p95 ≤50 ms, Expert wall-time mục tiêu ≤2 s. Đây là ngưỡng mục tiêu, chưa đo.
- [ ] Nếu vẫn khựng: profile Tiny-Skia raster/composite, event loop, font, cold initialization, CPU/allocations; chỉ cân nhắc WGPU tùy chọn và bounded queue sau khi đo. Gate một công việc CPU không đồng nghĩa hàng đợi hữu hạn.

### Nhánh thử nghiệm P001–P006 — CI PASS, full-budget pilot hoàn thành

- Candidate [candidate/p001-p006-expert](https://github.com/learn-rust-with-me/caro-expert/tree/candidate/p001-p006-expert) exact SHA `4fb87af40843996454664175e3bd39c3e5191863`; [run 49251549824](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49251549824) 2/2 jobs PASS. 75 test executions mỗi OS (bao gồm test dùng chung được chạy lại trong example), 80/80 benchmark samples <=2000 ms trên Windows/Linux và hai chế độ; worst 1700 ms. [Evidence](docs/evidence/P006-pilot-ci-4fb87af.md).
- P006 full-budget pilot Linux: 2 cặp đảo màu, 4 ván, seed 42, 1700 ms; 3 thắng/1 thua/0 hòa/0 cap, score 75%. Khoảng bootstrap mô tả [0.50,1.00], cỡ mẫu quá nhỏ để kết luận Elo hoặc sức mạnh vượt trội. [Artifact](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49251549824/artifacts/16734455996).
- P005: hai lane private-TT không tăng depth nhất quán; giữ một worker mặc định. Chưa phải shared-TT Lazy SMP đầy đủ, chưa có UI latency comparison.
- P006.1 [incremental tactics](https://github.com/learn-rust-with-me/caro-expert/tree/candidate/p006-incremental-tactics), engine SHA `fb17bc77cf5db40c1e754be76e0cc515cec20229`: [run 49252444487](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49252444487) 2/2 jobs PASS, 81 test executions mỗi OS, 80/80 benchmark samples <=2000 ms (worst 1700 ms); differential 9840 line patterns và 2048 play/undo states PASS. [CI evidence](docs/evidence/P006.1-cache-ci-fb17bc7.md).
- P006.2 tooling exact-head `ee023f6ba0c4308a3afe222cff4df87a95a4a4a5`, engine/board/Cargo.lock không đổi. [Run 49257322807](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49257322807) tổ chức 20 cặp khai cuộc khác nhau, 40 ván đảo màu, 1700 ms, 4 Linux shards; lưu raw move/time/depth/proof traces và replay độc lập. Tournament hoàn thành: 40/40 replay hợp lệ, 19 thắng/20 thua/1 hòa, score 48.75%, paired bootstrap 95% [38.75%,58.75%]; không chứng minh tăng sức mạnh. 640 lượt mỗi engine, không lượt nào >2s.
- P006.2 controlled cache A/B job PASS: 20/20 exact score/move/node/qnode matches ở depth 6, cùng runner; aggregate speedup 1.206852x, elapsed giảm 17.14%, median từng thế 1.140–1.225x. [A/B evidence](docs/evidence/P006.2-cache-ab-ee023f6.md). Không suy diễn thành tăng tốc toàn bộ mỗi lượt hoặc UI latency.
- **Checkpoint: P006.3a — P006.2 CI/tournament protocol PASS; strength superiority NOT_ESTABLISHED; loss diagnostic replay next. P000 physical UAT remains a promotion gate.** Normal CI [49257322441](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49257322441) PASS, 174 test executions per OS, 80/80 benchmark samples <=2s. [Final evidence](https://github.com/learn-rust-with-me/caro-expert/blob/614414570e8ee84cc8c82828e1356e751ed75926/docs/evidence/P006.2-final-ee023f6.md), [strength review and all 20 loss traces](https://github.com/learn-rust-with-me/caro-expert/blob/614414570e8ee84cc8c82828e1356e751ed75926/docs/P006_3_STRENGTH_REVIEW.md). Candidate median 1285.5765 ms vs baseline 251.2865 ms; no causal inference from different move sequences. All 6 ZIP hashes independently matched and 40 games replayed. P006.4 remediation only after reproducible failure; P006.5 consolidated acceptance; P007 provider/P008 packaging/P009 runtime. Giữ một worker mặc định; không merge engine thử nghiệm vào master, không release.

### P006.3a — Active diagnostic candidate (isolated)

**Historical checkpoint: P006.3a implementation (subsequently accepted in P006.3b below).** Parent candidate `614414570e8ee84cc8c82828e1356e751ed75926`: [CI 49261236240](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49261236240) 2/2 PASS, 174 test executions per OS, 80/80 benchmark samples <=2s. Master documentation `eb54b850ec2d721bccc18149de0946bd50ff0d8d`: [CI 49261293338](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49261293338) 2/2 PASS, 27 tests per OS, 16/16 benchmark samples <=2s. These are historical exact-head results.

- Active branch [candidate/p0063a-diagnostics](https://github.com/learn-rust-with-me/caro-expert/tree/candidate/p0063a-diagnostics), diagnostic source `445512883ae1f802afc6706aaaf061b095d5f08f`. Separate branch preserves the frozen P006.2 tournament pins and stable master engine.
- [Diagnostic protocol](https://github.com/learn-rust-with-me/caro-expert/blob/445512883ae1f802afc6706aaaf061b095d5f08f/docs/P006_3A_DIAGNOSTIC_REPLAY.md): 244 decisions from all 20 historical losses, independent root/pattern and short-proof checks, opt-in stage telemetry, full-turn and equal-work same-run A/B against the exact frozen engine. No search-policy change, no dependency change.
- [Normal CI 49262731978](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49262731978) and [diagnostic workflow 49262732122](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49262732122) are the new source gates. Headless regression job 151560568880 passed 36/36; four full replay shards, summary, Windows/Linux final CI and A/B acceptance still pending at this observation. P006.4 only with evidence of a reproducible defect or measured bottleneck. No engine merge, default parallel activation or release; physical UAT gates remain open.

### P006.3b — Diagnostic final acceptance / P006.4 active experiment

**Checkpoint: P006.4 — SOURCE_IMPLEMENTED / EXACT_HEAD_CI_AND_A_B_PENDING.** Diagnostic source `445512883ae1f802afc6706aaaf061b095d5f08f`: [normal CI 49262731978](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49262731978) 2/2 PASS; [diagnostic 49262732122](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49262732122) 6/6 PASS; [master docs 49262876208](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49262876208) 2/2 PASS. 210 candidate test executions per OS; 80/80 benchmark samples <=2s. 244/244 diagnostic decisions, 174/174 equal-work matches, 2828/2828 root probes, 1548 short proof claims independently checked, 146 long claims remain unverified. All 5 ZIP hashes verified; [durable evidence](https://github.com/learn-rust-with-me/caro-expert/blob/bd0dceb787c433f11bac0b62462544018518ad78/docs/evidence/P006.3b-final-4455128.md).

- PVS including quiescence 96.30% of aggregate traced time; qnodes 91.10% of strategic nodes, not time. No reproducible tactical correctness error established in tested subset. Keep VCF/VCT/defense budgets.
- Active experimental branch [candidate/p0064-qsearch](https://github.com/learn-rust-with-me/caro-expert/tree/candidate/p0064-qsearch) source `ac6feb398c1d3580d5f0801d4ef320e15ba10caf`, [protocol](https://github.com/learn-rust-with-me/caro-expert/blob/ac6feb398c1d3580d5f0801d4ef320e15ba10caf/docs/P006_4_QSEARCH_OPTIMIZATION.md). Optimize candidate materialization only (do not rank/allocate irrelevant quiet moves), preserve search semantics. Require differential tests, 522 exact repeated fixed-work A/B comparisons, 244 full-turn replays, predeclared performance screen and locked exact-head CI. Results not yet accepted. Preserve candidate P006.2/P006.3 and stable master source. No strength claim, no merge, no release. P006.5 consolidated strength/physical gate remains pending.

### Roadmap sau P000

| Phase | Việc tiếp theo | Gate |
|---|---|---|
| P001 | Tích hợp v0.3.0 Expert Tactical: VCF/VCT, threat-space, quiescence, defensive proof | CI + tactical regression + benchmark cùng ngân sách |
| P002 | Tactical solver verification: thắng/chặn, phản công, double-three, false threats; thêm thế cờ người dùng | Không tuyên bố forced win nếu proof chưa đầy đủ |
| P003 | LMR, aspiration windows, killer/history/countermove; giữ 12 ply/1700 ms | Paired benchmark, không regression chiến thuật |
| P004 | Persistent TT, giảm allocation, warm-up và bounded latest-job queue nếu profiling chỉ ra bottleneck | Cancellation, stale-result, memory cap |
| P005 | Lazy SMP có giới hạn CPU, chỉ bật nếu cải thiện strength không làm xấu UI | UI latency, wall time, self-play |
| P006 | Self-play tournament, fixed openings, tactical corpus | Báo cáo seed, version, số ván, khoảng bất định |
| P007 | AI provider mở rộng, timeout và fallback | Mock provider + Ollama thật |
| P008 | Windows/Linux packaging và runtime UAT | Artifact + SHA-256 + acceptance thực tế |

**Quy trình tiếp tục:** đọc mục này, xác minh HEAD và CI, xử lý lỗi P000 trước P001, cập nhật checkpoint/evidence sau mỗi giai đoạn. Đối với P007, commit/push vào nhánh ứng viên riêng, không force-push, không merge master/main, không release tự động. Kết thúc mỗi lượt phát triển, trình bày checkpoint kế tiếp cùng prompt có thể dùng lại. Không ghi PASS cho UAT/benchmark chưa chạy.

### Chạy thử bản release và thu bằng chứng trên Windows

```powershell
git pull --ff-only origin master
$sha = (git rev-parse HEAD).Trim()
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\Measure-Desktop.ps1 -ExpectedCommit $sha -Launch
```

Script không tự nghiệm thu thao tác trên GUI. Sau khi chơi thử, mở thư mục evidence được in ra, điền `operator.md` và gửi lại kết quả. Xem quy trình đối chiếu baseline trong [P000 Desktop UAT](docs/P000_DESKTOP_UAT.md).

## Chế độ

- **Bot Rust (offline)**: engine chuyên dụng, không cần mạng, chỉ có Expert (rất khó).
- **AI Provider (local)**: Ollama hoặc máy chủ OpenAI-compatible; model thực sự chọn một nước từ danh sách tối đa 12 ứng viên có xếp hạng (có thể có nhiều nước chiến thuật bắt buộc); engine Rust kiểm tra nước thắng/chặn duy nhất trước, kiểm tra tính hợp lệ của phản hồi và dự phòng khi lỗi/timeout.
- **Hai người**: chơi X/O luân phiên trên cùng máy.

Luật được chọn cho MVP: Freestyle Gomoku, 15 × 15, X đi trước, từ 5 quân liên tục trở lên là thắng; không áp dụng luật chặn hai đầu, Renju, Swap2 hay cấm overline. Không phải luật Caro Việt Nam chuẩn chặn hai đầu.

## Windows — build và chạy

Yêu cầu Rust stable mới nhất (rustup), MSVC toolchain, Visual Studio Build Tools với workload **Desktop development with C++** nếu máy chưa có compiler/linker. Kiểm tra bằng `rustc --version` và `cargo --version`. Lần đầu build cần mạng để tải dependency và đủ dung lượng đĩa.

Trong PowerShell, mở thư mục chứa `Cargo.toml`:

```powershell
cargo test --all-targets
cargo run --release
```

Hoặc dùng script build có kiểm tra exit code và SHA-256:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\Build.ps1
.\target\release\caro-iced.exe
```

`Run.ps1` có thể chạy app đã build, hoặc gọi Build.ps1 khi chưa có executable. Không cần quyền administrator để chạy app đã build. Không thay đổi chính sách execution policy của hệ thống; Bypass ở ví dụ trên chỉ có hiệu lực cho tiến trình gọi script. Có thể dùng trực tiếp lệnh cargo nếu không muốn dùng script.

## Ubuntu/Linux có GUI

```bash
sudo apt update
sudo apt install -y build-essential pkg-config libfontconfig1-dev libxkbcommon-dev libwayland-dev libx11-dev libx11-xcb-dev
cargo test --all-targets
cargo run --release
```

Cần Rust stable và phiên desktop X11/Wayland. Ubuntu Server không GUI phù hợp để chạy Ollama, không phải để hiển thị app này.

## Kết nối AI Provider (local)

Xem [P007 AI Provider](docs/P007_AI_PROVIDER.md) cho lựa chọn OpenAI-compatible (llama.cpp/LM Studio) và timeout HTTP 5/10/25 giây. Hướng dẫn Ollama bên dưới vẫn áp dụng khi chọn provider Ollama.

1. Khởi động Ollama trên PC hoặc server đã cài Ollama.
2. Tải model nhẹ: `ollama pull qwen2.5:1.5b`. Đây là cấu hình khởi đầu, không phải kết quả đo RAM/tốc độ trên máy của bạn.
3. Nếu chạy trên PC: URL `http://127.0.0.1:11434`. Nếu chạy trên Ubuntu Server: ưu tiên tunnel SSH an toàn từ Windows (thay `user` và địa chỉ thật):

   ```powershell
   ssh -N -L 11435:127.0.0.1:11434 user@192.168.1.100
   ```

   Giữ phiên SSH mở, trong app nhập `http://127.0.0.1:11435`. Nếu có reverse proxy HTTPS/VPN/LAN riêng được bảo vệ, dùng URL gốc phù hợp. Không mở cổng Ollama trực tiếp ra Internet; API mặc định không xác thực. App không hỗ trợ header xác thực hoặc proxy URL có path prefix ở bản này.
4. Trong app chọn **AI Provider (local)**, chọn **Ollama**, nhập URL và tên model rồi bấm **Kiểm tra kết nối**. Test gọi `/api/tags` để xác minh model. Chọn **Ván mới** nếu muốn chơi từ đầu. X luôn đi trước.
5. Đánh X/O; sau mỗi nước hợp lệ app gửi thế cờ và danh sách ứng viên qua `/api/chat` với JSON schema `{ "row": 8, "col": 9 }`, tọa độ 1–15. Không gửi dữ liệu tài khoản. Khi endpoint lỗi, phản hồi sai hoặc timeout HTTP đã chọn (mặc định 25 giây), app chuyển sang engine Rust. Nguồn nước đi được hiển thị ở panel.

Không dùng ChatGPT Desktop subscription làm API endpoint; tích hợp chỉ dành cho máy chủ cục bộ/tin cậy, Ollama hoặc OpenAI-compatible không yêu cầu API key. Có thể thay bằng model khác đã tải nếu hỗ trợ structured outputs. Model ngôn ngữ nhỏ không mặc định chơi mạnh hơn engine tìm kiếm.

## Expert duy nhất — mục tiêu 1–2 giây

| Cấp | Độ sâu tìm kiếm tối đa (ply) | Ngân sách mỗi lượt | Số ứng viên root tối đa thông thường |
|---|---:|---:|---:|
| **Expert** | **1–20** (mặc định 12) | **1200 ms** | **16** |

Bot Rust có ngân sách 1.200 ms mỗi lượt. Sau mỗi vòng tìm kiếm, bot dùng thời gian của hai vòng gần nhất để ước lượng chi phí tìm sâu thêm một ply. Nếu dự kiến vòng tiếp theo sẽ kết thúc sau mốc 750 ms tính từ đầu lượt, bot trả về nước tốt nhất ở độ sâu vừa hoàn tất. Vòng đã bắt đầu vẫn có thể chạy đến giới hạn 1.200 ms.

Độ sâu thực tế phụ thuộc CPU và thế cờ. Nước khai cuộc, thắng ngay hoặc chặn bắt buộc có thể trả về gần như tức thì. Nếu hết giờ trước khi hoàn tất độ sâu đầu tiên, bot dùng ứng viên hợp lệ được xếp hạng cao nhất. Ngân sách này áp dụng cho engine Rust. AI Provider có timeout HTTP riêng 5, 10 hoặc 25 giây, mặc định 25 giây.

### Tối ưu v0.2.0

- Bảng lookup 65.536 mẫu 8 ô mã hóa 2 bit/ô; tính threat của X/O qua bốn đường packed, giảm việc quét cửa sổ lặp lại trong sắp xếp ứng viên.
- Cache lân cận, điểm đường và nước thắng ngay, cập nhật chỉ vùng ảnh hưởng sau mỗi nước. Undo phục hồi snapshot của bốn đường thay vì tính lại.
- Partial selection chỉ sắp xếp top-K, luôn giữ đủ các nước thắng/chặn ngay; TT chỉ đổi thứ tự trong tập ứng viên đã chọn.
- Transposition table 65.536 slot cố định, kiểm tra hash/tag, chuẩn hóa khoảng cách mate; Principal Variation Search với full-window re-search khi cần.
- Engine tìm kiếm sâu dần đến 20 ply hoặc số ô trống còn lại trên bàn. Ở cuối mỗi nhánh, bot có thể xét thêm tối đa 6 ply chiến thuật. Khi tìm các nước tạo thế bốn, bot chỉ xét những đường đã có ít nhất ba quân cùng bên trong một đoạn năm ô không bị chặn.

### Kiểm tra tốc độ trên máy thật

```powershell
cargo test --all-targets
cargo run --release --example expert_bench -- --strict
cargo run --release
```

Benchmark gồm 4 thế cờ, mỗi thế chạy 2 lần, in độ sâu thực tế, node, engine ms, wall ms, node/giây và tọa độ. `--strict` yêu cầu mọi mẫu không vượt quá 2000 ms (bỏ cờ nếu chỉ muốn đo); thời gian biên dịch Cargo không tính vào kết quả. Chạy ở chế độ release để đánh giá tốc độ; không dùng debug. Mẫu này chưa đo trực tiếp độ trễ UI hoặc sức mạnh Elo, và không đại diện cho toàn bộ thế cờ. CI chạy benchmark release không strict để thu số liệu, tránh kết luận sai do tài nguyên runner dùng chung.

## Điều khiển

- Trong menu **Giao diện**, chọn **Neon Arena** để đặt quân giữa ô vuông hoặc **Cổ điển** để đặt quân tại giao điểm. Bạn có thể đổi giao diện ngay trong ván. Ứng dụng ghi nhớ giao diện cho lần mở sau.
- Bấm **Toàn màn hình** để mở rộng bàn cờ. Bấm **Thoát toàn màn hình** hoặc nhấn Esc để trở về bố cục thường mà vẫn giữ ván đang chơi.
- Bảng **Nước đi** hiển thị sáu nước gần nhất, từ mới đến cũ, với số nước, quân và hàng/cột. Nhãn hàng và cột của nước mới nhất được gạch dưới trên bàn cờ.
- Ở giao diện **Cổ điển**, X là quân đen và O là quân trắng. Một chấm đỏ ở tâm đánh dấu quân vừa đặt, kể cả nước thắng. Ở giao diện **Neon Arena**, quân X hoặc O vừa đánh có nét sáng và dày hơn các quân trước. Các quân thắng được tô xanh.
- Hoàn tác một nước khi chơi hai người, hoặc về lượt người chơi gần nhất khi đấu AI (kể cả khi AI đang suy nghĩ).
- Ván mới, đổi bên hoặc đổi chế độ sẽ reset bàn. Mỗi yêu cầu AI có ID riêng; bỏ kết quả cũ khi reset/undo, hủy tìm kiếm bằng atomic flag. Mô hình AI nhận bản sao bàn cờ; không thay đổi trực tiếp state.
- Kéo **Độ sâu tìm kiếm** từ 1 đến 20 ply hoặc dùng **−** và **+** để chỉnh từng 1 ply. Mức mới áp dụng từ lượt bot tiếp theo và được giữ khi tạo ván mới trong cùng phiên. Đây là giới hạn tìm kiếm chiến lược. Bot có thể dừng sớm hoặc phân tích sâu hơn ở các nhánh chiến thuật.
- Trong chế độ AI Provider, thanh kéo chỉ điều chỉnh bot Rust dự phòng. Thay URL/model có hiệu lực ở yêu cầu kế tiếp. Chế độ hai người ẩn thanh kéo.
- Mọi phân tích CPU của Rust/Ollama chạy qua worker Tokio `spawn_blocking` có gate một tác vụ CPU nặng; HTTP vẫn async. Canvas cache tách khỏi hover. Chưa có đo độ trễ GUI thực tế.

## Cấu trúc

```text
src/
  main.rs       Khởi động Iced và cấu hình cửa sổ
  app/
    mod.rs      Trạng thái ván và xử lý sự kiện
    view.rs     Bố cục cửa sổ, bảng nước đi và các điều khiển
    bot.rs      Tác vụ bot chạy nền, hủy lượt và chuyển sang bot dự phòng
    display.rs  Đọc và lưu tùy chọn hiển thị
    tests.rs    Kiểm thử hành vi ứng dụng
  board.rs      Luật và board 15x15, Zobrist hash
  engine.rs     Expert-only, packed threat lookup và PVS
  lib.rs        API dùng chung cho app và benchmark
  arena_theme.rs  Bảng màu và kiểu widget
  provider.rs   Ollama/OpenAI-compatible HTTP, timeout, JSON validation
  ui_board.rs   Iced Canvas và hit-testing
examples/expert_bench.rs  Benchmark release
Build.ps1       Kiểm thử, build Windows và SHA-256
Run.ps1         Chạy Windows
.github/workflows/ci.yml  CI Windows/Linux khi đưa lên GitHub
```

## Kiểm thử và giới hạn bàn giao

Đã viết các unit test cho 4 hướng thắng, overline, không wrap hàng, ô trùng/out-of-range, hòa, hash hoàn tác, thắng/chặn bắt buộc, open four, incremental evaluation, cancellation, tọa độ, stale response, hoàn tác cặp nước và JSON/URL guard. Bổ sung test so sánh threat lookup với bộ tính tham chiếu, cache play/undo, các nước bắt buộc không bị cắt, deadline và TT mate score. CI workflow có trong repository; patch P000 cần xác minh run đúng commit mới nhất.

**Chưa nghiệm thu runtime P000:** CI ứng viên đã PASS; chưa có số đo Desktop UAT/Ollama thật. Cargo.lock đã lưu trong repo; patch không đổi dependency. Dùng `cargo test --locked --all-targets` và `cargo build --release --locked` để tái lập dependency graph.

UAT đề xuất gồm chơi đủ ba chế độ, kiểm tra thắng/hòa/undo, reset lúc AI đang nghĩ, đổi bên, kéo thanh độ sâu qua từng nấc từ 1 đến 20 ply, ngắt Ollama để kiểm tra fallback, thử model có và không có trên server, ghi lại độ sâu/thời gian Expert trong thế trung cuộc. Chỉ đánh dấu PASS sau khi chạy trên máy thật.

## Tài liệu API tham chiếu

- Iced 0.14 application, Canvas: https://docs.rs/iced/0.14.0/iced/
- Ollama structured outputs: https://docs.ollama.com/capabilities/structured-outputs
- Ollama chat: https://docs.ollama.com/api/chat

### P006.6b independent verification

[Independent audit](docs/evidence/P006.6b-independent.md) · [digests and flagged cases](docs/evidence/p0066-f4d55aa/independent.json). Run `python3 tools/check-p0066-proofs.py` from this checkout to verify the archived defense claims through five plies. Longer claims remain unverified. The [P006.7 A/B experiment](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49331872471) is isolated on `candidate/p0067-hole-scan` at `bfe556cc54385dece4c6b2fcf27286b420c4c1ca`. No speed or strength claim here.

P011.2b bounded cache build failure: [exact-head evidence](docs/evidence/P011.2b-cache-build-6d30f8d.md). All three jobs failed E0596 at the second winning-line stroke: closure already receives &mut Frame. Pass it directly, retaining cache experiment and unchanged gates. No fresh latency or screenshots produced; runtime profiling and acceptance pending fresh CI.

### P010.4b.2 — Final Technical Audit Acceptance; distribution BLOCKED

**P010.4B2_TECHNICAL_CI_AND_ARTIFACT_VERIFICATION_PASS / PUBLIC_DISTRIBUTION_BLOCKED / P010.4C_NEXT.** Independently reviewed all six original GitHub job logs at frozen exact-head `baa0569ecbbcd867c493c8845a49bd8e36b53f41`: build [49698254926](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49698254926) (Windows/Linux), notice/feature [49698254914](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49698254914) (3 jobs), recovery [49698254920](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49698254920) (1 job), all attempt 1 PASS. 392 Rust tests per OS, 8/8 targeted recovery and 13/13 notice regression groups PASS. All four original current-workflow ZIP hashes/CRC and both original accepted P008 ZIP package/sidecar/manifest hashes verified; five independently hashed exact full-length binary font spans across Windows/Linux retained. Recovery index: 18 exact-revision text *candidates*, `hexf-parse` source/declaration but separate text missing, `iced_tiny_skia` exact commit inaccessible. 274-row obligation CSV verified by SHA-256 `93dcd2ea11de50511a3ab8846a9aad34e8522b70c1141d1521fae91865291c90` (all alternative selections NOT_SELECTED, legal clearance NOT_ESTABLISHED). [Independent evidence](docs/evidence/P010.4b.2-final-audit.md) · [readiness decision](docs/P010_4_READINESS_REPORT.md). Fontello/Iced Icons glyph rights, source/notice obligations, root authorization, native reachability and outstanding security review block distribution. Next checkpoint **P010.4c Font Glyph Provenance & Obligation Closure**. Documentation commits after this accepted original exact-head must be independently checked; they do not invalidate earlier artifact evidence or substitute for new CI. No frozen source/lock/package changes, no UAT simulation, no main/master merge or release.

### P010.4c — Verified exact icon font lineage, unresolved rights

**P0104C_STATIC_PROVENANCE_VERIFIED / GLYPH_LICENSE_OPEN / NATIVE_CLOSURE_OPEN / DISTRIBUTION_BLOCKED.** Documentation-head Windows/Linux ordinary CI [49706185946](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49706185946) attempt 1 PASS, 392 Rust tests/OS. From original P008 Windows binary the 5700 contiguous Iced-Icons bytes hash to Git blob `f6b5a4edf585e8118f8fd28644719be0beacb1a7` exactly equal to `iced-rs/iced` tag `0.14.0`, which embeds `graphics/fonts/Iced-Icons.ttf` unconditionally. Seven Unicode glyph mappings identified, but the precise original Fontello license/author manifest is still missing. Source code MIT must not be treated as sufficient glyph redistribution authorization. The two original P008 binaries and 37 resource rows were re-inspected: five full-length positive byte-span hashes independently PASS, 69 negative source-byte checks remain original-CI-reported only, and pathname test/example scope does not prove exclusion. ELF native imports imply up to GLIBC_2.39 and Windows PE imports include VCRUNTIME140.dll; no clean-host dynamic closure. hexf CC0 declaration and standard authoritative CC0 legal code are distinct from missing exact-upstream named text; iced_tiny_skia exact VCS revision remains OPEN. All 274 license selections NOT_SELECTED, clearance NOT_ESTABLISHED, public distribution BLOCKED. [P010.4c evidence](docs/evidence/P010.4c-provenance-audit.md) · [Readiness](docs/P010_4_READINESS_REPORT.md). **Next P010.4d — exact glyph attribution, source and native obligation closure.** All frozen application source, Cargo.lock, original P008 packages and Expert configuration unchanged; no fabricated UAT/merge/release.

### P010.4d — Static replay accepted, distribution BLOCKED

At `c6bad67bff3510daa42ec3b4b3991c3c9efdb69c` both [ordinary CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49711537777) and [independent audit](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49711537947) succeeded, attempt 1. All 74 resource comparisons replayed. Two Linux Fiat symbol bodies match the locked assembly with branch protection. GLIBC_2.39 is weak, with a highest global GLIBC reference of 2.35. The existing Windows review host resolved 282 direct imports. No clean-machine acceptance. Six Font Awesome catalog candidates and one Iced logo candidate have measured outline support. Rights remain OPEN. No yanked entries among 370 registry records at collection. Legal clearance NOT_ESTABLISHED, security REVIEW_REQUIRED.

[Evidence](docs/evidence/P010.4d-static-audit.md) · [274 obligations](docs/evidence/p0104d/obligations.csv) · [37 resources](docs/evidence/p0104d/resources.csv) · [Next P010.4e](docs/evidence/p0104d/continue.md)

### P010.4e — Static audit accepted, distribution BLOCKED

At `4ecb6abeb39a9b38541a47fc110206d7fca0b0c3`, [Windows and Linux CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49716091624) and [static inspection and verification](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49716091641) passed on attempt 1. The two original P008 packages and all 74 resource comparisons were verified. Of 108 ring executable sections, 35 match in full. Another 38 Linux and 12 Windows sections match only after excluding relocation fields. The exact Cantarell font and its upstream OFL text were located. Fira Sans terms and rights for all seven Iced glyphs remain OPEN. Host signatures do not establish clean runtime or security clearance. Legal clearance NOT_ESTABLISHED, security REVIEW_REQUIRED.

[Report](docs/evidence/P010.4e-native-rights.md) · [CI and job logs](docs/evidence/p0104e/ci.json) · [274 obligations](docs/evidence/p0104e/obligations.csv) · [37 resources](docs/evidence/p0104e/resources.csv) · [41 object candidates](docs/evidence/p0104e/ring-notices.csv) · [Next P010.4f](docs/evidence/p0104e/continue.md)

### P010.4f — Native references and full-lock review

**Static audit accepted. Public distribution BLOCKED.** Technical commit `d4a9e963bda9a09a4cb36e2d6b6d478f3efcb224` passed [CI](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49721948560) and [independent replay](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49721948557). The pinned [security scan](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49720581190) covered all 371 lock identities. Two informational warnings remain under review. No yanked records among 370 registry entries on 16 December 2026. The two original P008 packages, 74 resource comparisons and 108 ring sections were verified. Of 1,339 relocation fields, 1,280 address checks matched. For the other 59 only referenced constant bytes were confirmed. The Cantarell notice passed an offline text check. Fira's exact Iced introduction is known. Seven glyph rights and distribution authorization remain open. Legal clearance NOT_ESTABLISHED. No UAT, merge or release.

[Report](docs/evidence/P010.4f-target-audit.md) · [Run and job register](docs/evidence/p0104f/ci.json) · [Security](docs/evidence/p0104f/security.json) · [274 identities](docs/evidence/p0104f/review.csv) · [Native checks](docs/evidence/p0104f/relocations.csv) · [Next P010.4g](docs/evidence/p0104f/continue.md)
