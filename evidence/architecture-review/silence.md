# An error the page shows and Candidate A denies

Output of `probes/silence.mjs`.

````text
### Open the form
> schlub_navigate {"kind":"go","url":"http://site/inlineError"}
{"v":1,"id":"mcp-1","ok":true,"session":"s1","tab":"t1","seq":1,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":552,"data":{"document":"d1","source":"untrusted_page","title":"New supplier","until":"DOMContentLoaded","url":"http://site/inlineError","view":{"document":"d1","nodes":[{"level":1,"name":"New supplier","ref":"e1","role":"heading"},{"name":"Name","ref":"e2","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e3","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e4","role":"button"}],"omitted":0,"revision":"r1","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}},"timings":{"launchMs":331,"stepsMs":220,"closeMs":0}}

### Save, expecting any change
> schlub_act {"kind":"click","target":{"role":"button","name":"Save supplier"},"expect":{"kind":"changedSince","revision":"r1"}}
{"v":1,"id":"mcp-2","ok":false,"session":"s1","tab":"t1","seq":2,"effect":"unknown","elapsedMs":2309,"error":{"code":"outcome_unknown","phase":"verify","retryable":false,"next":"inspect_receipt","message":"The input reached its target, but the expected result did not appear, and the page showed no activity and had no request in flight for 2000 ms, so Schlub stopped waiting after 2276 ms. Do not repeat the action: the site may already have acted on it. The page showed no message or visible change after the input (detail.changes has no items). Many sites act without showing anything, so this is not a sign that the action failed: do not repeat it. If the observe in detail.check does not show the result either, report the action as sent but unconfirmed, not as failed.","detail":{"changes":{"items":[],"requests":0,"source":"untrusted_page"},"check":{"since":"r1","view":"delta"},"condition":"changedSince","delivered":true,"last":"false","observed":[{"changedAfterInput":false,"condition":"changedSince","revision":"r1"}],"quiet":{"quietMs":2000},"target":{"name":"Save supplier","ref":"e4","role":"button","source":"untrusted_page"},"waitedMs":2276}}}

### What the page shows
> schlub_observe {"view":"text"}
{"v":1,"id":"mcp-3","ok":true,"session":"s1","tab":"t1","seq":3,"effect":"none","elapsedMs":1,"data":{"document":"d1","source":"untrusted_page","text":"New supplier\nName Tax code \n\nTax code must have nine digits. Nothing was saved.\n\nSave supplier","truncated":false,"url":"http://site/inlineError","view":"text"}}
````
