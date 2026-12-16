#!/usr/bin/env bash
# P006.8c operator launcher. Runs the exact previously tested driver/harness.
# No root, sudo, setcap, sysctl, automatic installs, selective reruns, or engine edits.
set -Eeuo pipefail
umask 077
readonly HEAD_PIN=3e728ccf4821164342ca7f84e5ac759e53e0839c
readonly BRANCH=candidate/p0068-pvs-profile
readonly REPO=https://github.com/learn-rust-with-me/caro-expert.git
mode=full
case "${1:-}" in
  '') ;;
  --full) mode=full; shift ;;
  --probe-only) mode=probe; shift ;;
  -h|--help)
    printf '%s\n' 'Usage: bash P0068c-operator.sh [--probe-only|--full]' \
      'Default: --full. Probe-only records real perf availability at 499 and 199 Hz.' \
      'All attempts produce a new evidence directory under HOME; no automatic reruns.'
    exit 0 ;;
  *) printf 'Unknown argument: %s\n' "$1" >&2; exit 2 ;;
esac
[[ $# -eq 0 ]] || { echo 'Unexpected extra arguments' >&2; exit 2; }
# Use a private, fresh evidence path and a separate checkout (not part of the archive).
out=$(mktemp -d "$HOME/p0068c-$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
work="${out}.checkout"
stage=INITIALIZING
exec 3>&1 4>&2
exec >>"$out/launcher.log" 2>&1

mark() {
  stage="$1"
  printf '%s\n' "$stage" > "$out/stage.txt"
  printf '[P006.8c] %s\n' "$stage" >&3
}
block() { printf 'BLOCKED: %s\n' "$*"; mark "BLOCKED: $*"; exit 20; }
finish() {
  local rc=$? pack_rc=0 archive="${out}.tar.gz"
  trap - EXIT INT TERM
  set +e
  printf 'exit_code=%s\nlast_stage=%s\nmode=%s\nsource=%s\n' "$rc" "$stage" "$mode" "$HEAD_PIN" > "$out/result.txt"
  exec 1>&3 2>&4
  # Close the redirected launcher log before hashing. Include nested manifests.
  if (cd "$out" && find . -type f ! -path './bundle.sha256' -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum > bundle.sha256); then
    if tar -czf "$archive" -C "$(dirname "$out")" "$(basename "$out")"; then
      (cd "$(dirname "$archive")" && sha256sum "$(basename "$archive")" > "$(basename "$archive").sha256") || pack_rc=$?
    else pack_rc=$?; fi
  else pack_rc=$?; fi
  printf '\n[P006.8c] Evidence directory: %s\n' "$out"
  if [[ $pack_rc -eq 0 ]]; then
    printf '[P006.8c] Send these two files together:\n  %s\n  %s.sha256\n' "$archive" "$archive"
  else
    printf '[P006.8c] Packaging FAILED (%s); preserve the evidence directory.\n' "$pack_rc" >&2
    [[ $rc -ne 0 ]] || rc=$pack_rc
  fi
  if [[ -d "$work" ]]; then
    printf '[P006.8c] Checkout retained at %s (required for local re-symbolization).\n' "$work"
  fi
  printf '[P006.8c] Exit: %s; last stage: %s\n' "$rc" "$stage"
  exit "$rc"
}
trap finish EXIT
trap 'mark INTERRUPTED; exit 130' INT
trap 'mark TERMINATED; exit 143' TERM
printf '%s\n' "$HEAD_PIN" > "$out/tested-head.txt"
printf '%s\n' "$mode" > "$out/mode.txt"
mark HOST_CHECK
{ date -u; uname -a; id; cat /etc/os-release; cat /proc/sys/kernel/perf_event_paranoid; df -h "$out"; } > "$out/host.txt" 2>&1
[[ $(id -u) -ne 0 ]] || block 'Run as a normal non-root user (no sudo).'
[[ $(uname -s) == Linux && $(getconf LONG_BIT) == 64 ]] || block '64-bit Linux required.'
for exe in python3 perf taskset sha256sum tar; do
  command -v "$exe" >/dev/null || block "Missing executable: $exe"
done
python3 -c 'import sys; assert sys.version_info >= (3,11), "Python >=3.11 required"' || block 'Python 3.11 or newer required.'
perf version > "$out/perf-version.txt" 2>&1 || block 'perf version failed.'
taskset -pc $$ > "$out/affinity.txt" 2>&1
mkdir "$out/probes"
mark ACTUAL_PERF_PROBE
# Both frequencies are checked once, even if the first is blocked. These are
# genuine CPU-clock probe recordings, NOT engine profiling or acceptance.
probe_failed=0
for freq in 499 199; do
  tag="$out/probes/sample${freq}-probe"
  if perf record -e cpu-clock -F "$freq" --call-graph fp --clockid mono -o "$tag-B.perf.data" -- python3 -c 'import time; end=time.process_time()+1; x=0
while time.process_time()<end: x+=1' > "$tag.record.log" 2>&1; then
    if perf evlist -i "$tag-B.perf.data" -v > "$tag.evlist.txt" 2>&1 && \
       perf script -i "$tag-B.perf.data" --ns --inline --show-lost-events -F time,period,event,ip,sym,dso > "$tag.stacks.txt" 2> "$tag.script.log" && \
       [[ -s "$tag-B.perf.data" && -s "$tag.stacks.txt" ]] && \
       grep -q 'cpu-clock' "$tag.stacks.txt" && ! grep -Eq 'PERF_RECORD_LOST|LOST_SAMPLES' "$tag.stacks.txt"; then
      printf 'RECORDED_PROBE_ONLY\n' > "$tag.status.txt"
    else
      printf 'BLOCKED_OR_UNUSABLE_PROBE\n' > "$tag.status.txt"; probe_failed=1
    fi
  else
    printf 'BLOCKED_OR_UNUSABLE_PROBE\n' > "$tag.status.txt"; probe_failed=1
  fi
done
[[ $probe_failed -eq 0 ]] || block 'At least one real perf frequency probe failed; preserve both logs. Do not change host security.'
if [[ "$mode" == probe ]]; then
  mark REAL_PERF_PROBE_PASS_ONLY
  exit 0
fi
mark BUILD_PREREQUISITES
for exe in git rustc; do command -v "$exe" >/dev/null || block "Missing executable: $exe"; done
rustc -Vv > "$out/toolchain.txt" 2>&1
mark FETCH_EXACT_TESTED_SOURCE
# Clone once into an isolated checkout. No branch updates or repo writes upstream.
git clone --no-checkout --single-branch --branch "$BRANCH" -- "$REPO" "$work"
git -C "$work" checkout --detach "$HEAD_PIN"
[[ $(git -C "$work" rev-parse HEAD) == "$HEAD_PIN" ]] || block 'Exact tested commit mismatch.'
git -C "$work" diff --exit-code HEAD --
# Evidence for exact checked-out production blobs before any run.
git -C "$work" ls-tree HEAD -- src/engine.rs src/board.rs Cargo.lock Cargo.toml > "$out/frozen-tree.txt"
mark REAL_PROBE_FORMAT_CHECK
# Exercise the actual pinned verifier on real perf data before expensive replay.
# A successful probe does not establish engine stack attribution or calibration.
(cd "$work" && python3 - "$out/probes" <<'PY'
import pathlib, runpy, sys
v = runpy.run_path('tools/verify-p0068.py')
root = pathlib.Path(sys.argv[1])
for hz in (499,199):
    name=f'sample{hz}'
    v['recheck_perf'](root, name, 'probe')
    count=0
    last=-1
    for stamp,period,frames in v['stack_records'](root/f'{name}-probe.stacks.txt'):
        if stamp<last or period<=0: raise RuntimeError('bad sample timestamp or period')
        last=stamp
        count+=1
    if count==0: raise RuntimeError('no parseable sample records')
    print(f'{hz}: {count} real probe samples; format check only')
PY
) > "$out/probe-verifier.txt" 2>&1 || block 'Pinned verifier cannot parse/recheck real probe; preserve output for technical diagnosis.'
mark FULL_OPERATOR_ATTEMPT_1
# Exact frozen harness performs all eight shards serially and all three A/B
# comparisons; same-host flag calibration and both sampling frequencies.
# No hidden resume or rerun; a failure archives every completed/partial shard.
if (cd "$work" && bash tools/p0068-operator.sh "$HEAD_PIN" "$out/evidence") > "$out/operator.log" 2>&1; then
  [[ -s "$out/evidence/summary.json" ]] || { mark MISSING_VERIFIER_SUMMARY; exit 21; }
  # Pinned verifier exit 0 is necessary but never substitute for independent review.
  mark OPERATOR_VERIFIER_COMPLETED_REVIEW_REQUIRED
else
  rc=$?
  mark OPERATOR_INCOMPLETE_OR_GATE_FAILED
  exit "$rc"
fi
