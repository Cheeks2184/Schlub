| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 5,476 | 1,311 / 1,557 | 805 | 195.1 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,400 | 615 / 653 | 702 | 189.9 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 3,324 | 956 / 1,069 | 750 | 191.8 |
| schlub | T4 cart | 5/5 | 2.0 | 1,010 | 720 / 922 | 721 | 190.6 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 469 / 527 | 707 | 197.5 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,836 | 725 / 789 | 718 | 190.0 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 1,928 | 646 / 714 | 728 | 192.2 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 1,722 | 607 / 623 | 717 | 199.1 |
| schlub | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 2,050 | 725 / 752 | 726 | 191.7 |
| schlub | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.0 | 1,471 | 641 / 678 | 708 | 191.4 |
| schlub | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 1,930 | 725 / 829 | 758 | 190.8 |
| schlub | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 5/5 | 2.0 | 1,990 | 629 / 678 | 727 | 194.1 |
| schlub | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 5/5 | 2.0 | 1,789 | 595 / 648 | 735 | 199.4 |
| playwright | T1 list_delete | 5/5 | 6.0 | 7,131 | 2,056 / 2,082 | 1,045 | 248.8 |
| playwright | T2 overlay_buy | 5/5 | 3.0 | 1,419 | 1,537 / 1,548 | 989 | 241.5 |
| playwright | T3 controlled_form | 5/5 | 4.0 | 1,250 | 1,569 / 1,578 | 1,057 | 245.7 |
| playwright | T4 cart | 5/5 | 3.6 | 1,554 | 1,537 / 2,082 | 1,002 | 242.5 |
| playwright | T5 table | 5/5 | 2.0 | 10,572 | 505 / 509 | 983 | 244.8 |
| playwright | T6 spa_cancel | 5/5 | 5.0 | 2,562 | 2,063 / 2,076 | 1,054 | 242.5 |
| playwright | T7 dupes_edit | 5/5 | 3.0 | 2,142 | 1,547 / 1,567 | 1,008 | 245.7 |
| playwright | T8 nested_scroll | 5/5 | 3.0 | 2,667 | 1,532 / 1,629 | 1,002 | 247.6 |
| playwright | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,668 | 2,071 / 2,099 | 1,048 | 243.1 |
| playwright | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.6 | 1,800 | 1,531 / 7,033 | 1,025 | 242.2 |
| playwright | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 5/5 | 5.0 | 2,729 | 2,066 / 2,144 | 1,101 | 243.1 |
| playwright | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 2,264 | 1,536 / 1,551 | 995 | 246.3 |
| playwright | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 2,823 | 1,545 / 1,624 | 1,034 | 248.1 |
| agent-browser | T1 list_delete | 5/5 | 6.0 | 5,105 | 747 / 776 | 1,169 | 247.1 |
| agent-browser | T2 overlay_buy | 5/5 | 3.0 | 204 | 704 / 756 | 1,123 | 242.6 |
| agent-browser | T3 controlled_form | 5/5 | 6.0 | 361 | 884 / 902 | 1,170 | 246.1 |
| agent-browser | T4 cart | 5/5 | 4.0 | 491 | 736 / 907 | 1,135 | 243.5 |
| agent-browser | T5 table | 5/5 | 2.0 | 8,770 | 632 / 693 | 1,108 | 245.9 |
| agent-browser | T6 spa_cancel | 5/5 | 5.0 | 497 | 776 / 799 | 1,156 | 243.8 |
| agent-browser | T7 dupes_edit | 5/5 | 3.0 | 1,673 | 718 / 736 | 1,155 | 244.9 |
| agent-browser | T8 nested_scroll | 5/5 | 3.0 | 669 | 702 / 738 | 1,133 | 252.7 |
| agent-browser | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 5.0 | 270 | 778 / 877 | 1,148 | 246.5 |
| agent-browser | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.8 | 281 | 709 / 811 | 1,131 | 245.2 |
| agent-browser | T6-visible spa_cancel_visible (visible-result variant, not in totals) | 5/5 | 5.0 | 512 | 783 / 832 | 1,194 | 244.1 |
| agent-browser | T7-visible dupes_edit_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 1,697 | 685 / 749 | 1,130 | 247.3 |
| agent-browser | T8-visible nested_scroll_visible (visible-result variant, not in totals) | 5/5 | 3.0 | 684 | 733 / 811 | 1,141 | 251.5 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 2,514 | 100,574 | 685 / 1,311 | 731 | 193.3 | 18 | 14827 | 689 |
| playwright | 40/40 | 3.7 | 3,662 | 146,484 | 1,548 / 2,076 | 1,018 | 244.9 | 212 | 21867 | 0 |
| agent-browser | 40/40 | 4.0 | 2,221 | 88,848 | 735 / 889 | 1,144 | 245.8 | 19 | n/a | 20439 |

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
