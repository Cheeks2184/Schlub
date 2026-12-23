| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,201 | 1,222 / 1,419 | 808 | 195.2 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 556 / 655 | 686 | 189.7 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,214 | 851 / 942 | 730 | 191.8 |
| schlub | T4 cart | 5/5 | 2.0 | 1,008 | 670 / 762 | 718 | 190.8 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 497 / 589 | 709 | 197.6 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 751 / 773 | 720 | 190.2 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 733 | 634 / 710 | 699 | 192.4 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 623 / 696 | 716 | 199.0 |
| schlub | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,769 | 668 / 716 | 722 | 191.8 |
| schlub | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.0 | 1,208 | 511 / 545 | 688 | 191.0 |
| playwright | T1 list_delete | 5/5 | 6.0 | 7,131 | 2,057 / 2,114 | 1,034 | 248.8 |
| playwright | T2 overlay_buy | 5/5 | 3.0 | 1,419 | 1,533 / 1,581 | 984 | 241.8 |
| playwright | T3 controlled_form | 5/5 | 4.0 | 1,250 | 1,562 / 1,598 | 1,053 | 244.4 |
| playwright | T4 cart | 5/5 | 3.6 | 1,554 | 1,539 / 2,081 | 998 | 241.7 |
| playwright | T5 table | 5/5 | 2.0 | 10,572 | 496 / 505 | 978 | 244.9 |
| playwright | T6 spa_cancel | 5/5 | 5.0 | 2,562 | 2,081 / 2,112 | 1,037 | 242.3 |
| playwright | T7 dupes_edit | 5/5 | 3.0 | 2,142 | 1,533 / 1,545 | 1,006 | 245.0 |
| playwright | T8 nested_scroll | 5/5 | 3.0 | 2,667 | 1,546 / 1,568 | 995 | 247.3 |
| playwright | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,668 | 2,066 / 2,068 | 1,030 | 243.7 |
| playwright | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.6 | 1,800 | 1,530 / 7,051 | 1,018 | 242.6 |
| agent-browser | T1 list_delete | 5/5 | 6.0 | 5,105 | 839 / 849 | 1,154 | 247.1 |
| agent-browser | T2 overlay_buy | 5/5 | 3.0 | 204 | 702 / 719 | 1,113 | 243.0 |
| agent-browser | T3 controlled_form | 5/5 | 6.0 | 361 | 912 / 933 | 1,199 | 247.1 |
| agent-browser | T4 cart | 5/5 | 4.0 | 491 | 723 / 862 | 1,131 | 243.6 |
| agent-browser | T5 table | 5/5 | 2.0 | 8,770 | 669 / 687 | 1,123 | 247.6 |
| agent-browser | T6 spa_cancel | 5/5 | 5.0 | 497 | 779 / 812 | 1,158 | 243.6 |
| agent-browser | T7 dupes_edit | 5/5 | 3.0 | 1,673 | 712 / 751 | 1,116 | 245.2 |
| agent-browser | T8 nested_scroll | 5/5 | 3.0 | 669 | 693 / 739 | 1,142 | 251.9 |
| agent-browser | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 5.0 | 270 | 770 / 882 | 1,151 | 245.4 |
| agent-browser | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.8 | 281 | 767 / 844 | 1,123 | 244.8 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,715 | 68,617 | 656 / 1,222 | 723 | 193.3 | 17 | 14827 | 689 |
| playwright | 40/40 | 3.7 | 3,662 | 146,484 | 1,549 / 2,084 | 1,011 | 244.5 | 212 | 21867 | 0 |
| agent-browser | 40/40 | 4.0 | 2,221 | 88,848 | 723 / 912 | 1,142 | 246.1 | 18 | n/a | 20439 |

Recovery measures (automated; see bench/README.md#recovery-measures). "Unmeasured" means the result did not allow the measure; it is not a zero.

| Tool | Passed but reported failed | Repeated write | Verification timeouts | Timeout time (ms) |
| --- | ---: | ---: | ---: | ---: |
| schlub | 0/40 | 0/40 | 0 (0 runs) | 0 |
| playwright | 0/40 | 0/40 | n/a, 40 unmeasured | n/a (40 unmeasured) |
| agent-browser | 0/40 | 0/40 | n/a, 40 unmeasured | n/a (40 unmeasured) |

| Tool | Task | Passed but reported failed | Repeated write | Verification timeouts | Timeout time (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T2 overlay_buy | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T3 controlled_form | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T4 cart | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T5 table | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T6 spa_cancel | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T7 dupes_edit | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T8 nested_scroll | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 0/5 | 0/5 | 0 (0 runs) | 0 |
| playwright | T1 list_delete | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T2 overlay_buy | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T3 controlled_form | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T4 cart | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T5 table | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T6 spa_cancel | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T7 dupes_edit | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T8 nested_scroll | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T1 list_delete | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T2 overlay_buy | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T3 controlled_form | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T4 cart | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T5 table | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T6 spa_cancel | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T7 dupes_edit | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T8 nested_scroll | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |

Failed measured runs: 0
