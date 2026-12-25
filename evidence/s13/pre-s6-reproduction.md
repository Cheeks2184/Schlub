# Reproduction of the pre-S6 paired comparison

## Verdict

- Means and success counts: REPRODUCED. 30 means and 70 success counts checked; all exact or within the published precision.
- Interval bounds: 34 of 60 published bounds differ from the in-repo method at published precision (republished values are in the report). Against the in-repo method's range across seeds: 59 of 60 published bounds inside, 1 outside.
- Why they differ: the published bounds came from a resampling run whose random stream the repository does not reproduce (the original script is gone). The in-repo method uses the same statistic and percentiles with seed 20261224, so its bounds are a different draw of the same bootstrap.
- Exit status: 0 (every mean and success count matches; bounds are reported, not failed).

Method: lib/compare.mjs cross-build comparison, arm (branch) minus base (main), paired by task and seed, Schlub rows only. Task-cluster bootstrap with 10,000 resamples and seed 20261224. Published values are read from numbers.json. Means and success counts are compared at published precision; bounds are republished values from the same method, shown next to the published ones.

Fixture exception: --allow-fixture-change is used for 8 pairs whose published fixture binary differs from main's (run 2 headline, run 2 scale, run 3 headline, run 3 scale, run 4 headline, run 4 scale, run 5 headline, run 5 scale). Each such pair's summary states "Fixture changed between builds". No other check is relaxed.
Seed sweep: the in-repo bounds were computed for seeds 1 to 20; "inside" means the published bound lies within the range those seeds give, allowing for the published rounding.

## Inputs

