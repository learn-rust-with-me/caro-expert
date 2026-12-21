# Caro Rust tools

Run from the repository root. The tools have their own Cargo manifest and lockfile.

```sh
cargo test --locked --manifest-path tools/Cargo.toml --all-targets
cargo run --locked --manifest-path tools/Cargo.toml --bin p009-operator -- ORIGINAL_ZIP --verify-only
```

Use `cargo run --locked --manifest-path tools/Cargo.toml --bin NAME -- ARGS`.
The workflows in `.github/workflows` show the pinned inputs and order of operations.

| Task | NAME | ARGS |
| --- | --- | --- |
| Check a Windows host against an import list | `windows-static` | `docs/evidence/p0104d/native.json` |
| Rebuild the ring CSV | `p010-evidence` | `ring-notice-map PATH_TO_RING_0.17.14_CRATE` |
| Rebuild the ring JSON | `p010-evidence` | `index-ring PATH_TO_RING_0.17.14_CRATE` |
| Test the original Cantarell notice | `p010-evidence` | `test-notice PATH_TO_COPYING` |
| Review native files, objects, relocations and fonts | `p010-static` | `analyze`, `objects`, `glyphs` or `verify` |
| Check layout | `test-p011-layout` | `panel REFERENCE BINARY OUT` or `refinement BINARY OUT` |
| Replay counter observations | `p011-pixel-trace` | `test-counter ZIP` |
| Replay pixel observations | `p011-pixel-trace` | `verify ZIP --head SHA --run RUN --sha DIGEST --out FILE [--attempt N] [--repair]` |

The P010 evidence commands print CSV or JSON to stdout. Keep the archived reports
unchanged when comparing a new run. Live P011 measurements use Linux X11 with
XTEST, and sampling uses Linux x86-64 process tracing. Offline replay reads
the captured files. The `python_random` module implements deterministic sampling
in Rust so historical seeds reproduce their original sequences.
