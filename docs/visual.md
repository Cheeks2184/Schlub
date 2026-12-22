# Visual workflows

An agent should be able to ask “What changed after opening this menu?” and receive a small crop, a geometry change and a precise way to inspect the relevant control. Pixel capture, layout facts and heuristic findings are different kinds of evidence. Return them separately.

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
| Full page | Use bounded beyond-viewport capture if supported. Otherwise return ordered overlapping tiles with coverage and seams. Detect fixed/sticky repetition, infinite growth, virtual lists and lazy-loading gaps. Do not claim offscreen data was rendered. Scrolling sweeps need consent because they can trigger effects. |

Proposed ceilings for calibration are 16 megapixels per image, 64 megapixels total per tiled request, 8 MiB encoded per image and a separate decoded-memory semaphore. Reject or propose smaller regions when limits are exceeded. A single full-page screenshot may be slower and less readable than a few full-resolution crops.

## Targeting and delivery

Compute an explicit mapping from screenshot pixels to top-level viewport CSS pixels using clip origin, actual output dimensions, scroll, zoom and device scale. For a simple untransformed image use `cssX = clipLeft + pixelX * clipWidth / imageWidth` then subtract the current viewport origin if the clip uses document coordinates. Use transformed quads for nested frames and rotated content. Test inverse mapping, fractional scales and out-of-bounds points. If mapping or hit target changed, reject the action and request a current capture. Never click a stitched or resized image without an unambiguous current mapping.

Return a compact map of ref, polygon, role, clipped label, hit point, overlap and hittability. Suppress decorative nodes, flag ambiguous overlaps, place labels away from text where possible and cap density. Preserve a clean image for evaluation. A canvas point has no implied semantic identity.

Default to text geometry when it answers the question. Then offer a small preview, changed crops, a region at native scale and finally the full image. Keep PNG for small text and comparison baselines. Evaluate JPEG or WebP for photographic previews when the client accepts them. Never use a lossy preview as the definitive pixel diff. Count actual host image preprocessing and model charges. Encoded file size measures transport cost. Tokenization depends on the receiving model.

## Incremental evidence

- Keep a bounded, tenant-local base keyed by capture ID, document, policy epoch, viewport, scale and capture settings. Normalize color and alpha consistently. Compute lossless tile hashes, compare candidate pixels, coalesce adjacent rectangles and add context padding. A small configured changed-area threshold can select crops versus a fresh frame. Benchmark the crossover.
- For identical geometry return changed rectangles, total changed area, max channel difference, affected refs, optional heatmap and crops. A missed or expired base returns `stale_view`. A different viewport or document needs a fresh base. Allow an explicit side-by-side comparison across configurations with the differences declared.
- DOM changes can prioritize inspection. They cannot prove pixel equality for video, canvas or animations. A tile diff after full capture saves delivery bytes but may add capture latency. Measure both. Distinguish scroll, reflow and insertion. Never hide changes behind automatic masks. Record explicit exclusions and masked area.
- Pin browser, fonts, GPU/software path, locales, timezone, theme and fixture data for goldens. Keep a separate live-fidelity lane with ordinary rendering. [Playwright's comparison guidance](https://playwright.dev/docs/test-snapshots) describes environmental variation. Require review for updated baselines.

## Responsive and interaction testing

Run a declared matrix of CSS width and height, DPR, touch, orientation, media preferences and optional user-agent overrides. Begin with 360×800, 768×1024 and 1440×900 plus breakpoint neighbors. These examples cover common layout sizes. Compare responsive emulation with selected real devices before making device-specific claims.

Use independent disposable pages and identical seeded fixture state. Run serial first, then bounded parallel variants under CPU and memory limits. Never clone live accounts or repeat purchases to create a matrix. Live resize is explicit, records prior settings and attempts restoration. Preserve per-variant failures and compare serial versus parallel outcomes.

Record browser frames with monotonic timestamps and sanitized input markers using a capability-tested [screencast](https://chromedevtools.github.io/devtools-protocol/tot/Page/) or bounded sampled captures. Acknowledge frames promptly, use a bounded queue, count drops and stop on expiry, policy change, handoff or resource pressure. Proposed default 10 fps for 10 seconds, no audio or raw keystrokes. Provide a contact sheet and seekable frame index first. Export video optionally. A sampled recording cannot establish frame-perfect timing. For animation diagnosis report actual intervals, event-to-frame gaps and long stalls.

## Layout and accessibility findings

Fetch only requested computed properties and a bounded ancestor chain. Include box edges, scroll and client sizes, gaps, alignment, stacking, clipping, transforms, computed font family, size, weight, line height, letter spacing, text and background colors. Distinguish specified family from actual rendered font where available. Include source, ref, viewport, measured values, severity, confidence, crop and explanation for each finding.

| Check | Evidence | Avoid false certainty |
| --- | --- | --- |
| Overflow or clipping | Compare scroll/client geometry, ancestor clips and rendered text bounds at each width | Horizontal carousels, intentional ellipsis and hidden panels need context |
| Obstruction or poor reachability | Visible quads, sampled hit tests, sticky regions, focus order and keyboard traversal | A single center point cannot establish full obstruction. Do not activate destructive controls during a scan |
| Typography and color | Computed values and composited contrast where foreground and backdrop are known | Report unknown for gradients, imagery and uncertain compositing |
| Accessibility | Names, roles, labels, focus visibility, target size, keyboard reachability, reflow and contrast | Cite applicable [WCAG 2.2](https://www.w3.org/TR/WCAG22/) criteria and exceptions. A finding needs review. Silence cannot certify compliance |

Evaluate optional [axe-core](https://github.com/dequelabs/axe-core) in controlled developer sessions with license and script-isolation review. Do not inject third-party scripts into privileged pages. Use labeled positive and negative fixtures, measure precision and recall by finding type, and preserve a human review lane per [W3C guidance](https://www.w3.org/WAI/test-evaluate/tools/selecting/).
