#!/usr/bin/env bash
# Compatibility lab for Schlub S2 (docs/roadmap.md#s2).
#
# Installs several Chromium/Chrome builds side by side under /opt/schlub-lab, then records how
# Schlub treats each one: `schlub doctor` for every build, and the S1 fixture task three times,
# each time in a fresh browser. The system Google Chrome is run the same way as a baseline.
# Machine-readable evidence goes to evidence/s2/compat/ (raw command output in raw/, gitignored).
#
# Phases (--phase):
#   install  Download and verify each build, then extract it as root into $LAB/<label>/ and make
#            its chrome-sandbox the setuid helper. Writes $OUT/install.json. $DL must be a new or
#            empty directory, so nothing from an earlier download is mixed in.
#   run      Doctor and the S1 task for every installed build and for the baseline, plus a snapshot of
#            each browser's renderer processes taken while doctor launches it (observation only).
#            Writes $OUT/builds/*.json, $OUT/results.json and $OUT/README.md. Earlier results are
#            moved into $OUT/archive/ first, so a rerun with a newer schlub keeps the history.
#            Everything written under $OUT has the account name replaced with <user>.
#   all      install, then run (the default).
#
# Why the install steps look the way they do:
#   - Schlub clears the browser's environment, so CHROME_DEVEL_SANDBOX cannot point at a helper.
#     Each build therefore needs `chrome-sandbox` next to its binary, owned root:root, mode 4755.
#     Chrome for Testing ships it as `chrome_sandbox`, so it is copied to the expected name.
#   - Ubuntu 24.04's AppArmor denies unprivileged user namespaces to binaries outside the packaged
#     Google Chrome path. The setuid helper is what these copies sandbox with.
#   - Nothing here weakens the sandbox: no --no-sandbox, no sysctl or AppArmor changes.
#   - /opt/google/chrome (system Chrome) is only executed. It is never modified or reinstalled.
#   - No apt package is installed on this machine. The debs are only unpacked with dpkg-deb -x.
#
# Trust chain for downloads:
#   apt: InRelease is checked against Google's apt key in the system keyring. It names the SHA256
#        of Packages, and Packages names the SHA256 of each .deb. Every .deb is hashed and must match.
#   CfT: the official JSON index gives each zip's URL and its version. The index publishes no zip
#        checksum, so the SHA256 of each zip is recorded in install.json.
#
# Usage:
#   scripts/compat-lab.sh                 # install, then run
#   scripts/compat-lab.sh --phase run     # rerun against the existing lab, e.g. after updating schlub
# Environment:
#   SCHLUB_DIR  directory with schlub and schlub-fixture   (default target/release; never built here)
#   LAB         lab install root                            (default /opt/schlub-lab)
#   OUT         evidence directory                          (default evidence/s2/compat)
#   DL          new, empty download directory               (default: a fresh directory under ~/.cache)
#   RUNS        S1 tasks per build                          (default 3)
#   KEYRING     Google apt keyring                          (default /usr/share/keyrings/google-chrome.gpg)
# Exit: 0 done, 1 error, 2 bad usage, 3 blocked (no passwordless sudo, or a missing prerequisite).
set -euo pipefail
cd "$(dirname "$0")/.."

# ---- configuration -----------------------------------------------------------------------------

# Chrome debs from Google's apt repository: label, apt package, directory inside the deb's tree
# that holds `chrome` and `chrome-sandbox`.
readonly DEB_BUILDS=(
  "chrome-beta google-chrome-beta opt/google/chrome-beta"
  "chrome-dev google-chrome-unstable opt/google/chrome-unstable"
  "chrome-canary google-chrome-canary opt/google/chrome-canary"
)
# Chrome for Testing majors. For each major the newest linux64 build in the index is used:
# 125 is below Schlub's minimum (132) and proves refusal; 159 is the current stable major.
readonly CFT_MAJORS=(125 132 140 150 155 158 159)
readonly APT_BASE=https://dl.google.com/linux/chrome/deb
readonly CFT_INDEX=https://googlechromelabs.github.io/chrome-for-testing/known-good-versions-with-downloads.json
readonly SYSTEM_CHROME=/opt/google/chrome/chrome
# The S1 task from docs/guide.md, with the fixture origin and a per-run id filled in with jq.
readonly JOB_JQ='{v: 1, id: $id, op: "batch", args: {return: "last", steps: [
  {op: "navigate", args: {kind: "go", url: $url}},
  {op: "act", args: {kind: "fill", target: {label: "City"}, text: "Lisbon"}},
  {op: "act", args: {kind: "click", target: {role: "button", name: "Save"},
                     expect: {kind: "visible", target: {role: "heading", name: "Saved"}}}},
  {op: "observe", args: {view: "text", maxBytes: 1024}}]}}'

PHASE=all
while [ $# -gt 0 ]; do
  case "$1" in
    --phase)
      [ $# -ge 2 ] || { echo "compat-lab: --phase needs a value (see --help)" >&2; exit 2; }
      PHASE=$2
      shift 2
      ;;
    --phase=*) PHASE=${1#--phase=}; shift ;;
    -h|--help)
      sed -n '/^# Usage:/,/^# Exit:/p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "compat-lab: unknown argument: $1 (see --help)" >&2; exit 2 ;;
  esac
done
case "$PHASE" in
  all|install|run) ;;
  *) echo "compat-lab: --phase must be all, install or run" >&2; exit 2 ;;
esac

SCHLUB_DIR=${SCHLUB_DIR:-target/release}
SCHLUB=$SCHLUB_DIR/schlub
FIXTURE=$SCHLUB_DIR/schlub-fixture
LAB=${LAB:-/opt/schlub-lab}
OUT=${OUT:-evidence/s2/compat}
RUNS=${RUNS:-3}
KEYRING=${KEYRING:-/usr/share/keyrings/google-chrome.gpg}
DL=${DL:-}
TODAY=$(date -u +%F)
INVOCATION="scripts/compat-lab.sh --phase $PHASE"
# Committed evidence must not carry the account name (it appears in home and scratch paths).
# Every file this script writes under $OUT has it replaced with <user>. Raw output under raw/ is
# gitignored and keeps the real paths for debugging.
# Exported: the summarizer is a child python process, and every build record it writes is scrubbed
# through this variable. An unexported value silently scrubs nothing.
export SCRUB_NAME=$(id -un)
# Also scrubbed: the home directory (doctor names the font cache under it) becomes `~`.
export SCRUB_HOME=$HOME
SUDO=(sudo -n)  # -n: fail at once instead of prompting, so an unattended run cannot hang

# ---- helpers -----------------------------------------------------------------------------------

