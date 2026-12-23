| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,201 | 1,248 / 1,489 | 806 | 195.1 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 498 / 535 | 742 | 189.7 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,195 | 852 / 894 | 764 | 192.0 |
| schlub | T4 cart | 5/5 | 2.0 | 1,008 | 621 / 727 | 741 | 190.7 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 468 / 527 | 746 | 197.8 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 707 / 763 | 745 | 190.7 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 733 | 587 / 711 | 723 | 192.0 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 627 / 738 | 728 | 199.2 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,713 | 68,519 | 627 / 1,248 | 749 | 193.4 | 18 | 14827 | 481 |

Failed measured runs: 0
