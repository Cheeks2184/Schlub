#!/usr/bin/env bash
# Comparative benchmark jobs, independent of development checks (test-only).
#
# The correctness gates (scripts/s{1,2,3}-gate.sh, cargo test) decide whether an
# implementation is ready. The jobs here only measure it against other tools, take
# much longer, and some of them spend model usage, so they run separately, e.g.
# overnight, and never block a commit.
#
#   bench/jobs.sh                  run every pending job, in order
#   bench/jobs.sh controller agent run only these jobs
#   bench/jobs.sh status           show what is done, partial or pending
#   bench/jobs.sh stop             ask running jobs to stop after their current run
#
# Jobs (each independent; a finished job is never rerun for the same commit):
#   selfcheck   grader self-check (seconds; runs before controller)
#   controller  fixed scripts, 3 tools x 8 tasks x 5 seeds + diagnostics (~4 min)
#               With VARIANTS=visible it also runs T6-visible, T7-visible and T8-visible
#               (the same tasks with their result shown in a status line). That run is its own
#               job, controller-visible, with its own directory and DONE marker, so the default
#               matrix for the commit is unchanged. Its rows are outside the headline totals.
#   agent       model-driven pilot, 3 tools x 8 tasks x 3 seeds (~45 min; needs a
#               logged-in `claude` CLI and spends model usage). Resumable: a stopped
#               or interrupted job continues from its last finished run.
#
# Stopping: Ctrl-C, SIGTERM or `bench/jobs.sh stop` lets the run in flight finish,
# keeps every completed row and exits 3. Runners are started in their own session,
# so a terminal Ctrl-C reaches only this script, never a half-finished run.
#
# Builds: target/bench-build (separate from target/release, see build()).
# Outputs: raw results in $OUT/<job>/ (default target/bench/<commit>, git-ignored),
# with binaries snapshotted in each job's bin/. A finished job publishes a redacted
# copy (no transcripts, no host paths) to $EVIDENCE/<job>/<commit>/.
#
# Env: BENCH_PLAYWRIGHT_CLI  path to @playwright/mcp's cli.js   (controller, agent)
#      BENCH_AGENT_BROWSER   path to the agent-browser binary   (controller, agent)
#      OUT                   output root (default target/bench/<commit>)
#      EVIDENCE              publish root, relative to the repository root
#                            (default evidence/s3/bench; an S4a run uses evidence/s4a/bench)
#      VARIANTS              "visible" adds the visible-result variants to the controller job
#                            (job name controller-visible); empty (default) keeps the matrix
#      EXPERIMENTS           comma-separated Schlub experiments (write-delta, network-hints,
#                            scoped-reads; docs/s4a.md#experiments) for the controller and agent
#                            jobs. The job gets its own name, e.g. agent+write-delta, so the
#                            default arm for the commit is untouched. Only Schlub changes.
#      SEEDS                 agent seeds per task (default 3)
set -uo pipefail
cd "$(dirname "$0")/.." || exit 9
repo=$(pwd)
commit=$(git rev-parse --short HEAD)
[ -z "$(git status --porcelain --untracked-files=no)" ] || commit="$commit-dirty"
out=${OUT:-target/bench/$commit}
evidence=${EVIDENCE:-evidence/s3/bench}
case "${VARIANTS:-}" in
  ""|visible) ;;
  *) echo "VARIANTS must be empty or 'visible' (got '$VARIANTS')" >&2; exit 2 ;;
esac
[ -n "$evidence" ] || { echo "EVIDENCE must not be empty" >&2; exit 2; }
# Experiment arms: each name is checked here as well as by the binary, so a typo
# fails before any run instead of producing a mislabelled arm.
experiments=${EXPERIMENTS:-}
arm=""
if [ -n "$experiments" ]; then
  IFS=, read -ra names <<< "$experiments"
  for n in "${names[@]}"; do
    case "$n" in
      write-delta|network-hints|scoped-reads) arm="$arm+$n" ;;
      *) echo "EXPERIMENTS: unknown experiment '$n' (known: write-delta, network-hints, scoped-reads)" >&2; exit 2 ;;
    esac
  done