| Run | Suite | Role | Job directory | Commit | Started (UTC) | Sessions | Valid | Passed | Schlub SHA-256 | Fixture SHA-256 | Checks |
| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: | --- | --- | --- |
| 1 | headline | main | headline-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T17:54:57.710Z | 40 | 40 | 40 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 1 | headline | branch | headline-opt | d446b1c80713fa9c503e6bb9e8046bd82dc65291 | 2026-12-24T17:50:29.344Z | 40 | 40 | 40 | c9a293793a902b65f1c8827844c57e274d81cc5de9c123836a3f0f361f02c723 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 1 | scale | main | scale-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T17:30:11.489Z | 60 | 60 | 58 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 1 | scale | branch | scale-opt | d446b1c80713fa9c503e6bb9e8046bd82dc65291 | 2026-12-24T17:30:11.491Z | 60 | 60 | 57 | c9a293793a902b65f1c8827844c57e274d81cc5de9c123836a3f0f361f02c723 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 2 | headline | main | headline-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T18:59:23.341Z | 40 | 40 | 40 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 2 | headline | branch | headline-opt2 | 49ce80462e455f8dbc07350df0f22facc4e3e3e4 | 2026-12-24T18:54:26.785Z | 40 | 40 | 40 | 20edeee561d6cb4f3414e2dd2361a7176a88bacbe940b02cc268132d946df13a | eecab42d8569731e5d09d967706998ef3892210b6316fdb9a6cd6a8d78e9c1a9 | match |
| 2 | scale | main | scale-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T18:34:41.602Z | 60 | 60 | 54 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 2 | scale | branch | scale-opt2 | 49ce80462e455f8dbc07350df0f22facc4e3e3e4 | 2026-12-24T18:34:41.602Z | 60 | 60 | 57 | 20edeee561d6cb4f3414e2dd2361a7176a88bacbe940b02cc268132d946df13a | eecab42d8569731e5d09d967706998ef3892210b6316fdb9a6cd6a8d78e9c1a9 | match |
| 3 | headline | main | headline-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T20:01:00.904Z | 40 | 40 | 40 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 3 | headline | branch | headline-opt3 | 49f2cec89e59387af8b29c07aaf58c73956fd377 | 2026-12-24T19:50:51.028Z | 40 | 40 | 40 | ee52a154e0b6913a31d0a22192544a88162b5f7dfcaa53e85db8d170f3023909 | eecab42d8569731e5d09d967706998ef3892210b6316fdb9a6cd6a8d78e9c1a9 | match |
| 3 | scale | main | scale-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T19:21:25.061Z | 60 | 60 | 51 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 3 | scale | branch | scale-opt3 | 49f2cec89e59387af8b29c07aaf58c73956fd377 | 2026-12-24T19:21:25.065Z | 60 | 60 | 56 | ee52a154e0b6913a31d0a22192544a88162b5f7dfcaa53e85db8d170f3023909 | eecab42d8569731e5d09d967706998ef3892210b6316fdb9a6cd6a8d78e9c1a9 | match |
| 4 | headline | main | headline-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T21:20:19.863Z | 40 | 40 | 40 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 4 | headline | branch | headline-opt4 | 279b16efa2a21f353a2fe3bb59a442843e03de00 | 2026-12-24T21:09:58.042Z | 40 | 40 | 40 | 199953de21041d7a5885dd6230d01482c330ceb400e2ad11481a87c898cfb73f | eecab42d8569731e5d09d967706998ef3892210b6316fdb9a6cd6a8d78e9c1a9 | match |
| 4 | scale | main | scale-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T20:39:51.078Z | 60 | 60 | 55 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 4 | scale | branch | scale-opt4 | 279b16efa2a21f353a2fe3bb59a442843e03de00 | 2026-12-24T20:39:51.078Z | 60 | 60 | 60 | 199953de21041d7a5885dd6230d01482c330ceb400e2ad11481a87c898cfb73f | eecab42d8569731e5d09d967706998ef3892210b6316fdb9a6cd6a8d78e9c1a9 | match |
| 5 | headline | main | headline-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T22:07:00.568Z | 40 | 40 | 40 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 5 | headline | branch | headline-opt5 | 44fa913f0cf380dd55bbfb4e301e2c9732826356 | 2026-12-24T21:57:43.292Z | 40 | 40 | 40 | 4a2a73b911a69461bc22383068dec1d723612a824538df3d843b8622dac79c32 | da9e94a72faac4b87fdfa8c846aa3cabf1a650784cdabead17c6f073caf2fe94 | match |
| 5 | scale | main | scale-main | ddb3013508ab343d3ad07ecda3a10a2a9a56b7df | 2026-12-24T21:35:37.875Z | 60 | 60 | 55 | 6a3ad1a8d7327099b4d49b4a04a651ca2390b41d584d76942dbc7ef22a0deb05 | b18f2de90da533602d72060e68c2868abf9e99823d5acc804d435866922b0117 | match |
| 5 | scale | branch | scale-opt5 | 44fa913f0cf380dd55bbfb4e301e2c9732826356 | 2026-12-24T21:35:37.875Z | 60 | 60 | 60 | 4a2a73b911a69461bc22383068dec1d723612a824538df3d843b8622dac79c32 | da9e94a72faac4b87fdfa8c846aa3cabf1a650784cdabead17c6f073caf2fe94 | match |

## Means: published vs reproduced

| Run | Suite | Measure | Published | Reproduced | Verdict |
| --- | --- | --- | ---: | ---: | --- |
| 1 | headline | Model requests (difference) | 1.35 | 1.35 | exact |
| 1 | headline | Input tokens (difference) | 17629 | 17629 | rounding |
| 1 | headline | Wall time, ms (difference) | 589 | 589 | rounding |
| 1 | scale | Model requests (difference) | -4.92 | -4.92 | rounding |
| 1 | scale | Input tokens (difference) | -74863 | -74863 | rounding |
| 1 | scale | Wall time, ms (difference) | -4475 | -4475 | rounding |
| 2 | headline | Model requests (difference) | 1.78 | 1.78 | rounding |
| 2 | headline | Input tokens (difference) | 32812 | 32812 | rounding |
| 2 | headline | Wall time, ms (difference) | 975 | 975 | rounding |
| 2 | scale | Model requests (difference) | -5.50 | -5.50 | exact |
| 2 | scale | Input tokens (difference) | -84431 | -84431 | rounding |
| 2 | scale | Wall time, ms (difference) | -4943 | -4943 | rounding |
| 3 | headline | Model requests (difference) | 0.45 | 0.45 | exact |
| 3 | headline | Input tokens (difference) | 6257 | 6257 | rounding |
| 3 | headline | Wall time, ms (difference) | 3054 | 3054 | rounding |
| 3 | scale | Model requests (difference) | -4.92 | -4.92 | rounding |
| 3 | scale | Input tokens (difference) | -73496 | -73496 | rounding |
| 3 | scale | Wall time, ms (difference) | -10164 | -10164 | rounding |
| 4 | headline | Model requests (difference) | 1.18 | 1.18 | rounding |
| 4 | headline | Input tokens (difference) | 15249 | 15249 | rounding |
| 4 | headline | Wall time, ms (difference) | 1444 | 1444 | rounding |
| 4 | scale | Model requests (difference) | -5.62 | -5.62 | rounding |
| 4 | scale | Input tokens (difference) | -82232 | -82232 | rounding |
| 4 | scale | Wall time, ms (difference) | -10361 | -10361 | rounding |
| 5 | headline | Model requests (difference) | 0.45 | 0.45 | exact |
| 5 | headline | Input tokens (difference) | 4339 | 4339 | rounding |
| 5 | headline | Wall time, ms (difference) | 3043 | 3043 | rounding |
| 5 | scale | Model requests (difference) | -5.07 | -5.07 | rounding |
| 5 | scale | Input tokens (difference) | -75847 | -75847 | rounding |
| 5 | scale | Wall time, ms (difference) | -9296 | -9296 | rounding |