log()   { echo "compat-lab: $*" >&2; }
die()   { echo "compat-lab: error: $*" >&2; exit 1; }
block() { echo "BLOCKED: $*" >&2; exit 3; }

need() {
  local tool
  for tool in "$@"; do
    command -v "$tool" >/dev/null 2>&1 || die "missing required tool: $tool"
  done
}

# Scratch space for this run only (never the download directory, which is kept).
WORK=$(mktemp -d)
FIX_PID=""
cleanup() {
  # Runs on every exit. If a fixture is still running (a step failed mid-run), closing fd 8 ends
  # its stdin, its normal shutdown. Then the scratch files go.
  if [ -n "$FIX_PID" ] && kill -0 "$FIX_PID" 2>/dev/null; then
    exec 8>&- 2>/dev/null || true
    kill "$FIX_PID" 2>/dev/null || true
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

# Value of one field of one package stanza in the signed apt index: apt_field PACKAGE FIELD.
apt_field() {
  awk -v pkg="$1" -v fld="$2" '
    BEGIN { RS = ""; FS = "\n" }
    {
      hit = 0
      for (i = 1; i <= NF; i++) if ($i == "Package: " pkg) hit = 1
      if (!hit) next
      for (i = 1; i <= NF; i++) if (index($i, fld ": ") == 1) { print substr($i, length(fld) + 3); exit }
    }' "$DL/Packages"
}

INSTALL_LINES=""
record_unavailable() {  # record_unavailable LABEL KIND REASON
  jq -cn --arg label "$1" --arg kind "$2" --arg reason "$3" \
    '{label: $label, source: $kind, status: "unavailable", reason: $reason}' >>"$INSTALL_LINES"
  log "unavailable: $1: $3"
}

# Extract one archive into $LAB/<label>/, make its sandbox helper setuid root, and check that the
# binary runs and reports the expected version. Arguments: LABEL KIND FILE REL VERSION URL SHA256.
# KIND is deb (dpkg-deb -x) or cft (unzip). REL is the directory inside the tree that holds chrome.
install_tree() {
  local label=$1 kind=$2 file=$3 rel=$4 version=$5 url=$6 sha=$7
  local dir="$LAB/$label" bin sb bver bytes mode
  "${SUDO[@]}" install -d -m 0755 -o root -g root "$LAB"
  "${SUDO[@]}" install -d -m 0755 -o root -g root "$dir"
  # Reinstall cleanly. $dir is this lab's own directory for this label.
  "${SUDO[@]}" find "$dir" -mindepth 1 -delete
  if [ "$kind" = deb ]; then
    # Unpacks the package tree as root without running its maintainer scripts.
    "${SUDO[@]}" dpkg-deb -x "$file" "$dir"
  else
    "${SUDO[@]}" unzip -q "$file" -d "$dir"
    [ -f "$dir/$rel/chrome_sandbox" ] || die "$file has no $rel/chrome_sandbox"
    "${SUDO[@]}" cp "$dir/$rel/chrome_sandbox" "$dir/$rel/chrome-sandbox"
  fi
  "${SUDO[@]}" chown -R root:root "$dir"
  # Archives can carry restrictive modes: the beta deb's top directory is 0750, which the invoking
  # user cannot traverse. Everyone gets read and traverse, nobody gets write. This runs before the
  # setuid bit is set, so it cannot clear that bit.
  "${SUDO[@]}" chmod -R a+rX,go-w "$dir"
  bin="$dir/$rel/chrome"
  sb="$dir/$rel/chrome-sandbox"
  [ -x "$bin" ] || die "no browser binary at $bin"
  [ -f "$sb" ] || die "no sandbox helper at $sb"
  # Setuid root is what lets Chrome's sandbox work when unprivileged user namespaces are denied.
  "${SUDO[@]}" chmod 4755 "$sb"
  # --version does not start a browser profile or a renderer, so it is a safe identity check.
  bver=$("$bin" --version) || die "$bin --version failed"
  case "$bver" in
    *"$version"*) ;;
    *) die "$bin reports '$bver', but the index says $version" ;;
  esac
  bytes=$(du -sb "$dir" | cut -f1)
  mode=$(stat -c '%U:%G %a' "$sb")
  jq -cn --arg label "$label" --arg kind "$kind" --arg version "$version" --arg url "$url" \
    --arg sha "$sha" --arg file "$file" --arg dir "$dir" --arg bin "$bin" --arg sb "$sb" \
    --arg mode "$mode" --arg bver "$bver" --argjson bytes "$bytes" \
    '{label: $label, source: $kind, status: "installed", version: $version, archive_url: $url,
      archive_sha256: $sha, archive_file: $file, install_dir: $dir, binary: $bin,
      sandbox_helper: $sb, sandbox_owner_mode: $mode, binary_version_output: $bver,
      install_bytes: $bytes}' >>"$INSTALL_LINES"
  log "installed $label: $bver (sandbox helper $mode)"
}

install_deb() {  # install_deb LABEL APT_PACKAGE REL
  local label=$1 pkg=$2 rel=$3 version filename sha url file got
  version=$(apt_field "$pkg" Version)
  filename=$(apt_field "$pkg" Filename)
  sha=$(apt_field "$pkg" SHA256)
  if [ -z "$version" ] || [ -z "$filename" ] || [ -z "$sha" ]; then
    record_unavailable "$label" deb "$pkg is not in the signed apt index"
    return 0
  fi
  url="$APT_BASE/$filename"
  file="$DL/$(basename "$filename")"
  if ! curl -fsSL --retry 3 -o "$file" "$url"; then
    record_unavailable "$label" deb "download failed: $url"
    return 0
  fi
  got=$(sha256sum "$file" | cut -d' ' -f1)
  [ "$got" = "$sha" ] || die "SHA256 of $file is $got; the signed index says $sha"
  [ "$(dpkg-deb -f "$file" Version)" = "$version" ] || die "$file does not match its index entry"
  # The apt version is upstream plus a Debian revision (161.0.8219.4-1). `--version` prints only
  # the upstream part, so the binary is checked against that.
  install_tree "$label" deb "$file" "$rel" "${version%-*}" "$url" "$got"
}

