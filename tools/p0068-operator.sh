#!/usr/bin/env bash
# Operator must already have permission for unprivileged perf events.
# No sudo, sysctl, setcap, dependency changes, or production writes.
set -euo pipefail
if [ "$#" -ne 2 ]; then
  echo "Usage: bash tools/p0068-operator.sh EXPECTED_HEAD NEW_OUTPUT_DIR" >&2
  exit 2
fi
manifest="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/Cargo.toml"
head="$1"
out="$(realpath -m "$2")"
test "$(git rev-parse HEAD)" = "$head"
test ! -e "$out"
git diff --exit-code HEAD --
git fetch --no-tags --depth=1 origin a722e481a9ebca5658d616e54b5a68cf6a8db4da a531119b5b1faad1a797295b1f4422afbdbbe19b
mkdir -p "$out/shards"
run="operator-$(date -u +%Y%m%dT%H%M%SZ)"
printf '%s\n' "$run" > "$out/run.txt"
cargo test --locked --manifest-path "$manifest" --lib perf_report::tests
for sh in 0 1 2 3 4 5 6 7; do
  cargo run --release --locked --manifest-path "$manifest" --bin p0068-run -- --out "$out/shards/p0068-$sh-a1" --shard "$sh" --head "$head" --run "$run" --attempt 1 --profile
done
cargo run --release --locked --manifest-path "$manifest" --bin verify-p0068 -- --root "$out/shards" --head "$head" --run "$run" --attempt 1 --profile --output "$out/summary.json"
