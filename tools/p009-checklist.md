# P009 operator observations — edit only after real interaction
Machine/OS, display/renderer, CPU/GPU, power mode:
Test date and operator (optional identifier):
Mark each PASS / FAIL / NOT_RUN, with observations and evidence filename.
- Desktop launched and visibly rendered, resize/hover/leave/reenter: NOT_RUN
- Two-player, coordinate input, wins/highlight, undo/reset/side swap: NOT_RUN
- Offline Expert: >=30 midgame turns, cold/warm timing and no stale moves after reset/undo/mode changes: NOT_RUN
- Real Ollama: model listed, actual model move (or recorded safe fallback), missing model, unavailable endpoint, timeout, reset/undo: NOT_RUN
- Real local OpenAI-compatible provider: model listed, actual model move (or recorded safe fallback), missing/unavailable/timeout and reset/undo: NOT_RUN
- Active frame interval p50/p95/p99 (target p95 <=33 ms), method/raw samples: NOT_MEASURED
- Click-to-visible p95 (target <=50 ms), synchronized method/raw samples: NOT_MEASURED
- Strict Expert wall-time <=2000 ms per sample, method/raw samples: NOT_MEASURED
- Paired P000 baseline on same machine/settings: NOT_RUN
- Clean-machine loader/dependency observations: NOT_RUN
- Failures, reproduction steps, actual model/server versions and timeout (no tokens or secrets):
A safe fallback is not proof of actual model-generated move. Process exit alone is not GUI UAT.
Do not replace unknown measurements with estimates. Review evidence/logs for private information before sharing.
