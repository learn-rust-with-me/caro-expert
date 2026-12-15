# Neon Arena UI — candidate P011.1

Status: P011.2b_XKB_RUNTIME_REMEDIATION_PASS / GRID_DETECTOR_REMEDIATION_CI_PENDING / VISUAL_ACCEPTANCE_INCOMPLETE / DESKTOP_VISUAL_UAT_NOT_RUN.

The user supplied a dark neon CARO / AI ARENA screenshot on 2026-12-15. This candidate implements its visual direction in native Rust/Iced 0.14, not a screenshot or web wrapper. Isolated branch from P010 head `73d8fdfa33e3ebec9ed6e058f76fdd31d790e8c9`; the P010 distribution/security baseline and original packages remain frozen and must not be replaced by this candidate.

## Design
- Deep navy gradient window, blue bordered rounded cards, compact single-row wordmark and cyan New Game button.
- Square 15×15 board with correct 01–15 labels on both axes, cyan X, pink O, cached bounded stroke halos, amber last-move border/dot, cyan legal hover, green actual winning line.
- Right-side scrollable match panel: live heading/status/count, undo/swap, opponent selection, Expert badge, provider controls, coordinates, and real latest move history. No fabricated Elo, recommended moves or prefilled board. All three modes remain available.
- Full-width bottom instruction bar. Default 1200×840; minimum 900×620; side panel scrolls at smaller sizes. Palette and widget styles in src/arena_theme.rs.
- Performance: preserve BoardState cache invalidation and uncached hover overlay; no animated blur, new assets, new crates, renderer change or engine logic change. Static layered strokes and card shadow only.
- Accessibility: X/O shape distinction; actual turn and win text; contrast assertions for foreground and button palette; disabled styles, focus border on input, original controls. Full WCAG and keyboard-accessible canvas are not asserted.

## Acceptance
1. Exact-head Windows/Linux ordinary CI: locked tests and build, existing engine/board/provider regressions, new palette contrast and resize geometry tests.
2. Actual desktop visual UAT at 1200×840 and minimum size; verify real rendered layout, no clipping, resize/DPI, scroll, hover, click-to-cell alignment, undo/reset/swap, all modes and actual win state. Record screenshot and latency, compare to accepted baseline on the same machine. Not executed here.
3. Original P008 package technical acceptance remains bound to its original bytes. New packaging, runtime acceptance, signing or redistribution require separate authorization and evidence. No merge or release.

The reference's sample count and skipped row label are not copied; the visible state is driven by Game. The sample threat/evaluation box is represented by real move history rather than a new engine capability.

## P011.2 — Visual fidelity & performance acceptance

[Preflight evidence](evidence/P011.2-preflight-e788730.md). Dedicated native Xvfb workflow observes actual app framebuffer on Linux, pairs original accepted baseline and candidate at the same size, records 30 first-move proxy samples each and 20 actual screenshots. New technical review target is explicitly not physical frame/display latency. Review exact-head ordinary CI plus visual workflow, download/hash and independently verify evidence with tools/verify-p011-visual.py; visually inspect the three window sizes and real played boards before accepting fidelity. Physical Windows/Linux desktop DPI, active-frame p95 <=33 ms, physical click-to-visible p95 <=50 ms and full gameplay/provider observations remain NOT_RUN. Do not overwrite P010 frozen source/packages or merge/release.

## P011.2b — first attempt disposition and targeted runner repair

Ordinary CI [49516235149](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49516235149) PASS (2/2, 394 tests per OS). Visual run [49516235330](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49516235330) failed before baseline window mapped, with zero completed lanes. Independent download and SHA-256 check of failure evidence identifies the `xkbcommon-dl 0.4.2` X11 loader panic, not a candidate-rendering regression. See [first-attempt evidence](evidence/P011.2b-first-attempt-5a9b1fc.md). Install `libxkbcommon-x11-0` on the Xvfb CI runner, capture package versions, and require successful dlopen of the SONAME and four loader symbols before testing. This also establishes a dynamic Linux runtime dependency for later distribution documentation, not a modification to the frozen P010 audit or packages. Re-evaluate both workflows at the remediation exact-head; require complete A/B/B/A, all screenshot digests, 60 raw observations, independent verifier and visual review. Do not weaken original gates or substitute a rerun for the recorded first-attempt failure.

## P011.2b — XKB repair accepted; detector-specific remediation

Exact head `291ddcf6a26cca076a2c2d00f84b4e3eddb31814`: [ordinary CI 49517496831](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49517496831) PASS, [visual CI 49517496880](https://github.com/learn-rust-with-me/caro-expert/actions/runs/49517496880) FAIL. XKB dependency installation, all four required symbols, release build, verified original baseline and baseline lane 0 succeeded. Actual candidate window mapped and screenshot was captured; the detector failed because the panel gradient shared the exact board RGB. This is a tooling false negative, not evidence of broken grid geometry. [Detailed independent evidence](evidence/P011.2b-remediation-291ddcf.md). Use dense row/column projections, exactly 15 regularly spaced bands on each axis and all 225 cell interiors; retain original exact RGB, square tolerance, minimum area and density. Eight regression groups and four pinned archive replays pass locally; rerun them in CI with original artifact SHA-256 pinned. Re-execute the entire A/B/B/A schedule at the new head, without pooling any measurements from incomplete runs. No candidate performance clearance until all 60 samples and 20 screenshot digests plus independent review are available. Visual refinement is separate and must use actual complete evidence. Physical UAT remains NOT_RUN; frame intervals NOT_MEASURED.
