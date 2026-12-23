#!/usr/bin/env bash
# The overnight S4 evaluation plan (test-only): every benchmark job the comparison needs, in
# order, through bench/jobs.sh. Nothing here is a correctness gate, and nothing runs unless
# asked: `plan` only prints the steps.
#
#   bench/overnight.sh plan     print the steps, run counts and rough durations (default)
#   bench/overnight.sh run      run every step; a finished job is skipped, a partial one resumes
#   bench/overnight.sh status   what is done, partial or pending for this commit
#   bench/overnight.sh stop     ask the running job to stop after its current run
#
# Steps (each a separate, resumable job with its own directory and DONE marker):
#   1. selfcheck                                    grader controls (seconds)
#   2. controller-scale                             Schlub scripts on the large-page suite (no model)
#   3. agent, agent-visible, agent-scale            default S4a configuration, all three tools
#   4. the same three, EXPERIMENTS=scoped-reads     Schlub only; competitors come from step 3
#   5. the same three, EXPERIMENTS=write-delta      Schlub only
#   6. compare                                      paired arm-vs-default reports (no model)
#
# A stop (Ctrl-C, SIGTERM, `stop`) ends the plan after the run in flight; `run` again resumes
# at that run. A step that fails is reported and the plan continues with the next step, so one
# broken job does not waste the night; the exit status is then 1.
#
# Env: as bench/jobs.sh (BENCH_PLAYWRIGHT_CLI, BENCH_AGENT_BROWSER, OUT, MODEL, SEEDS,
#      BENCH_CLAUDE). EVIDENCE defaults to evidence/s4a/bench here. ALLOW_DIRTY=1 permits a
#      worktree with uncommitted tracked changes (results are then labelled <commit>-dirty).
set -uo pipefail
cd "$(dirname "$0")/.." || exit 9
export EVIDENCE=${EVIDENCE:-evidence/s4a/bench}
seeds=${SEEDS:-3}
suites=(agent agent-visible agent-scale)
arms=(scoped-reads write-delta)

# Runs per step at $seeds seeds: headline 8 tasks, visible 3, large-page 6; 3 tools by default.
runs_for() { # tools-count
  echo $(( ($1) * (8 + 3 + 6) * seeds ))
}

plan() {
  local d=$(( $(runs_for 3) )) a=$(( $(runs_for 1) ))
  cat <<EOF
Overnight S4 plan for $(git rev-parse --short HEAD) (model ${MODEL:-claude-haiku-5-5}, $seeds seeds, evidence in $EVIDENCE):
  1. selfcheck                                          seconds, no model
  2. controller-scale                                   about 2 min, no model
  3. ${suites[*]}            $d runs, all three tools
EOF
  local i=4
  for x in "${arms[@]}"; do
    echo "  $i. ${suites[*]} +$x   $a runs, Schlub only"
    i=$((i + 1))
  done
  cat <<EOF
  $i. compare                                            seconds, no model
Total model-driven runs: $(( d + a * ${#arms[@]} )). At the S3 pilot's pace (about 40 s per run) that is
roughly $(( ((d + a * ${#arms[@]}) * 40 + 3599) / 3600 )) to $(( (d + a * ${#arms[@]}) * 60 / 3600 + 1 )) hours, plus model usage. Large-page runs are slower than the others.
Start with: bench/overnight.sh run   (stop any time with bench/overnight.sh stop; run again to resume)
EOF
}

case "${1:-plan}" in
  plan) plan; exit 0 ;;
  status) exec bench/jobs.sh status ;;
  stop) exec bench/jobs.sh stop ;;
  run) ;;
  *) echo "usage: bench/overnight.sh [plan|run|status|stop]" >&2; exit 2 ;;
esac

if [ -n "$(git status --porcelain --untracked-files=no)" ] && [ "${ALLOW_DIRTY:-0}" != 1 ]; then
  echo "the worktree has uncommitted tracked changes; commit them (or set ALLOW_DIRTY=1) so results name a commit" >&2
  exit 2
fi
plan

failed=()
step() { # label, then env assignments and jobs for jobs.sh
  local label=$1; shift
  echo "== overnight: $label ($(date +%T))"
  env "$@"
  local rc=$?
  case $rc in
    0) ;;
    3) echo "== overnight: stopped during '$label'; run again to resume" >&2; exit 3 ;;
    2) echo "== overnight: '$label' could not start (configuration); fix it and run again" >&2; exit 2 ;;
    *) echo "== overnight: '$label' failed (exit $rc); continuing with the next step" >&2; failed+=("$label") ;;
  esac
}

step "selfcheck" bench/jobs.sh selfcheck
step "controller-scale" bench/jobs.sh controller-scale
step "default arm" bench/jobs.sh "${suites[@]}"
for x in "${arms[@]}"; do
  step "arm $x" EXPERIMENTS="$x" bench/jobs.sh "${suites[@]}"
done
step "compare" bench/jobs.sh compare

if [ ${#failed[@]} -gt 0 ]; then
  echo "== overnight: finished with failed steps: ${failed[*]}" >&2
  exit 1
fi
echo "== overnight: all steps finished ($(date +%T)); results published under $EVIDENCE"