## Interval bounds: published vs republished

Republished = the in-repo method at seed 20261224. A bound matches when it equals the published value at published precision.

| Run | Suite | Measure | Published [lo, hi] | Republished [lo, hi] | Lo | Hi | Published lo in seed range | Published hi in seed range |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | headline | Model requests (difference) | [0.38, 2.65] | [0.38, 2.65] | rounding | exact | inside (0.35 to 0.40) | inside (2.63 to 2.70) |
| 1 | headline | Input tokens (difference) | [4220, 36909] | [4202, 37311] | differs | differs | inside (4134.18 to 4289.68) | inside (36871.00 to 37674.75) |
| 1 | headline | Wall time, ms (difference) | [-1978, 3272] | [-1929, 3280] | differs | differs | inside (-2029.53 to -1903.53) | inside (3217.13 to 3352.03) |
| 1 | scale | Model requests (difference) | [-11.57, 1.70] | [-11.70, 1.47] | differs | differs | inside (-11.72 to -11.55) | inside (1.45 to 1.72) |
| 1 | scale | Input tokens (difference) | [-169778, 19130] | [-170424, 17487] | differs | differs | inside (-170993.17 to -169425.97) | inside (16917.33 to 19699.93) |
| 1 | scale | Wall time, ms (difference) | [-13186, 4129] | [-13186, 4012] | rounding | differs | inside (-13186.38 to -13078.28) | inside (3875.75 to 4128.92) |
| 2 | headline | Model requests (difference) | [0.33, 4.45] | [0.33, 4.45] | rounding | exact | inside (0.33 to 0.33) | inside (4.45 to 4.48) |
| 2 | headline | Input tokens (difference) | [3774, 88665] | [3715, 88685] | differs | differs | inside (3672.35 to 3809.15) | inside (88610.80 to 88820.85) |
| 2 | headline | Wall time, ms (difference) | [-2945, 5205] | [-2980, 5254] | differs | differs | inside (-3101.00 to -2824.48) | inside (5159.68 to 5263.93) |
| 2 | scale | Model requests (difference) | [-11.33, -0.03] | [-11.48, -0.03] | differs | rounding | inside (-11.72 to -11.33) | inside (-0.18 to 0.08) |
| 2 | scale | Input tokens (difference) | [-174133, -4363] | [-177272, -4363] | differs | rounding | inside (-177908.47 to -174132.95) | inside (-5970.90 to -3401.88) |
| 2 | scale | Wall time, ms (difference) | [-12787, 2145] | [-12938, 2018] | differs | differs | inside (-12953.03 to -12771.32) | inside (1978.55 to 2144.95) |
| 3 | headline | Model requests (difference) | [-0.23, 1.43] | [-0.23, 1.43] | rounding | rounding | inside (-0.23 to -0.23) | inside (1.43 to 1.45) |
| 3 | headline | Input tokens (difference) | [-2596, 19356] | [-2625, 19477] | differs | differs | inside (-2754.78 to -2553.43) | inside (19271.20 to 19849.15) |
| 3 | headline | Wall time, ms (difference) | [-2268, 7345] | [-2268, 7345] | rounding | rounding | inside (-2473.08 to -2081.83) | inside (7267.33 to 7396.95) |
| 3 | scale | Model requests (difference) | [-10.40, 0.12] | [-10.40, 0.12] | exact | rounding | inside (-10.52 to -10.33) | inside (0.07 to 0.17) |
| 3 | scale | Input tokens (difference) | [-149941, -2376] | [-150142, -2376] | differs | rounding | inside (-151055.27 to -149227.93) | inside (-2576.70 to -2376.20) |
| 3 | scale | Wall time, ms (difference) | [-22529, 1574] | [-22596, 1545] | differs | differs | inside (-23007.67 to -22528.62) | inside (1477.23 to 1573.52) |
| 4 | headline | Model requests (difference) | [0.50, 2.13] | [0.50, 2.13] | exact | rounding | inside (0.50 to 0.53) | inside (2.10 to 2.15) |
| 4 | headline | Input tokens (difference) | [4765, 31379] | [4642, 31379] | differs | rounding | inside (4515.68 to 4852.98) | inside (31147.30 to 31684.78) |
| 4 | headline | Wall time, ms (difference) | [-1819, 4014] | [-1873, 4014] | differs | rounding | inside (-1936.83 to -1739.43) | inside (3999.88 to 4075.10) |
| 4 | scale | Model requests (difference) | [-10.97, -0.68] | [-11.22, -0.68] | differs | rounding | inside (-11.20 to -10.80) | inside (-0.82 to -0.57) |
| 4 | scale | Input tokens (difference) | [-161442, -13899] | [-163187, -13899] | differs | rounding | inside (-163937.10 to -157570.10) | inside (-14771.07 to -12768.18) |
| 4 | scale | Wall time, ms (difference) | [-24258, 4961] | [-24269, 4961] | differs | rounding | inside (-24279.98 to -24258.45) | inside (4861.45 to 5564.88) |
| 5 | headline | Model requests (difference) | [0.08, 0.83] | [0.08, 0.83] | rounding | rounding | inside (0.08 to 0.10) | inside (0.83 to 0.83) |
| 5 | headline | Input tokens (difference) | [1030, 7784] | [1069, 7792] | differs | differs | inside (928.35 to 1105.78) | outside (7792.05 to 7953.25) |
| 5 | headline | Wall time, ms (difference) | [825, 5344] | [843, 5314] | differs | differs | inside (807.13 to 898.33) | inside (5224.18 to 5344.70) |
| 5 | scale | Model requests (difference) | [-9.98, -0.27] | [-10.15, -0.27] | differs | rounding | inside (-10.22 to -9.98) | inside (-0.43 to -0.23) |
| 5 | scale | Input tokens (difference) | [-150133, -3740] | [-151552, -3740] | differs | rounding | inside (-152665.93 to -149753.23) | inside (-5539.17 to -3183.37) |
| 5 | scale | Wall time, ms (difference) | [-18810, -508] | [-19048, -508] | differs | rounding | inside (-19167.90 to -18789.53) | inside (-627.82 to -507.53) |

## Success counts: published vs reproduced

| Run | Suite | Pairs | Branch passed | Main passed | Branch only | Main only | Both | Neither | Verdict |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 1 | headline | 40 | 40 | 40 | 0 | 0 | 40 | 0 | exact |
| 1 | scale | 60 | 57 | 58 | 2 | 3 | 55 | 0 | exact |
| 2 | headline | 40 | 40 | 40 | 0 | 0 | 40 | 0 | exact |
| 2 | scale | 60 | 57 | 54 | 6 | 3 | 51 | 0 | exact |
| 3 | headline | 40 | 40 | 40 | 0 | 0 | 40 | 0 | exact |
| 3 | scale | 60 | 56 | 51 | 9 | 4 | 47 | 0 | exact |
| 4 | headline | 40 | 40 | 40 | 0 | 0 | 40 | 0 | exact |
| 4 | scale | 60 | 60 | 55 | 5 | 0 | 55 | 0 | exact |
| 5 | headline | 40 | 40 | 40 | 0 | 0 | 40 | 0 | exact |
| 5 | scale | 60 | 60 | 55 | 5 | 0 | 55 | 0 | exact |
