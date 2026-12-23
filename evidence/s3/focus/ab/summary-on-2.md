| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,202 | 1,347 / 1,507 | 814 | 195.4 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 536 / 639 | 720 | 189.7 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,195 | 825 / 905 | 757 | 192.2 |
| schlub | T4 cart | 5/5 | 2.0 | 1,009 | 748 / 762 | 725 | 190.9 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 522 / 595 | 722 | 197.4 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 705 / 765 | 745 | 190.2 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 733 | 621 / 671 | 740 | 192.3 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 640 / 693 | 720 | 198.5 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,713 | 68,521 | 671 / 1,347 | 743 | 193.3 | 17 | 14827 | 481 |

Failed measured runs: 0
