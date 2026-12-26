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
#   agent-visible   the agent pilot on T6-visible, T7-visible, T8-visible (~15 min, model usage)
#   agent-scale     the agent pilot on the large-page suite L1-L4, L2-visible, L4-visible
#                   (~40 min, model usage)
#   controller-scale  fixed Schlub scripts for the large-page suite (~2 min, no model)
#   compare     paired report of every finished or partial experiment arm against the default
#               arm of the same suite and commit (seconds, no model; reruns every time)
#
# Not in the default list: run them by name, or the whole overnight plan with bench/overnight.sh.
#
# Stopping: Ctrl-C, SIGTERM or `bench/jobs.sh stop` lets the run in flight finish,
# keeps every completed row and exits 3. Runners are started in their own session,
# so a terminal Ctrl-C reaches only this script, never a half-finished run.
# A job run with only some of its tools (TOOLS) keeps its rows, is not marked done
# and makes the script exit 4.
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
#      EXPERIMENTS           comma-separated Schlub experiments (bench/lib/experiments.mjs KNOWN:
#                            docs/s4a.md#experiments, docs/s13.md) for the controller and agent
#                            jobs. The job gets its own name, e.g. agent+write-delta, so the
#                            default arm for the commit is untouched. An arm runs Schlub only:
#                            the other tools do not change with a Schlub switch, so their rows
#                            come from the default arm (the compare job pairs them).
#      TOOLS                 comma-separated tools for the controller and agent jobs (default:
#                            all three; an experiment arm: schlub). A job run with a different set
#                            keeps its rows but is not marked done, so a later run can finish it.
#      MODEL                 agent model (default claude-haiku-5-5). Another model gets its own
#                            job name, e.g. agent@claude-sonnet-5-5, for a second-model check.
#      SEEDS                 agent seeds per task (default 3)
#      BENCH_CLAUDE          the claude CLI for agent jobs (default `claude`). bench/lib/fake-claude.mjs
#                            is a stand-in for the harness smoke: no model, every run fails, and
#                            EVIDENCE must then be outside evidence/.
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
# The harness smoke (BENCH_CLAUDE=bench/lib/fake-claude.mjs) makes no model request, so its
# results must never be published next to real ones.
case "${BENCH_CLAUDE:-}" in *fake-claude*)
  case "$evidence" in evidence/*|./evidence/*) echo "BENCH_CLAUDE is the harness smoke stand-in: set EVIDENCE outside evidence/ (for example target/bench-smoke)" >&2; exit 2 ;; esac ;;
esac
# Experiment arms: each name is checked here as well as by the binary, so a typo
# fails before any run instead of producing a mislabelled arm.
experiments=${EXPERIMENTS:-}
arm=""
if [ -n "$experiments" ]; then
  IFS=, read -ra names <<< "$experiments"
  for n in "${names[@]}"; do
    case "$n" in
      # The same names as KNOWN in bench/lib/experiments.mjs (S4a and S13).
      write-delta|network-hints|scoped-reads|outcome-evidence|quiet-stop|strict-expect|orient|compact-tools|single-copy) arm="$arm+$n" ;;
      *) echo "EXPERIMENTS: unknown experiment '$n' (known: write-delta, network-hints, scoped-reads, outcome-evidence, quiet-stop, strict-expect, orient, compact-tools, single-copy)" >&2; exit 2 ;;
    esac
  done
fi
# The model and tool set. A non-default model is part of the job name; a tool subset is not,
# but it keeps the job from being marked done (see `complete` below).
model=${MODEL:-claude-haiku-5-5}
case "$model" in *[!a-zA-Z0-9._-]*|"") echo "MODEL must be a plain model ID (got '$model')" >&2; exit 2 ;; esac
model_tag=""
[ "$model" = claude-haiku-5-5 ] || model_tag="@$model"
all_tools=schlub,playwright,agent-browser
expected_tools=$all_tools
[ -n "$arm" ] && expected_tools=schlub
tools=${TOOLS:-$expected_tools}
IFS=, read -ra tool_list <<< "$tools"
for t in "${tool_list[@]}"; do
  case "$t" in schlub|playwright|agent-browser) ;; *) echo "TOOLS: unknown tool '$t' (known: $all_tools)" >&2; exit 2 ;; esac
done
complete=1
[ "$tools" = "$expected_tools" ] || complete=0
mkdir -p "$out"
out=$(cd "$out" && pwd)
all_jobs=(selfcheck controller agent)
extra_jobs=(controller-scale agent-visible agent-scale compare)

state() { # done | partial | pending
  if [ -f "$out/$1/DONE" ]; then echo done
  elif [ -d "$out/$1" ]; then echo partial
  else echo pending; fi
}

case "${1:-}" in
  status)
    echo "results: $out"
    jobs_seen=("${all_jobs[@]}" "${extra_jobs[@]}")
    for d in "$out"/*/; do
      [ -d "$d" ] || continue
      j=$(basename "$d")
      case " ${jobs_seen[*]} " in *" $j "*) ;; *) jobs_seen+=("$j") ;; esac
    done
    for j in "${jobs_seen[@]}"; do
      case "$j" in *.partial-*|bin|compare) continue ;; compare-*) echo "  $j: report (rebuilt by every compare run)"; continue ;; esac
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

