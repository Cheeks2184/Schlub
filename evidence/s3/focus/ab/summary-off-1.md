| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,201 | 1,218 / 1,441 | 814 | 195.5 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 519 / 572 | 706 | 190.0 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,195 | 835 / 884 | 746 | 192.2 |
| schlub | T4 cart | 5/5 | 2.0 | 1,008 | 630 / 701 | 723 | 191.5 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 518 / 527 | 708 | 197.4 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 711 / 802 | 730 | 189.9 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 733 | 629 / 641 | 724 | 192.1 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 617 / 729 | 715 | 199.4 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,713 | 68,516 | 630 / 1,218 | 733 | 193.5 | 17 | 14827 | 481 |

Failed measured runs: 0
