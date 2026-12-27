# Constructed near-miss calls

Output of `probes/slips.mjs`. The calls were written by the reviewer, not taken from a transcript.

| Case | Call | Result | Time | Message |
| --- | --- | --- | ---: | --- |
| open with only a url | `schlub_navigate {"url":"http://site/inlineError"}` | refused: invalid_request | 1 ms | The request is not valid JSON for this operation: missing field `kind`. |
| read with no arguments | `schlub_observe {}` | refused: invalid_request | 0 ms | `observe` needs a `view` (usually "semantic": controls, field values and status text, with refs; or "text"), a `find` text, or a `cursor` from an earlier answer. |
| click, ref given flat | `schlub_act {"kind":"click","ref":"e12"}` | refused: invalid_request | 0 ms | The request is not valid JSON for this operation: unknown field `ref`, expected one of `kind`, `target`, `text`, `expect`, `return`, `since`, `button`, `modifiers`, `checked`, `values`, `key`, `steps`, `dx`, `dy`, `to`. |
| click, target is the ref string | `schlub_act {"kind":"click","target":"e16"}` | refused: invalid_request | 0 ms | The request is not valid JSON for this operation: invalid type: string "e16", expected struct WireSelector. |
| click, target {ref} | `schlub_act {"kind":"click","target":{"ref":"e20"}}` | accepted | 147 ms |  |
| click, name in another case | `schlub_act {"kind":"click","target":{"role":"button","name":"save supplier"}}` | refused: not_found | 2019 ms | No button named "save supplier" was found on the page. The page showed no activity and had no request in flight for 2000 ms, so Schlub stopped waiting for it after 2018 ms. |
| click, part of the name | `schlub_act {"kind":"click","target":{"role":"button","name":"Save"}}` | refused: not_found | 2020 ms | No button named "Save" was found on the page. The page showed no activity and had no request in flight for 2000 ms, so Schlub stopped waiting for it after 2018 ms. |
| click, name without role | `schlub_act {"kind":"click","target":{"name":"Save supplier"}}` | refused: invalid_request | 0 ms | A target needs exactly one of `ref`, `role`, `label`, `text` or `css`. |
| fill with text | `schlub_act {"kind":"fill","target":{"ref":"e35"},"text":"123456789"}` | accepted | 10 ms |  |
| fill with value | `schlub_act {"kind":"fill","target":{"ref":"e39"},"value":"123456789"}` | refused: invalid_request | 0 ms | The request is not valid JSON for this operation: unknown field `value`, expected one of `kind`, `target`, `text`, `expect`, `return`, `since`, `button`, `modifiers`, `checked`, `values`, `key`, `steps`, `dx`, `dy`, `to`. |
| type into a field | `schlub_act {"kind":"type","target":{"ref":"e43"},"text":"123456789"}` | accepted | 12 ms |  |
| expect given as a string | `schlub_act {"kind":"click","target":{"ref":"e48"},"expect":"Saved"}` | refused: invalid_request | 0 ms | The request is not valid JSON for this operation: invalid type: string "Saved", expected struct WirePredicate. |
