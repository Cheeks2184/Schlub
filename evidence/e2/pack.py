#!/usr/bin/env python3
"""Split the E2 page set into an open and a closed half, and close one.

The rule, so that nobody picks:
  1. Two passes: pages with "responds": true, then the others.
  2. In each pass, kinds in the order of KINDS (the brief's order).
  3. In each kind, pages by the lowercase hex SHA-256 of "<SALT>:<id>" (UTF-8).
  4. Deal them alternately. Each kind starts with the half that has fewer pages
     so far, or with the open half if both have the same number.
Both halves therefore differ by at most one page, overall and among the pages
that respond.

The closed half becomes one encrypted archive. Its passphrase goes to KEY.txt,
which the maintainer moves away. That stops anyone from opening it by accident.
It does not stop a program of the same user that looks for the key first.

Output is limited to totals, because the person who runs the project reads it.
"""
import argparse, collections, hashlib, io, json, os, re, secrets, shutil, subprocess, sys, tarfile

SALT = "e2-split-2026-12-28"
KINDS = ["article", "reference", "form", "table", "dashboard", "search", "shop", "account", "everyday", "public"]
ARCHIVE = "E2-closed-set.tar.gz.gpg"


def split(sheets):
    """{id: sheet} -> (open ids, closed ids), by the rule above."""
    halves = ([], [])
    for responds in (True, False):
        for kind in KINDS:
            ids = [i for i, s in sheets.items() if s["kind"] == kind and bool(s["responds"]) == responds]
            ids.sort(key=lambda i: hashlib.sha256(f"{SALT}:{i}".encode()).hexdigest())
            turn = 1 if len(halves[1]) < len(halves[0]) else 0
            for i in ids:
                halves[turn].append(i)
                turn = 1 - turn
    return sorted(halves[0]), sorted(halves[1])


def parts(root, page):
    """Everything that belongs to one page. All of it must exist."""
    return [f"pages/{page}", f"answers/{page}.json", f"check/{page}.json", f"check/{page}.md"]


def digests(root, names):
    """{relative file: SHA-256} for files and folders. Links are refused."""
    out = {}
    for n in names:
        top = os.path.join(root, n)
        files = [top] if os.path.isfile(top) else [os.path.join(d, f) for d, _, fs in os.walk(top) for f in fs]
        for f in files:
            if os.path.islink(f):
                sys.exit("problem: the set contains a symbolic link")
            out[os.path.relpath(f, root)] = hashlib.sha256(open(f, "rb").read()).hexdigest()
    return out


def gpg(key, *args, **kw):
    cmd = ["gpg", "--batch", "--yes", "--quiet", "--no-symkey-cache", "--pinentry-mode", "loopback", "--passphrase-file", key]
    return subprocess.run(cmd + list(args), check=True, stdout=subprocess.PIPE, **kw).stdout


def opened(archive, key):
    """{relative file: SHA-256} of what the encrypted archive really holds."""
    with tarfile.open(fileobj=io.BytesIO(gpg(key, "--decrypt", archive)), mode="r:gz") as t:
        return {m.name: hashlib.sha256(t.extractfile(m).read()).hexdigest() for m in t if m.isfile()}


