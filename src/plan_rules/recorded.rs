//! GitHub #1360: the plan rules a plan was made with travel with it to its run, so execution reviews use
//! the same rules and a later edit only reaches the next plan.
use std::{fs, path::Path};

/// Kept in a plan's directory when the plan is made.
const PLAN_FILE: &str = "plan-rules.md";
/// The most rule text a coordinator review reads; the charter keeps all of it.
pub const REVIEW_LIMIT: usize = 16 * 1024;

/// Records the rules beside a plan the coordinator just made.
pub fn record(plan_directory: &Path, rules: &str) -> Result<(), String> {
    fs::write(plan_directory.join(PLAN_FILE), rules).map_err(|e| e.to_string())
}

/// At approval, hands the plan's rules to its run; a plan made without the coordinator (written by hand,
/// empty, or an earlier version) takes the rules in effect now.
pub fn hand_to_run(
    plan_directory: &Path,
    run: &Path,
    current: impl FnOnce() -> Result<String, String>,
) -> Result<(), String> {
    let rules = match fs::read_to_string(plan_directory.join(PLAN_FILE)) {
        Ok(rules) => rules,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => current()?,
        Err(error) => return Err(format!("plan rules unreadable: {error}")),
    };
    fs::write(run.with_extension(PLAN_FILE), rules).map_err(|e| e.to_string())
}

/// The rules handed to this run; none for runs started before #1360.
pub fn for_run(run: &Path) -> Option<String> {
    fs::read_to_string(run.with_extension(PLAN_FILE)).ok()
}

/// The rules as a review reads them: at most [`REVIEW_LIMIT`] bytes, cut on a character boundary and marked.
pub fn for_review(rules: &str) -> String {
    if rules.len() <= REVIEW_LIMIT {
        return rules.to_string();
    }
    let mut end = REVIEW_LIMIT;
    while !rules.is_char_boundary(end) {
        end -= 1;
    }
    format!(
        "{}\n[plan rules truncated: {} of {} bytes shown]",
        &rules[..end],
        end,
        rules.len()
    )
}
