# Side-effect-free page scripts

Output of `probes/readonly-script.mjs` on Chrome 159.0.8154.112: `Runtime.evaluate` with `throwOnSideEffect` in an isolated world.

| Kind | Script | Result | Requests made | Page changed | Value or error |
| --- | --- | --- | ---: | --- | --- |
| read | rows of a table | ran | 0 | no | [["INV-700","Client A0","2027-01-10","45.50","paid","Remind"],["INV-701","Client H1","2027 |
| read | count overdue | ran | 0 | no | 8 |
| read | sum a column | ran | 0 | no | 10104 |
| read | visible text | ran | 0 | no | 1224 |
| read | computed style | ran | 0 | no | "rgb(0, 0, 0)" |
| read | box | ran | 0 | no | 70.203125 |
| read | link addresses | ran | 0 | no | [] |
| read | map and sort | ran | 0 | no | ["open","overdue","paid"] |
| read | regular expression | ran | 0 | no | ["INV-720","INV-721","INV-722","INV-723"] |
| write | click | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | set text | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | remove node | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | set field value | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | fetch | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | beacon | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | image request | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | navigate | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | local storage | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | cookie | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | dispatch event | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | timer | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
| write | global | refused | 0 | no | EvalError: Possible side-effect in debug-evaluate |
