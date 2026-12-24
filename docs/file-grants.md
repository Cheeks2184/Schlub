# File grants

Schlub never touches your files unless you say so when you start it. With no file grants, the agent cannot upload anything, downloads are refused by the browser, and printing to PDF is off. This guide is for the person who starts Schlub (the operator). Agents see only what you grant, by name. The design and its limits are in [S4c](s4c.md); site binding is in [S5](s5.md#file-grants-per-site).

## Granting files

Add these options to `schlub stdio` or `schlub mcp`. They are fixed for the life of the process. A one-shot `schlub run` does not accept them.

| Option | What it allows |
| --- | --- |
| `--upload NAME=PATH` | The agent may put this one file into a page's file input, calling it `NAME`. Repeat for up to 16 files. `NAME` uses `a-z`, `0-9`, `.`, `_` and `-`, starts with a letter or digit, and is at most 64 characters. |
| `--download-dir DIR` | The browser may download, into a private holding area, and the agent may copy finished downloads and printed PDFs into `DIR`. |
| `--transfer-max-bytes N` | The largest file in either direction. Default 64 MiB (67108864), at most 1 GiB. |
| `--grant-ttl SECS` | All file grants end this many seconds after start (at most 7 days). |
| `--transfer-origin ORIGIN` | A site that may receive uploads, start downloads and be printed. Needed only when you allow more than one site ([below](#sites)). Repeatable. |

Example, for an MCP host:

```sh
schlub mcp --allow-origin http://127.0.0.1:8400 \
  --upload receipt=/home/you/receipts/march.pdf \
  --download-dir /home/you/schlub-downloads \
  --grant-ttl 3600
```

With the Rust client: `Client::builder(exe).upload("receipt", path).download_dir(dir).grant_ttl(3600)`.

## Sites

File grants work only on the sites you choose. Each upload goes only into a page (or framed page) from one of those sites. Only those sites' pages, and framed pages from those sites, can start a download you can keep. Only their pages can be printed, and a page is not printed while it shows a framed page from another site.

- **One site allowed** (one `--allow-origin`, no `--allow-frame-origin`): that site is chosen automatically. Nothing else to add.
- **Several sites allowed**: name the ones that handle files with `--transfer-origin`. Schlub will not start until you do, so a file meant for one site is never offered to the others. Each named site must also be allowed with `--allow-origin` or `--allow-frame-origin`.

```sh
schlub mcp --allow-origin https://shop.example.test --allow-origin https://help.example.test \
  --boundary shop --upload receipt=/home/you/receipts/march.pdf \
  --transfer-origin https://shop.example.test
```

Here the help site can be browsed but cannot receive the receipt or save downloads. When a site that was not chosen tries, the agent is told `denied` with the reason `site_not_granted`, and a download it started is stopped and listed as refused. Sites outside this machine also need a [host boundary](s5.md#host-boundary), named with `--boundary`.

## What Schlub checks before starting

If any check fails, Schlub prints the reason and exits with status 2, before a browser starts.

- **Uploads.** The path must be a regular file (not a folder, device or link) no larger than the limit. Schlub records its size and fingerprint (SHA-256). If the file is changed or replaced later, the agent's upload is refused and nothing is sent.
- **Download folder.** It must exist, belong to you, not be a link, and be on a filesystem where Schlub can write a file completely or not at all (any ordinary local disk). Schlub holds this folder open from now on. Moving it, or putting something else at its path, does not redirect where files go.

## What the agent can do

- **Upload** granted files by name into a file input, or into the file chooser a button opens, including inside frames. The page receives a copy with the file's own name (for example `march.pdf`), never its location on your computer.
- **Download.** Every download first lands in a private holding area that only Schlub can read, and is deleted when the session ends. Schlub checks each finished download's size and fingerprint and what kind of file it really is.
- **Keep** a finished download or printed PDF by copying it into your folder. Schlub:
  - never replaces an existing file: if `report.csv` exists, the copy is `report (1).csv`, then `report (2).csv`, up to 99;
  - writes the whole file and checks its fingerprint before it appears in the folder, so you never see a half-written file;
  - makes names safe (no folders, no hidden files, no control characters);
  - refuses a name that misrepresents the file, such as a program called `invoice.pdf`.
- **Print** the current page to PDF and keep it the same way.

The agent cannot read your files, list your folders, choose a path, or see where the folder is. It cannot read the text inside PDFs ([why](s4c.md#pdf-coverage)).

## Limits

- Each file: `--transfer-max-bytes`. The holding area: 256 MiB and 32 transfers per session. Larger downloads are stopped and deleted. At most 128 copies (2 GiB) go into your folder per session.
- Grants apply to the [sites](#sites) you chose, not to every site you allowed. All granted files go to the same sites: a file cannot yet be limited to one site and another file to a different one.
- The agent cannot print a page while a password, card number or code is filled in anywhere on it.
- Grants end at `--grant-ttl`, or when Schlub exits. After that, uploads, keeping and printing are refused, and new downloads are stopped.
- PDFs open as downloads, not in the browser's PDF viewer.

## Taking it back

Stop Schlub. Grants live only in that process. Files already copied into your folder stay there. Everything in the holding area is deleted with the session.
