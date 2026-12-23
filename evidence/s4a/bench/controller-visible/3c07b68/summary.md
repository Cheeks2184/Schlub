| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,202 | 1,252 / 1,449 | 798 | 195.5 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 514 / 570 | 697 | 189.4 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,214 | 819 / 880 | 736 | 191.9 |
| schlub | T4 cart | 5/5 | 2.0 | 1,008 | 628 / 789 | 712 | 190.8 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 552 / 623 | 700 | 197.2 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 724 / 837 | 722 | 189.9 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 733 | 613 / 686 | 695 | 192.2 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 604 / 621 | 717 | 198.9 |
| schlub | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,769 | 661 / 709 | 705 | 192.0 |
| schlub | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.4 | 1,376 | 516 / 1,744 | 727 | 191.5 |
| schlub | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 1,185 | 626 / 732 | 713 | 190.3 |
| schlub | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 5/5 | 2.0 | 740 | 513 / 524 | 718 | 193.9 |
| schlub | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 5/5 | 2.0 | 769 | 551 / 574 | 728 | 199.5 |
| playwright | T1 list_delete | 5/5 | 6.0 | 7,131 | 2,070 / 2,108 | 1,027 | 248.5 |
| playwright | T2 overlay_buy | 5/5 | 3.0 | 1,419 | 1,528 / 1,581 | 980 | 241.7 |
| playwright | T3 controlled_form | 5/5 | 4.0 | 1,250 | 1,567 / 1,572 | 1,055 | 244.6 |
| playwright | T4 cart | 5/5 | 3.6 | 1,554 | 1,544 / 2,074 | 989 | 242.4 |
| playwright | T5 table | 5/5 | 2.0 | 10,572 | 505 / 534 | 976 | 244.7 |
| playwright | T6 spa_cancel | 5/5 | 5.0 | 2,562 | 2,081 / 2,103 | 1,050 | 242.6 |
| playwright | T7 dupes_edit | 5/5 | 3.0 | 2,142 | 1,560 / 1,583 | 993 | 244.6 |
| playwright | T8 nested_scroll | 5/5 | 3.0 | 2,667 | 1,550 / 1,559 | 996 | 247.8 |
| playwright | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,668 | 2,082 / 2,090 | 1,004 | 244.1 |
| playwright | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.6 | 1,800 | 1,539 / 7,103 | 1,027 | 242.9 |
| playwright | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 5/5 | 5.0 | 2,729 | 2,065 / 2,107 | 1,047 | 243.0 |
| playwright | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 2,264 | 1,538 / 1,549 | 1,004 | 246.1 |
| playwright | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 2,823 | 1,534 / 1,548 | 998 | 247.7 |
| agent-browser | T1 list_delete | 5/5 | 6.0 | 5,105 | 743 / 822 | 1,167 | 247.5 |
| agent-browser | T2 overlay_buy | 5/5 | 3.0 | 204 | 671 / 707 | 1,126 | 244.4 |
| agent-browser | T3 controlled_form | 5/5 | 6.0 | 361 | 873 / 909 | 1,188 | 246.9 |
| agent-browser | T4 cart | 5/5 | 4.0 | 491 | 778 / 865 | 1,129 | 244.4 |
| agent-browser | T5 table | 5/5 | 2.0 | 8,770 | 646 / 696 | 1,114 | 247.3 |
| agent-browser | T6 spa_cancel | 5/5 | 5.0 | 497 | 790 / 856 | 1,155 | 244.6 |
| agent-browser | T7 dupes_edit | 5/5 | 3.0 | 1,673 | 681 / 720 | 1,120 | 244.9 |
| agent-browser | T8 nested_scroll | 5/5 | 3.0 | 669 | 724 / 766 | 1,134 | 252.8 |
| agent-browser | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 5.0 | 270 | 818 / 831 | 1,154 | 246.8 |
| agent-browser | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.0 | 204 | 707 / 724 | 1,119 | 244.7 |
| agent-browser | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 5/5 | 5.0 | 512 | 789 / 816 | 1,149 | 244.8 |
| agent-browser | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 1,697 | 688 / 814 | 1,126 | 246.8 |
| agent-browser | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 684 | 727 / 741 | 1,141 | 252.3 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,715 | 68,615 | 626 / 1,252 | 722 | 193.2 | 17 | 14827 | 689 |
| playwright | 40/40 | 3.7 | 3,662 | 146,484 | 1,559 / 2,087 | 1,008 | 244.6 | 213 | 21867 | 0 |
| agent-browser | 40/40 | 4.0 | 2,221 | 88,848 | 722 / 873 | 1,142 | 246.6 | 19 | n/a | 20439 |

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
| schlub | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 0/5 | 0/5 | 0 (0 runs) | 0 |
| schlub | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 0/5 | 0/5 | 0 (0 runs) | 0 |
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
| playwright | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| playwright | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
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
| agent-browser | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |
| agent-browser | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 0/5 | 0/5 | n/a, 5 unmeasured | n/a (5 unmeasured) |

Failed measured runs: 0
