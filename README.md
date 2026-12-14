# Caro Iced v0.2.0 — Đấu AI

Ứng dụng desktop mẫu độc lập bằng Rust + Iced 0.14.0. Không sử dụng trình duyệt, Python hay JavaScript lúc chạy. Renderer Tiny-Skia CPU, bàn cờ Canvas, giao diện tiếng Việt. Bản P000 đã qua CI build/test Windows/Linux; kiểm thử desktop thực tế vẫn chưa thực hiện.

## CURRENT DEVELOPMENT PLAN — 2026-12-14

**Checkpoint: P000.3 — FINAL_CI_PASS / PHYSICAL_UAT_PENDING.**

Nhánh làm việc: `master` (mã ứng dụng); `main` không thay đổi. Baseline trước patch: `156cdddc679836323568f64ea6a1d182bc981ccf`. Giữ nguyên Cargo.toml, Cargo.lock, Iced 0.14, luật Freestyle 15×15, Expert duy nhất, MAX_DEPTH=12, BUDGET_MS=1700 và ba chế độ chơi. Không tự xác nhận CI/UAT chưa chạy.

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

**Quy trình tiếp tục:** đọc mục này, xác minh HEAD và CI, xử lý lỗi P000 trước P001, cập nhật checkpoint/evidence sau mỗi giai đoạn. Commit và push trực tiếp vào `master` theo yêu cầu người dùng, không force-push, không đổi `main`, không release tự động. Kết thúc mỗi lượt phát triển, trình bày checkpoint kế tiếp cùng prompt có thể dùng lại. Không ghi PASS cho UAT/benchmark chưa chạy.

### Chạy thử bản release và thu bằng chứng trên Windows

```powershell
git pull --ff-only origin master
$sha = (git rev-parse HEAD).Trim()
powershell -NoProfile -ExecutionPolicy Bypass -File .\tools\Measure-Desktop.ps1 -ExpectedCommit $sha -Launch
```

Script không tự nghiệm thu thao tác trên GUI. Sau khi chơi thử, mở thư mục evidence được in ra, điền `operator.md` và gửi lại kết quả. Xem quy trình đối chiếu baseline trong [P000 Desktop UAT](docs/P000_DESKTOP_UAT.md).

## Chế độ

- **Bot Rust (offline)**: engine chuyên dụng, không cần mạng, chỉ có Expert (rất khó).
- **AI Ollama**: model thực sự chọn một nước từ danh sách tối đa 12 ứng viên có xếp hạng (có thể có nhiều nước chiến thuật bắt buộc); engine Rust kiểm tra nước thắng/chặn duy nhất trước, kiểm tra tính hợp lệ của phản hồi và dự phòng khi lỗi/timeout.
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

## Kết nối AI Ollama

1. Khởi động Ollama trên PC hoặc server đã cài Ollama.
2. Tải model nhẹ: `ollama pull qwen2.5:1.5b`. Đây là cấu hình khởi đầu, không phải kết quả đo RAM/tốc độ trên máy của bạn.
3. Nếu chạy trên PC: URL `http://127.0.0.1:11434`. Nếu chạy trên Ubuntu Server: ưu tiên tunnel SSH an toàn từ Windows (thay `user` và địa chỉ thật):

   ```powershell
   ssh -N -L 11435:127.0.0.1:11434 user@192.168.1.100
   ```

   Giữ phiên SSH mở, trong app nhập `http://127.0.0.1:11435`. Nếu có reverse proxy HTTPS/VPN/LAN riêng được bảo vệ, dùng URL gốc phù hợp. Không mở cổng Ollama trực tiếp ra Internet; API mặc định không xác thực. App không hỗ trợ header xác thực hoặc proxy URL có path prefix ở bản này.
4. Trong app chọn **AI Ollama**, nhập URL và tên model rồi bấm **Kiểm tra kết nối**. Test gọi `/api/tags` để xác minh model. Chọn **Ván mới** nếu muốn chơi từ đầu. X luôn đi trước.
5. Đánh X/O; sau mỗi nước hợp lệ app gửi thế cờ và danh sách ứng viên qua `/api/chat` với JSON schema `{ "row": 8, "col": 9 }`, tọa độ 1–15. Không gửi dữ liệu tài khoản. Khi endpoint lỗi, phản hồi sai hoặc timeout 25 giây, app chuyển sang engine Rust. Nguồn nước đi được hiển thị ở panel.

Không dùng ChatGPT Desktop subscription làm API endpoint; tích hợp hiện chỉ là Ollama HTTP API. Có thể thay bằng model khác đã tải nếu hỗ trợ structured outputs. Model ngôn ngữ nhỏ không mặc định chơi mạnh hơn engine tìm kiếm.

## Expert duy nhất — mục tiêu 1–2 giây

| Cấp | Độ sâu tìm kiếm tối đa (ply) | Ngân sách mỗi lượt | Số ứng viên root tối đa thông thường |
|---|---:|---:|---:|
| **Expert** | **12** | **1700 ms** | **16** |

Bỏ toàn bộ tùy chọn Dễ/Trung bình/Khó. Ngân sách engine Rust giảm từ 4000 xuống 1700 ms (57,5%); đây là thay đổi cấu hình, không phải tốc độ đo thực tế. Độ sâu thực tế phụ thuộc CPU và thế cờ. Tối đa 3 ply extension; không đảm bảo luôn hoàn thành 12 ply. Nước thắng/chặn duy nhất và khai cuộc có thể trả về gần như ngay lập tức. Khi hết hạn, dùng nước từ iteration đã hoàn tất gần nhất (hoặc ứng viên hợp lệ xếp hạng cao nhất nếu chưa hoàn thành iteration). Kiểm tra deadline tại từng node; đây là ngân sách mềm, không bảo đảm thời gian wall-clock tuyệt đối dưới 2 giây trên mọi CPU hoặc khi hệ thống quá tải. Chế độ Ollama giữ riêng timeout HTTP 25 giây; không áp dụng cam kết 1–2 giây cho model ngoại vi.

