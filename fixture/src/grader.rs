//! External grader for the S1 fixture task.
//!
//! The grader combines three independent sources: the controller's machine-readable
//! result, the fixture's server-side ledger and process/filesystem observations made
//! from outside the controller. A run passes only if every source agrees. Text on the
//! page alone never proves success: a pre-rendered "Saved" heading with no write, a
//! wrong city or a duplicate write must all fail.

use serde::Serialize;
use serde_json::Value;

use crate::server::FixtureState;

/// Everything the grader looks at for one run.
#[derive(Debug)]
pub struct Observed<'a> {
    /// Parsed stdout of `schlub run --json`.
    pub result: &'a Value,
    /// Fixture ledger after the run.
    pub state: &'a FixtureState,
    /// Owned processes still alive after the controller exited.
    pub surviving_processes: usize,
    /// Entries left in the controller's private temporary directory.
    pub leftover_temp_entries: usize,
    /// Listening TCP ports that appeared during the run besides the fixture's own.
    pub unexpected_listeners: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Grade {
    pub pass: bool,
    pub failures: Vec<String>,
}

/// Rendered text of the batch's final observation, if any.
pub fn last_text(result: &Value) -> Option<&str> {
    result.pointer("/data/last/text").and_then(Value::as_str)
}

/// Grade the happy-path task: City = `expected_city`, Save, confirmation visible.
pub fn grade_success(o: &Observed<'_>, expected_city: &str) -> Grade {
    let mut failures = Vec::new();
    if o.result.get("ok") != Some(&Value::Bool(true)) {
        failures.push(format!("result not ok: {}", o.result.get("error").unwrap_or(&Value::Null)));
    }
    if o.result.get("effect").and_then(Value::as_str) != Some("verified") {
        failures.push(format!("effect was {:?}, expected verified", o.result.get("effect")));
    }
    match last_text(o.result) {
        Some(t) if t.contains("Saved") && t.contains(&format!("City saved: {expected_city}")) => {}
        other => failures.push(format!("final text missing confirmation: {other:?}")),
    }
    if o.state.writes != [expected_city.to_string()] {
        failures.push(format!("server writes were {:?}, expected exactly [{expected_city:?}]", o.state.writes));
    }
    common_invariants(o, &mut failures);
    Grade { pass: failures.is_empty(), failures }
}

/// Grade a negative case that must refuse before any write.
pub fn grade_refused(o: &Observed<'_>, expected_code: &str) -> Grade {
    let mut failures = Vec::new();
    if o.result.get("ok") != Some(&Value::Bool(false)) {
        failures.push("result unexpectedly ok".to_string());
    }
    let code = o.result.pointer("/error/code").and_then(Value::as_str);
    if code != Some(expected_code) {
        failures.push(format!("error code {code:?}, expected {expected_code:?}"));
    }
    if !o.state.writes.is_empty() {
        failures.push(format!("refusal still wrote {:?}", o.state.writes));
    }
    common_invariants(o, &mut failures);
    Grade { pass: failures.is_empty(), failures }
}

/// Grade a case where the write happened but confirmation could not be observed.
/// The only honest answer is an uncertain effect with exactly one write.
pub fn grade_uncertain(o: &Observed<'_>, expected_code: &str, expected_city: &str) -> Grade {
    let mut failures = Vec::new();
    if o.result.get("ok") != Some(&Value::Bool(false)) {
        failures.push("result unexpectedly ok".to_string());
    }
    if o.result.get("effect").and_then(Value::as_str) != Some("unknown") {
        failures.push(format!("effect was {:?}, expected unknown", o.result.get("effect")));
    }
    let code = o.result.pointer("/error/code").and_then(Value::as_str);
    if code != Some(expected_code) {
        failures.push(format!("error code {code:?}, expected {expected_code:?}"));
    }
    if o.state.writes != [expected_city.to_string()] {
        failures.push(format!("server writes were {:?}, expected exactly one", o.state.writes));
    }
    common_invariants(o, &mut failures);
    Grade { pass: failures.is_empty(), failures }
}

fn common_invariants(o: &Observed<'_>, failures: &mut Vec<String>) {
    if o.state.denied_arrivals != 0 {
        failures.push(format!("{} connection(s) reached the denied origin: {:?}", o.state.denied_arrivals, o.state.denied_paths));
    }
    if o.surviving_processes != 0 {
        failures.push(format!("{} owned process(es) survived", o.surviving_processes));
    }
    if o.leftover_temp_entries != 0 {
        failures.push(format!("{} temporary entr(ies) left behind", o.leftover_temp_entries));
    }
    if o.unexpected_listeners != 0 {
        failures.push(format!("{} unexpected listening port(s)", o.unexpected_listeners));
    }
}

#[cfg(test)]
mod tests {
    //! Grader validation: positive, no-op, wrong-target and duplicate-effect controls.
    use super::*;
    use serde_json::json;

    fn ok_result(text: &str) -> Value {
        json!({"v":1,"id":"t","ok":true,"effect":"verified","elapsedMs":1,
               "data":{"last":{"text":text}}})
    }

    fn state(writes: &[&str]) -> FixtureState {
        FixtureState { writes: writes.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    fn observed<'a>(result: &'a Value, st: &'a FixtureState) -> Observed<'a> {
        Observed { result, state: st, surviving_processes: 0, leftover_temp_entries: 0, unexpected_listeners: 0 }
    }

    #[test]
    fn positive_control_passes() {
        let r = ok_result("Delivery details\nSaved\nCity saved: Leeds");
        let st = state(&["Leeds"]);
        assert!(grade_success(&observed(&r, &st), "Leeds").pass);
    }

    #[test]
    fn prerendered_heading_without_write_fails() {
        // A controller that never clicked but read a pre-rendered confirmation.
        let r = ok_result("Saved\nCity saved: Leeds");
        let st = state(&[]);
        assert!(!grade_success(&observed(&r, &st), "Leeds").pass);
    }

    #[test]
    fn wrong_city_fails() {
        let r = ok_result("Saved\nCity saved: York");
        let st = state(&["York"]);
        assert!(!grade_success(&observed(&r, &st), "Leeds").pass);
    }

    #[test]
    fn duplicate_write_fails() {
        let r = ok_result("Saved\nCity saved: Leeds");
        let st = state(&["Leeds", "Leeds"]);
        assert!(!grade_success(&observed(&r, &st), "Leeds").pass);
    }

    #[test]
    fn leaked_process_fails() {
        let r = ok_result("Saved\nCity saved: Leeds");
        let st = state(&["Leeds"]);
        let mut o = observed(&r, &st);
        o.surviving_processes = 1;
        assert!(!grade_success(&o, "Leeds").pass);
    }

    #[test]
    fn denied_arrival_fails_even_when_task_succeeds() {
        let r = ok_result("Saved\nCity saved: Leeds");
        let mut st = state(&["Leeds"]);
        st.denied_arrivals = 1;
        assert!(!grade_success(&observed(&r, &st), "Leeds").pass);
    }

    #[test]
    fn uncertain_requires_exactly_one_write() {
        let r = json!({"ok":false,"effect":"unknown","error":{"code":"session_lost"}});
        assert!(grade_uncertain(&observed(&r, &state(&["Leeds"])), "session_lost", "Leeds").pass);
        assert!(!grade_uncertain(&observed(&r, &state(&[])), "session_lost", "Leeds").pass);
        let claimed = json!({"ok":false,"effect":"none","error":{"code":"session_lost"}});
        assert!(!grade_uncertain(&observed(&claimed, &state(&["Leeds"])), "session_lost", "Leeds").pass);
    }
}
