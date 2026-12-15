# P007 — AI provider expansion and fallback

## P007.1 scope and acceptance

Status: TECHNICAL_PASS / REAL_PROVIDER_UAT_PENDING / P008_PACKAGING_NEXT.

User decision 2026-12-15: defer Actual Operator Execution (P006.8c). Keep original P006 candidate at f017765ff9abb2c17641d55efde8609538e13f78; launcher CI 49488166011 attempt 1 passed 2/2, 383 tests per OS. Native/symbol flag calibration P006.8b stays PASS, actual sampling is NOT_RUN, attribution NOT_ESTABLISHED and conditional engine remediation P006.9 is deferred. This is not acceptance, a merge, or an engine optimization. Start independent P007 work on candidate/p007-ai-provider. Frozen engine blob 9232adb759e11f45cf7f14b9d8b30aeae04d7b05, board 0ae2d67fd24059df387801155d4df5136fa69e2d, Cargo.lock f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8, Cargo.toml cd0ef076810998195c2aade6ad77c8f2f268ae0f; 1700 ms, 12 ply, one worker. No merge/master/release or unexecuted UAT PASS.

### Provider contract

| Provider | Model check | Move request | Response |
|---|---|---|---|
| Ollama (default provider) | GET /api/tags, models[].name | POST /api/chat, format schema | message.content |
| OpenAI-compatible local | GET /v1/models, data[].id | POST /v1/chat/completions, non-stream | choices[0].message.content |

The app defaults to offline Rust, still three modes. Choose AI Provider (local), then provider. Enter a root URL, not /v1 or any other path. For Ollama default http://127.0.0.1:11434 and qwen2.5:1.5b; for a local compatible server default http://127.0.0.1:8080, enter the exact model ID reported by its model list. LM Studio often uses port 1234. Both are candidate integrations; compatibility with a specific version/model requires runtime testing. References: https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md and https://lmstudio.ai/docs/developer/openai-compat. Provider switch resets URL/model/timeout to that dialect's defaults; editing settings affects the next move, not an in-flight immutable request. Connection-test revision guard rejects old responses. Provider authentication/API keys/cloud endpoints intentionally out of scope. Only send the board to an explicitly selected trusted service, prefer loopback or existing protected SSH/VPN transport; do not expose a credentialless model server publicly.

HTTP timeout presets 5/10/25 seconds, default 25; connect timeout min(3 seconds, selected timeout). reqwest total request timeout includes body read; this is separate from Rust fallback's unchanged 1700 ms soft budget, candidate preparation and UI scheduling. No application-level retries. Client rejects redirects, proxy use, credentialed/query/fragment/path URLs, oversized (>128 KiB) responses, bad JSON and invalid/occupied/out-of-list moves. No server error body echoed. Generic contract intentionally uses no vendor-specific JSON-mode parameter; local strict JSON coordinate validation is authoritative. Rust checks immediate win/unique block and generates allowed candidates before HTTP; errors fall back to unchanged Rust Expert. Reset/undo/mode change cancels pending move and generation guard drops stale results. Single CPU worker gate unchanged.

### Acceptance checklist

- [x] Exact-head locked CI Windows/Linux (all targets, release build, existing benchmark/smoke).
- [x] Review both job logs and actual loopback HTTP tests: correct endpoint/payload/model matching, malformed list, HTTP error/redirect, invalid JSON/coordinate, response bound, timeout, invalid input, forced Rust bypass, real Rust fallback, in-flight cancellation and stale connection response.
- [x] Confirm frozen production engine/board and Cargo files byte-identical.
- [ ] Real Ollama operator check with loaded model, missing model, unavailable server, timeout, reset/undo and fallback.
- [ ] Real OpenAI-compatible operator check with an actual locally loaded model, exact model ID, valid reply or safe fallback, timeout and reset/undo; no unsupported claims about particular models.
- [ ] Desktop GUI UAT on a real machine remains independent.

Mock server exercises actual TCP/HTTP socket but does not run a model; mock success cannot satisfy real provider UAT. No actual provider performance or strength claim.

## Next phase

P007.2 exact-head technical acceptance, evidence/CI review and simple real-provider operator instructions. After technical gates, packaging can proceed on separate candidate without marking runtime, P006 profiling or Desktop UAT PASS. Any P006.9 engine remediation requires the original measured attribution evidence.

## P007.2 final technical acceptance

Tested exact source dfc26332c9934bc8fd761e3bb1a03fd6e092e85a. Run 49489477219 attempt 1: 2/2 jobs PASS (Ubuntu 152352299149, Windows 152352299513), 392 test executions per OS including 11 provider tests each. Both complete logs inspected; locked build, benchmark and self-play smoke PASS, reported benchmark worst wall 1700 ms. Frozen source and Cargo pins verified. No rerun or technical CI repair. [Report](evidence/P007.2-final-dfc2633.md) and [machine-readable evidence](evidence/p007-dfc2633/technical.json). This validates mock HTTP behavior and Rust integration, not actual model service, UI interaction or strength. P008 internal candidate packaging can proceed independently. Real provider/desktop UAT remains NOT_RUN.