fi
mkdir -p "$out"
out=$(cd "$out" && pwd)
all_jobs=(selfcheck controller agent)

state() { # done | partial | pending
  if [ -f "$out/$1/DONE" ]; then echo done
  elif [ -d "$out/$1" ]; then echo partial
  else echo pending; fi
}

case "${1:-}" in
  status)
    echo "results: $out"
    jobs_seen=("${all_jobs[@]}")
    for d in "$out"/*/; do
      [ -d "$d" ] || continue
      j=$(basename "$d")
      case " ${jobs_seen[*]} " in *" $j "*) ;; *) jobs_seen+=("$j") ;; esac
    done
    for j in "${jobs_seen[@]}"; do
      case "$j" in *.partial-*|bin) continue ;; esac
      extra=""
      [ -f "$out/$j/runs.jsonl" ] && extra=" ($(wc -l < "$out/$j/runs.jsonl") runs recorded)"
      [ -f "$out/$j/rows.jsonl" ] && extra=" ($(wc -l < "$out/$j/rows.jsonl") runs recorded)"
      echo "  $j: $(state "$j")$extra"
    done
    exit 0 ;;
  stop)
    for d in "$out"/*/; do [ -d "$d" ] && [ ! -f "$d/DONE" ] && touch "$d/STOP"; done
    echo "stop requested; running jobs finish their current run and exit"
    exit 0 ;;
esac