def main():
    p = argparse.ArgumentParser(description="Split the page set and encrypt the closed half.")
    p.add_argument("--set", required=True)
    p.add_argument("--open", required=True)
    p.add_argument("--closed", required=True)
    p.add_argument("--remove", action="store_true", help="after a first run: delete the closed half's loose files")
    a = p.parse_args()

    record, archive, key = (os.path.join(a.closed, n) for n in ("record.json", ARCHIVE, "KEY.txt"))
    sheets = {}
    for f in sorted(os.listdir(os.path.join(a.set, "answers"))):
        s = json.load(open(os.path.join(a.set, "answers", f)))
        if f != s["id"] + ".json" or not re.fullmatch(r"p\d\d", s["id"]):
            sys.exit("problem: an answer sheet's name and ID differ")
        if s["kind"] not in KINDS:
            sys.exit("problem: a sheet has an unknown kind")
        sheets[s["id"]] = s
    if sorted(sheets) != sorted(os.listdir(os.path.join(a.set, "pages"))):
        sys.exit("problem: pages and answer sheets do not match")
    half = split(sheets)
    names = [[n for i in h for n in parts(a.set, i)] for h in half]
    if any(not os.path.exists(os.path.join(a.set, n)) for h in names for n in h):
        sys.exit("problem: a page lacks its sheet, record or log")
    closed = digests(a.set, names[1])

    if a.remove:
        # Only files the archive provably holds, and only if it is the recorded one.
        r = json.load(open(record))
        if hashlib.sha256(open(archive, "rb").read()).hexdigest() != r["sha256"]:
            sys.exit("problem: the archive is not the recorded one")
        inside = opened(archive, key)
        if any(inside.get(n) != d for n, d in closed.items()):
            sys.exit("problem: the archive does not hold these files. Nothing was deleted")
        for n in names[1]:
            full = os.path.join(a.set, n)
            shutil.rmtree(full) if os.path.isdir(full) else os.remove(full)
        # These speak about both halves. Their closed rows are in the archive.
        for n in ("PLAN.md", "check/questions.md", "check/answers.md"):
            if os.path.exists(os.path.join(a.set, n)):
                os.remove(os.path.join(a.set, n))
        print(f"removed the loose files of {len(half[1])} closed pages")
        return

    if os.path.exists(a.open) or os.path.exists(a.closed):
        sys.exit("problem: an output folder already exists")
    os.makedirs(a.open)
    os.makedirs(a.closed, mode=0o700)

    # Open half: its pages, sheets, records and logs, and its rows of the plan.
    for n in names[0]:
        src, dst = os.path.join(a.set, n), os.path.join(a.open, n)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copytree(src, dst) if os.path.isdir(src) else shutil.copy(src, dst)
    for n in ("AUTHOR.md", "CHECKER.md"):
        shutil.copy(os.path.join(a.set, n), a.open)
    # A table row about a closed page is dropped. Any other line that names one
    # cannot be divided safely, so it stops the run.
    gone = set(half[1])
    with open(os.path.join(a.open, "PLAN.md"), "w") as out:
        for line in open(os.path.join(a.set, "PLAN.md")):
            row = re.match(r"\|\s*`?(p\d\d)`?\s*\|", line)
            if row and row.group(1) in gone:
                continue
            if gone & set(re.findall(r"\bp\d\d\b", line)):
                sys.exit("problem: PLAN.md names a closed page outside its own row. Remove the output folders after fixing")
            out.write(line)

    # Closed half, with the undivided plan and questions.
    extra = [n for n in ("PLAN.md", "check/questions.md", "check/answers.md") if os.path.exists(os.path.join(a.set, n))]
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        for n in sorted(names[1]) + extra:
            t.add(os.path.join(a.set, n), arcname=n)
    with os.fdopen(os.open(key, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w") as f:
        f.write(secrets.token_urlsafe(32) + "\n")
    gpg(key, "--symmetric", "--cipher-algo", "AES256", "--output", archive, input=buf.getvalue())
    if opened(archive, key) != digests(a.set, names[1] + extra):
        sys.exit("problem: the archive does not hold what was put in")

    sha = hashlib.sha256(open(archive, "rb").read()).hexdigest()
    count = lambda h, k: dict(sorted(collections.Counter(sheets[i].get(k) for i in h).items(), key=str))
    r = {"note": "E2 closed set. Do not open before the build and the runner are frozen.", "sha256": sha,
         "bytes": os.path.getsize(archive)}
    for name, h in zip(("open", "closed"), half):
        r[name] = {"pages": len(h), "respond": sum(bool(sheets[i]["responds"]) for i in h),
                   "kind": count(h, "kind"), "origin": count(h, "origin"), "size": count(h, "size")}
    json.dump(r, open(record, "w"), indent=2)
    print(json.dumps(r, indent=2))


if __name__ == "__main__":
    main()
