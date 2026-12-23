| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,201 | 1,225 / 1,433 | 834 | 195.5 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 495 / 560 | 725 | 189.9 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,195 | 804 / 838 | 771 | 191.9 |
| schlub | T4 cart | 5/5 | 2.0 | 1,008 | 614 / 756 | 726 | 190.3 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 462 / 506 | 721 | 197.0 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 713 / 727 | 733 | 189.8 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 733 | 608 / 619 | 732 | 192.6 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 582 / 681 | 728 | 198.7 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,713 | 68,516 | 611 / 1,225 | 746 | 193.2 | 17 | 14827 | 481 |

Failed measured runs: 0
