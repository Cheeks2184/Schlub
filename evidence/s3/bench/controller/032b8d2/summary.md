| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,293 | 1,418 / 1,613 | 789 | 195.6 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,198 | 625 / 661 | 681 | 189.8 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,180 | 905 / 1,040 | 728 | 191.8 |
| schlub | T4 cart | 5/5 | 2.0 | 1,005 | 825 / 903 | 693 | 190.7 |
| schlub | T5 table | 5/5 | 2.0 | 3,415 | 466 / 503 | 692 | 198.1 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,167 | 695 / 784 | 711 | 190.2 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 725 | 601 / 626 | 695 | 192.5 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 754 | 574 / 595 | 693 | 198.6 |
| schlub | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,755 | 693 / 712 | 697 | 191.7 |
| schlub | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.0 | 1,198 | 591 / 597 | 696 | 191.5 |
| playwright | T1 list_delete | 5/5 | 6.0 | 7,131 | 2,055 / 2,058 | 1,025 | 249.4 |
| playwright | T2 overlay_buy | 5/5 | 3.0 | 1,419 | 1,537 / 1,583 | 1,014 | 243.4 |
| playwright | T3 controlled_form | 5/5 | 4.0 | 1,250 | 1,564 / 1,609 | 1,037 | 244.5 |
| playwright | T4 cart | 5/5 | 3.6 | 1,554 | 1,547 / 2,091 | 983 | 242.9 |
| playwright | T5 table | 5/5 | 2.0 | 10,572 | 493 / 534 | 962 | 247.1 |
| playwright | T6 spa_cancel | 5/5 | 5.0 | 2,562 | 2,061 / 2,092 | 1,033 | 242.8 |
| playwright | T7 dupes_edit | 5/5 | 3.0 | 2,142 | 1,531 / 1,537 | 985 | 245.7 |
| playwright | T8 nested_scroll | 5/5 | 3.0 | 2,667 | 1,528 / 1,534 | 999 | 248.2 |
| playwright | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,668 | 2,064 / 2,081 | 1,011 | 244.3 |
| playwright | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.6 | 1,800 | 1,531 / 7,030 | 1,008 | 242.9 |
| agent-browser | T1 list_delete | 5/5 | 6.0 | 5,105 | 740 / 833 | 1,135 | 247.9 |
| agent-browser | T2 overlay_buy | 5/5 | 3.0 | 204 | 667 / 675 | 1,071 | 242.9 |
| agent-browser | T3 controlled_form | 5/5 | 6.0 | 361 | 855 / 887 | 1,155 | 247.3 |
| agent-browser | T4 cart | 5/5 | 4.0 | 491 | 722 / 839 | 1,092 | 244.2 |
| agent-browser | T5 table | 5/5 | 2.0 | 8,770 | 625 / 652 | 1,081 | 247.0 |
| agent-browser | T6 spa_cancel | 5/5 | 5.0 | 497 | 786 / 813 | 1,141 | 244.6 |
| agent-browser | T7 dupes_edit | 5/5 | 3.0 | 1,673 | 686 / 692 | 1,097 | 245.1 |
| agent-browser | T8 nested_scroll | 5/5 | 3.0 | 669 | 703 / 715 | 1,105 | 252.4 |
| agent-browser | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 5.0 | 270 | 755 / 783 | 1,122 | 245.0 |
| agent-browser | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.8 | 281 | 688 / 809 | 1,096 | 243.3 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,717 | 68,686 | 661 / 1,418 | 710 | 193.4 | 17 | 14776 | 481 |
| playwright | 40/40 | 3.7 | 3,662 | 146,484 | 1,537 / 2,063 | 1,005 | 245.5 | 206 | 21867 | 0 |
| agent-browser | 40/40 | 4.0 | 2,221 | 88,848 | 703 / 855 | 1,110 | 246.4 | 20 | n/a | 20439 |

Failed measured runs: 0