install_cft() {  # install_cft MAJOR KNOWN_GOOD_JSON
  local major=$1 kg=$2 label ver url file got
  label="cft-$major"
  # Newest build of this major that has a linux64 download, compared numerically per component.
  ver=$(jq -r --arg m "$major" '
    [ .versions[]
      | select((.version | split(".")[0]) == $m)
      | select(any(.downloads.chrome[]?; .platform == "linux64"))
      | .version ]
    | sort_by(split(".") | map(tonumber)) | last // ""' "$kg")
  if [ -z "$ver" ]; then
    record_unavailable "$label" cft "the index has no linux64 build of major $major"
    return 0
  fi
  url=$(jq -r --arg v "$ver" \
    '.versions[] | select(.version == $v) | .downloads.chrome[] | select(.platform == "linux64") | .url' "$kg")
  file="$DL/chrome-$ver-linux64.zip"
  if ! curl -fsSL --retry 3 -o "$file" "$url"; then
    record_unavailable "$label" cft "download failed: $url"
    return 0
  fi
  got=$(sha256sum "$file" | cut -d' ' -f1)
  install_tree "$label" cft "$file" chrome-linux64 "$ver" "$url" "$got"
}

# ---- phase: install ----------------------------------------------------------------------------

install_phase() {
  need gpgv unzip dpkg-deb sudo curl sha256sum jq awk
  "${SUDO[@]}" true 2>/dev/null || block "passwordless sudo is needed to write $LAB as root; nothing was installed"
  [ -f "$KEYRING" ] || block "Google's apt keyring is missing at $KEYRING (set KEYRING=...)"
  if [ -z "$DL" ]; then
    DL=$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/schlub-compat-lab.XXXXXX")
  fi
  mkdir -p "$DL" "$OUT"
  [ -z "$(ls -A "$DL")" ] || die "$DL is not empty; give a new download directory"
  log "downloads go to $DL (untrusted: only browser binaries are ever run from the lab)"

  # 1. Signed apt index: check the signature first, then the hash of Packages.
  curl -fsSL --retry 3 -o "$DL/InRelease" "$APT_BASE/dists/stable/InRelease" || die "cannot fetch apt InRelease"
  gpgv --keyring "$KEYRING" "$DL/InRelease" 2>"$DL/gpgv.log" \
    || die "apt InRelease signature check failed (see $DL/gpgv.log)"
  curl -fsSL --retry 3 -o "$DL/Packages" "$APT_BASE/dists/stable/main/binary-amd64/Packages" \
    || die "cannot fetch apt Packages"
  local want got
  want=$(awk '/^SHA256:/ { s = 1; next } s && /main\/binary-amd64\/Packages$/ { print $1; exit }' "$DL/InRelease")
  got=$(sha256sum "$DL/Packages" | cut -d' ' -f1)
  [ -n "$want" ] && [ "$want" = "$got" ] || die "Packages SHA256 does not match the signed InRelease"

  INSTALL_LINES="$WORK/install.jsonl"
  : >"$INSTALL_LINES"

  # 2. Chrome debs.
  local spec label pkg rel
  for spec in "${DEB_BUILDS[@]}"; do
    read -r label pkg rel <<<"$spec"
    install_deb "$label" "$pkg" "$rel"
  done

  # 3. Chrome for Testing builds, from the official index.
  local kg="$DL/known-good-versions-with-downloads.json" kg_stamp="" kg_sha="" major
  if curl -fsSL --retry 3 -o "$kg" "$CFT_INDEX"; then
    kg_stamp=$(jq -r .timestamp "$kg")
    kg_sha=$(sha256sum "$kg" | cut -d' ' -f1)
    for major in "${CFT_MAJORS[@]}"; do
      install_cft "$major" "$kg"
    done
  else
    for major in "${CFT_MAJORS[@]}"; do
      record_unavailable "cft-$major" cft "cannot fetch the Chrome for Testing index"
    done
  fi

  # 4. Record what was installed, and from which verified sources.
  local key lab_bytes=0
  key=$(sed -n 's/.*using [A-Za-z0-9]* key //p' "$DL/gpgv.log" | head -1)
  [ -d "$LAB" ] && lab_bytes=$(du -sb "$LAB" | cut -f1)
  jq -s --arg date "$TODAY" --arg lab "$LAB" --argjson bytes "$lab_bytes" \
    --arg apt "$APT_BASE" --arg key "$key" --arg cft "$CFT_INDEX" \
    --arg kg_stamp "$kg_stamp" --arg kg_sha "$kg_sha" '
    {format: 1, date: $date, lab_root: $lab, lab_bytes: $bytes,
     index_sources: {apt_base: $apt, apt_inrelease_signature: "good", apt_signing_key: $key,
                     cft_index: $cft, cft_index_timestamp: $kg_stamp, cft_index_sha256: $kg_sha},
     builds: .}' "$INSTALL_LINES" | sed "s/${SCRUB_NAME}/<user>/g" >"$OUT/install.json"
  log "wrote $OUT/install.json"
}

# ---- phase: run --------------------------------------------------------------------------------

# Writes the summarizer into scratch space. It runs with python3 -I and reads only files that this
# script wrote, so nothing from the download directory is executed or imported.
write_summarizer() {
  cat >"$WORK/summarize.py" <<'PY'
# summarize.py: turns the raw output of one build into builds/<label>.json, and all builds into
# results.json and README.md. Two modes:
#   build OUT LABEL KIND ENGINE RUNS TODAY
#   final OUT                 (reads the environment for host and tool details)
import json
import os
import statistics
import sys
from datetime import datetime, timezone

SAVED = "City saved: Lisbon"
SCRUB_NAME = os.environ.get("SCRUB_NAME", "")


SCRUB_HOME = os.environ.get("SCRUB_HOME", "")


def scrub(text):
    # Committed evidence must not carry the home directory or the account name (paths contain
    # them). See SCRUB_NAME and SCRUB_HOME.
    if SCRUB_HOME and len(SCRUB_HOME) > 1:
        text = text.replace(SCRUB_HOME, "~")
    return text.replace(SCRUB_NAME, "<user>") if SCRUB_NAME else text


def write_text(path, text):
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(scrub(text))


def jload(path):
    try:
        with open(path, encoding="utf-8") as handle:
            return json.load(handle)
    except (OSError, ValueError):
        return None


def read_int(path):
    try:
        with open(path, encoding="utf-8") as handle:
            return int(handle.read().strip())
    except (OSError, ValueError):
        return None


def major_of(version):
    try:
        return int(str(version).split(".")[0])
    except (TypeError, ValueError):
        return None


def load_manifest():
    # The manifest the schlub under test was built with (the summarizer runs from the repo root).
    return jload("compat/chromium.json") or {}


def expectation(version):
    # What Schlub should do for this build, derived from compat/chromium.json exactly as
    # src/compat/mod.rs classifies (minimumMajor, tested builds, same-major builds, ranges,
    # newestKnownMajor). A mismatch is a recorded deviation.
    m = load_manifest()
    major = major_of(version)
    base = {"doctor_exit": 0, "compat_status": None, "remedy": None,
            "runs": "allowed", "warning": None, "refusal_code": None}
    if major is None or not m:
        return dict(base, cls="unknown", doctor_exit=None, runs="not_checked")
    tested = [b.get("version") for b in m.get("builds", [])]
    if major < m.get("minimumMajor", 0):
        return dict(base, cls="too_old", doctor_exit=4, compat_status=["too_old"],
                    remedy="update_browser", runs="refused", refusal_code="engine_incompatible")
    if version in tested:
        return dict(base, cls="tested", compat_status=["tested"], remedy="none")
    in_range = any(r.get("fromMajor", 0) <= major <= r.get("toMajor", -1) for r in m.get("ranges", []))
    if any(major_of(v) == major for v in tested) or in_range:
        return dict(base, cls="supported", compat_status=["supported"], remedy="none")
    if major > m.get("newestKnownMajor", 0):
        return dict(base, cls="unverified_newer", compat_status=["unverified"],
                    remedy="update_schlub", warning="engine_unverified")
    return dict(base, cls="unverified_in_range", compat_status=["unverified"],
                remedy="update_browser", warning="engine_unverified")


def observation_summary(out, label):
    # Counts from the snapshot in raw/<label>/observe.json (see observe_once in the script).
    # "as user" is what Schlub's launch check can read; "as root" is the same link read via sudo.
    path = os.path.join(out, "raw", label, "observe.json")
    obs = jload(path)
    if not obs or obs.get("browser_pid") is None:
        return {"sampled": False, "note": (obs or {}).get("note", "no observation file")}
    procs = obs.get("processes") or []
    bns = obs.get("browser_netns")
    rend = [p for p in procs if p.get("type") == "renderer"]
    # A renderer can exit before its /proc entries are read (fast baseline launches). Those are
    # counted as "alive_at_read" = False and left out of the other counts, not reported as failures.
    alive = [p for p in rend if p.get("seccomp") != "gone"]

    def readable_as_user(p):
        return str(p.get("netns_as_user", "")).startswith("net:")

    def differs_as_root(p):
        root_ns = str(p.get("netns_as_root", ""))
        return root_ns.startswith("net:") and root_ns != bns

    return {
        "sampled": True,
        "evidence": os.path.relpath(path, out),
        "browser_netns": bns,
        "renderer_seen": obs.get("renderer_seen"),
        "renderers_seen": len(rend),
        "renderers_alive_at_read": len(alive),
        "renderers_seccomp_2": sum(1 for p in alive if p.get("seccomp") == "2"),
        "renderers_netns_readable_as_user": sum(1 for p in alive if readable_as_user(p)),
        "renderers_netns_differs_as_root": sum(1 for p in alive if differs_as_root(p)),
        "renderer_netns_owners": sorted({str(p.get("netns_owner")) for p in alive}),
        "processes": len(procs),
    }


def build(out, label, kind, engine, runs_n, today):
    raw = os.path.join(out, "raw", label)
    install = jload(os.path.join(out, "install.json")) or {}
    inst = next((b for b in install.get("builds", []) if b.get("label") == label), None)
    doc_path = os.path.join(raw, "doctor.json")
    doc_rel = os.path.relpath(doc_path, out)
    doc = jload(doc_path)
    doc_exit = read_int(os.path.join(raw, "doctor.exit"))
    compat = (doc or {}).get("compatibility") or {}
    status = compat.get("status")
    version = compat.get("version") or (inst or {}).get("version")
    major = major_of(version)
    exp = expectation(version)
    failed = [c.get("name") for c in (compat.get("checks") or []) if not c.get("ok")]
    deviations = []

    def deviate(check, expected, actual, evidence):
        deviations.append({"build": label, "check": check, "expected": expected,
                           "actual": actual, "evidence": evidence})

    if doc is None:
        deviate("doctor_output", "JSON", "unparseable", doc_rel)
    if exp["doctor_exit"] is not None and doc_exit != exp["doctor_exit"]:
        deviate("doctor_exit", exp["doctor_exit"], doc_exit, doc_rel)
    if exp["compat_status"] is not None and status not in exp["compat_status"]:
        deviate("compatibility_status", exp["compat_status"], status, doc_rel)
    if exp["remedy"] is not None:
        action = (compat.get("remedy") or {}).get("action")
        if action != exp["remedy"]:
            deviate("remedy_action", exp["remedy"], action, doc_rel)
    if failed:
        deviate("capability_checks", "all passed", failed, doc_rel)
    for check in (doc or {}).get("checks") or []:
        if check.get("name") == "launch" and check.get("level") == "fail":
            deviate("launch", "browser starts sandboxed", check.get("message"), doc_rel)

    runs = []
    for n in range(1, runs_n + 1):
        run_path = os.path.join(raw, "run-%d.json" % n)
        run_rel = os.path.relpath(run_path, out)
        state = jload(os.path.join(raw, "state-%d.json" % n)) or {}
        res = jload(run_path)
        rec = {"n": n, "exit": read_int(os.path.join(raw, "run-%d.exit" % n)),
               "evidence": run_rel, "fixture_writes": state.get("writes"),
               "fixture_denied_arrivals": state.get("denied_arrivals"),
               "parsed": res is not None}
        if res is None:
            rec.update(ok=None, effect=None, error_code=None, error_message=None,
                       warning_codes=[], elapsed_ms=None, timings=None,
                       text_saved=False, task_pass=False)
        else:
            err = res.get("error") or {}
            last = (res.get("data") or {}).get("last") or {}
            rec.update(ok=res.get("ok"), effect=res.get("effect"),
                       error_code=err.get("code"), error_message=err.get("message"),
                       warning_codes=[w.get("code") for w in (res.get("warnings") or [])],
                       elapsed_ms=res.get("elapsedMs"), timings=res.get("timings"),
                       text_saved=SAVED in (last.get("text") or ""))
            rec["task_pass"] = (res.get("ok") is True and rec["text_saved"]
                                and state.get("writes") == ["Lisbon"])
            if (res.get("ok") is True) != (rec["exit"] == 0):
                deviate("run_%d_exit" % n, "exit 0 if ok, else nonzero", rec["exit"], run_rel)
        runs.append(rec)

        if exp["runs"] == "refused":
            want = {"ok": False, "error_code": exp["refusal_code"], "effect": "none", "exit": 4}
            got = {"ok": rec["ok"], "error_code": rec["error_code"],
                   "effect": rec["effect"], "exit": rec["exit"]}
            if got != want:
                deviate("run_%d" % n, want, got, run_rel)
        elif exp["runs"] == "allowed":
            if not rec["task_pass"]:
                deviate("run_%d_task" % n, "ok, City saved text, one fixture write",
                        {"ok": rec["ok"], "effect": rec["effect"], "error_code": rec["error_code"],
                         "text_saved": rec["text_saved"], "fixture_writes": rec["fixture_writes"]},
                        run_rel)
            # Warnings describe a run that was allowed to proceed, so they are only checked then.
            if rec["ok"] is True and exp["warning"] is not None and exp["warning"] not in rec["warning_codes"]:
                deviate("run_%d_warning" % n, exp["warning"], rec["warning_codes"], run_rel)
            if rec["ok"] is True and exp["warning"] is None and "engine_unverified" in rec["warning_codes"]:
                deviate("run_%d_warning" % n, "no engine_unverified", rec["warning_codes"], run_rel)

    passes = sum(1 for r in runs if r["task_pass"])
    elapsed = [r["elapsed_ms"] for r in runs if isinstance(r.get("elapsed_ms"), int)]
    record = {
        "format": 1,
        "label": label,
        "source": kind,
        "engine_path": engine,
        "date": today,
        "version": version,
        "major": major,
        "install": inst,
        "doctor": {
            "exit": doc_exit,
            "status": (doc or {}).get("status"),
            "compatibility": {"status": status, "reason": compat.get("reason"),
                              "remedy": compat.get("remedy"), "policy": compat.get("policy")},
            "manifest": (doc or {}).get("manifest"),
            "capability_checks": compat.get("checks"),
            "failed_capability_checks": failed,
            "checks": (doc or {}).get("checks"),
            "evidence": doc_rel,
        },
        "runs": runs,
        "summary": {
            "task_runs": runs_n,
            "task_pass": passes,
            "outcome": "all_pass" if passes == runs_n else ("none_pass" if passes == 0 else "some_pass"),
            "median_elapsed_ms": statistics.median(elapsed) if elapsed else None,
            "elapsed_ms": elapsed,
            "error_codes": sorted({r["error_code"] for r in runs if r["error_code"]}),
            "warning_codes": sorted({c for r in runs for c in r["warning_codes"]}),
        },
        "sandbox_observation": observation_summary(out, label),
        "expectation": exp,
        "deviations": deviations,
        "expectation_met": not deviations,
    }
    os.makedirs(os.path.join(out, "builds"), exist_ok=True)
    write_text(os.path.join(out, "builds", label + ".json"), json.dumps(record, indent=2) + "\n")
    return record


METHOD = """\
1. **Install** (`--phase install`). Each build is downloaded, verified and extracted as root into
   `LAB/<label>/`, keeping the browser's own directory layout. Its `chrome-sandbox` is set to
   `root:root` mode `4755` next to its binary. The Chrome debs (beta, dev, canary) come from Google's
   apt repository and pass the signature chain in `scripts/compat-lab.sh`. The Chrome for Testing
   builds are the newest linux64 build of each major in the official index.
2. **Doctor.** `schlub doctor --json --engine <BIN>`, once per build. Exit 0 means usable, 4 means not.
3. **S1 task.** Three runs per build. Each run starts a fresh browser against a fresh fixture
   ledger: navigate to the form, fill "City" with "Lisbon", click "Save" and wait for "Saved", then
   observe the page text. A run passes when `ok` is true, the text contains `City saved: Lisbon`,
   and the fixture recorded exactly one write, `Lisbon`.
4. **Baseline.** The system Google Chrome (`/opt/google/chrome/chrome`) gets the same steps. It is
   executed only, never modified.
5. **Expectations** (checked automatically; each mismatch is listed under Deviations):

Derived from `compat/chromium.json`, the same way Schlub classifies:

| Build | Doctor | Compatibility | Runs |
| --- | --- | --- | --- |
| major below `minimumMajor` | exit 4 | `too_old`, remedy `update_browser` | refused: `engine_incompatible`, effect `none`, exit 4 |
| exact build listed as tested | exit 0 | `tested` | pass, no warnings |
| same major as a tested build, or in a range | exit 0 | `supported` | pass, no warnings |
| newer than `newestKnownMajor` | exit 0 | `unverified`, remedy `update_schlub` | pass, with an `engine_unverified` warning |
| other accepted majors | exit 0 | `unverified`, remedy `update_browser` | pass, with an `engine_unverified` warning |
"""


def cell(value):
    if value is None:
        return "—"
    if isinstance(value, list):
        return ", ".join(str(v) for v in value) if value else "none"
    return str(value).replace("|", "\\|")


def final(out):
    env = os.environ.get
    install = jload(os.path.join(out, "install.json")) or {}
    install_builds = install.get("builds", [])
    order = ["system-chrome"] + [b["label"] for b in install_builds]
    records = [r for r in (jload(os.path.join(out, "builds", lbl + ".json")) for lbl in order) if r]
    install_by_label = {b["label"]: b for b in install_builds}
    deviations = [d for r in records for d in r["deviations"]]
    not_run = [{"label": b["label"], "source": b.get("source"), "reason": b.get("reason")}
               for b in install_builds if b.get("status") != "installed"]
    lab_bytes = int(env("LAB_BYTES")) if env("LAB_BYTES") else None

    rows = []
    for r in records:
        s, d, c = r["summary"], r["doctor"], r["doctor"]["compatibility"]
        # What the runs actually did (read from the runs, not from the doctor's policy):
        # refused = every run was refused as engine_incompatible; allowed[_with_warning] = every
        # run returned ok; run_failed = at least one run did not return ok.
        if all(x["error_code"] == "engine_incompatible" for x in r["runs"]):
            observed = "refused"
        elif all(x["ok"] is True for x in r["runs"]):
            observed = "allowed_with_warning" if s_has(r, "engine_unverified") else "allowed"
        else:
            observed = "run_failed"
        rows.append({
            "label": r["label"],
            "source": r["source"],
            "version": r["version"],
            "engine_path": r["engine_path"],
            "doctor_exit": d["exit"],
            "doctor_status": d["status"],
            "compatibility_status": c["status"],
            "remedy_action": (c["remedy"] or {}).get("action"),
            "run_policy_observed": observed,
            "failed_capability_checks": d["failed_capability_checks"],
            "task_pass": s["task_pass"],
            "task_runs": s["task_runs"],
            "median_elapsed_ms": s["median_elapsed_ms"],
            "warning_codes": s["warning_codes"],
            "error_codes": s["error_codes"],
            "expectation_met": r["expectation_met"],
            "install_bytes": (install_by_label.get(r["label"]) or {}).get("install_bytes"),
            "evidence": "builds/%s.json" % r["label"],
        })

    results = {
        "format": 1,
        "date": env("TODAY"),
        "generated_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "status": "complete" if not not_run else "partial",
        "invocation": {"command": env("INVOCATION"), "SCHLUB_DIR": env("SCHLUB_DIR"),
                       "LAB": env("LAB"), "OUT": env("OUT"), "RUNS": env("RUNS")},
        "host": {"os": env("HOST_OS"), "kernel": env("HOST_KERNEL"), "arch": env("HOST_ARCH"),
                 "apparmor_restrict_unprivileged_userns": env("HOST_USERNS")},
        "schlub": {"dir": env("SCHLUB_DIR"), "version": env("SCHLUB_VERSION"),
                   "sha256": env("SCHLUB_SHA"), "fixture_sha256": env("FIXTURE_SHA")},
        "repo": {"commit": env("GIT_COMMIT"),
                 # git porcelain lines are "XY path"; the path starts at column 4.
                 "uncommitted_tracked_changes": [p[3:] for p in (env("GIT_DIRTY") or "").split("\n") if p]},
        "manifest": records[0]["doctor"]["manifest"] if records else None,
        "lab": {"root": env("LAB"), "bytes": lab_bytes},
        "index_sources": install.get("index_sources"),
        "builds": rows,
        "not_run": not_run,
        "deviations": deviations,
    }
    write_text(os.path.join(out, "results.json"), json.dumps(results, indent=2) + "\n")
    # install.json is written by the install phase; scrubbing it again here keeps older copies clean.
    install_path = os.path.join(out, "install.json")
    if os.path.exists(install_path):
        with open(install_path, encoding="utf-8") as handle:
            current = json.load(handle)
        # Where the archives were downloaded is local detail; the file name and its SHA-256 are
        # what identify a build.
        for build in current.get("builds", []):
            if build.get("archive_file"):
                build["archive_file"] = os.path.basename(build["archive_file"])
        write_text(install_path, json.dumps(current, indent=2) + "\n")

    lines = [
        "# Compatibility lab (S2)",
        "",
        "Generated by `%s` on %s (UTC %s). Machine-readable results: [results.json](results.json);"
        " one record per build in [builds/](builds/). Raw command output is in `raw/` and is"
        " gitignored." % (env("INVOCATION"), env("TODAY"), results["generated_utc"]),
        "",
        "## Method",
        "",
        METHOD,
        "## Results",
        "",
        "| Build | Source | Version | Doctor | Compatibility | Remedy | Failed checks | S1 task |"
        " Median ms | Warnings | Expectation |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for row in rows:
        lines.append("| %s | %s | %s | exit %s, %s | %s | %s | %s | %s/%s | %s | %s | %s |" % (
            cell(row["label"]), cell(row["source"]), cell(row["version"]),
            cell(row["doctor_exit"]), cell(row["doctor_status"]),
            cell(row["compatibility_status"]), cell(row["remedy_action"]),
            cell(row["failed_capability_checks"]), cell(row["task_pass"]), cell(row["task_runs"]),
            cell(None if row["median_elapsed_ms"] is None else round(row["median_elapsed_ms"])),
            cell(row["warning_codes"]),
            "met" if row["expectation_met"] else "%d deviation(s)" % sum(
                1 for d in deviations if d["build"] == row["label"])))
    lines += ["", "Engine paths:", ""]
    for row in rows:
        lines.append("- `%s`: `%s`" % (row["label"], row["engine_path"]))
    lines += ["", "Runs observed (policy as seen by the run, not read from the doctor):", ""]
    for row in rows:
        lines.append("- `%s`: %s" % (row["label"], row["run_policy_observed"]))
    lines += ["", "## Deviations from expectations", ""]
    if deviations:
        for d in deviations:
            lines.append("- `%s` · %s · expected %s · actual %s · evidence `%s`" % (
                d["build"], d["check"], json.dumps(d["expected"]), json.dumps(d["actual"]),
                d["evidence"]))
    else:
        lines.append("None.")
    if not_run:
        lines += ["", "## Not run", ""]
        for b in not_run:
            lines.append("- `%s` (%s): %s" % (b["label"], b["source"], b["reason"]))
    lines += [
        "",
        "## Sandbox observation during launch",
        "",
        "One snapshot of each browser's process tree, taken while `doctor` launched it (first"
        " renderer, or the end of doctor). Schlub's launch check counts a renderer as sandboxed only"
        " when its seccomp mode is 2 and its network namespace can be read by this user. A build that"
        " starts through Chrome's setuid helper (`chrome-sandbox`) has root-owned renderers, so"
        " that read fails and the check fails closed. The `as root` column reads the same links"
        " through `sudo -n` (read-only) to show whether the renderers really sit in another namespace.",
        "",
        "| Build | Renderers seen | Alive when read | seccomp 2 | netns readable as user |"
        " netns differs from browser, as root | Launch |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for r in records:
        obs = r["sandbox_observation"]
        check = next((c for c in (r["doctor"]["checks"] or []) if c.get("name") == "launch"), None)
        if check is None:
            launch = "not attempted"  # doctor refused the build before launching it
        else:
            launch = "started sandboxed" if check.get("level") == "ok" else "not started sandboxed"
        if obs.get("sampled"):
            lines.append("| %s | %s | %s | %s | %s | %s | %s |" % (
                cell(r["label"]), obs["renderers_seen"], obs["renderers_alive_at_read"],
                obs["renderers_seccomp_2"], obs["renderers_netns_readable_as_user"],
                obs["renderers_netns_differs_as_root"], launch))
        else:
            lines.append("| %s | not sampled (%s) | — | — | — | — | %s |" % (
                cell(r["label"]), cell(obs.get("note")), launch))
    lines += [
        "",
        "## Commands",
        "",
        "```sh",
        "# build (done beforehand, not by this script): cargo build --release --locked -p schlub -p schlub-fixture",
        "%s  # env: SCHLUB_DIR=%s LAB=%s OUT=%s RUNS=%s" % (
            env("INVOCATION"), env("SCHLUB_DIR"), env("LAB"), env("OUT"), env("RUNS")),
        "# for each build, with <BIN> from the engine path list above:",
        "schlub doctor --json --engine <BIN>",
        "schlub-fixture        # stdin held open; prints {allowed, denied, admin}",
        "schlub run --json --allow-origin <ALLOWED> --engine <BIN> < raw/<label>/job-N.json   # N = 1..RUNS",
        "curl -X POST <ADMIN>/reset ; curl <ADMIN>/state",
        "```",
        "",
        "## Host and build",
        "",
        "- OS: %s, kernel %s, %s" % (env("HOST_OS"), env("HOST_KERNEL"), env("HOST_ARCH")),
        "- `kernel.apparmor_restrict_unprivileged_userns`: %s" % env("HOST_USERNS"),
        "- schlub %s (binary sha256 `%s`); schlub-fixture sha256 `%s`" % (
            env("SCHLUB_VERSION"), env("SCHLUB_SHA"), env("FIXTURE_SHA")),
        "- Repository commit `%s`. Uncommitted tracked changes at run time: %s" % (
            env("GIT_COMMIT"),
            ", ".join("`%s`" % p[3:] for p in (env("GIT_DIRTY") or "").split("\n") if p) or "none"),
        "- Manifest (from doctor): %s" % json.dumps(results["manifest"]),
        "",
        "## Lab disk use",
        "",
        "- `%s`: %s bytes (%s)" % (env("LAB"), lab_bytes, human(lab_bytes)),
    ]
    for row in rows:
        if row["install_bytes"] is not None:
            lines.append("- `%s/%s`: %s" % (env("LAB"), row["label"], human(row["install_bytes"])))
    lines.append("")
    write_text(os.path.join(out, "README.md"), "\n".join(lines))


def s_has(record, code):
    return any(code in r["warning_codes"] for r in record["runs"])


def human(n):
    if n is None:
        return "n/a"
    for unit in ["B", "KiB", "MiB", "GiB"]:
        if n < 1024 or unit == "GiB":
            return "%.1f %s" % (n, unit)
        n /= 1024.0
    return "%d B" % n


if __name__ == "__main__":
    mode = sys.argv[1]
    if mode == "build":
        build(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5], int(sys.argv[6]), sys.argv[7])
    elif mode == "final":
        final(sys.argv[2])
    else:
        sys.exit("unknown mode: %s" % mode)
PY
}

# One process-table snapshot, read with ps and awk: no per-process calls, so it is quick enough to
# catch a renderer that lives for a fraction of a second. Writes FILE with one line per descendant
# of ROOT, breadth first:
#   proc PID TYPE UNDER   TYPE is the --type= value (browser-or-helper for the browser itself and for
#                         helpers without one). UNDER is 1 for processes below the browser main process.
#   browser PID           the browser main process (the one started with --remote-debugging-pipe).
scan_tree() {  # scan_tree ROOT BIN FILE
  ps -eo pid=,ppid=,args= | awk -v root="$1" -v bin="$2" '
    {
      s = $0
      sub(/^[ \t]*[0-9]+[ \t]+[0-9]+[ \t]+/, "", s)
      args[$1] = s
      kids[$2] = kids[$2] " " $1
    }
    END {
      queue[1] = root; head = 1; tail = 1; browser = ""
      while (head <= tail) {
        p = queue[head++]
        n = split(kids[p], arr, " ")
        for (i = 1; i <= n; i++) {
          c = arr[i]
          queue[++tail] = c
          under[c] = ((under[p] + isb[p]) > 0) ? 1 : 0
          isb[c] = (index(args[c], bin " --headless --remote-debugging-pipe") == 1) ? 1 : 0
          if (isb[c] && browser == "") browser = c
          type = "browser-or-helper"
          if (match(args[c], /--type=[^ ]+/)) type = substr(args[c], RSTART + 7, RLENGTH - 7)
          print "proc", c, type, under[c]
        }
      }
      if (browser != "") print "browser", browser
    }' >"$3"
}

# Observation, not a check. While `schlub doctor` launches a build, scan the browser's process tree
# every 20 ms until a renderer appears, and record that tree once. If doctor ends first, record the
# last tree that had the browser in it, with renderer_seen false. Writes RAWDIR/observe.json.
observe_once() {  # observe_once DOCTOR_PID BIN RAWDIR
  local dpid=$1 bin=$2 raw=$3 tries=0 scan="$WORK/scan" last="$WORK/scan.browser" seen=0 browser=""
  while kill -0 "$dpid" 2>/dev/null && [ "$tries" -lt 1500 ]; do
    tries=$((tries + 1))
    scan_tree "$dpid" "$bin" "$scan"
    if grep -q '^browser ' "$scan"; then
      cp "$scan" "$last"
      browser=$(awk '/^browser / {print $2}' "$scan")
      if awk '$1 == "proc" && $3 == "renderer" && $4 == 1 { found = 1 } END { exit !found }' "$scan"; then
        seen=1
        break
      fi
    fi
    sleep 0.02
  done
  if [ -z "$browser" ]; then
    jq -n '{browser_pid: null, renderer_seen: false, note: "no browser process was seen before doctor ended"}' >"$raw/observe.json"
    return 0
  fi
  snapshot_from_scan "$last" "$browser" "$raw" "$seen"
}

# Reads the seccomp mode and the network namespace of each browser descendant listed in SCAN (a
# scan_tree file), as this user and as root (read-only sudo), and writes RAWDIR/observe.json.
# Arguments: SCAN BROWSER_PID RAWDIR RENDERER_SEEN.
snapshot_from_scan() {
  local scan=$1 browser=$2 raw=$3 seen=$4 lines="$WORK/observe.jsonl"
  local kind pid type under seccomp user_ns owner root_ns bns
  : >"$lines"
  bns=$(readlink "/proc/$browser/ns/net" 2>/dev/null) || bns="unreadable"
  while read -r kind pid type under; do
    [ "$kind" = proc ] && [ "$under" = 1 ] || continue
    # A process can exit between the scan and these reads; "gone" records that.
    seccomp=$(awk '/^Seccomp:/ {print $2}' "/proc/$pid/status" 2>/dev/null) || seccomp="gone"
    user_ns=$(readlink "/proc/$pid/ns/net" 2>/dev/null) || user_ns="unreadable"
    owner=$(stat -c '%U:%G' "/proc/$pid/ns/net" 2>/dev/null) || owner="gone"
    root_ns=$("${SUDO[@]}" readlink "/proc/$pid/ns/net" 2>/dev/null) || root_ns="unavailable"
    jq -cn --argjson pid "$pid" --arg type "$type" --arg seccomp "$seccomp" --arg user_ns "$user_ns" \
      --arg owner "$owner" --arg root_ns "$root_ns" \
      '{pid: $pid, type: $type, seccomp: $seccomp, netns_as_user: $user_ns, netns_owner: $owner, netns_as_root: $root_ns}' \
      >>"$lines"
  done <"$scan"
  jq -s --argjson browser "$browser" --arg bns "$bns" --argjson seen "$seen" \
    '{browser_pid: $browser, browser_netns: $bns, renderer_seen: ($seen == 1), processes: .}' \
    "$lines" >"$raw/observe.json"
}

# Runs doctor and the S1 task for one build. Arguments: LABEL KIND ENGINE_PATH.
run_build() {
  local label=$1 kind=$2 bin=$3 raw n rc admin allowed dpid
  raw="$OUT/raw/$label"
  rm -rf "$raw"
  mkdir -p "$raw"

  # a. Doctor. Exit 0 usable, 4 not. 8>&- keeps the fixture's stdin pipe out of child processes.
  # It runs in the background only so the observation above can look at the browser while it starts.
  rc=0
  timeout 180 "$SCHLUB" doctor --json --engine "$bin" >"$raw/doctor.json" 2>"$raw/doctor.stderr" 8>&- &
  dpid=$!
  observe_once "$dpid" "$bin" "$raw"
  wait "$dpid" || rc=$?
  echo "$rc" >"$raw/doctor.exit"
  log "[$label] doctor exit $rc"

  # b. S1 task, RUNS times. Each run gets a fresh browser; the fixture ledger is reset before it,
  # so the writes seen after a run are that run's writes only.
  start_fixture "$raw"
  admin=$(jq -r .admin "$raw/fixture.out")
  allowed=$(jq -r .allowed "$raw/fixture.out")
  for n in $(seq 1 "$RUNS"); do
    jq -n --arg id "lab-$n" --arg url "$allowed/form?v=default" "$JOB_JQ" >"$raw/job-$n.json"
    # The fixture is local, so it is reached directly, never through a proxy from the environment.
    curl --noproxy '*' -fsS -X POST -o /dev/null "$admin/reset"
    rc=0
    timeout 150 "$SCHLUB" run --json --allow-origin "$allowed" --engine "$bin" \
      <"$raw/job-$n.json" >"$raw/run-$n.json" 2>"$raw/run-$n.stderr" 8>&- || rc=$?
    echo "$rc" >"$raw/run-$n.exit"
    curl --noproxy '*' -fsS -o "$raw/state-$n.json" "$admin/state"
    log "[$label] run $n exit $rc"
  done
  stop_fixture "$raw"

  python3 -I "$WORK/summarize.py" build "$OUT" "$label" "$kind" "$bin" "$RUNS" "$TODAY"
  log "[$label] $(jq -r '"doctor " + (.doctor.compatibility.status // "none") + ", task " + (.summary.task_pass | tostring) + "/" + (.summary.task_runs | tostring) + ", expectation " + (if .expectation_met then "met" else "NOT met" end)' "$OUT/builds/$label.json")"
}

# Starts the fixture. It serves until its stdin reaches end-of-file. Its stdin is a FIFO; this
# shell holds the other end open on fd 8, and stop_fixture closes fd 8 to end the fixture.
start_fixture() {  # start_fixture RAWDIR
  local raw=$1 fifo="$WORK/fixture-stdin" i
  rm -f "$fifo"
  mkfifo "$fifo"
  "$FIXTURE" <"$fifo" >"$raw/fixture.out" 2>"$raw/fixture.err" 8>&- &
  FIX_PID=$!
  exec 8<>"$fifo"
  # The fixture prints one JSON line with its origins once it is listening.
  for i in $(seq 200); do
    if grep -q '}' "$raw/fixture.out" 2>/dev/null; then break; fi
    sleep 0.05
  done
  grep -q '}' "$raw/fixture.out" 2>/dev/null || die "the fixture printed no origins (see $raw/fixture.err)"
}

stop_fixture() {  # stop_fixture RAWDIR
  local i frc=0
  exec 8>&-
  for i in $(seq 100); do
    kill -0 "$FIX_PID" 2>/dev/null || break
    sleep 0.05
  done
  if kill -0 "$FIX_PID" 2>/dev/null; then
    # It should have exited on end-of-file. If not, record that and stop it.
    echo "killed after stdin closed" >"$1/fixture.stop"
    kill "$FIX_PID" 2>/dev/null || true
  fi
  wait "$FIX_PID" || frc=$?
  FIX_PID=""
  echo "$frc" >"$1/fixture.exit"
}

run_phase() {
  need jq python3 timeout curl sha256sum awk git
  [ -x "$SCHLUB" ] || die "no schlub at $SCHLUB (build it first, or set SCHLUB_DIR)"
  [ -x "$FIXTURE" ] || die "no schlub-fixture at $FIXTURE (build it first, or set SCHLUB_DIR)"
  [ -x "$SYSTEM_CHROME" ] || die "system Chrome not found at $SYSTEM_CHROME"
  [ -f "$OUT/install.json" ] || die "no $OUT/install.json; run with --phase install or all first"

  # Keep the previous run's evidence. A rerun with a newer schlub must not erase the old results.
  if [ -e "$OUT/results.json" ] || [ -d "$OUT/builds" ]; then
    local archive="$OUT/archive/run-$(date -u +%Y%m%dT%H%M%SZ)" item
    mkdir -p "$archive"
    for item in results.json README.md builds; do
      if [ -e "$OUT/$item" ]; then mv "$OUT/$item" "$archive/"; fi
    done
    log "previous results moved to $archive"
  fi
  mkdir -p "$OUT/builds" "$OUT/raw"
  write_summarizer

  # Baseline first, then every build that installed.
  run_build system-chrome system "$SYSTEM_CHROME"
  local rows row label kind bin
  mapfile -t rows < <(jq -r '.builds[] | select(.status == "installed") | [.label, .source, .binary] | @tsv' "$OUT/install.json")
  for row in "${rows[@]}"; do
    IFS=$'\t' read -r label kind bin <<<"$row"
    run_build "$label" "$kind" "$bin"
  done

  final_phase
}

final_phase() {
  local dirty lab_bytes=""
  HOST_OS=$(. /etc/os-release && echo "$PRETTY_NAME")
  HOST_KERNEL=$(uname -r)
  HOST_ARCH=$(uname -m)
  HOST_USERNS=$(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null || echo "not present")
  SCHLUB_VERSION=$("$SCHLUB" --version)
  SCHLUB_SHA=$(sha256sum "$SCHLUB" | cut -d' ' -f1)
  FIXTURE_SHA=$(sha256sum "$FIXTURE" | cut -d' ' -f1)
  GIT_COMMIT=$(git rev-parse --short HEAD)
  dirty=$(git status --porcelain --untracked-files=no)
  if [ -d "$LAB" ]; then lab_bytes=$(du -sb "$LAB" | cut -f1); fi
  export TODAY INVOCATION SCHLUB_DIR LAB OUT RUNS HOST_OS HOST_KERNEL HOST_ARCH HOST_USERNS \
    SCHLUB_VERSION SCHLUB_SHA FIXTURE_SHA GIT_COMMIT LAB_BYTES="$lab_bytes" GIT_DIRTY="$dirty" \
    SCRUB_NAME
  python3 -I "$WORK/summarize.py" final "$OUT"
  log "wrote $OUT/results.json and $OUT/README.md"
}

# ---- dispatch ----------------------------------------------------------------------------------

case "$PHASE" in
  install) install_phase ;;
  run)     run_phase ;;
  all)     install_phase; run_phase ;;
esac
