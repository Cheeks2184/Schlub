# S4c · Transfers

**State: approved on 2026-12-23, subject to PR review; implemented on `t3/schlub-s4c-transfers`.** This page is the S4c record: what was built, the decisions behind it, the PDF coverage matrix, the tool budget and the open limits. Evidence is in [evidence/s4c](../evidence/s4c/README.md). Operators start with the [file grant guide](file-grants.md).

The roadmap asks for fixed operator grants approved at launch, one destination, opaque handles, refusal without grants, and tested choosers, uploads, download quarantine, progress, cancellation and bounded print-to-PDF ([roadmap S4c](roadmap.md#s4c--transfers)). Interactive decisions begin only at S8, so nothing here asks a person anything.

## What exists

- **Operator grants, fixed at launch.** `--upload NAME=PATH` (up to 16), `--download-dir DIR`, `--transfer-max-bytes N` (default 64 MiB, at most 1 GiB) and `--grant-ttl SECS`, on `schlub stdio` and `schlub mcp`, and through the Rust client's builder. A one-shot `schlub run` refuses them: transfers need a session. Every grant is checked before the browser starts, and a bad one stops Schlub with a usage error (exit 2). See [file grants](file-grants.md).
- **The `file` operation** (persistent sessions only), with six kinds:
  - `upload {target, files}`: put granted files, by grant name, into a file input, or into the chooser a button opens. Effect `verified` once the input holds exactly the granted names and sizes.
  - `downloads`: the session's downloads and printed PDFs, with state, size, SHA-256, what the content looks like, and the folder's grants.
  - `cancel {handle}`: stop a download. `verified` when the browser confirmed the stop, `none` for one that had already ended.
  - `collect {handle, name?}`: copy a completed download or printed PDF into the operator's folder. Never replaces a file. Effect `verified`: the copy's digest was checked before it got a name.
  - `printPdf {pages?, paper?, landscape?, background?}`: print the tab into quarantine. Returns a handle (`p1` …), the page count and the digest.
  - `readPdf`: parsed and refused (`unsupported`), with a pointer to the [coverage matrix](#pdf-coverage).
- **Downloads.** With a folder granted, the browser saves every download into the session's private quarantine (`<data root>/transfers/q`, mode 0700) under the protocol's GUID, never under the page's name. Without one, the browser refuses downloads, and each refusal is still recorded. Each download gets a handle (`d1` …) and the tab that started it. It counts as `completed` only after Schlub read the finished file itself, checked its size against the limit and computed its digest. An input that starts downloads lists them in `data.downloads`. Each change of state is a `download` event on that tab.
- **`downloadComplete`.** A new predicate for `wait` and `expect`: `{"kind": "downloadComplete", "download": "d1"}`, or without `download` for "a download this action started" (in `expect`) or "this tab's newest download" (in `wait`). A download that ends any other way stops the wait at once.
- **PDF navigation.** The profile sets Chrome's own preference to download PDFs instead of opening its viewer. `navigate go` to a PDF answers `navigated: false` with the download it started, effect `dispatched`, and the tab stays on its page.
- **Errors.** New code `transfer_failed` (next: `list_downloads`) for a transfer that ended without completing or could not be kept. Refusals are `denied` with `detail.reason`: `not_granted`, `expired` or `changed`.

## Decisions

### Grants are launch flags, checked once and held

A request names grants and handles only. It never carries a host path, and a result never shows one: it shows grant names, file names inside the operator's folder, sizes and digests. `describe` lists the grants (`data.grants.files`) without paths.

- **Uploads** are fingerprinted at launch: a regular file reached without a symlink (`O_NOFOLLOW`), within the limit, and its device, inode, size and SHA-256 recorded. An upload copies the file into the session's data root and checks the copy against the record, so a file edited or swapped after launch is refused (`denied`, `changed`) instead of sent. The browser only ever sees the session's copy.
- **The download folder** is opened once (`O_DIRECTORY | O_NOFOLLOW`), must belong to the user running Schlub, and is held as a descriptor. Every later write goes through it, so renaming or replacing the path afterwards cannot redirect a write (tested by moving the folder and putting a link to another folder in its place).
- **Writes are all-or-nothing.** `collect` writes into an unnamed file in the folder (`O_TMPFILE`), compares its digest with the record, then names it with `linkat`, which never replaces an existing entry. A failed check or a crash leaves nothing behind. The launch check refuses a folder whose filesystem cannot do this. A taken name becomes `name (1).ext`, `name (2).ext`, … up to 99, like the browser's own download shelf, and the result says `renamedFrom`.
- **Expiry** (`--grant-ttl`) counts from launch. After it, uploads, collection and printing are refused (`expired`), new downloads are cancelled and deleted, and a download still arriving is stopped at its next progress report.
- **Copies are bounded.** One session may write at most 128 copies and 2 GiB into the folder (`budget_exceeded` after that), so an agent cannot fill the operator's disk by collecting one download under ever new names.

*Alternatives rejected.* Granting a folder for uploads, or letting a request name a path under a granted root, would make the agent choose host files; S4c has no interactive decision to approve such a choice (that is S8). Re-opening the destination by path on each write would follow a replaced path.

### Quarantine first, then an explicit copy

Nothing a page sends reaches the operator's folder until the agent collects it, and only after Schlub checked it. Quarantine is bounded: 256 MiB in total and 32 records per session, printed PDFs included. A print reserves a record and its allowance (the per-file limit, capped by the room left) before it starts, so downloads that begin while it runs see that space as taken; one print runs at a time (`busy`), and a print that fails, misses its deadline or is cancelled removes its partial file and releases the reservation. A completed download keeps its place after it is collected, so it can be collected again; quarantine is deleted with the session. A download that grows past the per-file limit or the total is cancelled and its partial file deleted (`tooLarge`). At the record limit the browser is told to refuse further downloads, which are still counted (`refusedOverLimit`); at most eight cancel requests are in flight at once. Download names, addresses and events are marked `source: "untrusted_page"`, like other page text.

**Content and name must agree.** Schlub sniffs the first bytes of each finished file (PDF, PNG, JPEG, GIF, ZIP, gzip, programs, scripts). A name whose extension promises another kind is refused: `denied` when the page chose the name, `invalid_request` when the agent did. The fixture's Linux program called `invoice.pdf` can be kept only under an honest name such as `invoice.bin`. Names are made safe: no `/`, `\`, control characters, bidirectional or zero-width characters (so `payroll\u202Efdp.exe` cannot pose as a PDF), leading dots or trailing dots and spaces, and at most 200 bytes.

### PDFs never open in the browser's viewer

Chrome's PDF viewer is a privileged extension frame. On Chrome 159 its accessibility tree is only the toolbar, and the inner document has no page text (probe below). Opening it would add an untrusted, unreadable frame and a privileged extension to the session. The profile therefore sets `plugins.always_open_pdf_externally`, which turns a PDF navigation into a download (quarantined, or refused without a grant).

### PDF coverage

| Content | Result | Why |
| --- | --- | --- |
| HTML page printed with `printPdf` | **Supported.** Handle, bytes, SHA-256 and page count. `pages` selects a range; out of range is `invalid_request`. Bounded by `--transfer-max-bytes` while streaming. | `Page.printToPDF` with `ReturnAsStream`, read in 1 MiB chunks, hashed as it is written. |
| Page count of a printed PDF | **Supported** up to 32 MiB (larger: kept and hashed, no `pages`). | Read from the PDF's own cross-reference table and page tree by a small structural reader. Text is never searched. A compressed object table gives no count rather than a guess. |
| Downloaded PDF (link or navigation) | **Supported as a file.** Quarantined, digest-checked, collectable. Content is recognised as `pdf`. | Download path above. |
| Text of a PDF page (`readPdf`) | **Unsupported.** `unsupported` with `detail.coverage`. | The engine does not provide it: on Chrome 159 the viewer's accessibility tree is its toolbar (81 nodes), and the inner document's tree is a root and one embedded object. That held with renderer accessibility forced on, `Accessibility.enable` and a 12 s wait. Parsing PDFs inside Schlub would add a large untrusted-input parser to the controller. Neither is done. |
| Crops or images of PDF pages | **Not in S4c.** | Pixels are [S6](roadmap.md#s6b--full-visual-evidence) (bounded capture with its own limits). |
| Scanned PDFs (images only) | **Unsupported** like any page text. | No OCR in Schlub. |
| Malformed or encrypted PDFs | Kept as files when they download; `pages` absent when the structure cannot be read. | Nothing is inferred from an unreadable structure. |

Collected files can be opened by the operator or a separate, sandboxed tool. Schlub does not read them.

### Printing never exports a protected value

Views never show the value of a protected field (a password, card number, security or one-time code, by the shared rule in `src/browser/mod.rs`). A printed page would. So before printing, Schlub reads every document of the tab, the top one and each same-process and out-of-process frame, in a fresh isolated world, and refuses (`denied`, `reason: "protected_values"`, effect `none`) when any protected field holds a value. A page it cannot check completely (frames over the limit, a frame still attaching or a read that fails after a bounded wait) is refused too (`protected_unchecked`). Just after a load, an out-of-process frame may still be attaching. The check therefore waits up to 3 s for every frame to be ready and retries an incomplete check every 200 ms within that time. The second regression attempt showed why: under load, the S3 gate refused a print that was attempted while the card frame was attaching. A page that can never be checked (more than 32 out-of-process frames) is refused after that wait. Card fields usually sit in another site's frame, which is why frames are included. Shadow roots are not searched, as for views.

### The `file` tool is an opt-in MCP group

The [interface](interface.md#operation-registry) already planned a small core and opt-in file, visual and human groups. `schlub_file` appears in the MCP tool list only when the operator granted files or a folder: a host without grants does not pay for, or see, a tool that would always refuse. The JSON-RPC and CLI interfaces list every operation, and `describe` shows `file` as available with its grants.

### Tool-description budget

The 16 KiB budget ([D10](decisions/D10-contract-and-adapters.md#s4c-transfers-2026-12-23)) stays. S4b left the core list 85 bytes under it. S4c first made the list smaller without losing meaning, then added the file group:

| List | Tools | Compact bytes |
| --- | --- | --- |
| Core, end of S4b | 12 | 16,299 |
| Core after consolidation (`1673c62`) | 12 | 14,818 |
| Core, S4c final | 12 | 14,829 |
| With file grants (core + `schlub_file`) | 13 | 16,250 |

What changed, with nothing an agent needs removed:

- `batch`'s `when` refers to `wait`'s `until` instead of repeating the whole condition schema in a second place.
- Tool annotations leave out values equal to MCP's defaults (`readOnlyHint: false`, `destructiveHint: true`, `idempotentHint: false`, `openWorldHint: true`). They mean the same to every client, and a test checks the projection against the registry.
- Empty `required` lists are left out.
- `readPdf`, which always refuses, is not advertised in the tool's schema. A request that uses it is still parsed and answered with the coverage pointer.

The opt-in list is 134 bytes under the budget. The next group (S6 capture) will need either its own consolidation or a measured budget change, recorded in D10 with the host-side cost.

### An expectation on a failed download

`expect: downloadComplete` after a click that starts a download that then fails (too large, interrupted) follows the S4a rule for any unmet expectation after input: `outcome_unknown`, effect `unknown`, because the site's state after the click is not known ([D10 S4a review](decisions/D10-contract-and-adapters.md#s4a-review-delivery-and-unmet-expectations)). The detail says the condition is decided (`last: "false"`, `permanent: true`) and gives the download's failure as the reason; the message says the result will never appear rather than that it cannot be checked. A `wait` (no input) answers `transfer_failed` directly.

`downloads`, `cancel` and `collect` refuse a `tab` (`invalid_request`): transfers belong to the session, and a tab there would suggest a scope that does not exist.

## Found and fixed: sessions lost to binary request bodies

S4c's upload fixture exposed a defect present since S1. Chrome puts a request's body into `Fetch.requestPaused` as a string and escapes bytes that are not valid text as unpaired UTF-16 surrogates (`\ud800`). `serde_json` rejects those, the frame counted as malformed, and the connection closed: **any page that posted binary data (an image upload, for example) ended the session.** Frames that fail to parse are now scanned once, unpaired surrogate escapes are replaced with `\uFFFD`, and the frame is parsed again. Anything else malformed still closes the connection. Scripted-transport tests cover the repair (pairs, escaped backslashes and plain text are untouched), and the seeded upload runs post up to 200 KB of binary data through the policy layer. Larger bodies still ended the session, from a little over 2 MB, until the [large-request fix](../evidence/large-requests/README.md) stopped reading bodies at all.

## Frames (issue #10)

The S4b frame limits stay tracked in [issue #10](https://github.com/Cheeks2184/Schlub/issues/10). Where S4c touches frames:

- Uploads into a file input inside a cross-site (out-of-process) frame work through `frame: "fN"` targets and are graded by the server (seeded runs).
- A download started in a frame belongs to the frame's tab.
- Values in frames remain withheld. Large frame documents, transformed frames, late targets next to frame matches, the headed reference and the pointer barrier are unchanged by S4c.

## Tests

`tests/s4c_transfers.rs`, against the `/s4c/` fixture pages ([fixture module](../fixture/src/s4c.rs)). Grading never takes Schlub's word: the fixture server hashes every upload it receives, downloads serve bytes the test knows, the test hashes collected files itself (and once with `sha256sum`), and counts PDF pages itself and with `pdfinfo` where installed.

| Requirement | Test |
| --- | --- |
| Visible input, several files, a chooser opened by a button and a cross-site frame input; a download with an independent digest, a page-made download and a print with an independent page count. **Ten seeded runs**, even seeds on stdio (Rust client), odd on MCP | `seeded_transfers_across_adapters` |
| Duplicate names numbered, an existing file never replaced, hostile page and agent names kept inside the folder, copies bounded | `collected_names_never_replace_or_escape` |
| A replaced folder does not redirect writes | `a_replaced_folder_does_not_redirect_collection` |
| Byte overruns (declared and streamed), an interrupted download and a cancelled one leave nothing in quarantine (listed on disk) or the folder | `failed_downloads_leave_nothing` |
| Content and name must agree | `a_program_named_like_a_pdf_is_not_kept_as_one` |
| No grants: no MCP file tool, refused downloads and requests | `without_grants_transfers_are_off` |
| Expired grants and a file changed after launch (and the next upload still works) | `expired_grants_and_changed_files_are_refused` |
| Symlinks, folders, bad names, duplicates, oversize files, foreign and symlinked folders, zero TTL and one-shot runs refused at launch | `unsafe_grants_are_refused_at_launch` |
| `downloadComplete` in `wait`, PDF navigation as a download, `download` events | `download_complete_and_pdf_navigation` |
| PDF text refused honestly; `tab` refused on session kinds | `pdf_text_is_refused` |
| No print while a protected field holds a value, in the page or a cross-site frame; a page with more frames than a tab observes is refused as unchecked | `printing_refuses_protected_values` |

Unit tests cover digests, safe names, content sniffing, staging a changed file, collection that never replaces or leaves partial files (including a planted symlink and a renamed folder), base64, the PDF page count, request parsing for every kind and the surrogate repair.

## Review

An independent read-only review of `f13ee51` found no high-severity issue and fifteen others, all addressed in the next commit:

| Finding | Disposition |
| --- | --- |
| Unbounded copies into the folder | 128 copies and 2 GiB per session |
| A refused staging blocked every later upload (reused folder) | A folder per attempt, removed on failure; tested |
| `printPdf` could export protected field values | Frame-wide check before printing; tested with a cross-site card frame |
| Grants not bound to sites | Documented limit (above) |
| `cancel` reported no effect when its reply was lost | Marked dispatched before the stop is sent |
| Bidirectional and zero-width characters in names | Replaced; unit-tested |
| Quarantine message wrong; prints could overshoot the total | Message corrected; prints limited to the room left |
| Page-derived names and addresses not tagged | `source: "untrusted_page"` |
| A failed check could leave its file | Deleted |
| Folder flush result ignored | A failed flush takes the name back and fails the copy |
| Downloads continued after expiry; `describe` said downloads were on | Stopped at the next progress report; `downloads` false after expiry |
| A page could trigger unbounded cancel work | Browser refuses further downloads at the record limit; eight cancels in flight at most |
| `tab` silently ignored on session kinds | Refused |
| Chooser refusal message hid the click | Message names it; effect stays `unknown` |
| Tests did not look at quarantine on disk | The failure test lists the session's quarantine directory (MCP, private `TMPDIR`) |

### Pull-request review

Automated review of PR #11 found three issues, all fixed with regression tests:

| Finding | Disposition |
| --- | --- |
| `collect` ignored the request deadline: the copy ran to completion on a blocking thread | The copy checks a stop flag between 64 KiB chunks and immediately before the file takes a name; the flag fires at the deadline or on cancellation. The copy stays unnamed until then, so a refused request leaves nothing in the folder. `a_stopped_collect_leaves_nothing` |
| `file` requests ignored cancellation | Every kind races the request's cancellation and deadline. An upload stopped before `DOM.setFileInputFiles` sends nothing; one interrupted after it is `outcome_unknown` with effect `unknown`. Collection is told to stop and then awaited, so its answer says truthfully whether a file was written |
| A print did not reserve quarantine: downloads admitted meanwhile could pass the 256 MiB or 32-record limits | `reserve_print` holds a record and the byte allowance until the print is recorded or dropped. `a_print_in_progress_holds_its_record_slot`, `a_print_in_progress_holds_its_space_and_gives_it_back` |

## Found by the regression gates

The S3, S1 and S2 gates passed on `f13ee51`. On `f24a6a8` (review fixes and documentation) S1 passed and two tests failed under the gates' load. Both were fixed in `1c6fa25`, and both suites were then run under deliberate load ([evidence](../evidence/s4c/README.md)):

- **S3, `printing_refuses_protected_values`:** `protected_unchecked` at 0 ms, because the card frame was still attaching. The print check now waits for frames ([above](#printing-never-exports-a-protected-value)). In twenty runs, four at once beside six busy cores, all twenty passed.
- **S2, `switching_tabs_matches_the_headed_order`:** a new tab gained focus before the old tab's window blur. That is an S4b guarantee, which the user asked to preserve. A switch now takes the old tab's focus first and waits for it ([S4b transition order](s4b.md#transition-order)). The hand-over held in 200 of 200 switches under load. The cost is that the new tab now usually sees focus before `visibilitychange`.

## Remaining limits

- **No interactive decisions.** A page cannot ask for a file the operator did not grant at launch, and nothing asks a person. That is [S8](intervention.md).
- **`readPdf` and crops** are not available ([coverage](#pdf-coverage)).
- **Not covered:** directory pickers, drag-and-drop of files, the File System Access API (`showOpenFilePicker`, `showSaveFilePicker`) and downloads started by a service worker (recorded without a tab).
- **No origin binding.** A grant applies to every site the session allows. Allow only the sites the task needs; binding a grant to sites is a candidate for S8's one-use confirmations.
- **Protected values in shadow roots** are not found by the print check (nor hidden by views).
- **TTL** counts from launch, not from the first transfer.
- **Engine coverage.** Measured on Chrome 159 (local) and run in CI on 158. The PDF viewer preference and the download events are Chrome behaviour, rechecked by the compatibility suite on every channel.
