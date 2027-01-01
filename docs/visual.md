# Visual workflows

**Proposed S6–S7.** [S6a](roadmap.md#s6a--basic-screenshot) delivers only a clean viewport or element image, by [D18](decisions/D18-page-interface.md). Regions, full pages, maps, targeting and incremental evidence below belong to S6b and S7. The controller supplies evidence for one requested configuration at a time. An agent should be able to ask “What changed after opening this menu?” and receive a small crop, a geometry change and a precise way to inspect the relevant control. Pixel capture, layout facts and heuristic findings are different kinds of evidence. Return them separately.

## Capture pipeline

1. Check the caller, document, frame permissions, protected state and pixel budget. A screenshot includes other origins and overlays. If release is unsafe, deny the entire affected capture. Never rely on CSS masking or post-processing alone for protected content.
2. Resolve the requested viewport, visual viewport offset, page scroll, device scale, zoom, frame transforms, writing direction, color scheme and clip. Record these along with browser build, OS/font pack, rendering backend, locale, reduced motion, timestamp and revision. Bound the output dimensions and decoded bytes before allocation.
3. Choose a readiness policy. **Live** captures the current frame promptly. **Settled** waits within a deadline for relevant fonts, images and stable layout samples. **Controlled** uses a declared fixture clock and optional animation controls on disposable tests only. Report timeout, missing fonts, pending lazy content and changed settings. Never silently freeze a live interaction.
4. Start with [Page.captureScreenshot and layout metrics](https://chromedevtools.github.io/devtools-protocol/tot/Page/). Prefer a single clipped image. Keep the compressed bytes if no transform is needed. Compare native clipping, full capture plus crop, and tile capture under identical pixel bounds. Record encode, transfer and processing costs independently.
5. Re-read geometry and document generation. Mark drift or retry once within budget. Recheck the policy epoch before publishing any artifact. Emit image dimensions, CSS rectangle, clipping and coverage, content type, scale transform, capture ID, age and stability. Keep the original clean. Return annotation overlays as a separate mapping or derived artifact.

| Mode | Behavior and edge cases |
| --- | --- |
| Viewport | Capture visible content, including fixed UI. Do not scroll. Prefer for transient state and pointer targeting. |
| Region | Accept explicit CSS rectangle and viewport or document space. Intersect with supported bounds, report clipping. Never silently stretch. |
| Element | Resolve ref, collect [content quads and box model](https://chromedevtools.github.io/devtools-protocol/tot/DOM/), include optional padding and indicate occlusion. Explicit reveal may scroll and change the page. Report before and after offsets. |
| Full page | Use bounded beyond-viewport capture if supported. Otherwise return bounded coverage with explicit gaps or refuse. Any tiled result must describe overlaps and seams. Detect fixed/sticky repetition, infinite growth, virtual lists and lazy-loading gaps. Do not claim offscreen data was rendered. Scrolling sweeps need consent because they can trigger effects. |

Proposed ceilings for calibration are 16 megapixels per image, 64 megapixels total per tiled request, 8 MiB encoded per image and a separate decoded-memory semaphore. Reject or propose smaller regions when limits are exceeded. A single full-page screenshot may be slower and less readable than a few full-resolution crops.

## Targeting and delivery

Compute an explicit mapping from screenshot pixels to top-level viewport CSS pixels using clip origin, actual output dimensions, scroll, zoom and device scale. For a simple untransformed image use `cssX = clipLeft + pixelX * clipWidth / imageWidth` then subtract the current viewport origin if the clip uses document coordinates. Use transformed quads for nested frames and rotated content. Test inverse mapping, fractional scales and out-of-bounds points. If mapping or hit target changed, reject the action and request a current capture. Never click a stitched or resized image without an unambiguous current mapping.

Return a compact map of ref, polygon, role, clipped label, hit point, overlap and hittability. Suppress decorative nodes, flag ambiguous overlaps, place labels away from text where possible and cap density. Preserve a clean image for evaluation. A canvas point has no implied semantic identity.

Default to text geometry when it answers the question. Then offer a small preview, changed crops, a region at native scale and finally the full image. Keep PNG for small text and comparison baselines. Defer additional codecs until a photographic-preview workload justifies them. Never use a lossy preview as the definitive pixel diff. Count actual host image preprocessing and model charges. Encoded file size measures transport cost. Tokenization depends on the receiving model.

## Incremental evidence

- Keep a bounded, session-local base keyed by capture ID, document, policy epoch, viewport, scale and capture settings. Normalize color and alpha consistently. Compute lossless tile hashes, compare candidate pixels, coalesce adjacent rectangles and add context padding. A small configured changed-area threshold can select crops versus a fresh frame. Benchmark the crossover.
- For identical geometry return changed rectangles, total changed area, max channel difference, affected refs, and crops. A missed or expired base returns `stale_view`. A different viewport or document needs a fresh base. A caller can place independent captures side by side with their settings declared.
- DOM changes can prioritize inspection. They cannot prove pixel equality for video, canvas or animations. A tile diff after full capture saves delivery bytes but may add capture latency. Measure both. Distinguish scroll, reflow and insertion. Never hide changes behind automatic masks. Record explicit exclusions and masked area.
- Pin browser, fonts, GPU/software path, locales, timezone, theme and fixture data for goldens. Keep a separate live-fidelity lane with ordinary rendering. [Playwright's comparison guidance](https://playwright.dev/docs/test-snapshots) describes environmental variation. Require review for updated baselines.

## Responsive and interaction testing

Schlub applies one explicit viewport, DPR, orientation, touch and media configuration at a time where supported. Return the actual settings and invalidate earlier point mappings. A live resize may trigger page behavior. Record prior settings and report restoration failures. A harness can request 360×800, 768×1024 and 1440×900 plus breakpoint neighbors on independent seeded pages. Never clone live accounts or repeat effects for comparison. Emulation cannot establish real-device behavior.

Pair a before and after capture with a monotonic time, action receipt and event positions. Disclose drift and gaps. The pair cannot establish what happened between frames. Continuous recording, video encoding and timeline playback are deferred. A future extension would have to justify the cost against paired evidence, bound time, frames, bytes and queue growth, account for dropped frames and stop before any protected interaction.

## Layout and accessibility evidence

Fetch only requested properties and a bounded ancestor chain. Include units, source ref, viewport, coverage and optional crop. Keep diagnostics to aggregate status and error classes. Never return raw logs, headers, bodies or stack traces. Use known fixtures to test each measurement independently.

| Question | Return | Limit |
| --- | --- | --- |
| Does this fit? | Scroll and client sizes, box edges, ancestor clips, text bounds and transforms | Intentional ellipsis and horizontal carousels also clip |
| Can it be reached? | Visible quads, sampled hit tests, covering refs and observed focus | One blocked point cannot prove total obstruction. No automatic activation |
| Why did it move? | Gaps, alignment, computed font family, size, weight, line height and spacing | Separate specified from actual rendered font. Report uncertainty |
| Can the label be read? | Accessible name, role, state and computed colors | Unknown compositing, gradients or imagery preclude a simple contrast conclusion |

Leave judgment, matrix scheduling and reports to callers. For formal audits use separately reviewed tools such as [axe-core](https://github.com/dequelabs/axe-core) on controlled pages and follow [W3C evaluation guidance](https://www.w3.org/WAI/test-evaluate/tools/selecting/). No script injection tool or compliance score. If rule-based findings are proposed later, retain the original minimum of ten positive and ten negative fixtures per rule, published precision and recall of at least 90% each on that set and human review.