# Only the selected competitors need their paths (an experiment arm runs Schlub alone).
need_tools() {
  local ok=1 want=${1:-$tools}
  case ",$want," in *,playwright,*)
    [ -n "${BENCH_PLAYWRIGHT_CLI:-}" ] && [ -f "$BENCH_PLAYWRIGHT_CLI" ] || { echo "set BENCH_PLAYWRIGHT_CLI to @playwright/mcp's cli.js" >&2; ok=0; } ;;
  esac
  case ",$want," in *,agent-browser,*)
    [ -n "${BENCH_AGENT_BROWSER:-}" ] && [ -x "$BENCH_AGENT_BROWSER" ] || { echo "set BENCH_AGENT_BROWSER to the agent-browser binary" >&2; ok=0; } ;;
  esac
  [ $ok = 1 ]
}

# Mark a finished job done only when it ran the job's full tool set.
finish() {
  if [ $complete = 1 ]; then touch "$dir/DONE"; return 0; fi
  echo "$job: ran TOOLS=$tools only (the job's set is $expected_tools); rows kept, not marked done" >&2
  partial=1
  return 1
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
  partial=0
  # VARIANTS=visible: the controller job becomes controller-visible (own directory and DONE marker).
  base=$job
  if [ "$job" = controller ] && [ "${VARIANTS:-}" = visible ]; then job=controller-visible; base=controller-visible; fi
  # EXPERIMENTS: the controller and agent jobs become e.g. agent+write-delta; MODEL adds @model
  # to agent jobs. The selfcheck and compare jobs keep their names.
  case "$job" in selfcheck|compare) ;; *) [ -n "$arm" ] && job="$job$arm" ;; esac
  case "$base" in agent|agent-visible|agent-scale) job="$job$model_tag" ;; esac
  if [ "$base" != compare ] && [ "$(state "$job")" = done ]; then echo "$job: done for $commit (results in $out/$job)"; continue; fi
  # The compare job reads finished results only, so it needs no build.
  [ "$base" = compare ] || build || { echo "build failed" >&2; exit 1; }
  dir="$out/$job"
  rm -f "$dir/STOP"
  echo "== $job -> $dir ($(date +%T))"
  case "$base" in
    selfcheck)
      mkdir -p "$dir"
      run_detached "$dir/selfcheck.txt" node bench/lib/selfcheck.mjs --exe "$bin/schlub-fixture"
      rc=$?; tail -1 "$dir/selfcheck.txt"
      [ $rc = 0 ] && touch "$dir/DONE" ;;
    controller|controller-visible|controller-scale)
      tasks=T1,T2,T3,T4,T5,T6,T7,T8,T2-now,T2-fast
      [ "$base" = controller-visible ] && tasks=$tasks,T6-visible,T7-visible,T8-visible
      # The large-page suite has fixed scripts for Schlub only (bench/README.md#large-page-suite).
      ctl_tools=$tools
      if [ "$base" = controller-scale ]; then tasks=L1,L2,L3,L4,L2-visible,L4-visible; ctl_tools=schlub; fi
      need_tools "$ctl_tools" || exit 2
      # Not resumable at run level (its blocks are randomized as a whole), and short:
      # a partial matrix is kept aside, then the job starts over.
      [ -d "$dir" ] && mv "$dir" "$dir.partial-$(date +%Y%m%d-%H%M%S)"
      run_detached "$out/$job.log" env BENCH_SCHLUB_BIN="$bin/schlub" \
        BENCH_FIXTURE_BIN="$bin/schlub-fixture" BENCH_BUILD_REVISION="$(git rev-parse HEAD)" \
        BENCH_SCHLUB_EXPERIMENTS="$experiments" node bench/controller/run.mjs --out "$dir" --tasks "$tasks" --tools "$ctl_tools"
      rc=$?
      if [ $rc = 0 ]; then
        if [ "$base" = controller-scale ] || finish; then
          touch "$dir/DONE"; publish "$job" summary.md summary.json rows.jsonl schedule.json manifest.json
        fi
      fi ;;
    agent|agent-visible|agent-scale)
      need_tools || exit 2
      command -v "${BENCH_CLAUDE:-claude}" > /dev/null || { echo "the agent jobs need the claude CLI (or BENCH_CLAUDE)" >&2; exit 2; }
      suite=headline
      [ "$base" = agent-visible ] && suite=visible
      [ "$base" = agent-scale ] && suite=scale
      mkdir -p "$dir"
      run_detached "$out/$job.log" env BENCH_SCHLUB="$bin/schlub" \
        BENCH_FIXTURE="$bin/schlub-fixture" BENCH_SCHLUB_EXPERIMENTS="$experiments" \
        node bench/agent/run.mjs --out "$dir" --suite "$suite" --tools "$tools" --model "$model" --seeds "${SEEDS:-3}"
      rc=$?
      if [ $rc = 0 ] && finish; then publish "$job" summary.md summary.json runs.jsonl manifest.json; fi ;;
    compare)
      # Every experiment arm of each agent suite against that suite's default arm (same commit
      # and model). Arms that do not exist yet are skipped; a refused pairing fails the job.
      rc=0; found=0
      for suite_job in agent agent-visible agent-scale; do
        base_dir="$out/$suite_job$model_tag"
        [ -f "$base_dir/runs.jsonl" ] || continue
        arms=()
        for d in "$out/$suite_job"+*"$model_tag"; do
          [ -f "$d/runs.jsonl" ] || continue
          # Only this model's arms: agent+x@other must not pair with the default model's base.
          if [ -z "$model_tag" ]; then case "$(basename "$d")" in *@*) continue ;; esac; fi
          arms+=(--arm "$d")
        done
        [ ${#arms[@]} -gt 0 ] || continue
        found=1
        cjob="compare-$suite_job$model_tag"
        mkdir -p "$out/$cjob"
        node bench/compare.mjs --base "$base_dir" "${arms[@]}" --out "$out/$cjob" || rc=1
        job=$cjob; dir="$out/$cjob"
        publish "$cjob" summary.md summary.json
      done
      [ $found = 1 ] || echo "compare: no experiment arm with a default arm to pair yet (run an agent job with and without EXPERIMENTS)" ;;
    *) echo "unknown job $job (jobs: ${all_jobs[*]} ${extra_jobs[*]})" >&2; exit 2 ;;
  esac
  case $rc in
    # A run with only some of the job's tools finished without error but is
    # not marked done (`finish`): say so, and exit 4 so a plan does not count it.
    0) if [ "${partial:-0}" = 1 ]; then
         echo "$job: finished for TOOLS=$tools only; not marked done"
         [ $overall = 0 ] && overall=4
       else
         echo "$job: done"
       fi ;;
    3) if [ "${base#controller}" != "$base" ]; then
         echo "$job: stopped; completed runs kept in $dir; a rerun moves them aside and starts the matrix again"
       else
         echo "$job: stopped; completed runs kept in $dir; rerun to continue"
       fi
       overall=3 ;;
    *) echo "$job: failed (exit $rc); see $out/$job.log or $dir"; overall=1 ;;
  esac
done
exit $overall
