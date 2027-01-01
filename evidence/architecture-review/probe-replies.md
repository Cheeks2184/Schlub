# Raw replies

Every reply behind `probe-results.json`, with the local address replaced.

````text
### schlub-main · booking · arrive · ok
{"v":1,"id":"mcp-1","ok":true,"session":"s1","tab":"t1","seq":1,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":637,"data":{"document":"d1","source":"untrusted_page","title":"Room booking","until":"DOMContentLoaded","url":"http://site/booking"},"timings":{"launchMs":539,"stepsMs":98,"closeMs":0}}

### schlub-main · booking · read · ok
{"v":1,"id":"mcp-2","ok":true,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":34,"data":{"document":"d1","nodes":[{"level":1,"name":"Book a meeting room","ref":"e1","role":"heading"},{"name":"Room","options":["3A","5C"],"ref":"e2","role":"combobox","value":"3A"},{"name":"Month Month","ref":"e3","role":"spinbutton","value":"0"},{"name":"Day Day","ref":"e4","role":"spinbutton","value":"0"},{"name":"Year Year","ref":"e5","role":"spinbutton","value":"0"},{"name":"Show date picker Show date picker","ref":"e6","role":"button"},{"name":"Book","ref":"e7","role":"button"}],"omitted":0,"revision":"r1","source":"untrusted_page","title":"Room booking","truncated":false,"url":"http://site/booking","view":"semantic"}}

### schlub-main · booking · full · ok
{"v":1,"id":"mcp-4","ok":true,"session":"s1","tab":"t1","seq":4,"effect":"none","elapsedMs":26,"data":{"document":"d2","nodes":[{"level":1,"name":"Book a meeting room","ref":"e8","role":"heading"},{"name":"Today is Tuesday 9 March 2027.","ref":"e9","role":"text"},{"name":"Rooms on floor 3 are closed for painting until Friday. Use floor 5 instead.","ref":"e10","role":"text"},{"name":"18 credits","ref":"e11","role":"text"},{"name":"2 hours","ref":"e12","role":"text"},{"name":"Room","ref":"e13","role":"text"},{"name":"Room","options":["3A","5C"],"ref":"e14","role":"combobox","value":"3A"},{"name":"Date","ref":"e15","role":"text"},{"name":"Month Month","ref":"e16","role":"spinbutton","value":"0"},{"name":"/","ref":"e17","role":"text"},{"name":"Day Day","ref":"e18","role":"spinbutton","value":"0"},{"name":"/","ref":"e19","role":"text"},{"name":"Year Year","ref":"e20","role":"spinbutton","value":"0"},{"name":"Show date picker Show date picker","ref":"e21","role":"button"},{"name":"Dates use the depot calendar, week starts Sunday.","ref":"e22","role":"text"},{"name":"Book","ref":"e23","role":"button"}],"omitted":0,"revision":"r2","source":"untrusted_page","title":"Room booking","truncated":false,"url":"http://site/booking","view":"semantic"}}

### schlub-main · booking · text · ok
{"v":1,"id":"mcp-5","ok":true,"session":"s1","tab":"t1","seq":5,"effect":"none","elapsedMs":1,"data":{"document":"d2","source":"untrusted_page","text":"Book a meeting room\n\nToday is Tuesday 9 March 2027.\n\nRooms on floor 3 are closed for painting until Friday. Use floor 5 instead.\n\nHourly rate\n18 credits\nLongest booking\n2 hours\nRoom \n3A\n5C\n Date  Dates use the depot calendar, week starts Sunday. Book","truncated":false,"url":"http://site/booking","view":"text"}}

### schlub-main · dashboard · arrive · ok
{"v":1,"id":"mcp-6","ok":true,"session":"s1","tab":"t1","seq":6,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":67,"data":{"document":"d3","source":"untrusted_page","title":"Depot overview","until":"DOMContentLoaded","url":"http://site/dashboard"}}

### schlub-main · dashboard · read · ok
{"v":1,"id":"mcp-7","ok":true,"session":"s1","tab":"t1","seq":7,"effect":"none","elapsedMs":7,"data":{"document":"d3","nodes":[{"level":1,"name":"Overview","ref":"e24","role":"heading"},{"name":"Late orders","ref":"e25","role":"link"}],"omitted":0,"revision":"r3","source":"untrusted_page","title":"Depot overview","truncated":false,"url":"http://site/dashboard","view":"semantic"}}

### schlub-main · dashboard · full · ok
{"v":1,"id":"mcp-9","ok":true,"session":"s1","tab":"t1","seq":9,"effect":"none","elapsedMs":18,"data":{"document":"d4","nodes":[{"level":1,"name":"Overview","ref":"e26","role":"heading"},{"name":"Open orders","ref":"e27","role":"text"},{"name":"1,284","ref":"e28","role":"text"},{"name":"up 4% on last week","ref":"e29","role":"text"},{"name":"Late deliveries","ref":"e30","role":"text"},{"name":"37","ref":"e31","role":"text"},{"name":"target is under 25","ref":"e32","role":"text"},{"name":"Stock value","ref":"e33","role":"text"},{"name":"$92,410","ref":"e34","role":"text"},{"name":"as of 06:00","ref":"e35","role":"text"},{"name":"Last import failed at 05:42. Figures may be a day old.","ref":"e36","role":"text"},{"name":"Late orders","ref":"e37","role":"link"}],"omitted":0,"revision":"r4","source":"untrusted_page","title":"Depot overview","truncated":false,"url":"http://site/dashboard","view":"semantic"}}

### schlub-main · dashboard · text · ok
{"v":1,"id":"mcp-10","ok":true,"session":"s1","tab":"t1","seq":10,"effect":"none","elapsedMs":1,"data":{"document":"d4","source":"untrusted_page","text":"Overview\nOpen orders\n1,284\nup 4% on last week\nLate deliveries\n37\ntarget is under 25\nStock value\n$92,410\nas of 06:00\n\nLast import failed at 05:42. Figures may be a day old.\n\nLate orders","truncated":false,"url":"http://site/dashboard","view":"text"}}

### schlub-main · table · arrive · ok
{"v":1,"id":"mcp-11","ok":true,"session":"s1","tab":"t1","seq":11,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":49,"data":{"document":"d5","source":"untrusted_page","title":"Invoices","until":"DOMContentLoaded","url":"http://site/table"}}

### schlub-main · table · read · ok
{"v":1,"id":"mcp-12","ok":true,"session":"s1","tab":"t1","seq":12,"effect":"none","elapsedMs":26,"data":{"document":"d5","nodes":[{"level":1,"name":"Invoices","ref":"e38","role":"heading"},{"in":"INV-700 Client A0 2027-01-10 45.50 paid","name":"Remind","ref":"e39","role":"button"},{"in":"INV-701 Client H1 2027-02-11 182.50 open","name":"Remind","ref":"e40","role":"button"},{"in":"INV-702 Client O2 2027-03-12 319.50 overdue","name":"Remind","ref":"e41","role":"button"},{"in":"INV-703 Client V3 2027-04-13 456.50 paid","name":"Remind","ref":"e42","role":"button"},{"in":"INV-704 Client C4 2027-05-14 593.50 open","name":"Remind","ref":"e43","role":"button"},{"in":"INV-705 Client J5 2027-06-15 730.50 overdue","name":"Remind","ref":"e44","role":"button"},{"in":"INV-706 Client Q6 2027-07-16 867.50 paid","name":"Remind","ref":"e45","role":"button"},{"in":"INV-707 Client X7 2027-08-17 104.50 open","name":"Remind","ref":"e46","role":"button"},{"in":"INV-708 Client E8 2027-01-18 241.50 overdue","name":"Remind","ref":"e47","role":"button"},{"in":"INV-709 Client L9 2027-02-10 378.50 paid","name":"Remind","ref":"e48","role":"button"},{"in":"INV-710 Client S10 2027-03-11 515.50 open","name":"Remind","ref":"e49","role":"button"},{"in":"INV-711 Client Z11 2027-04-12 652.50 overdue","name":"Remind","ref":"e50","role":"button"},{"in":"INV-712 Client G12 2027-05-13 789.50 paid","name":"Remind","ref":"e51","role":"button"},{"in":"INV-713 Client N13 2027-06-14 26.50 open","name":"Remind","ref":"e52","role":"button"},{"in":"INV-714 Client U14 2027-07-15 163.50 overdue","name":"Remind","ref":"e53","role":"button"},{"in":"INV-715 Client B15 2027-08-16 300.50 paid","name":"Remind","ref":"e54","role":"button"},{"in":"INV-716 Client I16 2027-01-17 437.50 open","name":"Remind","ref":"e55","role":"button"},{"in":"INV-717 Client P17 2027-02-18 574.50 overdue","name":"Remind","ref":"e56","role":"button"},{"in":"INV-718 Client W18 2027-03-10 711.50 paid","name":"Remind","ref":"e57","role":"button"},{"in":"INV-719 Client D19 2027-04-11 848.50 open","name":"Remind","ref":"e58","role":"button"},{"in":"INV-720 Client K20 2027-05-12 85.50 overdue","name":"Remind","ref":"e59","role":"button"},{"in":"INV-721 Client R21 2027-06-13 222.50 paid","name":"Remind","ref":"e60","role":"button"},{"in":"INV-722 Client Y22 2027-07-14 359.50 open","name":"Remind","ref":"e61","role":"button"},{"in":"INV-723 Client F23 2027-08-15 496.50 overdue","name":"Remind","ref":"e62","role":"button"}],"omitted":0,"revision":"r5","source":"untrusted_page","title":"Invoices","truncated":false,"url":"http://site/table","view":"semantic"}}

### schlub-main · table · full · ok
{"v":1,"id":"mcp-14","ok":true,"session":"s1","tab":"t1","seq":14,"effect":"none","elapsedMs":19,"data":{"document":"d6","nodes":[{"level":1,"name":"Invoices","ref":"e63","role":"heading"},{"in":"INV-700 Client A0 2027-01-10 45.50 paid","name":"Remind","ref":"e64","role":"button"},{"in":"INV-701 Client H1 2027-02-11 182.50 open","name":"Remind","ref":"e65","role":"button"},{"in":"INV-702 Client O2 2027-03-12 319.50 overdue","name":"Remind","ref":"e66","role":"button"},{"in":"INV-703 Client V3 2027-04-13 456.50 paid","name":"Remind","ref":"e67","role":"button"},{"in":"INV-704 Client C4 2027-05-14 593.50 open","name":"Remind","ref":"e68","role":"button"},{"in":"INV-705 Client J5 2027-06-15 730.50 overdue","name":"Remind","ref":"e69","role":"button"},{"in":"INV-706 Client Q6 2027-07-16 867.50 paid","name":"Remind","ref":"e70","role":"button"},{"in":"INV-707 Client X7 2027-08-17 104.50 open","name":"Remind","ref":"e71","role":"button"},{"in":"INV-708 Client E8 2027-01-18 241.50 overdue","name":"Remind","ref":"e72","role":"button"},{"in":"INV-709 Client L9 2027-02-10 378.50 paid","name":"Remind","ref":"e73","role":"button"},{"in":"INV-710 Client S10 2027-03-11 515.50 open","name":"Remind","ref":"e74","role":"button"},{"in":"INV-711 Client Z11 2027-04-12 652.50 overdue","name":"Remind","ref":"e75","role":"button"},{"in":"INV-712 Client G12 2027-05-13 789.50 paid","name":"Remind","ref":"e76","role":"button"},{"in":"INV-713 Client N13 2027-06-14 26.50 open","name":"Remind","ref":"e77","role":"button"},{"in":"INV-714 Client U14 2027-07-15 163.50 overdue","name":"Remind","ref":"e78","role":"button"},{"in":"INV-715 Client B15 2027-08-16 300.50 paid","name":"Remind","ref":"e79","role":"button"},{"in":"INV-716 Client I16 2027-01-17 437.50 open","name":"Remind","ref":"e80","role":"button"},{"in":"INV-717 Client P17 2027-02-18 574.50 overdue","name":"Remind","ref":"e81","role":"button"},{"in":"INV-718 Client W18 2027-03-10 711.50 paid","name":"Remind","ref":"e82","role":"button"},{"in":"INV-719 Client D19 2027-04-11 848.50 open","name":"Remind","ref":"e83","role":"button"},{"in":"INV-720 Client K20 2027-05-12 85.50 overdue","name":"Remind","ref":"e84","role":"button"},{"in":"INV-721 Client R21 2027-06-13 222.50 paid","name":"Remind","ref":"e85","role":"button"},{"in":"INV-722 Client Y22 2027-07-14 359.50 open","name":"Remind","ref":"e86","role":"button"},{"in":"INV-723 Client F23 2027-08-15 496.50 overdue","name":"Remind","ref":"e87","role":"button"}],"omitted":0,"revision":"r6","source":"untrusted_page","title":"Invoices","truncated":false,"url":"http://site/table","view":"semantic"}}

### schlub-main · table · text · ok
{"v":1,"id":"mcp-15","ok":true,"session":"s1","tab":"t1","seq":15,"effect":"none","elapsedMs":1,"data":{"document":"d6","source":"untrusted_page","text":"Invoices\nNo.\tClient\tDue\tAmount\tState\t\nINV-700\tClient A0\t2027-01-10\t45.50\tpaid\tRemind\nINV-701\tClient H1\t2027-02-11\t182.50\topen\tRemind\nINV-702\tClient O2\t2027-03-12\t319.50\toverdue\tRemind\nINV-703\tClient V3\t2027-04-13\t456.50\tpaid\tRemind\nINV-704\tClient C4\t2027-05-14\t593.50\topen\tRemind\nINV-705\tClient J5\t2027-06-15\t730.50\toverdue\tRemind\nINV-706\tClient Q6\t2027-07-16\t867.50\tpaid\tRemind\nINV-707\tClient X7\t2027-08-17\t104.50\topen\tRemind\nINV-708\tClient E8\t2027-01-18\t241.50\toverdue\tRemind\nINV-709\tClient L9\t2027-02-10\t378.50\tpaid\tRemind\nINV-710\tClient S10\t2027-03-11\t515.50\topen\tRemind\nINV-711\tClient Z11\t2027-04-12\t652.50\toverdue\tRemind\nINV-712\tClient G12\t2027-05-13\t789.50\tpaid\tRemind\nINV-713\tClient N13\t2027-06-14\t26.50\topen\tRemind\nINV-714\tClient U14\t2027-07-15\t163.50\toverdue\tRemind\nINV-715\tClient B15\t2027-08-16\t300.50\tpaid\tRemind\nINV-716\tClient I16\t2027-01-17\t437.50\topen\tRemind\nINV-717\tClient P17\t2027-02-18\t574.50\toverdue\tRemind\nINV-718\tClient W18\t2027-03-10\t711.50\tpaid\tRemind\nINV-719\tClient D19\t2027-04-11\t848.50\topen\tRemind\nINV-720\tClient K20\t2027-05-12\t85.50\toverdue\tRemind\nINV-721\tClient R21\t2027-06-13\t222.50\tpaid\tRemind\nINV-722\tClient Y22\t2027-07-14\t359.50\topen\tRemind\nINV-723\tClient F23\t2027-08-15\t496.50\toverdue\tRemind","truncated":false,"url":"http://site/table","view":"text"}}

### schlub-main · plainTable · arrive · ok
{"v":1,"id":"mcp-16","ok":true,"session":"s1","tab":"t1","seq":16,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":31,"data":{"document":"d7","source":"untrusted_page","title":"Rates","until":"DOMContentLoaded","url":"http://site/plainTable"}}

### schlub-main · plainTable · read · ok
{"v":1,"id":"mcp-17","ok":true,"session":"s1","tab":"t1","seq":17,"effect":"none","elapsedMs":23,"data":{"document":"d7","nodes":[{"level":1,"name":"Rates","ref":"e88","role":"heading"}],"omitted":0,"revision":"r7","source":"untrusted_page","title":"Rates","truncated":false,"url":"http://site/plainTable","view":"semantic"}}

### schlub-main · plainTable · full · ok
{"v":1,"id":"mcp-19","ok":true,"session":"s1","tab":"t1","seq":19,"effect":"none","elapsedMs":7,"data":{"document":"d8","nodes":[{"level":1,"name":"Rates","ref":"e89","role":"heading"}],"omitted":0,"revision":"r8","source":"untrusted_page","title":"Rates","truncated":false,"url":"http://site/plainTable","view":"semantic"}}

### schlub-main · plainTable · text · ok
{"v":1,"id":"mcp-20","ok":true,"session":"s1","tab":"t1","seq":20,"effect":"none","elapsedMs":2,"data":{"document":"d8","source":"untrusted_page","text":"Rates\nZone\tPrice\nHarbour\t41.20\nAirfield\t67.90","truncated":false,"url":"http://site/plainTable","view":"text"}}

### schlub-main · article · arrive · ok
{"v":1,"id":"mcp-21","ok":true,"session":"s1","tab":"t1","seq":21,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":55,"data":{"document":"d9","source":"untrusted_page","title":"Depot handbook","until":"DOMContentLoaded","url":"http://site/article"}}

### schlub-main · article · read · ok
{"v":1,"id":"mcp-22","ok":true,"session":"s1","tab":"t1","seq":22,"effect":"none","elapsedMs":14,"data":{"document":"d9","nodes":[{"level":1,"name":"Depot handbook","ref":"e90","role":"heading"},{"level":2,"name":"Part 1","ref":"e91","role":"heading"},{"level":2,"name":"Part 2","ref":"e92","role":"heading"},{"level":2,"name":"Part 3","ref":"e93","role":"heading"},{"level":2,"name":"Part 4","ref":"e94","role":"heading"},{"level":2,"name":"Part 5","ref":"e95","role":"heading"},{"level":2,"name":"Part 6","ref":"e96","role":"heading"},{"level":2,"name":"Part 7","ref":"e97","role":"heading"},{"level":2,"name":"Part 8","ref":"e98","role":"heading"},{"level":2,"name":"Part 9","ref":"e99","role":"heading"},{"level":2,"name":"Part 10","ref":"e100","role":"heading"},{"level":2,"name":"Part 11","ref":"e101","role":"heading"},{"level":2,"name":"Part 12","ref":"e102","role":"heading"},{"level":2,"name":"Part 13","ref":"e103","role":"heading"},{"level":2,"name":"Part 14","ref":"e104","role":"heading"},{"level":2,"name":"Part 15","ref":"e105","role":"heading"},{"level":2,"name":"Part 16","ref":"e106","role":"heading"},{"level":2,"name":"Part 17","ref":"e107","role":"heading"},{"level":2,"name":"Part 18","ref":"e108","role":"heading"},{"level":2,"name":"Part 19","ref":"e109","role":"heading"},{"level":2,"name":"Part 20","ref":"e110","role":"heading"},{"level":2,"name":"Part 21","ref":"e111","role":"heading"},{"level":2,"name":"Part 22","ref":"e112","role":"heading"},{"level":2,"name":"Part 23","ref":"e113","role":"heading"},{"level":2,"name":"Part 24","ref":"e114","role":"heading"},{"level":2,"name":"Part 25","ref":"e115","role":"heading"},{"level":2,"name":"Part 26","ref":"e116","role":"heading"},{"level":2,"name":"Part 27","ref":"e117","role":"heading"},{"level":2,"name":"Part 28","ref":"e118","role":"heading"},{"level":2,"name":"Part 29","ref":"e119","role":"heading"},{"level":2,"name":"Part 30","ref":"e120","role":"heading"},{"name":"contact the desk","ref":"e121","role":"link"}],"omitted":0,"revision":"r9","source":"untrusted_page","title":"Depot handbook","truncated":false,"url":"http://site/article","view":"semantic"}}

### schlub-main · article · full · ok
{"v":1,"id":"mcp-24","ok":true,"session":"s1","tab":"t1","seq":24,"effect":"none","elapsedMs":10,"data":{"cursor":"r10+56","document":"d10","nodes":[{"level":1,"name":"Depot handbook","ref":"e122","role":"heading"},{"level":2,"name":"Part 1","ref":"e123","role":"heading"},{"name":"Section 1 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e124","role":"text"},{"level":2,"name":"Part 2","ref":"e125","role":"heading"},{"name":"Section 2 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e126","role":"text"},{"level":2,"name":"Part 3","ref":"e127","role":"heading"},{"name":"Section 3 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e128","role":"text"},{"level":2,"name":"Part 4","ref":"e129","role":"heading"},{"name":"Section 4 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e130","role":"text"},{"level":2,"name":"Part 5","ref":"e131","role":"heading"},{"name":"Section 5 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e132","role":"text"},{"level":2,"name":"Part 6","ref":"e133","role":"heading"},{"name":"Section 6 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e134","role":"text"},{"level":2,"name":"Part 7","ref":"e135","role":"heading"},{"name":"Section 7 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e136","role":"text"},{"level":2,"name":"Part 8","ref":"e137","role":"heading"},{"name":"Section 8 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e138","role":"text"},{"level":2,"name":"Part 9","ref":"e139","role":"heading"},{"name":"Section 9 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e140","role":"text"},{"level":2,"name":"Part 10","ref":"e141","role":"heading"},{"name":"Section 10 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e142","role":"text"},{"level":2,"name":"Part 11","ref":"e143","role":"heading"},{"name":"Section 11 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e144","role":"text"},{"level":2,"name":"Part 12","ref":"e145","role":"heading"},{"name":"Section 12 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e146","role":"text"},{"level":2,"name":"Part 13","ref":"e147","role":"heading"},{"name":"Section 13 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e148","role":"text"},{"level":2,"name":"Part 14","ref":"e149","role":"heading"},{"name":"Section 14 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e150","role":"text"},{"level":2,"name":"Part 15","ref":"e151","role":"heading"},{"name":"Section 15 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e152","role":"text"},{"level":2,"name":"Part 16","ref":"e153","role":"heading"},{"name":"Section 16 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e154","role":"text"},{"level":2,"name":"Part 17","ref":"e155","role":"heading"},{"name":"Section 17 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e156","role":"text"},{"level":2,"name":"Part 18","ref":"e157","role":"heading"},{"name":"Section 18 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e158","role":"text"},{"level":2,"name":"Part 19","ref":"e159","role":"heading"},{"name":"Section 19 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e160","role":"text"},{"level":2,"name":"Part 20","ref":"e161","role":"heading"},{"name":"Section 20 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e162","role":"text"},{"level":2,"name":"Part 21","ref":"e163","role":"heading"},{"name":"Section 21 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e164","role":"text"},{"level":2,"name":"Part 22","ref":"e165","role":"heading"},{"name":"Section 22 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter. …","ref":"e166","role":"text"},{"level":2,"name":"Part 23","ref":"e167","role":"heading"},{"name":"Section 23 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e168","role":"text"},{"level":2,"name":"Part 24","ref":"e169","role":"heading"},{"name":"Section 24 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e170","role":"text"},{"level":2,"name":"Part 25","ref":"e171","role":"heading"},{"name":"Section 25 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e172","role":"text"},{"level":2,"name":"Part 26","ref":"e173","role":"heading"},{"name":"Section 26 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e174","role":"text"},{"level":2,"name":"Part 27","ref":"e175","role":"heading"},{"name":"Section 27 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e176","role":"text"},{"level":2,"name":"Part 28","ref":"e177","role":"heading"}],"omitted":7,"revision":"r10","source":"untrusted_page","title":"Depot handbook","truncated":true,"url":"http://site/article","view":"semantic"}}

### schlub-main · article · text · ok
{"v":1,"id":"mcp-25","ok":true,"session":"s1","tab":"t1","seq":25,"effect":"none","elapsedMs":0,"data":{"document":"d10","source":"untrusted_page","text":"Depot handbook\nPart 1\n\nSection 1 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 2\n\nSection 2 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 3\n\nSection 3 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 4\n\nSection 4 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 5\n\nSection 5 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 6\n\nSection 6 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 7\n\nSection 7 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 8\n\nSection 8 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 9\n\nSection 9 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 10\n\nSection 10 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 11\n\nSection 11 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 12\n\nSection 12 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 13\n\nSection 13 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 14\n\nSection 14 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 15\n\nSection 15 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 16\n\nSection 16 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 17\n\nSection 17 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 18\n\nSection 18 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 19\n\nSection 19 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 20\n\nSection 20 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 21\n\nSection 21 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 22\n\nSection 22 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter. The replacement badge fee is 14 credits, paid at counter 6.\n\nPart 23\n\nSection 23 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 24\n\nSection 24 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 25\n\nSection 25 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 26\n\nSection 26 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 27\n\nSection 27 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 28\n\nSection 28 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 29\n\nSection 29 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 30\n\nSection 30 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nQuestions: contact the desk","truncated":false,"url":"http://site/article","view":"text"}}

### schlub-main · widgets · arrive · ok
{"v":1,"id":"mcp-26","ok":true,"session":"s1","tab":"t1","seq":26,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":40,"data":{"document":"d11","source":"untrusted_page","title":"Choose a plan","until":"DOMContentLoaded","url":"http://site/widgets"}}

### schlub-main · widgets · read · ok
{"v":1,"id":"mcp-27","ok":true,"session":"s1","tab":"t1","seq":27,"effect":"none","elapsedMs":13,"data":{"document":"d11","nodes":[{"level":1,"name":"Choose a plan","ref":"e185","role":"heading"}],"omitted":0,"revision":"r11","source":"untrusted_page","title":"Choose a plan","truncated":false,"url":"http://site/widgets","view":"semantic"}}

### schlub-main · widgets · act · ok
{"v":1,"id":"mcp-28","ok":true,"session":"s1","tab":"t1","seq":28,"effect":"dispatched","target":{"name":"","ref":"e186","role":"generic","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":156,"data":{"changed":true,"check":{"since":"r11","view":"delta"},"document":"d11","navigated":false,"target":{"name":"","ref":"e186","role":"generic","source":"untrusted_page"},"url":"http://site/widgets"}}

### schlub-main · widgets · next · recommended: {"since":"r11","view":"delta"} · ok
{"v":1,"id":"mcp-29","ok":true,"session":"s1","tab":"t1","seq":29,"effect":"none","elapsedMs":5,"data":{"base":"r11","document":"d11","revision":"r11","source":"untrusted_page","unchanged":true,"url":"http://site/widgets","view":"delta"}}

### schlub-main · widgets · settled · ok
{"v":1,"id":"mcp-30","ok":true,"session":"s1","tab":"t1","seq":30,"effect":"none","elapsedMs":2,"data":{"document":"d11","nodes":[{"level":1,"name":"Choose a plan","ref":"e185","role":"heading"}],"omitted":0,"revision":"r11","source":"untrusted_page","title":"Choose a plan","truncated":false,"url":"http://site/widgets","view":"semantic"}}

### schlub-main · widgets · settled text · ok
{"v":1,"id":"mcp-31","ok":true,"session":"s1","tab":"t1","seq":31,"effect":"none","elapsedMs":0,"data":{"document":"d11","source":"untrusted_page","text":"Choose a plan\nBasic\n3 seats, 9 a month\nTeam\n12 seats, 29 a month\nRegion: Select region\n⚙\n\nPlan chosen: Team","truncated":false,"url":"http://site/widgets","view":"text"}}

### schlub-main · widgets · full · ok
{"v":1,"id":"mcp-33","ok":true,"session":"s1","tab":"t1","seq":33,"effect":"none","elapsedMs":4,"data":{"document":"d12","nodes":[{"level":1,"name":"Choose a plan","ref":"e187","role":"heading"},{"name":"Basic","ref":"e188","role":"text"},{"name":"3 seats, 9 a month","ref":"e189","role":"text"},{"name":"Team","ref":"e190","role":"text"},{"name":"12 seats, 29 a month","ref":"e191","role":"text"},{"name":"Region:","ref":"e192","role":"text"},{"name":"Select region","ref":"e193","role":"text"},{"name":"⚙","ref":"e194","role":"text"}],"omitted":0,"revision":"r12","source":"untrusted_page","title":"Choose a plan","truncated":false,"url":"http://site/widgets","view":"semantic"}}

### schlub-main · widgets · text · ok
{"v":1,"id":"mcp-34","ok":true,"session":"s1","tab":"t1","seq":34,"effect":"none","elapsedMs":1,"data":{"document":"d12","source":"untrusted_page","text":"Choose a plan\nBasic\n3 seats, 9 a month\nTeam\n12 seats, 29 a month\nRegion: Select region\n⚙","truncated":false,"url":"http://site/widgets","view":"text"}}

### schlub-main · inlineError · arrive · ok
{"v":1,"id":"mcp-35","ok":true,"session":"s1","tab":"t1","seq":35,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":33,"data":{"document":"d13","source":"untrusted_page","title":"New supplier","until":"DOMContentLoaded","url":"http://site/inlineError"}}

### schlub-main · inlineError · read · ok
{"v":1,"id":"mcp-36","ok":true,"session":"s1","tab":"t1","seq":36,"effect":"none","elapsedMs":12,"data":{"document":"d13","nodes":[{"level":1,"name":"New supplier","ref":"e195","role":"heading"},{"name":"Name","ref":"e196","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e197","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e198","role":"button"}],"omitted":0,"revision":"r13","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}}

### schlub-main · inlineError · act · ok
{"v":1,"id":"mcp-37","ok":true,"session":"s1","tab":"t1","seq":37,"effect":"dispatched","target":{"name":"Save supplier","ref":"e198","role":"button","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":170,"data":{"changed":true,"check":{"since":"r13","view":"delta"},"document":"d13","navigated":false,"target":{"name":"Save supplier","ref":"e198","role":"button","source":"untrusted_page"},"url":"http://site/inlineError"}}

### schlub-main · inlineError · next · recommended: {"since":"r13","view":"delta"} · ok
{"v":1,"id":"mcp-38","ok":true,"session":"s1","tab":"t1","seq":38,"effect":"none","elapsedMs":6,"data":{"base":"r13","changed":[{"name":"Save supplier","ref":"e198","role":"button","states":{"focused":true}}],"document":"d13","revision":"r14","source":"untrusted_page","unchanged":false,"url":"http://site/inlineError","view":"delta"}}

### schlub-main · inlineError · settled · ok
{"v":1,"id":"mcp-39","ok":true,"session":"s1","tab":"t1","seq":39,"effect":"none","elapsedMs":7,"data":{"document":"d13","nodes":[{"level":1,"name":"New supplier","ref":"e195","role":"heading"},{"name":"Name","ref":"e196","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e197","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e198","role":"button","states":{"focused":true}}],"omitted":0,"revision":"r14","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}}

### schlub-main · inlineError · settled text · ok
{"v":1,"id":"mcp-40","ok":true,"session":"s1","tab":"t1","seq":40,"effect":"none","elapsedMs":0,"data":{"document":"d13","source":"untrusted_page","text":"New supplier\nName Tax code \n\nTax code must have nine digits. Nothing was saved.\n\nSave supplier","truncated":false,"url":"http://site/inlineError","view":"text"}}

### schlub-main · inlineError · full · ok
{"v":1,"id":"mcp-42","ok":true,"session":"s1","tab":"t1","seq":42,"effect":"none","elapsedMs":3,"data":{"document":"d14","nodes":[{"level":1,"name":"New supplier","ref":"e199","role":"heading"},{"name":"Name","ref":"e200","role":"text"},{"name":"Name","ref":"e201","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e202","role":"text"},{"name":"Tax code","ref":"e203","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e204","role":"button"}],"omitted":0,"revision":"r15","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}}

### schlub-main · inlineError · text · ok
{"v":1,"id":"mcp-43","ok":true,"session":"s1","tab":"t1","seq":43,"effect":"none","elapsedMs":0,"data":{"document":"d14","source":"untrusted_page","text":"New supplier\nName Tax code \n\nSave supplier","truncated":false,"url":"http://site/inlineError","view":"text"}}

### schlub-main · inlineResult · arrive · ok
{"v":1,"id":"mcp-44","ok":true,"session":"s1","tab":"t1","seq":44,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":21,"data":{"document":"d15","source":"untrusted_page","title":"Parcel label","until":"DOMContentLoaded","url":"http://site/inlineResult"}}

### schlub-main · inlineResult · read · ok
{"v":1,"id":"mcp-45","ok":true,"session":"s1","tab":"t1","seq":45,"effect":"none","elapsedMs":3,"data":{"document":"d15","nodes":[{"level":1,"name":"Parcel label","ref":"e205","role":"heading"},{"name":"Create label","ref":"e206","role":"button"}],"omitted":0,"revision":"r16","source":"untrusted_page","title":"Parcel label","truncated":false,"url":"http://site/inlineResult","view":"semantic"}}

### schlub-main · inlineResult · act · ok
{"v":1,"id":"mcp-46","ok":true,"session":"s1","tab":"t1","seq":46,"effect":"dispatched","target":{"name":"Create label","ref":"e206","role":"button","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":156,"data":{"changed":true,"check":{"since":"r16","view":"delta"},"document":"d15","navigated":false,"target":{"name":"Create label","ref":"e206","role":"button","source":"untrusted_page"},"url":"http://site/inlineResult"}}

### schlub-main · inlineResult · next · recommended: {"since":"r16","view":"delta"} · ok
{"v":1,"id":"mcp-47","ok":true,"session":"s1","tab":"t1","seq":47,"effect":"none","elapsedMs":8,"data":{"base":"r16","changed":[{"name":"Create label","ref":"e206","role":"button","states":{"focused":true}}],"document":"d15","revision":"r17","source":"untrusted_page","unchanged":false,"url":"http://site/inlineResult","view":"delta"}}

### schlub-main · inlineResult · settled · ok
{"v":1,"id":"mcp-48","ok":true,"session":"s1","tab":"t1","seq":48,"effect":"none","elapsedMs":5,"data":{"document":"d15","nodes":[{"level":1,"name":"Parcel label","ref":"e205","role":"heading"},{"name":"Create label","ref":"e206","role":"button","states":{"focused":true}},{"level":2,"name":"Label ready","ref":"e207","role":"heading"}],"omitted":0,"revision":"r18","source":"untrusted_page","title":"Parcel label","truncated":false,"url":"http://site/inlineResult","view":"semantic"}}

### schlub-main · inlineResult · settled text · ok
{"v":1,"id":"mcp-49","ok":true,"session":"s1","tab":"t1","seq":49,"effect":"none","elapsedMs":0,"data":{"document":"d15","source":"untrusted_page","text":"Parcel label\n\nWeight 2.4 kg to Leith.\n\nCreate label\nLabel ready\n\nTracking code QX-48213. Collection after 14:00.","truncated":false,"url":"http://site/inlineResult","view":"text"}}

### schlub-main · inlineResult · full · ok
{"v":1,"id":"mcp-51","ok":true,"session":"s1","tab":"t1","seq":51,"effect":"none","elapsedMs":2,"data":{"document":"d16","nodes":[{"level":1,"name":"Parcel label","ref":"e208","role":"heading"},{"name":"Weight 2.4 kg to Leith.","ref":"e209","role":"text"},{"name":"Create label","ref":"e210","role":"button"}],"omitted":0,"revision":"r19","source":"untrusted_page","title":"Parcel label","truncated":false,"url":"http://site/inlineResult","view":"semantic"}}

### schlub-main · inlineResult · text · ok
{"v":1,"id":"mcp-52","ok":true,"session":"s1","tab":"t1","seq":52,"effect":"none","elapsedMs":0,"data":{"document":"d16","source":"untrusted_page","text":"Parcel label\n\nWeight 2.4 kg to Leith.\n\nCreate label","truncated":false,"url":"http://site/inlineResult","view":"text"}}

### schlub-main · toast · arrive · ok
{"v":1,"id":"mcp-53","ok":true,"session":"s1","tab":"t1","seq":53,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":18,"data":{"document":"d17","source":"untrusted_page","title":"Preferences","until":"DOMContentLoaded","url":"http://site/toast"}}

### schlub-main · toast · read · ok
{"v":1,"id":"mcp-54","ok":true,"session":"s1","tab":"t1","seq":54,"effect":"none","elapsedMs":2,"data":{"document":"d17","nodes":[{"level":1,"name":"Preferences","ref":"e211","role":"heading"},{"name":"Weekly digest","ref":"e212","role":"checkbox"},{"name":"Save preferences","ref":"e213","role":"button"}],"omitted":0,"revision":"r20","source":"untrusted_page","title":"Preferences","truncated":false,"url":"http://site/toast","view":"semantic"}}

### schlub-main · toast · act · ok
{"v":1,"id":"mcp-55","ok":true,"session":"s1","tab":"t1","seq":55,"effect":"dispatched","target":{"name":"Save preferences","ref":"e213","role":"button","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":150,"data":{"changed":true,"check":{"since":"r20","view":"delta"},"document":"d17","navigated":false,"target":{"name":"Save preferences","ref":"e213","role":"button","source":"untrusted_page"},"url":"http://site/toast"}}

### schlub-main · toast · next · recommended: {"since":"r20","view":"delta"} · ok
{"v":1,"id":"mcp-56","ok":true,"session":"s1","tab":"t1","seq":56,"effect":"none","elapsedMs":2,"data":{"base":"r20","changed":[{"name":"Save preferences","ref":"e213","role":"button","states":{"focused":true}}],"document":"d17","revision":"r21","source":"untrusted_page","unchanged":false,"url":"http://site/toast","view":"delta"}}

### schlub-main · toast · settled · ok
{"v":1,"id":"mcp-57","ok":true,"session":"s1","tab":"t1","seq":57,"effect":"none","elapsedMs":7,"data":{"document":"d17","nodes":[{"level":1,"name":"Preferences","ref":"e211","role":"heading"},{"name":"Weekly digest","ref":"e212","role":"checkbox"},{"name":"Save preferences","ref":"e213","role":"button","states":{"focused":true}}],"omitted":0,"revision":"r21","source":"untrusted_page","title":"Preferences","truncated":false,"url":"http://site/toast","view":"semantic"}}

### schlub-main · toast · settled text · ok
{"v":1,"id":"mcp-58","ok":true,"session":"s1","tab":"t1","seq":58,"effect":"none","elapsedMs":1,"data":{"document":"d17","source":"untrusted_page","text":"Preferences\n Weekly digestSave preferences\nPreferences saved at 10:32","truncated":false,"url":"http://site/toast","view":"text"}}

### schlub-main · toast · full · ok
{"v":1,"id":"mcp-60","ok":true,"session":"s1","tab":"t1","seq":60,"effect":"none","elapsedMs":7,"data":{"document":"d18","nodes":[{"level":1,"name":"Preferences","ref":"e214","role":"heading"},{"name":"Weekly digest","ref":"e215","role":"checkbox"},{"name":"Save preferences","ref":"e216","role":"button"}],"omitted":0,"revision":"r22","source":"untrusted_page","title":"Preferences","truncated":false,"url":"http://site/toast","view":"semantic"}}

### schlub-main · toast · text · ok
{"v":1,"id":"mcp-61","ok":true,"session":"s1","tab":"t1","seq":61,"effect":"none","elapsedMs":1,"data":{"document":"d18","source":"untrusted_page","text":"Preferences\n Weekly digestSave preferences","truncated":false,"url":"http://site/toast","view":"text"}}

### schlub-main · newPage · arrive · ok
{"v":1,"id":"mcp-62","ok":true,"session":"s1","tab":"t1","seq":62,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":75,"data":{"document":"d19","source":"untrusted_page","title":"Orders","until":"DOMContentLoaded","url":"http://site/newPage"}}

### schlub-main · newPage · read · ok
{"v":1,"id":"mcp-63","ok":true,"session":"s1","tab":"t1","seq":63,"effect":"none","elapsedMs":12,"data":{"document":"d19","nodes":[{"level":1,"name":"Orders","ref":"e217","role":"heading"},{"name":"Review order 5521","ref":"e218","role":"link"}],"omitted":0,"revision":"r23","source":"untrusted_page","title":"Orders","truncated":false,"url":"http://site/newPage","view":"semantic"}}

### schlub-main · newPage · act · ok
{"v":1,"id":"mcp-64","ok":true,"session":"s1","tab":"t1","seq":64,"effect":"dispatched","target":{"name":"Review order 5521","ref":"e218","role":"link","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":164,"data":{"changed":true,"check":{"view":"semantic"},"document":"d20","navigated":true,"target":{"name":"Review order 5521","ref":"e218","role":"link","source":"untrusted_page"},"url":"http://site/newPage2"}}

### schlub-main · newPage · next · recommended: {"view":"semantic"} · ok
{"v":1,"id":"mcp-65","ok":true,"session":"s1","tab":"t1","seq":65,"effect":"none","elapsedMs":5,"data":{"document":"d20","nodes":[{"level":1,"name":"Order 5521","ref":"e219","role":"heading"},{"name":"Approve","ref":"e220","role":"button"}],"omitted":0,"revision":"r24","source":"untrusted_page","title":"Order 5521","truncated":false,"url":"http://site/newPage2","view":"semantic"}}

### schlub-main · newPage · settled · ok
{"v":1,"id":"mcp-66","ok":true,"session":"s1","tab":"t1","seq":66,"effect":"none","elapsedMs":3,"data":{"document":"d20","nodes":[{"level":1,"name":"Order 5521","ref":"e219","role":"heading"},{"name":"Approve","ref":"e220","role":"button"}],"omitted":0,"revision":"r24","source":"untrusted_page","title":"Order 5521","truncated":false,"url":"http://site/newPage2","view":"semantic"}}

### schlub-main · newPage · settled text · ok
{"v":1,"id":"mcp-67","ok":true,"session":"s1","tab":"t1","seq":67,"effect":"none","elapsedMs":0,"data":{"document":"d20","source":"untrusted_page","text":"Order 5521\n\nHold until the credit check clears.\n\nApprove","truncated":false,"url":"http://site/newPage2","view":"text"}}

### schlub-main · newPage · full · ok
{"v":1,"id":"mcp-69","ok":true,"session":"s1","tab":"t1","seq":69,"effect":"none","elapsedMs":9,"data":{"document":"d21","nodes":[{"level":1,"name":"Orders","ref":"e221","role":"heading"},{"name":"3 orders wait for approval.","ref":"e222","role":"text"},{"name":"Review order 5521","ref":"e223","role":"link"}],"omitted":0,"revision":"r25","source":"untrusted_page","title":"Orders","truncated":false,"url":"http://site/newPage","view":"semantic"}}

### schlub-main · newPage · text · ok
{"v":1,"id":"mcp-70","ok":true,"session":"s1","tab":"t1","seq":70,"effect":"none","elapsedMs":0,"data":{"document":"d21","source":"untrusted_page","text":"Orders\n\n3 orders wait for approval.\n\nReview order 5521","truncated":false,"url":"http://site/newPage","view":"text"}}

### schlub-main · frame · arrive · ok
{"v":1,"id":"mcp-71","ok":true,"session":"s1","tab":"t1","seq":71,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":36,"data":{"document":"d22","source":"untrusted_page","title":"Payment","until":"DOMContentLoaded","url":"http://site/frame"}}

### schlub-main · frame · read · ok
{"v":1,"id":"mcp-72","ok":true,"session":"s1","tab":"t1","seq":72,"effect":"none","elapsedMs":7,"data":{"document":"d22","nodes":[{"level":1,"name":"Payment","ref":"e224","role":"heading"},{"holds":"f1","name":"Card details","origin":"http://site","ref":"e225","role":"frame"},{"frame":"f1","name":"Holder","ref":"e226","role":"textbox"},{"name":"Pay 41.20","ref":"e227","role":"button"}],"omitted":0,"revision":"r26","source":"untrusted_page","title":"Payment","truncated":false,"url":"http://site/frame","view":"semantic"}}

### schlub-main · frame · full · ok
{"v":1,"id":"mcp-74","ok":true,"session":"s1","tab":"t1","seq":74,"effect":"none","elapsedMs":19,"data":{"document":"d23","nodes":[{"level":1,"name":"Payment","ref":"e228","role":"heading"},{"holds":"f2","name":"Card details","origin":"http://site","ref":"e229","role":"frame"},{"frame":"f2","name":"Cards from region B are refused.","ref":"e230","role":"text"},{"frame":"f2","name":"Holder","ref":"e231","role":"text"},{"frame":"f2","name":"Holder","ref":"e232","role":"textbox"},{"name":"Pay 41.20","ref":"e233","role":"button"},{"name":"Charged in EUR.","ref":"e234","role":"text"}],"omitted":0,"revision":"r27","source":"untrusted_page","title":"Payment","truncated":false,"url":"http://site/frame","view":"semantic"}}

### schlub-main · frame · text · ok
{"v":1,"id":"mcp-75","ok":true,"session":"s1","tab":"t1","seq":75,"effect":"none","elapsedMs":0,"data":{"document":"d23","source":"untrusted_page","text":"Payment","truncated":false,"url":"http://site/frame","view":"text"}}

### schlub-a · booking · arrive · ok
{"v":1,"id":"mcp-1","ok":true,"session":"s1","tab":"t1","seq":1,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":836,"data":{"document":"d1","source":"untrusted_page","title":"Room booking","until":"DOMContentLoaded","url":"http://site/booking","view":{"document":"d1","nodes":[{"level":1,"name":"Book a meeting room","ref":"e1","role":"heading"},{"name":"Room","options":["3A","5C"],"ref":"e2","role":"combobox","value":"3A"},{"name":"Month Month","ref":"e3","role":"spinbutton","value":"0"},{"name":"Day Day","ref":"e4","role":"spinbutton","value":"0"},{"name":"Year Year","ref":"e5","role":"spinbutton","value":"0"},{"name":"Show date picker Show date picker","ref":"e6","role":"button"},{"name":"Book","ref":"e7","role":"button"}],"omitted":0,"revision":"r1","source":"untrusted_page","title":"Room booking","truncated":false,"url":"http://site/booking","view":"semantic"}},"timings":{"launchMs":448,"stepsMs":388,"closeMs":0}}

### schlub-a · booking · read · ok
{"v":1,"id":"mcp-2","ok":true,"session":"s1","tab":"t1","seq":2,"effect":"none","elapsedMs":8,"data":{"document":"d1","nodes":[{"level":1,"name":"Book a meeting room","ref":"e1","role":"heading"},{"name":"Room","options":["3A","5C"],"ref":"e2","role":"combobox","value":"3A"},{"name":"Month Month","ref":"e3","role":"spinbutton","value":"0"},{"name":"Day Day","ref":"e4","role":"spinbutton","value":"0"},{"name":"Year Year","ref":"e5","role":"spinbutton","value":"0"},{"name":"Show date picker Show date picker","ref":"e6","role":"button"},{"name":"Book","ref":"e7","role":"button"}],"omitted":0,"revision":"r1","source":"untrusted_page","title":"Room booking","truncated":false,"url":"http://site/booking","view":"semantic"}}

### schlub-a · booking · full · ok
{"v":1,"id":"mcp-4","ok":true,"session":"s1","tab":"t1","seq":4,"effect":"none","elapsedMs":5,"data":{"document":"d2","nodes":[{"level":1,"name":"Book a meeting room","ref":"e8","role":"heading"},{"name":"Today is Tuesday 9 March 2027.","ref":"e15","role":"text"},{"name":"Rooms on floor 3 are closed for painting until Friday. Use floor 5 instead.","ref":"e16","role":"text"},{"name":"18 credits","ref":"e17","role":"text"},{"name":"2 hours","ref":"e18","role":"text"},{"name":"Room","ref":"e19","role":"text"},{"name":"Room","options":["3A","5C"],"ref":"e9","role":"combobox","value":"3A"},{"name":"Date","ref":"e20","role":"text"},{"name":"Month Month","ref":"e10","role":"spinbutton","value":"0"},{"name":"/","ref":"e21","role":"text"},{"name":"Day Day","ref":"e11","role":"spinbutton","value":"0"},{"name":"/","ref":"e22","role":"text"},{"name":"Year Year","ref":"e12","role":"spinbutton","value":"0"},{"name":"Show date picker Show date picker","ref":"e13","role":"button"},{"name":"Dates use the depot calendar, week starts Sunday.","ref":"e23","role":"text"},{"name":"Book","ref":"e14","role":"button"}],"omitted":0,"revision":"r3","source":"untrusted_page","title":"Room booking","truncated":false,"url":"http://site/booking","view":"semantic"}}

### schlub-a · booking · text · ok
{"v":1,"id":"mcp-5","ok":true,"session":"s1","tab":"t1","seq":5,"effect":"none","elapsedMs":1,"data":{"document":"d2","source":"untrusted_page","text":"Book a meeting room\n\nToday is Tuesday 9 March 2027.\n\nRooms on floor 3 are closed for painting until Friday. Use floor 5 instead.\n\nHourly rate\n18 credits\nLongest booking\n2 hours\nRoom \n3A\n5C\n Date  Dates use the depot calendar, week starts Sunday. Book","truncated":false,"url":"http://site/booking","view":"text"}}

### schlub-a · dashboard · arrive · ok
{"v":1,"id":"mcp-6","ok":true,"session":"s1","tab":"t1","seq":6,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":139,"data":{"document":"d3","source":"untrusted_page","title":"Depot overview","until":"DOMContentLoaded","url":"http://site/dashboard","view":{"document":"d3","nodes":[{"level":1,"name":"Overview","ref":"e24","role":"heading"},{"name":"Late orders","ref":"e25","role":"link"}],"omitted":0,"revision":"r4","source":"untrusted_page","title":"Depot overview","truncated":false,"url":"http://site/dashboard","view":"semantic"}}}

### schlub-a · dashboard · read · ok
{"v":1,"id":"mcp-7","ok":true,"session":"s1","tab":"t1","seq":7,"effect":"none","elapsedMs":4,"data":{"document":"d3","nodes":[{"level":1,"name":"Overview","ref":"e24","role":"heading"},{"name":"Late orders","ref":"e25","role":"link"}],"omitted":0,"revision":"r4","source":"untrusted_page","title":"Depot overview","truncated":false,"url":"http://site/dashboard","view":"semantic"}}

### schlub-a · dashboard · full · ok
{"v":1,"id":"mcp-9","ok":true,"session":"s1","tab":"t1","seq":9,"effect":"none","elapsedMs":5,"data":{"document":"d4","nodes":[{"level":1,"name":"Overview","ref":"e26","role":"heading"},{"name":"Open orders","ref":"e28","role":"text"},{"name":"1,284","ref":"e29","role":"text"},{"name":"up 4% on last week","ref":"e30","role":"text"},{"name":"Late deliveries","ref":"e31","role":"text"},{"name":"37","ref":"e32","role":"text"},{"name":"target is under 25","ref":"e33","role":"text"},{"name":"Stock value","ref":"e34","role":"text"},{"name":"$92,410","ref":"e35","role":"text"},{"name":"as of 06:00","ref":"e36","role":"text"},{"name":"Last import failed at 05:42. Figures may be a day old.","ref":"e37","role":"text"},{"name":"Late orders","ref":"e27","role":"link"}],"omitted":0,"revision":"r6","source":"untrusted_page","title":"Depot overview","truncated":false,"url":"http://site/dashboard","view":"semantic"}}

### schlub-a · dashboard · text · ok
{"v":1,"id":"mcp-10","ok":true,"session":"s1","tab":"t1","seq":10,"effect":"none","elapsedMs":1,"data":{"document":"d4","source":"untrusted_page","text":"Overview\nOpen orders\n1,284\nup 4% on last week\nLate deliveries\n37\ntarget is under 25\nStock value\n$92,410\nas of 06:00\n\nLast import failed at 05:42. Figures may be a day old.\n\nLate orders","truncated":false,"url":"http://site/dashboard","view":"text"}}

### schlub-a · table · arrive · ok
{"v":1,"id":"mcp-11","ok":true,"session":"s1","tab":"t1","seq":11,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":187,"data":{"document":"d5","source":"untrusted_page","title":"Invoices","until":"DOMContentLoaded","url":"http://site/table","view":{"document":"d5","nodes":[{"level":1,"name":"Invoices","ref":"e38","role":"heading"},{"in":"INV-700 Client A0 2027-01-10 45.50 paid","name":"Remind","ref":"e39","role":"button"},{"in":"INV-701 Client H1 2027-02-11 182.50 open","name":"Remind","ref":"e40","role":"button"},{"in":"INV-702 Client O2 2027-03-12 319.50 overdue","name":"Remind","ref":"e41","role":"button"},{"in":"INV-703 Client V3 2027-04-13 456.50 paid","name":"Remind","ref":"e42","role":"button"},{"in":"INV-704 Client C4 2027-05-14 593.50 open","name":"Remind","ref":"e43","role":"button"},{"in":"INV-705 Client J5 2027-06-15 730.50 overdue","name":"Remind","ref":"e44","role":"button"},{"in":"INV-706 Client Q6 2027-07-16 867.50 paid","name":"Remind","ref":"e45","role":"button"},{"in":"INV-707 Client X7 2027-08-17 104.50 open","name":"Remind","ref":"e46","role":"button"},{"in":"INV-708 Client E8 2027-01-18 241.50 overdue","name":"Remind","ref":"e47","role":"button"},{"in":"INV-709 Client L9 2027-02-10 378.50 paid","name":"Remind","ref":"e48","role":"button"},{"in":"INV-710 Client S10 2027-03-11 515.50 open","name":"Remind","ref":"e49","role":"button"},{"in":"INV-711 Client Z11 2027-04-12 652.50 overdue","name":"Remind","ref":"e50","role":"button"},{"in":"INV-712 Client G12 2027-05-13 789.50 paid","name":"Remind","ref":"e51","role":"button"},{"in":"INV-713 Client N13 2027-06-14 26.50 open","name":"Remind","ref":"e52","role":"button"},{"in":"INV-714 Client U14 2027-07-15 163.50 overdue","name":"Remind","ref":"e53","role":"button"},{"in":"INV-715 Client B15 2027-08-16 300.50 paid","name":"Remind","ref":"e54","role":"button"},{"in":"INV-716 Client I16 2027-01-17 437.50 open","name":"Remind","ref":"e55","role":"button"},{"in":"INV-717 Client P17 2027-02-18 574.50 overdue","name":"Remind","ref":"e56","role":"button"},{"in":"INV-718 Client W18 2027-03-10 711.50 paid","name":"Remind","ref":"e57","role":"button"},{"in":"INV-719 Client D19 2027-04-11 848.50 open","name":"Remind","ref":"e58","role":"button"},{"in":"INV-720 Client K20 2027-05-12 85.50 overdue","name":"Remind","ref":"e59","role":"button"},{"in":"INV-721 Client R21 2027-06-13 222.50 paid","name":"Remind","ref":"e60","role":"button"},{"in":"INV-722 Client Y22 2027-07-14 359.50 open","name":"Remind","ref":"e61","role":"button"},{"in":"INV-723 Client F23 2027-08-15 496.50 overdue","name":"Remind","ref":"e62","role":"button"}],"omitted":0,"revision":"r7","source":"untrusted_page","title":"Invoices","truncated":false,"url":"http://site/table","view":"semantic"}}}

### schlub-a · table · read · ok
{"v":1,"id":"mcp-12","ok":true,"session":"s1","tab":"t1","seq":12,"effect":"none","elapsedMs":26,"data":{"document":"d5","nodes":[{"level":1,"name":"Invoices","ref":"e38","role":"heading"},{"in":"INV-700 Client A0 2027-01-10 45.50 paid","name":"Remind","ref":"e39","role":"button"},{"in":"INV-701 Client H1 2027-02-11 182.50 open","name":"Remind","ref":"e40","role":"button"},{"in":"INV-702 Client O2 2027-03-12 319.50 overdue","name":"Remind","ref":"e41","role":"button"},{"in":"INV-703 Client V3 2027-04-13 456.50 paid","name":"Remind","ref":"e42","role":"button"},{"in":"INV-704 Client C4 2027-05-14 593.50 open","name":"Remind","ref":"e43","role":"button"},{"in":"INV-705 Client J5 2027-06-15 730.50 overdue","name":"Remind","ref":"e44","role":"button"},{"in":"INV-706 Client Q6 2027-07-16 867.50 paid","name":"Remind","ref":"e45","role":"button"},{"in":"INV-707 Client X7 2027-08-17 104.50 open","name":"Remind","ref":"e46","role":"button"},{"in":"INV-708 Client E8 2027-01-18 241.50 overdue","name":"Remind","ref":"e47","role":"button"},{"in":"INV-709 Client L9 2027-02-10 378.50 paid","name":"Remind","ref":"e48","role":"button"},{"in":"INV-710 Client S10 2027-03-11 515.50 open","name":"Remind","ref":"e49","role":"button"},{"in":"INV-711 Client Z11 2027-04-12 652.50 overdue","name":"Remind","ref":"e50","role":"button"},{"in":"INV-712 Client G12 2027-05-13 789.50 paid","name":"Remind","ref":"e51","role":"button"},{"in":"INV-713 Client N13 2027-06-14 26.50 open","name":"Remind","ref":"e52","role":"button"},{"in":"INV-714 Client U14 2027-07-15 163.50 overdue","name":"Remind","ref":"e53","role":"button"},{"in":"INV-715 Client B15 2027-08-16 300.50 paid","name":"Remind","ref":"e54","role":"button"},{"in":"INV-716 Client I16 2027-01-17 437.50 open","name":"Remind","ref":"e55","role":"button"},{"in":"INV-717 Client P17 2027-02-18 574.50 overdue","name":"Remind","ref":"e56","role":"button"},{"in":"INV-718 Client W18 2027-03-10 711.50 paid","name":"Remind","ref":"e57","role":"button"},{"in":"INV-719 Client D19 2027-04-11 848.50 open","name":"Remind","ref":"e58","role":"button"},{"in":"INV-720 Client K20 2027-05-12 85.50 overdue","name":"Remind","ref":"e59","role":"button"},{"in":"INV-721 Client R21 2027-06-13 222.50 paid","name":"Remind","ref":"e60","role":"button"},{"in":"INV-722 Client Y22 2027-07-14 359.50 open","name":"Remind","ref":"e61","role":"button"},{"in":"INV-723 Client F23 2027-08-15 496.50 overdue","name":"Remind","ref":"e62","role":"button"}],"omitted":0,"revision":"r7","source":"untrusted_page","title":"Invoices","truncated":false,"url":"http://site/table","view":"semantic"}}

### schlub-a · table · full · ok
{"v":1,"id":"mcp-14","ok":true,"session":"s1","tab":"t1","seq":14,"effect":"none","elapsedMs":39,"data":{"document":"d6","nodes":[{"level":1,"name":"Invoices","ref":"e63","role":"heading"},{"in":"INV-700 Client A0 2027-01-10 45.50 paid","name":"Remind","ref":"e64","role":"button"},{"in":"INV-701 Client H1 2027-02-11 182.50 open","name":"Remind","ref":"e65","role":"button"},{"in":"INV-702 Client O2 2027-03-12 319.50 overdue","name":"Remind","ref":"e66","role":"button"},{"in":"INV-703 Client V3 2027-04-13 456.50 paid","name":"Remind","ref":"e67","role":"button"},{"in":"INV-704 Client C4 2027-05-14 593.50 open","name":"Remind","ref":"e68","role":"button"},{"in":"INV-705 Client J5 2027-06-15 730.50 overdue","name":"Remind","ref":"e69","role":"button"},{"in":"INV-706 Client Q6 2027-07-16 867.50 paid","name":"Remind","ref":"e70","role":"button"},{"in":"INV-707 Client X7 2027-08-17 104.50 open","name":"Remind","ref":"e71","role":"button"},{"in":"INV-708 Client E8 2027-01-18 241.50 overdue","name":"Remind","ref":"e72","role":"button"},{"in":"INV-709 Client L9 2027-02-10 378.50 paid","name":"Remind","ref":"e73","role":"button"},{"in":"INV-710 Client S10 2027-03-11 515.50 open","name":"Remind","ref":"e74","role":"button"},{"in":"INV-711 Client Z11 2027-04-12 652.50 overdue","name":"Remind","ref":"e75","role":"button"},{"in":"INV-712 Client G12 2027-05-13 789.50 paid","name":"Remind","ref":"e76","role":"button"},{"in":"INV-713 Client N13 2027-06-14 26.50 open","name":"Remind","ref":"e77","role":"button"},{"in":"INV-714 Client U14 2027-07-15 163.50 overdue","name":"Remind","ref":"e78","role":"button"},{"in":"INV-715 Client B15 2027-08-16 300.50 paid","name":"Remind","ref":"e79","role":"button"},{"in":"INV-716 Client I16 2027-01-17 437.50 open","name":"Remind","ref":"e80","role":"button"},{"in":"INV-717 Client P17 2027-02-18 574.50 overdue","name":"Remind","ref":"e81","role":"button"},{"in":"INV-718 Client W18 2027-03-10 711.50 paid","name":"Remind","ref":"e82","role":"button"},{"in":"INV-719 Client D19 2027-04-11 848.50 open","name":"Remind","ref":"e83","role":"button"},{"in":"INV-720 Client K20 2027-05-12 85.50 overdue","name":"Remind","ref":"e84","role":"button"},{"in":"INV-721 Client R21 2027-06-13 222.50 paid","name":"Remind","ref":"e85","role":"button"},{"in":"INV-722 Client Y22 2027-07-14 359.50 open","name":"Remind","ref":"e86","role":"button"},{"in":"INV-723 Client F23 2027-08-15 496.50 overdue","name":"Remind","ref":"e87","role":"button"}],"omitted":0,"revision":"r9","source":"untrusted_page","title":"Invoices","truncated":false,"url":"http://site/table","view":"semantic"}}

### schlub-a · table · text · ok
{"v":1,"id":"mcp-15","ok":true,"session":"s1","tab":"t1","seq":15,"effect":"none","elapsedMs":3,"data":{"document":"d6","source":"untrusted_page","text":"Invoices\nNo.\tClient\tDue\tAmount\tState\t\nINV-700\tClient A0\t2027-01-10\t45.50\tpaid\tRemind\nINV-701\tClient H1\t2027-02-11\t182.50\topen\tRemind\nINV-702\tClient O2\t2027-03-12\t319.50\toverdue\tRemind\nINV-703\tClient V3\t2027-04-13\t456.50\tpaid\tRemind\nINV-704\tClient C4\t2027-05-14\t593.50\topen\tRemind\nINV-705\tClient J5\t2027-06-15\t730.50\toverdue\tRemind\nINV-706\tClient Q6\t2027-07-16\t867.50\tpaid\tRemind\nINV-707\tClient X7\t2027-08-17\t104.50\topen\tRemind\nINV-708\tClient E8\t2027-01-18\t241.50\toverdue\tRemind\nINV-709\tClient L9\t2027-02-10\t378.50\tpaid\tRemind\nINV-710\tClient S10\t2027-03-11\t515.50\topen\tRemind\nINV-711\tClient Z11\t2027-04-12\t652.50\toverdue\tRemind\nINV-712\tClient G12\t2027-05-13\t789.50\tpaid\tRemind\nINV-713\tClient N13\t2027-06-14\t26.50\topen\tRemind\nINV-714\tClient U14\t2027-07-15\t163.50\toverdue\tRemind\nINV-715\tClient B15\t2027-08-16\t300.50\tpaid\tRemind\nINV-716\tClient I16\t2027-01-17\t437.50\topen\tRemind\nINV-717\tClient P17\t2027-02-18\t574.50\toverdue\tRemind\nINV-718\tClient W18\t2027-03-10\t711.50\tpaid\tRemind\nINV-719\tClient D19\t2027-04-11\t848.50\topen\tRemind\nINV-720\tClient K20\t2027-05-12\t85.50\toverdue\tRemind\nINV-721\tClient R21\t2027-06-13\t222.50\tpaid\tRemind\nINV-722\tClient Y22\t2027-07-14\t359.50\topen\tRemind\nINV-723\tClient F23\t2027-08-15\t496.50\toverdue\tRemind","truncated":false,"url":"http://site/table","view":"text"}}

### schlub-a · plainTable · arrive · ok
{"v":1,"id":"mcp-16","ok":true,"session":"s1","tab":"t1","seq":16,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":181,"data":{"document":"d7","source":"untrusted_page","title":"Rates","until":"DOMContentLoaded","url":"http://site/plainTable","view":{"document":"d7","nodes":[{"level":1,"name":"Rates","ref":"e88","role":"heading"}],"omitted":0,"revision":"r10","source":"untrusted_page","title":"Rates","truncated":false,"url":"http://site/plainTable","view":"semantic"}}}

### schlub-a · plainTable · read · ok
{"v":1,"id":"mcp-17","ok":true,"session":"s1","tab":"t1","seq":17,"effect":"none","elapsedMs":5,"data":{"document":"d7","nodes":[{"level":1,"name":"Rates","ref":"e88","role":"heading"}],"omitted":0,"revision":"r10","source":"untrusted_page","title":"Rates","truncated":false,"url":"http://site/plainTable","view":"semantic"}}

### schlub-a · plainTable · full · ok
{"v":1,"id":"mcp-19","ok":true,"session":"s1","tab":"t1","seq":19,"effect":"none","elapsedMs":2,"data":{"document":"d8","nodes":[{"level":1,"name":"Rates","ref":"e89","role":"heading"}],"omitted":0,"revision":"r12","source":"untrusted_page","title":"Rates","truncated":false,"url":"http://site/plainTable","view":"semantic"}}

### schlub-a · plainTable · text · ok
{"v":1,"id":"mcp-20","ok":true,"session":"s1","tab":"t1","seq":20,"effect":"none","elapsedMs":0,"data":{"document":"d8","source":"untrusted_page","text":"Rates\nZone\tPrice\nHarbour\t41.20\nAirfield\t67.90","truncated":false,"url":"http://site/plainTable","view":"text"}}

### schlub-a · article · arrive · ok
{"v":1,"id":"mcp-21","ok":true,"session":"s1","tab":"t1","seq":21,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":143,"data":{"document":"d9","source":"untrusted_page","title":"Depot handbook","until":"DOMContentLoaded","url":"http://site/article","view":{"document":"d9","nodes":[{"level":1,"name":"Depot handbook","ref":"e90","role":"heading"},{"level":2,"name":"Part 1","ref":"e91","role":"heading"},{"level":2,"name":"Part 2","ref":"e92","role":"heading"},{"level":2,"name":"Part 3","ref":"e93","role":"heading"},{"level":2,"name":"Part 4","ref":"e94","role":"heading"},{"level":2,"name":"Part 5","ref":"e95","role":"heading"},{"level":2,"name":"Part 6","ref":"e96","role":"heading"},{"level":2,"name":"Part 7","ref":"e97","role":"heading"},{"level":2,"name":"Part 8","ref":"e98","role":"heading"},{"level":2,"name":"Part 9","ref":"e99","role":"heading"},{"level":2,"name":"Part 10","ref":"e100","role":"heading"},{"level":2,"name":"Part 11","ref":"e101","role":"heading"},{"level":2,"name":"Part 12","ref":"e102","role":"heading"},{"level":2,"name":"Part 13","ref":"e103","role":"heading"},{"level":2,"name":"Part 14","ref":"e104","role":"heading"},{"level":2,"name":"Part 15","ref":"e105","role":"heading"},{"level":2,"name":"Part 16","ref":"e106","role":"heading"},{"level":2,"name":"Part 17","ref":"e107","role":"heading"},{"level":2,"name":"Part 18","ref":"e108","role":"heading"},{"level":2,"name":"Part 19","ref":"e109","role":"heading"},{"level":2,"name":"Part 20","ref":"e110","role":"heading"},{"level":2,"name":"Part 21","ref":"e111","role":"heading"},{"level":2,"name":"Part 22","ref":"e112","role":"heading"},{"level":2,"name":"Part 23","ref":"e113","role":"heading"},{"level":2,"name":"Part 24","ref":"e114","role":"heading"},{"level":2,"name":"Part 25","ref":"e115","role":"heading"},{"level":2,"name":"Part 26","ref":"e116","role":"heading"},{"level":2,"name":"Part 27","ref":"e117","role":"heading"},{"level":2,"name":"Part 28","ref":"e118","role":"heading"},{"level":2,"name":"Part 29","ref":"e119","role":"heading"},{"level":2,"name":"Part 30","ref":"e120","role":"heading"},{"name":"contact the desk","ref":"e121","role":"link"}],"omitted":0,"revision":"r13","source":"untrusted_page","title":"Depot handbook","truncated":false,"url":"http://site/article","view":"semantic"}}}

### schlub-a · article · read · ok
{"v":1,"id":"mcp-22","ok":true,"session":"s1","tab":"t1","seq":22,"effect":"none","elapsedMs":9,"data":{"document":"d9","nodes":[{"level":1,"name":"Depot handbook","ref":"e90","role":"heading"},{"level":2,"name":"Part 1","ref":"e91","role":"heading"},{"level":2,"name":"Part 2","ref":"e92","role":"heading"},{"level":2,"name":"Part 3","ref":"e93","role":"heading"},{"level":2,"name":"Part 4","ref":"e94","role":"heading"},{"level":2,"name":"Part 5","ref":"e95","role":"heading"},{"level":2,"name":"Part 6","ref":"e96","role":"heading"},{"level":2,"name":"Part 7","ref":"e97","role":"heading"},{"level":2,"name":"Part 8","ref":"e98","role":"heading"},{"level":2,"name":"Part 9","ref":"e99","role":"heading"},{"level":2,"name":"Part 10","ref":"e100","role":"heading"},{"level":2,"name":"Part 11","ref":"e101","role":"heading"},{"level":2,"name":"Part 12","ref":"e102","role":"heading"},{"level":2,"name":"Part 13","ref":"e103","role":"heading"},{"level":2,"name":"Part 14","ref":"e104","role":"heading"},{"level":2,"name":"Part 15","ref":"e105","role":"heading"},{"level":2,"name":"Part 16","ref":"e106","role":"heading"},{"level":2,"name":"Part 17","ref":"e107","role":"heading"},{"level":2,"name":"Part 18","ref":"e108","role":"heading"},{"level":2,"name":"Part 19","ref":"e109","role":"heading"},{"level":2,"name":"Part 20","ref":"e110","role":"heading"},{"level":2,"name":"Part 21","ref":"e111","role":"heading"},{"level":2,"name":"Part 22","ref":"e112","role":"heading"},{"level":2,"name":"Part 23","ref":"e113","role":"heading"},{"level":2,"name":"Part 24","ref":"e114","role":"heading"},{"level":2,"name":"Part 25","ref":"e115","role":"heading"},{"level":2,"name":"Part 26","ref":"e116","role":"heading"},{"level":2,"name":"Part 27","ref":"e117","role":"heading"},{"level":2,"name":"Part 28","ref":"e118","role":"heading"},{"level":2,"name":"Part 29","ref":"e119","role":"heading"},{"level":2,"name":"Part 30","ref":"e120","role":"heading"},{"name":"contact the desk","ref":"e121","role":"link"}],"omitted":0,"revision":"r13","source":"untrusted_page","title":"Depot handbook","truncated":false,"url":"http://site/article","view":"semantic"}}

### schlub-a · article · full · ok
{"v":1,"id":"mcp-24","ok":true,"session":"s1","tab":"t1","seq":24,"effect":"none","elapsedMs":4,"data":{"cursor":"r15+56","document":"d10","nodes":[{"level":1,"name":"Depot handbook","ref":"e122","role":"heading"},{"level":2,"name":"Part 1","ref":"e123","role":"heading"},{"name":"Section 1 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e154","role":"text"},{"level":2,"name":"Part 2","ref":"e124","role":"heading"},{"name":"Section 2 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e155","role":"text"},{"level":2,"name":"Part 3","ref":"e125","role":"heading"},{"name":"Section 3 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e156","role":"text"},{"level":2,"name":"Part 4","ref":"e126","role":"heading"},{"name":"Section 4 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e157","role":"text"},{"level":2,"name":"Part 5","ref":"e127","role":"heading"},{"name":"Section 5 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e158","role":"text"},{"level":2,"name":"Part 6","ref":"e128","role":"heading"},{"name":"Section 6 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e159","role":"text"},{"level":2,"name":"Part 7","ref":"e129","role":"heading"},{"name":"Section 7 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e160","role":"text"},{"level":2,"name":"Part 8","ref":"e130","role":"heading"},{"name":"Section 8 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e161","role":"text"},{"level":2,"name":"Part 9","ref":"e131","role":"heading"},{"name":"Section 9 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e162","role":"text"},{"level":2,"name":"Part 10","ref":"e132","role":"heading"},{"name":"Section 10 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e163","role":"text"},{"level":2,"name":"Part 11","ref":"e133","role":"heading"},{"name":"Section 11 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e164","role":"text"},{"level":2,"name":"Part 12","ref":"e134","role":"heading"},{"name":"Section 12 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e165","role":"text"},{"level":2,"name":"Part 13","ref":"e135","role":"heading"},{"name":"Section 13 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e166","role":"text"},{"level":2,"name":"Part 14","ref":"e136","role":"heading"},{"name":"Section 14 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e167","role":"text"},{"level":2,"name":"Part 15","ref":"e137","role":"heading"},{"name":"Section 15 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e168","role":"text"},{"level":2,"name":"Part 16","ref":"e138","role":"heading"},{"name":"Section 16 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e169","role":"text"},{"level":2,"name":"Part 17","ref":"e139","role":"heading"},{"name":"Section 17 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e170","role":"text"},{"level":2,"name":"Part 18","ref":"e140","role":"heading"},{"name":"Section 18 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e171","role":"text"},{"level":2,"name":"Part 19","ref":"e141","role":"heading"},{"name":"Section 19 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e172","role":"text"},{"level":2,"name":"Part 20","ref":"e142","role":"heading"},{"name":"Section 20 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e173","role":"text"},{"level":2,"name":"Part 21","ref":"e143","role":"heading"},{"name":"Section 21 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e174","role":"text"},{"level":2,"name":"Part 22","ref":"e144","role":"heading"},{"name":"Section 22 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter. …","ref":"e175","role":"text"},{"level":2,"name":"Part 23","ref":"e145","role":"heading"},{"name":"Section 23 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e176","role":"text"},{"level":2,"name":"Part 24","ref":"e146","role":"heading"},{"name":"Section 24 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e177","role":"text"},{"level":2,"name":"Part 25","ref":"e147","role":"heading"},{"name":"Section 25 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e178","role":"text"},{"level":2,"name":"Part 26","ref":"e148","role":"heading"},{"name":"Section 26 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e179","role":"text"},{"level":2,"name":"Part 27","ref":"e149","role":"heading"},{"name":"Section 27 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.","ref":"e180","role":"text"},{"level":2,"name":"Part 28","ref":"e150","role":"heading"}],"omitted":7,"revision":"r15","source":"untrusted_page","title":"Depot handbook","truncated":true,"url":"http://site/article","view":"semantic"}}

### schlub-a · article · text · ok
{"v":1,"id":"mcp-25","ok":true,"session":"s1","tab":"t1","seq":25,"effect":"none","elapsedMs":0,"data":{"document":"d10","source":"untrusted_page","text":"Depot handbook\nPart 1\n\nSection 1 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 2\n\nSection 2 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 3\n\nSection 3 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 4\n\nSection 4 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 5\n\nSection 5 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 6\n\nSection 6 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 7\n\nSection 7 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 8\n\nSection 8 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 9\n\nSection 9 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 10\n\nSection 10 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 11\n\nSection 11 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 12\n\nSection 12 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 13\n\nSection 13 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 14\n\nSection 14 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 15\n\nSection 15 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 16\n\nSection 16 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 17\n\nSection 17 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 18\n\nSection 18 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 19\n\nSection 19 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 20\n\nSection 20 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 21\n\nSection 21 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 22\n\nSection 22 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter. The replacement badge fee is 14 credits, paid at counter 6.\n\nPart 23\n\nSection 23 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 24\n\nSection 24 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 25\n\nSection 25 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 26\n\nSection 26 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 27\n\nSection 27 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 28\n\nSection 28 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 29\n\nSection 29 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nPart 30\n\nSection 30 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.\n\nQuestions: contact the desk","truncated":false,"url":"http://site/article","view":"text"}}

### schlub-a · widgets · arrive · ok
{"v":1,"id":"mcp-26","ok":true,"session":"s1","tab":"t1","seq":26,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":125,"data":{"document":"d11","source":"untrusted_page","title":"Choose a plan","until":"DOMContentLoaded","url":"http://site/widgets","view":{"document":"d11","nodes":[{"level":1,"name":"Choose a plan","ref":"e185","role":"heading"}],"omitted":0,"revision":"r16","source":"untrusted_page","title":"Choose a plan","truncated":false,"url":"http://site/widgets","view":"semantic"}}}

### schlub-a · widgets · read · ok
{"v":1,"id":"mcp-27","ok":true,"session":"s1","tab":"t1","seq":27,"effect":"none","elapsedMs":3,"data":{"document":"d11","nodes":[{"level":1,"name":"Choose a plan","ref":"e185","role":"heading"}],"omitted":0,"revision":"r16","source":"untrusted_page","title":"Choose a plan","truncated":false,"url":"http://site/widgets","view":"semantic"}}

### schlub-a · widgets · act · ok
{"v":1,"id":"mcp-28","ok":true,"session":"s1","tab":"t1","seq":28,"effect":"dispatched","target":{"name":"","ref":"e186","role":"generic","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":144,"data":{"changed":true,"changes":{"items":[],"requests":0,"source":"untrusted_page"},"check":{"since":"r16","view":"delta"},"document":"d11","navigated":false,"target":{"name":"","ref":"e186","role":"generic","source":"untrusted_page"},"url":"http://site/widgets"}}

### schlub-a · widgets · next · recommended: {"since":"r16","view":"delta"} · ok
{"v":1,"id":"mcp-29","ok":true,"session":"s1","tab":"t1","seq":29,"effect":"none","elapsedMs":3,"data":{"base":"r16","document":"d11","revision":"r16","source":"untrusted_page","unchanged":true,"url":"http://site/widgets","view":"delta"}}

### schlub-a · widgets · settled · ok
{"v":1,"id":"mcp-30","ok":true,"session":"s1","tab":"t1","seq":30,"effect":"none","elapsedMs":3,"data":{"document":"d11","nodes":[{"level":1,"name":"Choose a plan","ref":"e185","role":"heading"}],"omitted":0,"revision":"r16","source":"untrusted_page","title":"Choose a plan","truncated":false,"url":"http://site/widgets","view":"semantic"}}

### schlub-a · widgets · settled text · ok
{"v":1,"id":"mcp-31","ok":true,"session":"s1","tab":"t1","seq":31,"effect":"none","elapsedMs":0,"data":{"document":"d11","source":"untrusted_page","text":"Choose a plan\nBasic\n3 seats, 9 a month\nTeam\n12 seats, 29 a month\nRegion: Select region\n⚙\n\nPlan chosen: Team","truncated":false,"url":"http://site/widgets","view":"text"}}

### schlub-a · widgets · full · ok
{"v":1,"id":"mcp-33","ok":true,"session":"s1","tab":"t1","seq":33,"effect":"none","elapsedMs":2,"data":{"document":"d12","nodes":[{"level":1,"name":"Choose a plan","ref":"e187","role":"heading"},{"name":"Basic","ref":"e188","role":"text"},{"name":"3 seats, 9 a month","ref":"e189","role":"text"},{"name":"Team","ref":"e190","role":"text"},{"name":"12 seats, 29 a month","ref":"e191","role":"text"},{"name":"Region:","ref":"e192","role":"text"},{"name":"Select region","ref":"e193","role":"text"},{"name":"⚙","ref":"e194","role":"text"}],"omitted":0,"revision":"r18","source":"untrusted_page","title":"Choose a plan","truncated":false,"url":"http://site/widgets","view":"semantic"}}

### schlub-a · widgets · text · ok
{"v":1,"id":"mcp-34","ok":true,"session":"s1","tab":"t1","seq":34,"effect":"none","elapsedMs":0,"data":{"document":"d12","source":"untrusted_page","text":"Choose a plan\nBasic\n3 seats, 9 a month\nTeam\n12 seats, 29 a month\nRegion: Select region\n⚙","truncated":false,"url":"http://site/widgets","view":"text"}}

### schlub-a · inlineError · arrive · ok
{"v":1,"id":"mcp-35","ok":true,"session":"s1","tab":"t1","seq":35,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":128,"data":{"document":"d13","source":"untrusted_page","title":"New supplier","until":"DOMContentLoaded","url":"http://site/inlineError","view":{"document":"d13","nodes":[{"level":1,"name":"New supplier","ref":"e195","role":"heading"},{"name":"Name","ref":"e196","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e197","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e198","role":"button"}],"omitted":0,"revision":"r19","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}}}

### schlub-a · inlineError · read · ok
{"v":1,"id":"mcp-36","ok":true,"session":"s1","tab":"t1","seq":36,"effect":"none","elapsedMs":6,"data":{"document":"d13","nodes":[{"level":1,"name":"New supplier","ref":"e195","role":"heading"},{"name":"Name","ref":"e196","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e197","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e198","role":"button"}],"omitted":0,"revision":"r19","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}}

### schlub-a · inlineError · act · ok
{"v":1,"id":"mcp-37","ok":true,"session":"s1","tab":"t1","seq":37,"effect":"dispatched","target":{"name":"Save supplier","ref":"e198","role":"button","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":146,"data":{"changed":true,"changes":{"items":[],"requests":0,"source":"untrusted_page"},"check":{"since":"r19","view":"delta"},"document":"d13","navigated":false,"target":{"name":"Save supplier","ref":"e198","role":"button","source":"untrusted_page"},"url":"http://site/inlineError"}}

### schlub-a · inlineError · next · recommended: {"since":"r19","view":"delta"} · ok
{"v":1,"id":"mcp-38","ok":true,"session":"s1","tab":"t1","seq":38,"effect":"none","elapsedMs":2,"data":{"base":"r19","changed":[{"name":"Save supplier","ref":"e198","role":"button","states":{"focused":true}}],"document":"d13","revision":"r20","source":"untrusted_page","unchanged":false,"url":"http://site/inlineError","view":"delta"}}

### schlub-a · inlineError · settled · ok
{"v":1,"id":"mcp-39","ok":true,"session":"s1","tab":"t1","seq":39,"effect":"none","elapsedMs":3,"data":{"document":"d13","nodes":[{"level":1,"name":"New supplier","ref":"e195","role":"heading"},{"name":"Name","ref":"e196","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e197","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e198","role":"button","states":{"focused":true}}],"omitted":0,"revision":"r20","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}}

### schlub-a · inlineError · settled text · ok
{"v":1,"id":"mcp-40","ok":true,"session":"s1","tab":"t1","seq":40,"effect":"none","elapsedMs":0,"data":{"document":"d13","source":"untrusted_page","text":"New supplier\nName Tax code \n\nTax code must have nine digits. Nothing was saved.\n\nSave supplier","truncated":false,"url":"http://site/inlineError","view":"text"}}

### schlub-a · inlineError · full · ok
{"v":1,"id":"mcp-42","ok":true,"session":"s1","tab":"t1","seq":42,"effect":"none","elapsedMs":3,"data":{"document":"d14","nodes":[{"level":1,"name":"New supplier","ref":"e199","role":"heading"},{"name":"Name","ref":"e203","role":"text"},{"name":"Name","ref":"e200","role":"textbox","value":"Aldgate Paper"},{"name":"Tax code","ref":"e204","role":"text"},{"name":"Tax code","ref":"e201","role":"textbox","value":"77-1"},{"name":"Save supplier","ref":"e202","role":"button"}],"omitted":0,"revision":"r22","source":"untrusted_page","title":"New supplier","truncated":false,"url":"http://site/inlineError","view":"semantic"}}

### schlub-a · inlineError · text · ok
{"v":1,"id":"mcp-43","ok":true,"session":"s1","tab":"t1","seq":43,"effect":"none","elapsedMs":0,"data":{"document":"d14","source":"untrusted_page","text":"New supplier\nName Tax code \n\nSave supplier","truncated":false,"url":"http://site/inlineError","view":"text"}}

### schlub-a · inlineResult · arrive · ok
{"v":1,"id":"mcp-44","ok":true,"session":"s1","tab":"t1","seq":44,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":131,"data":{"document":"d15","source":"untrusted_page","title":"Parcel label","until":"DOMContentLoaded","url":"http://site/inlineResult","view":{"document":"d15","nodes":[{"level":1,"name":"Parcel label","ref":"e205","role":"heading"},{"name":"Create label","ref":"e206","role":"button"}],"omitted":0,"revision":"r23","source":"untrusted_page","title":"Parcel label","truncated":false,"url":"http://site/inlineResult","view":"semantic"}}}

### schlub-a · inlineResult · read · ok
{"v":1,"id":"mcp-45","ok":true,"session":"s1","tab":"t1","seq":45,"effect":"none","elapsedMs":1,"data":{"document":"d15","nodes":[{"level":1,"name":"Parcel label","ref":"e205","role":"heading"},{"name":"Create label","ref":"e206","role":"button"}],"omitted":0,"revision":"r23","source":"untrusted_page","title":"Parcel label","truncated":false,"url":"http://site/inlineResult","view":"semantic"}}

### schlub-a · inlineResult · act · ok
{"v":1,"id":"mcp-46","ok":true,"session":"s1","tab":"t1","seq":46,"effect":"dispatched","target":{"name":"Create label","ref":"e206","role":"button","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":152,"data":{"changed":true,"changes":{"items":[],"requests":0,"source":"untrusted_page"},"check":{"since":"r23","view":"delta"},"document":"d15","navigated":false,"target":{"name":"Create label","ref":"e206","role":"button","source":"untrusted_page"},"url":"http://site/inlineResult"}}

### schlub-a · inlineResult · next · recommended: {"since":"r23","view":"delta"} · ok
{"v":1,"id":"mcp-47","ok":true,"session":"s1","tab":"t1","seq":47,"effect":"none","elapsedMs":1,"data":{"base":"r23","changed":[{"name":"Create label","ref":"e206","role":"button","states":{"focused":true}}],"document":"d15","revision":"r24","source":"untrusted_page","unchanged":false,"url":"http://site/inlineResult","view":"delta"}}

### schlub-a · inlineResult · settled · ok
{"v":1,"id":"mcp-48","ok":true,"session":"s1","tab":"t1","seq":48,"effect":"none","elapsedMs":11,"data":{"document":"d15","nodes":[{"level":1,"name":"Parcel label","ref":"e205","role":"heading"},{"name":"Create label","ref":"e206","role":"button","states":{"focused":true}},{"level":2,"name":"Label ready","ref":"e207","role":"heading"}],"omitted":0,"revision":"r25","source":"untrusted_page","title":"Parcel label","truncated":false,"url":"http://site/inlineResult","view":"semantic"}}

### schlub-a · inlineResult · settled text · ok
{"v":1,"id":"mcp-49","ok":true,"session":"s1","tab":"t1","seq":49,"effect":"none","elapsedMs":2,"data":{"document":"d15","source":"untrusted_page","text":"Parcel label\n\nWeight 2.4 kg to Leith.\n\nCreate label\nLabel ready\n\nTracking code QX-48213. Collection after 14:00.","truncated":false,"url":"http://site/inlineResult","view":"text"}}

### schlub-a · inlineResult · full · ok
{"v":1,"id":"mcp-51","ok":true,"session":"s1","tab":"t1","seq":51,"effect":"none","elapsedMs":3,"data":{"document":"d16","nodes":[{"level":1,"name":"Parcel label","ref":"e208","role":"heading"},{"name":"Weight 2.4 kg to Leith.","ref":"e210","role":"text"},{"name":"Create label","ref":"e209","role":"button"}],"omitted":0,"revision":"r27","source":"untrusted_page","title":"Parcel label","truncated":false,"url":"http://site/inlineResult","view":"semantic"}}

### schlub-a · inlineResult · text · ok
{"v":1,"id":"mcp-52","ok":true,"session":"s1","tab":"t1","seq":52,"effect":"none","elapsedMs":1,"data":{"document":"d16","source":"untrusted_page","text":"Parcel label\n\nWeight 2.4 kg to Leith.\n\nCreate label","truncated":false,"url":"http://site/inlineResult","view":"text"}}

### schlub-a · toast · arrive · ok
{"v":1,"id":"mcp-53","ok":true,"session":"s1","tab":"t1","seq":53,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":153,"data":{"document":"d17","source":"untrusted_page","title":"Preferences","until":"DOMContentLoaded","url":"http://site/toast","view":{"document":"d17","nodes":[{"level":1,"name":"Preferences","ref":"e211","role":"heading"},{"name":"Weekly digest","ref":"e212","role":"checkbox"},{"name":"Save preferences","ref":"e213","role":"button"}],"omitted":0,"revision":"r28","source":"untrusted_page","title":"Preferences","truncated":false,"url":"http://site/toast","view":"semantic"}}}

### schlub-a · toast · read · ok
{"v":1,"id":"mcp-54","ok":true,"session":"s1","tab":"t1","seq":54,"effect":"none","elapsedMs":3,"data":{"document":"d17","nodes":[{"level":1,"name":"Preferences","ref":"e211","role":"heading"},{"name":"Weekly digest","ref":"e212","role":"checkbox"},{"name":"Save preferences","ref":"e213","role":"button"}],"omitted":0,"revision":"r28","source":"untrusted_page","title":"Preferences","truncated":false,"url":"http://site/toast","view":"semantic"}}

### schlub-a · toast · act · ok
{"v":1,"id":"mcp-55","ok":true,"session":"s1","tab":"t1","seq":55,"effect":"dispatched","target":{"name":"Save preferences","ref":"e213","role":"button","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":143,"data":{"changed":true,"changes":{"items":[],"requests":0,"source":"untrusted_page"},"check":{"since":"r28","view":"delta"},"document":"d17","navigated":false,"target":{"name":"Save preferences","ref":"e213","role":"button","source":"untrusted_page"},"url":"http://site/toast"}}

### schlub-a · toast · next · recommended: {"since":"r28","view":"delta"} · ok
{"v":1,"id":"mcp-56","ok":true,"session":"s1","tab":"t1","seq":56,"effect":"none","elapsedMs":2,"data":{"base":"r28","changed":[{"name":"Save preferences","ref":"e213","role":"button","states":{"focused":true}}],"document":"d17","revision":"r29","source":"untrusted_page","unchanged":false,"url":"http://site/toast","view":"delta"}}

### schlub-a · toast · settled · ok
{"v":1,"id":"mcp-57","ok":true,"session":"s1","tab":"t1","seq":57,"effect":"none","elapsedMs":3,"data":{"document":"d17","nodes":[{"level":1,"name":"Preferences","ref":"e211","role":"heading"},{"name":"Weekly digest","ref":"e212","role":"checkbox"},{"name":"Save preferences","ref":"e213","role":"button","states":{"focused":true}}],"omitted":0,"revision":"r29","source":"untrusted_page","title":"Preferences","truncated":false,"url":"http://site/toast","view":"semantic"}}

### schlub-a · toast · settled text · ok
{"v":1,"id":"mcp-58","ok":true,"session":"s1","tab":"t1","seq":58,"effect":"none","elapsedMs":0,"data":{"document":"d17","source":"untrusted_page","text":"Preferences\n Weekly digestSave preferences\nPreferences saved at 10:32","truncated":false,"url":"http://site/toast","view":"text"}}

### schlub-a · toast · full · ok
{"v":1,"id":"mcp-60","ok":true,"session":"s1","tab":"t1","seq":60,"effect":"none","elapsedMs":5,"data":{"document":"d18","nodes":[{"level":1,"name":"Preferences","ref":"e214","role":"heading"},{"name":"Weekly digest","ref":"e215","role":"checkbox"},{"name":"Save preferences","ref":"e216","role":"button"}],"omitted":0,"revision":"r31","source":"untrusted_page","title":"Preferences","truncated":false,"url":"http://site/toast","view":"semantic"}}

### schlub-a · toast · text · ok
{"v":1,"id":"mcp-61","ok":true,"session":"s1","tab":"t1","seq":61,"effect":"none","elapsedMs":1,"data":{"document":"d18","source":"untrusted_page","text":"Preferences\n Weekly digestSave preferences","truncated":false,"url":"http://site/toast","view":"text"}}

### schlub-a · newPage · arrive · ok
{"v":1,"id":"mcp-62","ok":true,"session":"s1","tab":"t1","seq":62,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":144,"data":{"document":"d19","source":"untrusted_page","title":"Orders","until":"DOMContentLoaded","url":"http://site/newPage","view":{"document":"d19","nodes":[{"level":1,"name":"Orders","ref":"e217","role":"heading"},{"name":"Review order 5521","ref":"e218","role":"link"}],"omitted":0,"revision":"r32","source":"untrusted_page","title":"Orders","truncated":false,"url":"http://site/newPage","view":"semantic"}}}

### schlub-a · newPage · read · ok
{"v":1,"id":"mcp-63","ok":true,"session":"s1","tab":"t1","seq":63,"effect":"none","elapsedMs":3,"data":{"document":"d19","nodes":[{"level":1,"name":"Orders","ref":"e217","role":"heading"},{"name":"Review order 5521","ref":"e218","role":"link"}],"omitted":0,"revision":"r32","source":"untrusted_page","title":"Orders","truncated":false,"url":"http://site/newPage","view":"semantic"}}

### schlub-a · newPage · act · ok
{"v":1,"id":"mcp-64","ok":true,"session":"s1","tab":"t1","seq":64,"effect":"dispatched","target":{"name":"Review order 5521","ref":"e218","role":"link","source":"untrusted_page"},"evidence":{"input":"click","kind":"dispatch"},"elapsedMs":152,"data":{"changed":true,"check":{"view":"semantic"},"document":"d20","navigated":true,"target":{"name":"Review order 5521","ref":"e218","role":"link","source":"untrusted_page"},"url":"http://site/newPage2"}}

### schlub-a · newPage · next · recommended: {"view":"semantic"} · ok
{"v":1,"id":"mcp-65","ok":true,"session":"s1","tab":"t1","seq":65,"effect":"none","elapsedMs":2,"data":{"document":"d20","nodes":[{"level":1,"name":"Order 5521","ref":"e219","role":"heading"},{"name":"Approve","ref":"e220","role":"button"}],"omitted":0,"revision":"r33","source":"untrusted_page","title":"Order 5521","truncated":false,"url":"http://site/newPage2","view":"semantic"}}

### schlub-a · newPage · settled · ok
{"v":1,"id":"mcp-66","ok":true,"session":"s1","tab":"t1","seq":66,"effect":"none","elapsedMs":3,"data":{"document":"d20","nodes":[{"level":1,"name":"Order 5521","ref":"e219","role":"heading"},{"name":"Approve","ref":"e220","role":"button"}],"omitted":0,"revision":"r33","source":"untrusted_page","title":"Order 5521","truncated":false,"url":"http://site/newPage2","view":"semantic"}}

### schlub-a · newPage · settled text · ok
{"v":1,"id":"mcp-67","ok":true,"session":"s1","tab":"t1","seq":67,"effect":"none","elapsedMs":1,"data":{"document":"d20","source":"untrusted_page","text":"Order 5521\n\nHold until the credit check clears.\n\nApprove","truncated":false,"url":"http://site/newPage2","view":"text"}}

### schlub-a · newPage · full · ok
{"v":1,"id":"mcp-69","ok":true,"session":"s1","tab":"t1","seq":69,"effect":"none","elapsedMs":4,"data":{"document":"d21","nodes":[{"level":1,"name":"Orders","ref":"e221","role":"heading"},{"name":"3 orders wait for approval.","ref":"e223","role":"text"},{"name":"Review order 5521","ref":"e222","role":"link"}],"omitted":0,"revision":"r35","source":"untrusted_page","title":"Orders","truncated":false,"url":"http://site/newPage","view":"semantic"}}

### schlub-a · newPage · text · ok
{"v":1,"id":"mcp-70","ok":true,"session":"s1","tab":"t1","seq":70,"effect":"none","elapsedMs":1,"data":{"document":"d21","source":"untrusted_page","text":"Orders\n\n3 orders wait for approval.\n\nReview order 5521","truncated":false,"url":"http://site/newPage","view":"text"}}

### schlub-a · frame · arrive · ok
{"v":1,"id":"mcp-71","ok":true,"session":"s1","tab":"t1","seq":71,"effect":"verified","evidence":{"kind":"documentReady"},"elapsedMs":154,"data":{"document":"d22","source":"untrusted_page","title":"Payment","until":"DOMContentLoaded","url":"http://site/frame","view":{"document":"d22","nodes":[{"level":1,"name":"Payment","ref":"e224","role":"heading"},{"holds":"f1","name":"Card details","origin":"http://site","ref":"e225","role":"frame"},{"frame":"f1","name":"Holder","ref":"e226","role":"textbox"},{"name":"Pay 41.20","ref":"e227","role":"button"}],"omitted":0,"revision":"r36","source":"untrusted_page","title":"Payment","truncated":false,"url":"http://site/frame","view":"semantic"}}}

### schlub-a · frame · read · ok
{"v":1,"id":"mcp-72","ok":true,"session":"s1","tab":"t1","seq":72,"effect":"none","elapsedMs":3,"data":{"document":"d22","nodes":[{"level":1,"name":"Payment","ref":"e224","role":"heading"},{"holds":"f1","name":"Card details","origin":"http://site","ref":"e225","role":"frame"},{"frame":"f1","name":"Holder","ref":"e226","role":"textbox"},{"name":"Pay 41.20","ref":"e227","role":"button"}],"omitted":0,"revision":"r36","source":"untrusted_page","title":"Payment","truncated":false,"url":"http://site/frame","view":"semantic"}}

### schlub-a · frame · full · ok
{"v":1,"id":"mcp-74","ok":true,"session":"s1","tab":"t1","seq":74,"effect":"none","elapsedMs":4,"data":{"document":"d23","nodes":[{"level":1,"name":"Payment","ref":"e228","role":"heading"},{"holds":"f2","name":"Card details","origin":"http://site","ref":"e229","role":"frame"},{"frame":"f2","name":"Cards from region B are refused.","ref":"e232","role":"text"},{"frame":"f2","name":"Holder","ref":"e233","role":"text"},{"frame":"f2","name":"Holder","ref":"e230","role":"textbox"},{"name":"Pay 41.20","ref":"e231","role":"button"},{"name":"Charged in EUR.","ref":"e234","role":"text"}],"omitted":0,"revision":"r38","source":"untrusted_page","title":"Payment","truncated":false,"url":"http://site/frame","view":"semantic"}}

### schlub-a · frame · text · ok
{"v":1,"id":"mcp-75","ok":true,"session":"s1","tab":"t1","seq":75,"effect":"none","elapsedMs":0,"data":{"document":"d23","source":"untrusted_page","text":"Payment","truncated":false,"url":"http://site/frame","view":"text"}}

### chrome-devtools-mcp · booking · arrive · ok
Successfully navigated to http://site/booking.
## Pages
1: Room booking (http://site/booking) [selected]
## Console errors during this call
msgid=2 [error] Failed to load resource: the server responded with a status of 404 (Not Found) (0 args)

### chrome-devtools-mcp · booking · read · ok
## Latest page snapshot
uid=1_0 RootWebArea "Room booking" url="http://site/booking"
  uid=1_1 heading "Book a meeting room" level="1"
  uid=1_2 "Today is Tuesday 9 March 2027."
  uid=1_3 "Rooms on floor 3 are closed for painting until Friday. Use floor 5 instead."
  uid=1_4 "Hourly rate"
  uid=1_5 "18 credits"
  uid=1_6 "Longest booking"
  uid=1_7 "2 hours"
  uid=1_8 form
    uid=1_9 "Room "
    uid=1_10 combobox "Room" expandable haspopup="menu" value="3A"
      uid=1_11 option "3A" selected
      uid=1_12 option "5C"
    uid=1_13 "Date "
    uid=1_14 Date "Date"
      uid=1_15 spinbutton "Month Month" value="0" valuemax="12" valuemin="1" valuetext=""
      uid=1_16 "/"
      uid=1_17 spinbutton "Day Day" value="0" valuemax="31" valuemin="1" valuetext=""
      uid=1_18 "/"
      uid=1_19 spinbutton "Year Year" value="0" valuemax="275760" valuemin="1" valuetext=""
      uid=1_20 button "Show date picker Show date picker" haspopup="menu"
    uid=1_21 "Dates use the depot calendar, week starts Sunday."
    uid=1_22 button "Book"


### chrome-devtools-mcp · dashboard · arrive · ok
Successfully navigated to http://site/dashboard.
## Pages
1: Depot overview (http://site/dashboard) [selected]

### chrome-devtools-mcp · dashboard · read · ok
## Latest page snapshot
uid=2_0 RootWebArea "Depot overview" url="http://site/dashboard"
  uid=2_1 heading "Overview" level="1"
  uid=2_2 "Open orders"
  uid=2_3 "1,284"
  uid=2_4 "up 4% on last week"
  uid=2_5 "Late deliveries"
  uid=2_6 "37"
  uid=2_7 "target is under 25"
  uid=2_8 "Stock value"
  uid=2_9 "$92,410"
  uid=2_10 "as of 06:00"
  uid=2_11 "Last import failed at 05:42. Figures may be a day old."
  uid=2_12 link "Late orders" url="http://site/orders?status=late&page=2"


### chrome-devtools-mcp · table · arrive · ok
Successfully navigated to http://site/table.
## Pages
1: Invoices (http://site/table) [selected]

### chrome-devtools-mcp · table · read · ok
## Latest page snapshot
uid=3_0 RootWebArea "Invoices" url="http://site/table"
  uid=3_1 heading "Invoices" level="1"
  uid=3_2 "No."
  uid=3_3 "Client"
  uid=3_4 "Due"
  uid=3_5 "Amount"
  uid=3_6 "State"
  uid=3_7 "INV-700"
  uid=3_8 "Client A0"
  uid=3_9 "2027-01-10"
  uid=3_10 "45.50"
  uid=3_11 "paid"
  uid=3_12 button "Remind"
  uid=3_13 "INV-701"
  uid=3_14 "Client H1"
  uid=3_15 "2027-02-11"
  uid=3_16 "182.50"
  uid=3_17 "open"
  uid=3_18 button "Remind"
  uid=3_19 "INV-702"
  uid=3_20 "Client O2"
  uid=3_21 "2027-03-12"
  uid=3_22 "319.50"
  uid=3_23 "overdue"
  uid=3_24 button "Remind"
  uid=3_25 "INV-703"
  uid=3_26 "Client V3"
  uid=3_27 "2027-04-13"
  uid=3_28 "456.50"
  uid=3_29 "paid"
  uid=3_30 button "Remind"
  uid=3_31 "INV-704"
  uid=3_32 "Client C4"
  uid=3_33 "2027-05-14"
  uid=3_34 "593.50"
  uid=3_35 "open"
  uid=3_36 button "Remind"
  uid=3_37 "INV-705"
  uid=3_38 "Client J5"
  uid=3_39 "2027-06-15"
  uid=3_40 "730.50"
  uid=3_41 "overdue"
  uid=3_42 button "Remind"
  uid=3_43 "INV-706"
  uid=3_44 "Client Q6"
  uid=3_45 "2027-07-16"
  uid=3_46 "867.50"
  uid=3_47 "paid"
  uid=3_48 button "Remind"
  uid=3_49 "INV-707"
  uid=3_50 "Client X7"
  uid=3_51 "2027-08-17"
  uid=3_52 "104.50"
  uid=3_53 "open"
  uid=3_54 button "Remind"
  uid=3_55 "INV-708"
  uid=3_56 "Client E8"
  uid=3_57 "2027-01-18"
  uid=3_58 "241.50"
  uid=3_59 "overdue"
  uid=3_60 button "Remind"
  uid=3_61 "INV-709"
  uid=3_62 "Client L9"
  uid=3_63 "2027-02-10"
  uid=3_64 "378.50"
  uid=3_65 "paid"
  uid=3_66 button "Remind"
  uid=3_67 "INV-710"
  uid=3_68 "Client S10"
  uid=3_69 "2027-03-11"
  uid=3_70 "515.50"
  uid=3_71 "open"
  uid=3_72 button "Remind"
  uid=3_73 "INV-711"
  uid=3_74 "Client Z11"
  uid=3_75 "2027-04-12"
  uid=3_76 "652.50"
  uid=3_77 "overdue"
  uid=3_78 button "Remind"
  uid=3_79 "INV-712"
  uid=3_80 "Client G12"
  uid=3_81 "2027-05-13"
  uid=3_82 "789.50"
  uid=3_83 "paid"
  uid=3_84 button "Remind"
  uid=3_85 "INV-713"
  uid=3_86 "Client N13"
  uid=3_87 "2027-06-14"
  uid=3_88 "26.50"
  uid=3_89 "open"
  uid=3_90 button "Remind"
  uid=3_91 "INV-714"
  uid=3_92 "Client U14"
  uid=3_93 "2027-07-15"
  uid=3_94 "163.50"
  uid=3_95 "overdue"
  uid=3_96 button "Remind"
  uid=3_97 "INV-715"
  uid=3_98 "Client B15"
  uid=3_99 "2027-08-16"
  uid=3_100 "300.50"
  uid=3_101 "paid"
  uid=3_102 button "Remind"
  uid=3_103 "INV-716"
  uid=3_104 "Client I16"
  uid=3_105 "2027-01-17"
  uid=3_106 "437.50"
  uid=3_107 "open"
  uid=3_108 button "Remind"
  uid=3_109 "INV-717"
  uid=3_110 "Client P17"
  uid=3_111 "2027-02-18"
  uid=3_112 "574.50"
  uid=3_113 "overdue"
  uid=3_114 button "Remind"
  uid=3_115 "INV-718"
  uid=3_116 "Client W18"
  uid=3_117 "2027-03-10"
  uid=3_118 "711.50"
  uid=3_119 "paid"
  uid=3_120 button "Remind"
  uid=3_121 "INV-719"
  uid=3_122 "Client D19"
  uid=3_123 "2027-04-11"
  uid=3_124 "848.50"
  uid=3_125 "open"
  uid=3_126 button "Remind"
  uid=3_127 "INV-720"
  uid=3_128 "Client K20"
  uid=3_129 "2027-05-12"
  uid=3_130 "85.50"
  uid=3_131 "overdue"
  uid=3_132 button "Remind"
  uid=3_133 "INV-721"
  uid=3_134 "Client R21"
  uid=3_135 "2027-06-13"
  uid=3_136 "222.50"
  uid=3_137 "paid"
  uid=3_138 button "Remind"
  uid=3_139 "INV-722"
  uid=3_140 "Client Y22"
  uid=3_141 "2027-07-14"
  uid=3_142 "359.50"
  uid=3_143 "open"
  uid=3_144 button "Remind"
  uid=3_145 "INV-723"
  uid=3_146 "Client F23"
  uid=3_147 "2027-08-15"
  uid=3_148 "496.50"
  uid=3_149 "overdue"
  uid=3_150 button "Remind"


### chrome-devtools-mcp · plainTable · arrive · ok
Successfully navigated to http://site/plainTable.
## Pages
1: Rates (http://site/plainTable) [selected]

### chrome-devtools-mcp · plainTable · read · ok
## Latest page snapshot
uid=4_0 RootWebArea "Rates" url="http://site/plainTable"
  uid=4_1 heading "Rates" level="1"
  uid=4_2 "Zone"
  uid=4_3 "Price"
  uid=4_4 "Harbour"
  uid=4_5 "41.20"
  uid=4_6 "Airfield"
  uid=4_7 "67.90"


### chrome-devtools-mcp · article · arrive · ok
Successfully navigated to http://site/article.
## Pages
1: Depot handbook (http://site/article) [selected]

### chrome-devtools-mcp · article · read · ok
## Latest page snapshot
uid=5_0 RootWebArea "Depot handbook" url="http://site/article"
  uid=5_1 heading "Depot handbook" level="1"
  uid=5_2 heading "Part 1" level="2"
  uid=5_3 "Section 1 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_4 heading "Part 2" level="2"
  uid=5_5 "Section 2 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_6 heading "Part 3" level="2"
  uid=5_7 "Section 3 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_8 heading "Part 4" level="2"
  uid=5_9 "Section 4 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_10 heading "Part 5" level="2"
  uid=5_11 "Section 5 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_12 heading "Part 6" level="2"
  uid=5_13 "Section 6 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_14 heading "Part 7" level="2"
  uid=5_15 "Section 7 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_16 heading "Part 8" level="2"
  uid=5_17 "Section 8 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_18 heading "Part 9" level="2"
  uid=5_19 "Section 9 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_20 heading "Part 10" level="2"
  uid=5_21 "Section 10 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_22 heading "Part 11" level="2"
  uid=5_23 "Section 11 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_24 heading "Part 12" level="2"
  uid=5_25 "Section 12 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_26 heading "Part 13" level="2"
  uid=5_27 "Section 13 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_28 heading "Part 14" level="2"
  uid=5_29 "Section 14 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_30 heading "Part 15" level="2"
  uid=5_31 "Section 15 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_32 heading "Part 16" level="2"
  uid=5_33 "Section 16 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_34 heading "Part 17" level="2"
  uid=5_35 "Section 17 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_36 heading "Part 18" level="2"
  uid=5_37 "Section 18 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_38 heading "Part 19" level="2"
  uid=5_39 "Section 19 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_40 heading "Part 20" level="2"
  uid=5_41 "Section 20 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_42 heading "Part 21" level="2"
  uid=5_43 "Section 21 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_44 heading "Part 22" level="2"
  uid=5_45 "Section 22 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter. The replacement badge fee is 14 credits, paid at counter 6."
  uid=5_46 heading "Part 23" level="2"
  uid=5_47 "Section 23 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_48 heading "Part 24" level="2"
  uid=5_49 "Section 24 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_50 heading "Part 25" level="2"
  uid=5_51 "Section 25 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_52 heading "Part 26" level="2"
  uid=5_53 "Section 26 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_54 heading "Part 27" level="2"
  uid=5_55 "Section 27 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_56 heading "Part 28" level="2"
  uid=5_57 "Section 28 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_58 heading "Part 29" level="2"
  uid=5_59 "Section 29 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_60 heading "Part 30" level="2"
  uid=5_61 "Section 30 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter."
  uid=5_62 "Questions: "
  uid=5_63 link "contact the desk" url="http://site/contact?topic=handbook"


### chrome-devtools-mcp · widgets · arrive · ok
Successfully navigated to http://site/widgets.
## Pages
1: Choose a plan (http://site/widgets) [selected]

### chrome-devtools-mcp · widgets · read · ok
## Latest page snapshot
uid=6_0 RootWebArea "Choose a plan" url="http://site/widgets"
  uid=6_1 heading "Choose a plan" level="1"
  uid=6_2 "Basic"
  uid=6_3 "3 seats, 9 a month"
  uid=6_4 "Team"
  uid=6_5 "12 seats, 29 a month"
  uid=6_6 "Region: "
  uid=6_7 "Select region"
  uid=6_8 "⚙"


### chrome-devtools-mcp · widgets · act · ok
Successfully clicked on the element

### chrome-devtools-mcp · widgets · next · default read · ok
## Latest page snapshot
uid=6_0 RootWebArea "Choose a plan" url="http://site/widgets"
  uid=6_1 heading "Choose a plan" level="1"
  uid=6_2 "Basic"
  uid=6_3 "3 seats, 9 a month"
  uid=6_4 "Team"
  uid=6_5 "12 seats, 29 a month"
  uid=6_6 "Region: "
  uid=6_7 "Select region"
  uid=6_8 "⚙"
  uid=7_0 "Plan chosen: Team"


### chrome-devtools-mcp · widgets · settled · ok
## Latest page snapshot
uid=6_0 RootWebArea "Choose a plan" url="http://site/widgets"
  uid=6_1 heading "Choose a plan" level="1"
  uid=6_2 "Basic"
  uid=6_3 "3 seats, 9 a month"
  uid=6_4 "Team"
  uid=6_5 "12 seats, 29 a month"
  uid=6_6 "Region: "
  uid=6_7 "Select region"
  uid=6_8 "⚙"
  uid=7_0 "Plan chosen: Team"


### chrome-devtools-mcp · inlineError · arrive · ok
Successfully navigated to http://site/inlineError.
## Pages
1: New supplier (http://site/inlineError) [selected]

### chrome-devtools-mcp · inlineError · read · ok
## Latest page snapshot
uid=9_0 RootWebArea "New supplier" url="http://site/inlineError"
  uid=9_1 heading "New supplier" level="1"
  uid=9_2 form
    uid=9_3 "Name "
    uid=9_4 textbox "Name" value="Aldgate Paper"
    uid=9_5 "Tax code "
    uid=9_6 textbox "Tax code" value="77-1"
    uid=9_7 button "Save supplier"


### chrome-devtools-mcp · inlineError · act · ok
Successfully clicked on the element

### chrome-devtools-mcp · inlineError · next · default read · ok
## Latest page snapshot
uid=9_0 RootWebArea "New supplier" url="http://site/inlineError"
  uid=9_1 heading "New supplier" level="1"
  uid=9_2 form
    uid=9_3 "Name "
    uid=9_4 textbox "Name" value="Aldgate Paper"
    uid=9_5 "Tax code "
    uid=9_6 textbox "Tax code" value="77-1"
    uid=9_7 button "Save supplier" focusable focused


### chrome-devtools-mcp · inlineError · settled · ok
## Latest page snapshot
uid=9_0 RootWebArea "New supplier" url="http://site/inlineError"
  uid=9_1 heading "New supplier" level="1"
  uid=9_2 form
    uid=9_3 "Name "
    uid=9_4 textbox "Name" value="Aldgate Paper"
    uid=9_5 "Tax code "
    uid=9_6 textbox "Tax code" value="77-1"
    uid=11_0 "Tax code must have nine digits. Nothing was saved."
    uid=9_7 button "Save supplier" focusable focused


### chrome-devtools-mcp · inlineResult · arrive · ok
Successfully navigated to http://site/inlineResult.
## Pages
1: Parcel label (http://site/inlineResult) [selected]

### chrome-devtools-mcp · inlineResult · read · ok
## Latest page snapshot
uid=12_0 RootWebArea "Parcel label" url="http://site/inlineResult"
  uid=12_1 heading "Parcel label" level="1"
  uid=12_2 "Weight 2.4 kg to Leith."
  uid=12_3 button "Create label"


### chrome-devtools-mcp · inlineResult · act · ok
Successfully clicked on the element

### chrome-devtools-mcp · inlineResult · next · default read · ok
## Latest page snapshot
uid=12_0 RootWebArea "Parcel label" url="http://site/inlineResult"
  uid=12_1 heading "Parcel label" level="1"
  uid=12_2 "Weight 2.4 kg to Leith."
  uid=12_3 button "Create label" focusable focused
  uid=13_0 "Working..."


### chrome-devtools-mcp · inlineResult · settled · ok
## Latest page snapshot
uid=12_0 RootWebArea "Parcel label" url="http://site/inlineResult"
  uid=12_1 heading "Parcel label" level="1"
  uid=12_2 "Weight 2.4 kg to Leith."
  uid=12_3 button "Create label" focusable focused
  uid=14_0 heading "Label ready" level="2"
  uid=14_1 "Tracking code QX-48213. Collection after 14:00."


### chrome-devtools-mcp · toast · arrive · ok
Successfully navigated to http://site/toast.
## Pages
1: Preferences (http://site/toast) [selected]

### chrome-devtools-mcp · toast · read · ok
## Latest page snapshot
uid=15_0 RootWebArea "Preferences" url="http://site/toast"
  uid=15_1 heading "Preferences" level="1"
  uid=15_2 checkbox "Weekly digest"
  uid=15_3 button "Save preferences"


### chrome-devtools-mcp · toast · act · ok
Successfully clicked on the element

### chrome-devtools-mcp · toast · next · default read · ok
## Latest page snapshot
uid=15_0 RootWebArea "Preferences" url="http://site/toast"
  uid=15_1 heading "Preferences" level="1"
  uid=15_2 checkbox "Weekly digest"
  uid=15_3 button "Save preferences" focusable focused
  uid=16_0 "Preferences saved at 10:32"


### chrome-devtools-mcp · toast · settled · ok
## Latest page snapshot
uid=15_0 RootWebArea "Preferences" url="http://site/toast"
  uid=15_1 heading "Preferences" level="1"
  uid=15_2 checkbox "Weekly digest"
  uid=15_3 button "Save preferences" focusable focused
  uid=16_0 "Preferences saved at 10:32"


### chrome-devtools-mcp · newPage · arrive · ok
Successfully navigated to http://site/newPage.
## Pages
1: Orders (http://site/newPage) [selected]

### chrome-devtools-mcp · newPage · read · ok
## Latest page snapshot
uid=18_0 RootWebArea "Orders" url="http://site/newPage"
  uid=18_1 heading "Orders" level="1"
  uid=18_2 "3 orders wait for approval."
  uid=18_3 link "Review order 5521" url="http://site/newPage2"


### chrome-devtools-mcp · newPage · act · ok
Successfully clicked on the element
Page navigated to http://site/newPage2.

### chrome-devtools-mcp · newPage · next · default read · ok
## Latest page snapshot
uid=19_0 RootWebArea "Order 5521" url="http://site/newPage2"
  uid=19_1 heading "Order 5521" level="1"
  uid=19_2 "Hold until the credit check clears."
  uid=19_3 button "Approve"


### chrome-devtools-mcp · newPage · settled · ok
## Latest page snapshot
uid=19_0 RootWebArea "Order 5521" url="http://site/newPage2"
  uid=19_1 heading "Order 5521" level="1"
  uid=19_2 "Hold until the credit check clears."
  uid=19_3 button "Approve"


### chrome-devtools-mcp · frame · arrive · ok
Successfully navigated to http://site/frame.
## Pages
1: Payment (http://site/frame) [selected]

### chrome-devtools-mcp · frame · read · ok
## Latest page snapshot
uid=21_0 RootWebArea "Payment" url="http://site/frame"
  uid=21_1 heading "Payment" level="1"
  uid=21_2 Iframe "Card details"
    uid=21_3 RootWebArea "Card" url="http://site/frameInner"
      uid=21_4 "Cards from region B are refused."
      uid=21_5 "Holder "
      uid=21_6 textbox "Holder"
  uid=21_7 button "Pay 41.20"
  uid=21_8 "Charged in EUR."


### playwright-mcp · booking · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/booking');
```
### Page
- Page URL: http://site/booking
- Page Title: Room booking
- Console: 1 errors, 0 warnings
### Snapshot r1
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-47-009Z.yml)
### Events
- New console entries: .playwright-mcp/console-2026-12-27T08-41-46-907Z.log#L1

### playwright-mcp · booking · read · ok
### Page
- Page URL: http://site/booking
- Page Title: Room booking
- Console: 1 errors, 0 warnings
### Snapshot r1
```yaml
- generic [active] [ref=e1]:
  - heading "Book a meeting room" [level=1] [ref=e2]
  - paragraph [ref=e3]: Today is Tuesday 9 March 2027.
  - paragraph [ref=e4]: Rooms on floor 3 are closed for painting until Friday. Use floor 5 instead.
  - generic [ref=e5]:
    - term [ref=e6]: Hourly rate
    - definition [ref=e7]: 18 credits
    - term [ref=e8]: Longest booking
    - definition [ref=e9]: 2 hours
  - generic [ref=e10]:
    - generic [ref=e11]:
      - text: Room
      - combobox "Room" [ref=e12]:
        - option "3A" [selected]
        - option "5C"
    - generic [ref=e13]:
      - text: Date
      - textbox "Date" [ref=e14]
    - text: Dates use the depot calendar, week starts Sunday.
    - button "Book" [ref=e15]
```

### playwright-mcp · dashboard · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/dashboard');
```
### Page
- Page URL: http://site/dashboard
- Page Title: Depot overview
### Snapshot r2
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-47-101Z.yml)

### playwright-mcp · dashboard · read · ok
### Page
- Page URL: http://site/dashboard
- Page Title: Depot overview
### Snapshot r2
```yaml
- generic [active] [ref=f1e1]:
  - heading "Overview" [level=1] [ref=f1e2]
  - generic [ref=f1e3]:
    - generic [ref=f1e4]:
      - generic [ref=f1e5]: Open orders
      - generic [ref=f1e6]: 1,284
      - generic [ref=f1e7]: up 4% on last week
    - generic [ref=f1e8]:
      - generic [ref=f1e9]: Late deliveries
      - generic [ref=f1e10]: "37"
      - generic [ref=f1e11]: target is under 25
    - generic [ref=f1e12]:
      - generic [ref=f1e13]: Stock value
      - generic [ref=f1e14]: $92,410
      - generic [ref=f1e15]: as of 06:00
  - paragraph [ref=f1e16]: Last import failed at 05:42. Figures may be a day old.
  - link "Late orders" [ref=f1e17] [cursor=pointer]:
    - /url: /orders?status=late&page=2
```

### playwright-mcp · table · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/table');
```
### Page
- Page URL: http://site/table
- Page Title: Invoices
### Snapshot r3
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-47-219Z.yml)

### playwright-mcp · table · read · ok
### Page
- Page URL: http://site/table
- Page Title: Invoices
### Snapshot r3
```yaml
- generic [active] [ref=f2e1]:
  - heading "Invoices" [level=1] [ref=f2e2]
  - table [ref=f2e3]:
    - rowgroup [ref=f2e4]:
      - row [ref=f2e5]:
        - columnheader "No." [ref=f2e6]
        - columnheader "Client" [ref=f2e7]
        - columnheader "Due" [ref=f2e8]
        - columnheader "Amount" [ref=f2e9]
        - columnheader "State" [ref=f2e10]
        - columnheader [ref=f2e11]
      - row [ref=f2e12]:
        - cell "INV-700" [ref=f2e13]
        - cell "Client A0" [ref=f2e14]
        - cell "2027-01-10" [ref=f2e15]
        - cell "45.50" [ref=f2e16]
        - cell "paid" [ref=f2e17]
        - cell [ref=f2e18]:
          - button "Remind" [ref=f2e19]
      - row [ref=f2e20]:
        - cell "INV-701" [ref=f2e21]
        - cell "Client H1" [ref=f2e22]
        - cell "2027-02-11" [ref=f2e23]
        - cell "182.50" [ref=f2e24]
        - cell "open" [ref=f2e25]
        - cell [ref=f2e26]:
          - button "Remind" [ref=f2e27]
      - row [ref=f2e28]:
        - cell "INV-702" [ref=f2e29]
        - cell "Client O2" [ref=f2e30]
        - cell "2027-03-12" [ref=f2e31]
        - cell "319.50" [ref=f2e32]
        - cell "overdue" [ref=f2e33]
        - cell [ref=f2e34]:
          - button "Remind" [ref=f2e35]
      - row [ref=f2e36]:
        - cell "INV-703" [ref=f2e37]
        - cell "Client V3" [ref=f2e38]
        - cell "2027-04-13" [ref=f2e39]
        - cell "456.50" [ref=f2e40]
        - cell "paid" [ref=f2e41]
        - cell [ref=f2e42]:
          - button "Remind" [ref=f2e43]
      - row [ref=f2e44]:
        - cell "INV-704" [ref=f2e45]
        - cell "Client C4" [ref=f2e46]
        - cell "2027-05-14" [ref=f2e47]
        - cell "593.50" [ref=f2e48]
        - cell "open" [ref=f2e49]
        - cell [ref=f2e50]:
          - button "Remind" [ref=f2e51]
      - row [ref=f2e52]:
        - cell "INV-705" [ref=f2e53]
        - cell "Client J5" [ref=f2e54]
        - cell "2027-06-15" [ref=f2e55]
        - cell "730.50" [ref=f2e56]
        - cell "overdue" [ref=f2e57]
        - cell [ref=f2e58]:
          - button "Remind" [ref=f2e59]
      - row [ref=f2e60]:
        - cell "INV-706" [ref=f2e61]
        - cell "Client Q6" [ref=f2e62]
        - cell "2027-07-16" [ref=f2e63]
        - cell "867.50" [ref=f2e64]
        - cell "paid" [ref=f2e65]
        - cell [ref=f2e66]:
          - button "Remind" [ref=f2e67]
      - row [ref=f2e68]:
        - cell "INV-707" [ref=f2e69]
        - cell "Client X7" [ref=f2e70]
        - cell "2027-08-17" [ref=f2e71]
        - cell "104.50" [ref=f2e72]
        - cell "open" [ref=f2e73]
        - cell [ref=f2e74]:
          - button "Remind" [ref=f2e75]
      - row [ref=f2e76]:
        - cell "INV-708" [ref=f2e77]
        - cell "Client E8" [ref=f2e78]
        - cell "2027-01-18" [ref=f2e79]
        - cell "241.50" [ref=f2e80]
        - cell "overdue" [ref=f2e81]
        - cell [ref=f2e82]:
          - button "Remind" [ref=f2e83]
      - row [ref=f2e84]:
        - cell "INV-709" [ref=f2e85]
        - cell "Client L9" [ref=f2e86]
        - cell "2027-02-10" [ref=f2e87]
        - cell "378.50" [ref=f2e88]
        - cell "paid" [ref=f2e89]
        - cell [ref=f2e90]:
          - button "Remind" [ref=f2e91]
      - row [ref=f2e92]:
        - cell "INV-710" [ref=f2e93]
        - cell "Client S10" [ref=f2e94]
        - cell "2027-03-11" [ref=f2e95]
        - cell "515.50" [ref=f2e96]
        - cell "open" [ref=f2e97]
        - cell [ref=f2e98]:
          - button "Remind" [ref=f2e99]
      - row [ref=f2e100]:
        - cell "INV-711" [ref=f2e101]
        - cell "Client Z11" [ref=f2e102]
        - cell "2027-04-12" [ref=f2e103]
        - cell "652.50" [ref=f2e104]
        - cell "overdue" [ref=f2e105]
        - cell [ref=f2e106]:
          - button "Remind" [ref=f2e107]
      - row [ref=f2e108]:
        - cell "INV-712" [ref=f2e109]
        - cell "Client G12" [ref=f2e110]
        - cell "2027-05-13" [ref=f2e111]
        - cell "789.50" [ref=f2e112]
        - cell "paid" [ref=f2e113]
        - cell [ref=f2e114]:
          - button "Remind" [ref=f2e115]
      - row [ref=f2e116]:
        - cell "INV-713" [ref=f2e117]
        - cell "Client N13" [ref=f2e118]
        - cell "2027-06-14" [ref=f2e119]
        - cell "26.50" [ref=f2e120]
        - cell "open" [ref=f2e121]
        - cell [ref=f2e122]:
          - button "Remind" [ref=f2e123]
      - row [ref=f2e124]:
        - cell "INV-714" [ref=f2e125]
        - cell "Client U14" [ref=f2e126]
        - cell "2027-07-15" [ref=f2e127]
        - cell "163.50" [ref=f2e128]
        - cell "overdue" [ref=f2e129]
        - cell [ref=f2e130]:
          - button "Remind" [ref=f2e131]
      - row [ref=f2e132]:
        - cell "INV-715" [ref=f2e133]
        - cell "Client B15" [ref=f2e134]
        - cell "2027-08-16" [ref=f2e135]
        - cell "300.50" [ref=f2e136]
        - cell "paid" [ref=f2e137]
        - cell [ref=f2e138]:
          - button "Remind" [ref=f2e139]
      - row [ref=f2e140]:
        - cell "INV-716" [ref=f2e141]
        - cell "Client I16" [ref=f2e142]
        - cell "2027-01-17" [ref=f2e143]
        - cell "437.50" [ref=f2e144]
        - cell "open" [ref=f2e145]
        - cell [ref=f2e146]:
          - button "Remind" [ref=f2e147]
      - row [ref=f2e148]:
        - cell "INV-717" [ref=f2e149]
        - cell "Client P17" [ref=f2e150]
        - cell "2027-02-18" [ref=f2e151]
        - cell "574.50" [ref=f2e152]
        - cell "overdue" [ref=f2e153]
        - cell [ref=f2e154]:
          - button "Remind" [ref=f2e155]
      - row [ref=f2e156]:
        - cell "INV-718" [ref=f2e157]
        - cell "Client W18" [ref=f2e158]
        - cell "2027-03-10" [ref=f2e159]
        - cell "711.50" [ref=f2e160]
        - cell "paid" [ref=f2e161]
        - cell [ref=f2e162]:
          - button "Remind" [ref=f2e163]
      - row [ref=f2e164]:
        - cell "INV-719" [ref=f2e165]
        - cell "Client D19" [ref=f2e166]
        - cell "2027-04-11" [ref=f2e167]
        - cell "848.50" [ref=f2e168]
        - cell "open" [ref=f2e169]
        - cell [ref=f2e170]:
          - button "Remind" [ref=f2e171]
      - row [ref=f2e172]:
        - cell "INV-720" [ref=f2e173]
        - cell "Client K20" [ref=f2e174]
        - cell "2027-05-12" [ref=f2e175]
        - cell "85.50" [ref=f2e176]
        - cell "overdue" [ref=f2e177]
        - cell [ref=f2e178]:
          - button "Remind" [ref=f2e179]
      - row [ref=f2e180]:
        - cell "INV-721" [ref=f2e181]
        - cell "Client R21" [ref=f2e182]
        - cell "2027-06-13" [ref=f2e183]
        - cell "222.50" [ref=f2e184]
        - cell "paid" [ref=f2e185]
        - cell [ref=f2e186]:
          - button "Remind" [ref=f2e187]
      - row [ref=f2e188]:
        - cell "INV-722" [ref=f2e189]
        - cell "Client Y22" [ref=f2e190]
        - cell "2027-07-14" [ref=f2e191]
        - cell "359.50" [ref=f2e192]
        - cell "open" [ref=f2e193]
        - cell [ref=f2e194]:
          - button "Remind" [ref=f2e195]
      - row [ref=f2e196]:
        - cell "INV-723" [ref=f2e197]
        - cell "Client F23" [ref=f2e198]
        - cell "2027-08-15" [ref=f2e199]
        - cell "496.50" [ref=f2e200]
        - cell "overdue" [ref=f2e201]
        - cell [ref=f2e202]:
          - button "Remind" [ref=f2e203]
```

### playwright-mcp · plainTable · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/plainTable');
```
### Page
- Page URL: http://site/plainTable
- Page Title: Rates
### Snapshot r4
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-47-301Z.yml)

### playwright-mcp · plainTable · read · ok
### Page
- Page URL: http://site/plainTable
- Page Title: Rates
### Snapshot r4
```yaml
- generic [active] [ref=f3e1]:
  - heading "Rates" [level=1] [ref=f3e2]
  - table [ref=f3e3]:
    - rowgroup [ref=f3e4]:
      - row [ref=f3e5]:
        - columnheader "Zone" [ref=f3e6]
        - columnheader "Price" [ref=f3e7]
      - row [ref=f3e8]:
        - cell "Harbour" [ref=f3e9]
        - cell "41.20" [ref=f3e10]
      - row [ref=f3e11]:
        - cell "Airfield" [ref=f3e12]
        - cell "67.90" [ref=f3e13]
```

### playwright-mcp · article · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/article');
```
### Page
- Page URL: http://site/article
- Page Title: Depot handbook
### Snapshot r5
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-47-386Z.yml)

### playwright-mcp · article · read · ok
### Page
- Page URL: http://site/article
- Page Title: Depot handbook
### Snapshot r5
```yaml
- generic [active] [ref=f4e1]:
  - heading "Depot handbook" [level=1] [ref=f4e2]
  - heading "Part 1" [level=2] [ref=f4e3]
  - paragraph [ref=f4e4]: Section 1 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 2" [level=2] [ref=f4e5]
  - paragraph [ref=f4e6]: Section 2 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 3" [level=2] [ref=f4e7]
  - paragraph [ref=f4e8]: Section 3 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 4" [level=2] [ref=f4e9]
  - paragraph [ref=f4e10]: Section 4 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 5" [level=2] [ref=f4e11]
  - paragraph [ref=f4e12]: Section 5 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 6" [level=2] [ref=f4e13]
  - paragraph [ref=f4e14]: Section 6 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 7" [level=2] [ref=f4e15]
  - paragraph [ref=f4e16]: Section 7 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 8" [level=2] [ref=f4e17]
  - paragraph [ref=f4e18]: Section 8 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 9" [level=2] [ref=f4e19]
  - paragraph [ref=f4e20]: Section 9 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 10" [level=2] [ref=f4e21]
  - paragraph [ref=f4e22]: Section 10 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 11" [level=2] [ref=f4e23]
  - paragraph [ref=f4e24]: Section 11 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 12" [level=2] [ref=f4e25]
  - paragraph [ref=f4e26]: Section 12 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 13" [level=2] [ref=f4e27]
  - paragraph [ref=f4e28]: Section 13 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 14" [level=2] [ref=f4e29]
  - paragraph [ref=f4e30]: Section 14 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 15" [level=2] [ref=f4e31]
  - paragraph [ref=f4e32]: Section 15 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 16" [level=2] [ref=f4e33]
  - paragraph [ref=f4e34]: Section 16 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 17" [level=2] [ref=f4e35]
  - paragraph [ref=f4e36]: Section 17 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 18" [level=2] [ref=f4e37]
  - paragraph [ref=f4e38]: Section 18 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 19" [level=2] [ref=f4e39]
  - paragraph [ref=f4e40]: Section 19 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 20" [level=2] [ref=f4e41]
  - paragraph [ref=f4e42]: Section 20 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 21" [level=2] [ref=f4e43]
  - paragraph [ref=f4e44]: Section 21 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 22" [level=2] [ref=f4e45]
  - paragraph [ref=f4e46]: Section 22 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter. The replacement badge fee is 14 credits, paid at counter 6.
  - heading "Part 23" [level=2] [ref=f4e47]
  - paragraph [ref=f4e48]: Section 23 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 24" [level=2] [ref=f4e49]
  - paragraph [ref=f4e50]: Section 24 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 25" [level=2] [ref=f4e51]
  - paragraph [ref=f4e52]: Section 25 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 26" [level=2] [ref=f4e53]
  - paragraph [ref=f4e54]: Section 26 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 27" [level=2] [ref=f4e55]
  - paragraph [ref=f4e56]: Section 27 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 28" [level=2] [ref=f4e57]
  - paragraph [ref=f4e58]: Section 28 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 29" [level=2] [ref=f4e59]
  - paragraph [ref=f4e60]: Section 29 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - heading "Part 30" [level=2] [ref=f4e61]
  - paragraph [ref=f4e62]: Section 30 describes routine handling for depot staff and carries no figures. Bring the usual form, sign in at the desk and wait for the clerk to call your number before you move to the next counter.
  - paragraph [ref=f4e63]:
    - text: "Questions:"
    - link "contact the desk" [ref=f4e64] [cursor=pointer]:
      - /url: /contact?topic=handbook
```

### playwright-mcp · widgets · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/widgets');
```
### Page
- Page URL: http://site/widgets
- Page Title: Choose a plan
### Snapshot r6
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-47-432Z.yml)

### playwright-mcp · widgets · read · ok
### Page
- Page URL: http://site/widgets
- Page Title: Choose a plan
### Snapshot r6
```yaml
- generic [active] [ref=f5e1]:
  - heading "Choose a plan" [level=1] [ref=f5e2]
  - generic [ref=f5e3] [cursor=pointer]:
    - text: Basic
    - generic [ref=f5e4]: 3 seats, 9 a month
  - generic [ref=f5e5] [cursor=pointer]:
    - text: Team
    - generic [ref=f5e6]: 12 seats, 29 a month
  - generic [ref=f5e7]: "Region: Select region"
  - text: ⚙
  - paragraph
```

### playwright-mcp · widgets · act · ok
### Ran Playwright code
```js
await page.getByText('Team12 seats, 29 a month').click();
```
### Page
- Page URL: http://site/widgets
- Page Title: Choose a plan
### Snapshot r7
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-48-011Z.yml)
### Snapshot changes since r6
```diff
  - generic [active] [ref=f5e1]:
-   - paragraph
+   - paragraph [ref=f5e8]: "Plan chosen: Team"
```

### playwright-mcp · widgets · next · default read · ok
### Page
- Page URL: http://site/widgets
- Page Title: Choose a plan
### Snapshot r7
```yaml
- generic [active] [ref=f5e1]:
  - heading "Choose a plan" [level=1] [ref=f5e2]
  - generic [ref=f5e3] [cursor=pointer]:
    - text: Basic
    - generic [ref=f5e4]: 3 seats, 9 a month
  - generic [ref=f5e5] [cursor=pointer]:
    - text: Team
    - generic [ref=f5e6]: 12 seats, 29 a month
  - generic [ref=f5e7]: "Region: Select region"
  - text: ⚙
  - paragraph [ref=f5e8]: "Plan chosen: Team"
```

### playwright-mcp · widgets · settled · ok
### Page
- Page URL: http://site/widgets
- Page Title: Choose a plan
### Snapshot r7
```yaml
- generic [active] [ref=f5e1]:
  - heading "Choose a plan" [level=1] [ref=f5e2]
  - generic [ref=f5e3] [cursor=pointer]:
    - text: Basic
    - generic [ref=f5e4]: 3 seats, 9 a month
  - generic [ref=f5e5] [cursor=pointer]:
    - text: Team
    - generic [ref=f5e6]: 12 seats, 29 a month
  - generic [ref=f5e7]: "Region: Select region"
  - text: ⚙
  - paragraph [ref=f5e8]: "Plan chosen: Team"
```

### playwright-mcp · inlineError · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/inlineError');
```
### Page
- Page URL: http://site/inlineError
- Page Title: New supplier
### Snapshot r8
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-49-290Z.yml)

### playwright-mcp · inlineError · read · ok
### Page
- Page URL: http://site/inlineError
- Page Title: New supplier
### Snapshot r8
```yaml
- generic [active] [ref=f6e1]:
  - heading "New supplier" [level=1] [ref=f6e2]
  - generic [ref=f6e3]:
    - generic [ref=f6e4]:
      - text: Name
      - textbox "Name" [ref=f6e5]: Aldgate Paper
    - generic [ref=f6e6]:
      - text: Tax code
      - textbox "Tax code" [ref=f6e7]: 77-1
    - paragraph
    - button "Save supplier" [ref=f6e8]
```

### playwright-mcp · inlineError · act · ok
### Ran Playwright code
```js
await page.getByRole('button', { name: 'Save supplier' }).click();
```
### Page
- Page URL: http://site/inlineError
- Page Title: New supplier
### Snapshot r9
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-49-872Z.yml)
### Snapshot changes since r8
```diff
- - generic [active] [ref=f6e1]:
+ - generic [ref=f6e1]:
    - generic [ref=f6e3]:
-     - paragraph
+     - paragraph [ref=f6e9]: Tax code must have nine digits. Nothing was saved.
-     - button "Save supplier" [ref=f6e8]
+     - button "Save supplier" [active] [ref=f6e8]
```

### playwright-mcp · inlineError · next · default read · ok
### Page
- Page URL: http://site/inlineError
- Page Title: New supplier
### Snapshot r9
```yaml
- generic [ref=f6e1]:
  - heading "New supplier" [level=1] [ref=f6e2]
  - generic [ref=f6e3]:
    - generic [ref=f6e4]:
      - text: Name
      - textbox "Name" [ref=f6e5]: Aldgate Paper
    - generic [ref=f6e6]:
      - text: Tax code
      - textbox "Tax code" [ref=f6e7]: 77-1
    - paragraph [ref=f6e9]: Tax code must have nine digits. Nothing was saved.
    - button "Save supplier" [active] [ref=f6e8]
```

### playwright-mcp · inlineError · settled · ok
### Page
- Page URL: http://site/inlineError
- Page Title: New supplier
### Snapshot r9
```yaml
- generic [ref=f6e1]:
  - heading "New supplier" [level=1] [ref=f6e2]
  - generic [ref=f6e3]:
    - generic [ref=f6e4]:
      - text: Name
      - textbox "Name" [ref=f6e5]: Aldgate Paper
    - generic [ref=f6e6]:
      - text: Tax code
      - textbox "Tax code" [ref=f6e7]: 77-1
    - paragraph [ref=f6e9]: Tax code must have nine digits. Nothing was saved.
    - button "Save supplier" [active] [ref=f6e8]
```

### playwright-mcp · inlineResult · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/inlineResult');
```
### Page
- Page URL: http://site/inlineResult
- Page Title: Parcel label
### Snapshot r10
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-51-155Z.yml)

### playwright-mcp · inlineResult · read · ok
### Page
- Page URL: http://site/inlineResult
- Page Title: Parcel label
### Snapshot r10
```yaml
- generic [active] [ref=f7e1]:
  - heading "Parcel label" [level=1] [ref=f7e2]
  - paragraph [ref=f7e3]: Weight 2.4 kg to Leith.
  - button "Create label" [ref=f7e4]
```

### playwright-mcp · inlineResult · act · ok
### Ran Playwright code
```js
await page.getByRole('button', { name: 'Create label' }).click();
```
### Page
- Page URL: http://site/inlineResult
- Page Title: Parcel label
### Snapshot r11
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-51-756Z.yml)
### Snapshot changes since r10
```diff
- - generic [active] [ref=f7e1]:
+ - generic [ref=f7e1]:
-   - button "Create label" [ref=f7e4]
+   - button "Create label" [active] [ref=f7e4]
+   - paragraph [ref=f7e6]: Working...
```

### playwright-mcp · inlineResult · next · default read · ok
### Page
- Page URL: http://site/inlineResult
- Page Title: Parcel label
### Snapshot r11
```yaml
- generic [ref=f7e1]:
  - heading "Parcel label" [level=1] [ref=f7e2]
  - paragraph [ref=f7e3]: Weight 2.4 kg to Leith.
  - button "Create label" [active] [ref=f7e4]
  - paragraph [ref=f7e6]: Working...
```

### playwright-mcp · inlineResult · settled · ok
### Page
- Page URL: http://site/inlineResult
- Page Title: Parcel label
### Snapshot r12
```yaml
- generic [ref=f7e1]:
  - heading "Parcel label" [level=1] [ref=f7e2]
  - paragraph [ref=f7e3]: Weight 2.4 kg to Leith.
  - button "Create label" [active] [ref=f7e4]
  - generic [ref=f7e5]:
    - heading "Label ready" [level=2] [ref=f7e7]
    - paragraph [ref=f7e8]: Tracking code QX-48213. Collection after 14:00.
```

### playwright-mcp · toast · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/toast');
```
### Page
- Page URL: http://site/toast
- Page Title: Preferences
### Snapshot r13
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-53-028Z.yml)

### playwright-mcp · toast · read · ok
### Page
- Page URL: http://site/toast
- Page Title: Preferences
### Snapshot r13
```yaml
- generic [active] [ref=f8e1]:
  - heading "Preferences" [level=1] [ref=f8e2]
  - generic [ref=f8e3]:
    - checkbox "Weekly digest" [ref=f8e4]
    - text: Weekly digest
  - button "Save preferences" [ref=f8e5]
```

### playwright-mcp · toast · act · ok
### Ran Playwright code
```js
await page.getByRole('button', { name: 'Save preferences' }).click();
```
### Page
- Page URL: http://site/toast
- Page Title: Preferences
### Snapshot r14
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-53-621Z.yml)
### Snapshot changes since r13
```diff
- - generic [active] [ref=f8e1]:
+ - generic [ref=f8e1]:
-   - button "Save preferences" [ref=f8e5]
+   - button "Save preferences" [active] [ref=f8e5]
+   - generic [ref=f8e6]: Preferences saved at 10:32
```

### playwright-mcp · toast · next · default read · ok
### Page
- Page URL: http://site/toast
- Page Title: Preferences
### Snapshot r14
```yaml
- generic [ref=f8e1]:
  - heading "Preferences" [level=1] [ref=f8e2]
  - generic [ref=f8e3]:
    - checkbox "Weekly digest" [ref=f8e4]
    - text: Weekly digest
  - button "Save preferences" [active] [ref=f8e5]
  - generic [ref=f8e6]: Preferences saved at 10:32
```

### playwright-mcp · toast · settled · ok
### Page
- Page URL: http://site/toast
- Page Title: Preferences
### Snapshot r15
```yaml
- generic [ref=f8e1]:
  - heading "Preferences" [level=1] [ref=f8e2]
  - generic [ref=f8e3]:
    - checkbox "Weekly digest" [ref=f8e4]
    - text: Weekly digest
  - button "Save preferences" [active] [ref=f8e5]
```

### playwright-mcp · newPage · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/newPage');
```
### Page
- Page URL: http://site/newPage
- Page Title: Orders
### Snapshot r16
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-54-864Z.yml)

### playwright-mcp · newPage · read · ok
### Page
- Page URL: http://site/newPage
- Page Title: Orders
### Snapshot r16
```yaml
- generic [active] [ref=f9e1]:
  - heading "Orders" [level=1] [ref=f9e2]
  - paragraph [ref=f9e3]: 3 orders wait for approval.
  - link "Review order 5521" [ref=f9e4] [cursor=pointer]:
    - /url: /newPage2
```

### playwright-mcp · newPage · act · ok
### Ran Playwright code
```js
await page.getByRole('link', { name: 'Review order' }).click();
```
### Page
- Page URL: http://site/newPage2
- Page Title: Order 5521
### Snapshot r17
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-55-493Z.yml)

### playwright-mcp · newPage · next · default read · ok
### Page
- Page URL: http://site/newPage2
- Page Title: Order 5521
### Snapshot r17
```yaml
- generic [active] [ref=f10e1]:
  - heading "Order 5521" [level=1] [ref=f10e2]
  - paragraph [ref=f10e3]: Hold until the credit check clears.
  - button "Approve" [ref=f10e4]
```

### playwright-mcp · newPage · settled · ok
### Page
- Page URL: http://site/newPage2
- Page Title: Order 5521
### Snapshot r17
```yaml
- generic [active] [ref=f10e1]:
  - heading "Order 5521" [level=1] [ref=f10e2]
  - paragraph [ref=f10e3]: Hold until the credit check clears.
  - button "Approve" [ref=f10e4]
```

### playwright-mcp · frame · arrive · ok
### Ran Playwright code
```js
await page.goto('http://site/frame');
```
### Page
- Page URL: http://site/frame
- Page Title: Payment
### Snapshot r18
- [Snapshot](.playwright-mcp/page-2026-12-27T08-41-56-787Z.yml)

### playwright-mcp · frame · read · ok
### Page
- Page URL: http://site/frame
- Page Title: Payment
### Snapshot r18
```yaml
- generic [active] [ref=f11e1]:
  - heading "Payment" [level=1] [ref=f11e2]
  - iframe [ref=f11e3]:
    - /baseURI: http://site/frameInner
    - generic [ref=f12e1]:
      - paragraph [ref=f12e2]: Cards from region B are refused.
      - generic [ref=f12e3]:
        - text: Holder
        - textbox "Holder" [ref=f12e4]
  - generic [ref=f11e4]:
    - button "Pay 41.20" [ref=f11e5]
    - paragraph [ref=f11e6]: Charged in EUR.
```
````