jobs_to_run=("$@")
[ ${#jobs_to_run[@]} -gt 0 ] || jobs_to_run=("${all_jobs[@]}")

child=""
stopping=0
on_signal() {
  stopping=1
  echo "stopping after the current run (results are kept)..." >&2
  [ -n "$child" ] && kill -TERM "$child" 2>/dev/null
}
trap on_signal INT TERM

# Run a runner in its own session (appending to a log) and wait for it, staying
# responsive to signals. No subshell: the INT/TERM trap must see the child.
run_detached() {
  local log=$1; shift
  setsid "$@" >> "$log" 2>&1 < /dev/null &
  child=$!
  local rc
  while true; do
    wait "$child"; rc=$?
    # `wait` returns early (>128) when a trapped signal arrives; keep waiting.
    kill -0 "$child" 2>/dev/null || break
  done
  child=""
  return "$rc"
}

need_tools() {
  local ok=1
  [ -n "${BENCH_PLAYWRIGHT_CLI:-}" ] && [ -f "$BENCH_PLAYWRIGHT_CLI" ] || { echo "set BENCH_PLAYWRIGHT_CLI to @playwright/mcp's cli.js" >&2; ok=0; }
  [ -n "${BENCH_AGENT_BROWSER:-}" ] && [ -x "$BENCH_AGENT_BROWSER" ] || { echo "set BENCH_AGENT_BROWSER to the agent-browser binary" >&2; ok=0; }
  [ $ok = 1 ]
}

# Copy a finished job's summaries into the evidence tree, without host paths.
publish() {
  local job=$1; shift
  local dest="$evidence/$job/$commit"
  mkdir -p "$dest"
  local pw_dir ab_dir
  pw_dir=$(dirname "${BENCH_PLAYWRIGHT_CLI:-/nonexistent/x}")
  ab_dir=$(dirname "${BENCH_AGENT_BROWSER:-/nonexistent/x}")
  for f in "$@"; do
    [ -f "$out/$job/$f" ] || continue
    sed -e "s#$out#<out>#g" -e "s#$repo#<repo>#g" -e "s#$pw_dir#<playwright-mcp>#g" \
        -e "s#$ab_dir#<agent-browser>#g" -e "s#$HOME#~#g" "$out/$job/$f" > "$dest/$f"
  done
  # Refuse to leave a private path in the evidence tree.
  if grep -rlq -e "$HOME" -e "/tmp/claude-" -e "$(id -un)" "$dest" 2>/dev/null; then
    echo "publish: $dest still contains a local path or user name; fix it before committing:" >&2
    grep -rl -e "$HOME" -e "/tmp/claude-" -e "$(id -un)" "$dest" >&2
    return 1
  fi
  echo "published $dest"
}

# Benchmark binaries are built in their own target directory, so a job never
# replaces the binaries a gate or test run is using in target/release, and a
# development build never changes a job's binaries (each runner also snapshots
# them into its bin/ before the first run).
bin="$repo/target/bench-build/release"
built=0
build() {
  [ $built = 1 ] && return 0
  # Two builds on purpose, as in the gates: a workspace build would unify the
  # fixture's extra features into the controller.
  cargo build --release --locked --target-dir target/bench-build -p schlub >&2 \
    && cargo build --release --locked --target-dir target/bench-build -p schlub-fixture >&2 && built=1
}

overall=0
for job in "${jobs_to_run[@]}"; do
  [ $stopping = 1 ] && break
  # VARIANTS=visible: the controller job becomes controller-visible (own directory and DONE marker).
  base=$job
  if [ "$job" = controller ] && [ "${VARIANTS:-}" = visible ]; then job=controller-visible; base=controller-visible; fi
  # EXPERIMENTS: the controller and agent jobs become e.g. agent+write-delta.
  if [ -n "$arm" ] && [ "$job" != selfcheck ]; then job="$job$arm"; fi
  if [ "$(state "$job")" = done ]; then echo "$job: done for $commit (results in $out/$job)"; continue; fi
  build || { echo "build failed" >&2; exit 1; }
  dir="$out/$job"
  rm -f "$dir/STOP"
  echo "== $job -> $dir ($(date +%T))"
  case "$base" in
    selfcheck)
      mkdir -p "$dir"
      run_detached "$dir/selfcheck.txt" node bench/lib/selfcheck.mjs --exe "$bin/schlub-fixture"
      rc=$?; tail -1 "$dir/selfcheck.txt"
      [ $rc = 0 ] && touch "$dir/DONE" ;;
    controller|controller-visible)
      need_tools || exit 2
      tasks=T1,T2,T3,T4,T5,T6,T7,T8,T2-now,T2-fast
      [ "$base" = controller-visible ] && tasks=$tasks,T6-visible,T7-visible,T8-visible
      # Not resumable at run level (its blocks are randomized as a whole), and short:
      # a partial matrix is kept aside, then the job starts over.
      [ -d "$dir" ] && mv "$dir" "$dir.partial-$(date +%Y%m%d-%H%M%S)"
      run_detached "$out/$job.log" env BENCH_SCHLUB_BIN="$bin/schlub" \
        BENCH_FIXTURE_BIN="$bin/schlub-fixture" BENCH_BUILD_REVISION="$(git rev-parse HEAD)" \
        BENCH_SCHLUB_EXPERIMENTS="$experiments" node bench/controller/run.mjs --out "$dir" --tasks "$tasks"
      rc=$?
      if [ $rc = 0 ]; then touch "$dir/DONE"; publish "$job" summary.md summary.json rows.jsonl schedule.json manifest.json; fi ;;
    agent)
      need_tools || exit 2
      command -v claude > /dev/null || { echo "the agent job needs the claude CLI" >&2; exit 2; }
      mkdir -p "$dir"
      run_detached "$out/agent.log" env BENCH_SCHLUB="$bin/schlub" \
        BENCH_FIXTURE="$bin/schlub-fixture" BENCH_SCHLUB_EXPERIMENTS="$experiments" \
        node bench/agent/run.mjs --out "$dir" --seeds "${SEEDS:-3}"
      rc=$?
      if [ $rc = 0 ]; then touch "$dir/DONE"; publish "$job" summary.md summary.json runs.jsonl manifest.json; fi ;;
    *) echo "unknown job $job (jobs: ${all_jobs[*]})" >&2; exit 2 ;;
  esac
  case $rc in
    0) echo "$job: done" ;;
    3) if [ "$base" = controller ] || [ "$base" = controller-visible ]; then
         echo "$job: stopped; completed runs kept in $dir; a rerun moves them aside and starts the matrix again"
       else
         echo "$job: stopped; completed runs kept in $dir; rerun to continue"
       fi
       overall=3 ;;
    *) echo "$job: failed (exit $rc); see $out/$job.log or $dir"; overall=1 ;;
  esac
done
exit $overall
