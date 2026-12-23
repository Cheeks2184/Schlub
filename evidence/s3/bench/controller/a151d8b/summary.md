| Tool | Task | Pass | Mean calls | Mean response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | T1 list_delete | 5/5 | 4.0 | 3,201 | 1,236 / 1,462 | 808 | 196.1 |
| schlub | T2 overlay_buy | 5/5 | 3.0 | 1,208 | 488 / 641 | 721 | 189.9 |
| schlub | T3 controlled_form | 5/5 | 5.0 | 2,195 | 839 / 912 | 764 | 192.1 |
| schlub | T4 cart | 5/5 | 2.0 | 1,008 | 631 / 765 | 712 | 190.6 |
| schlub | T5 table | 5/5 | 2.0 | 3,419 | 519 / 684 | 711 | 197.4 |
| schlub | T6 spa_cancel | 5/5 | 3.0 | 1,177 | 767 / 821 | 717 | 190.2 |
| schlub | T7 dupes_edit | 5/5 | 2.0 | 734 | 630 / 728 | 700 | 192.4 |
| schlub | T8 nested_scroll | 5/5 | 2.0 | 762 | 631 / 676 | 709 | 199.6 |
| schlub | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,769 | 653 / 680 | 726 | 192.1 |
| schlub | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.0 | 1,208 | 545 / 561 | 707 | 191.7 |
| playwright | T1 list_delete | 5/5 | 6.0 | 7,131 | 2,062 / 2,106 | 1,050 | 248.7 |
| playwright | T2 overlay_buy | 5/5 | 3.0 | 1,419 | 1,544 / 1,618 | 1,008 | 242.6 |
| playwright | T3 controlled_form | 5/5 | 4.0 | 1,250 | 1,571 / 1,592 | 1,058 | 245.1 |
| playwright | T4 cart | 5/5 | 3.6 | 1,554 | 1,554 / 2,086 | 1,003 | 242.9 |
| playwright | T5 table | 5/5 | 2.0 | 10,572 | 524 / 556 | 975 | 246.6 |
| playwright | T6 spa_cancel | 5/5 | 5.0 | 2,562 | 2,071 / 2,122 | 1,052 | 242.6 |
| playwright | T7 dupes_edit | 5/5 | 3.0 | 2,142 | 1,543 / 1,566 | 1,008 | 245.6 |
| playwright | T8 nested_scroll | 5/5 | 3.0 | 2,667 | 1,533 / 1,552 | 998 | 247.6 |
| playwright | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 4.0 | 1,668 | 2,062 / 2,073 | 1,033 | 243.8 |
| playwright | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.6 | 1,800 | 1,536 / 7,080 | 1,045 | 242.0 |
| agent-browser | T1 list_delete | 5/5 | 6.0 | 5,105 | 763 / 785 | 1,156 | 246.1 |
| agent-browser | T2 overlay_buy | 5/5 | 3.0 | 204 | 690 / 799 | 1,136 | 242.9 |
| agent-browser | T3 controlled_form | 5/5 | 6.0 | 361 | 884 / 908 | 1,199 | 247.1 |
| agent-browser | T4 cart | 5/5 | 4.0 | 491 | 773 / 863 | 1,150 | 243.7 |
| agent-browser | T5 table | 5/5 | 2.0 | 8,770 | 665 / 699 | 1,138 | 247.5 |
| agent-browser | T6 spa_cancel | 5/5 | 5.0 | 497 | 811 / 828 | 1,158 | 246.3 |
| agent-browser | T7 dupes_edit | 5/5 | 3.0 | 1,673 | 692 / 771 | 1,133 | 244.8 |
| agent-browser | T8 nested_scroll | 5/5 | 3.0 | 669 | 710 / 790 | 1,142 | 252.9 |
| agent-browser | T2-now overlay_buy_banner_now (diagnostic, not in totals) | 5/5 | 5.0 | 270 | 848 / 887 | 1,209 | 247.2 |
| agent-browser | T2-fast overlay_buy_late_fast (diagnostic, not in totals) | 5/5 | 3.8 | 281 | 725 / 813 | 1,129 | 245.4 |

| Tool | Pass | Mean calls per run | Mean response bytes | Total response bytes | Wall p50 / p95 (ms) | Mean CPU (ms) | Mean peak (MiB) | Startup p50 (ms) | tools/list bytes | Instructions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| schlub | 40/40 | 2.9 | 1,713 | 68,524 | 674 / 1,236 | 730 | 193.5 | 17 | 14827 | 481 |
| playwright | 40/40 | 3.7 | 3,662 | 146,484 | 1,558 / 2,086 | 1,019 | 245.2 | 211 | 21867 | 0 |
| agent-browser | 40/40 | 4.0 | 2,221 | 88,848 | 729 / 884 | 1,152 | 246.4 | 19 | n/a | 20439 |

Failed measured runs: 0
