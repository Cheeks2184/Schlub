| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,202 | 1,269 / 1,455 | 873 | 195.5 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 520 / 648 | 746 | 190.1 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,195 | 870 / 908 | 790 | 192.0 |
| schlub | T4 cart | 5/5 | 2.0 | 1,009 | 663 / 815 | 751 | 191.2 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 513 / 577 | 729 | 197.7 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 761 / 853 | 759 | 190.4 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 733 | 662 / 714 | 742 | 191.9 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 616 / 813 | 766 | 199.1 |
| schlub | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,769 | 657 / 706 | 748 | 191.5 |
| schlub | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.0 | 1,208 | 542 / 567 | 733 | 191.2 |
| playwright | T1 list_delete | 5/5 | 6.0 | 7,131 | 2,066 / 2,123 | 1,102 | 248.5 |
| playwright | T2 overlay_buy | 5/5 | 3.0 | 1,419 | 1,544 / 1,581 | 1,052 | 242.4 |
| playwright | T3 controlled_form | 5/5 | 4.0 | 1,250 | 1,602 / 1,692 | 1,141 | 246.2 |
| playwright | T4 cart | 5/5 | 3.6 | 1,554 | 1,592 / 2,090 | 1,096 | 243.1 |
| playwright | T5 table | 5/5 | 2.0 | 10,572 | 519 / 549 | 1,033 | 247.1 |
| playwright | T6 spa_cancel | 5/5 | 5.0 | 2,562 | 2,077 / 2,122 | 1,117 | 244.0 |
| playwright | T7 dupes_edit | 5/5 | 3.0 | 2,142 | 1,558 / 1,647 | 1,066 | 245.8 |
| playwright | T8 nested_scroll | 5/5 | 3.0 | 2,667 | 1,558 / 1,597 | 1,095 | 247.8 |
| playwright | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,668 | 2,073 / 2,120 | 1,077 | 244.6 |
| playwright | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.6 | 1,800 | 1,542 / 7,095 | 1,068 | 243.6 |
| agent-browser | T1 list_delete | 5/5 | 6.0 | 5,105 | 811 / 1,073 | 1,353 | 248.5 |
| agent-browser | T2 overlay_buy | 5/5 | 3.0 | 204 | 720 / 855 | 1,201 | 243.3 |
| agent-browser | T3 controlled_form | 5/5 | 6.0 | 361 | 887 / 962 | 1,280 | 247.0 |
| agent-browser | T4 cart | 5/5 | 4.0 | 491 | 760 / 828 | 1,174 | 243.1 |
| agent-browser | T5 table | 5/5 | 2.0 | 8,770 | 635 / 695 | 1,202 | 248.8 |
| agent-browser | T6 spa_cancel | 5/5 | 5.0 | 497 | 866 / 903 | 1,250 | 244.7 |
| agent-browser | T7 dupes_edit | 5/5 | 3.0 | 1,673 | 738 / 787 | 1,174 | 244.9 |
| agent-browser | T8 nested_scroll | 5/5 | 3.0 | 669 | 735 / 908 | 1,237 | 253.4 |
| agent-browser | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 5.0 | 270 | 834 / 867 | 1,240 | 245.8 |
| agent-browser | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.8 | 281 | 692 / 876 | 1,193 | 245.3 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,713 | 68,528 | 663 / 1,269 | 769 | 193.5 | 17 | 14827 | 481 |
| playwright | 40/40 | 3.7 | 3,662 | 146,484 | 1,587 / 2,098 | 1,088 | 245.6 | 223 | 21867 | 0 |
| agent-browser | 40/40 | 4.0 | 2,221 | 88,848 | 772 / 937 | 1,234 | 246.7 | 19 | n/a | 20439 |

Failed measured runs: 0