### Tối ưu v0.2.0

- Bảng lookup 65.536 mẫu 8 ô mã hóa 2 bit/ô; tính threat của X/O qua bốn đường packed, giảm việc quét cửa sổ lặp lại trong sắp xếp ứng viên.
- Cache lân cận, điểm đường và nước thắng ngay, cập nhật chỉ vùng ảnh hưởng sau mỗi nước. Undo phục hồi snapshot của bốn đường thay vì tính lại.
- Partial selection chỉ sắp xếp top-K, luôn giữ đủ các nước thắng/chặn ngay; TT chỉ đổi thứ tự trong tập ứng viên đã chọn.
- Transposition table 65.536 slot cố định, kiểm tra hash/tag, chuẩn hóa khoảng cách mate; Principal Variation Search với full-window re-search khi cần.
- Iterative deepening đến 12 ply, alpha-beta và extension tối đa 3 ply; nhận diện nước thắng ngay cả ở độ sâu 0. Giữ nguyên luật, renderer và worker nền. Engine vẫn là tìm kiếm heuristic chọn lọc, chưa chứng minh bất bại.

### Kiểm tra tốc độ trên máy thật

```powershell
cargo test --all-targets
cargo run --release --example expert_bench -- --strict
cargo run --release
```

Benchmark gồm 4 thế cờ, mỗi thế chạy 2 lần, in độ sâu thực tế, node, engine ms, wall ms, node/giây và tọa độ. `--strict` yêu cầu mọi mẫu không vượt quá 2000 ms (bỏ cờ nếu chỉ muốn đo); thời gian biên dịch Cargo không tính vào kết quả. Chạy ở chế độ release để đánh giá tốc độ; không dùng debug. Mẫu này chưa đo trực tiếp độ trễ UI hoặc sức mạnh Elo, và không đại diện cho toàn bộ thế cờ. CI chạy benchmark release không strict để thu số liệu, tránh kết luận sai do tài nguyên runner dùng chung.

## Điều khiển

- Nhấn ô trống hoặc nhập `hàng,cột` (ví dụ 8,8), nhấn Enter/Đánh.
- Ô gần nhất có chấm sáng; các quân thắng được tô xanh.
- Hoàn tác một nước khi chơi hai người, hoặc về lượt người chơi gần nhất khi đấu AI (kể cả khi AI đang suy nghĩ).
- Ván mới, đổi bên hoặc đổi chế độ sẽ reset bàn. Mỗi yêu cầu AI có ID riêng; bỏ kết quả cũ khi reset/undo, hủy tìm kiếm bằng atomic flag. Mô hình AI nhận bản sao bàn cờ; không thay đổi trực tiếp state.
- Expert luôn cố định. Thay URL/model có hiệu lực ở yêu cầu kế tiếp.
- Mọi phân tích CPU của Rust/Ollama chạy qua worker Tokio `spawn_blocking` có gate một tác vụ CPU nặng; HTTP vẫn async. Canvas cache tách khỏi hover. Chưa có đo độ trễ GUI thực tế.

## Cấu trúc

```text
src/
  main.rs       State, Message, update, view, job lifecycle
  board.rs      Luật và board 15x15, Zobrist hash
  engine.rs     Expert-only, packed threat lookup và PVS
  lib.rs        API dùng chung cho app và benchmark
  ollama.rs     HTTP, schema JSON, validation, kết nối
  ui_board.rs   Iced Canvas và hit-testing
examples/expert_bench.rs  Benchmark release
Build.ps1       Kiểm thử, build Windows và SHA-256
Run.ps1         Chạy Windows
.github/workflows/ci.yml  CI Windows/Linux khi đưa lên GitHub
```

## Kiểm thử và giới hạn bàn giao

Đã viết các unit test cho 4 hướng thắng, overline, không wrap hàng, ô trùng/out-of-range, hòa, hash hoàn tác, thắng/chặn bắt buộc, open four, incremental evaluation, cancellation, tọa độ, stale response, hoàn tác cặp nước và JSON/URL guard. Bổ sung test so sánh threat lookup với bộ tính tham chiếu, cache play/undo, các nước bắt buộc không bị cắt, deadline và TT mate score. CI workflow có trong repository; patch P000 cần xác minh run đúng commit mới nhất.

**Chưa nghiệm thu runtime P000:** CI ứng viên đã PASS; chưa có số đo Desktop UAT/Ollama thật. Cargo.lock đã lưu trong repo; patch không đổi dependency. Dùng `cargo test --locked --all-targets` và `cargo build --release --locked` để tái lập dependency graph.

UAT đề xuất: chơi đủ ba chế độ, kiểm tra thắng/hòa/undo, reset lúc AI đang nghĩ, đổi bên, nhập tọa độ, ngắt Ollama để kiểm tra fallback, thử model có và không có trên server, ghi lại độ sâu/thời gian Expert trong thế trung cuộc. Chỉ đánh dấu PASS sau khi chạy trên máy thật.

## Tài liệu API tham chiếu

- Iced 0.14 application, Canvas: https://docs.rs/iced/0.14.0/iced/
- Ollama structured outputs: https://docs.ollama.com/capabilities/structured-outputs
- Ollama chat: https://docs.ollama.com/api/chat
