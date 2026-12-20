//! GitHub #1360: the plan rules a plan was made with reach its run's charter and coordinator reviews unchanged.
use agentconductor::{plan::Plan, plan_rules, prompt_form, workflow::guardrail};

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ac-1360-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("plan")).unwrap();
    dir
}

#[test]
fn the_rules_a_plan_was_made_with_reach_the_run_and_its_charter() {
    let dir = scratch("handoff");
    let (plan_dir, run) = (dir.join("plan"), dir.join("run-1"));
    plan_rules::record(&plan_dir, "- Keep files under 300 lines\n").unwrap();
    plan_rules::hand_to_run(&plan_dir, &run, || panic!("recorded rules win")).unwrap();
    // An edit after approval reaches only the next plan.
    plan_rules::record(&plan_dir, "- Edited later\n").unwrap();
    assert_eq!(
        plan_rules::for_run(&run).unwrap(),
        "- Keep files under 300 lines\n"
    );
    let plan: Plan =
        serde_json::from_value(serde_json::json!({"goal":"g","agents":[],"tasks":[]})).unwrap();
    let charter = guardrail::charter(&plan, &run);
    assert_eq!(charter["plan_rules"], "- Keep files under 300 lines\n");
    assert_eq!(charter["plan_rules_sha256"].as_str().unwrap().len(), 64);
    // A plan written by hand takes the rules in effect at approval; a run from before #1360 has none.
    let manual = dir.join("manual");
    std::fs::create_dir_all(&manual).unwrap();
    plan_rules::hand_to_run(&manual, &dir.join("run-2"), || Ok("- Current\n".into())).unwrap();
    assert_eq!(
        plan_rules::for_run(&dir.join("run-2")).unwrap(),
        "- Current\n"
    );
    let old = guardrail::charter(&plan, &dir.join("run-old"));
    assert!(old["plan_rules"].is_null() && old["plan_rules_sha256"].is_null());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reviews_read_the_rules_as_operator_guidance_within_16_kib() {
    let prompt = prompt_form::review(None, "{}", Some("- TDD first"));
    let task = &prompt[prompt.find("# Task").unwrap()..prompt.find("# Format").unwrap()];
    assert!(
        task.contains("Plan rules the operator recorded") && task.contains("- TDD first"),
        "{task}"
    );
    assert!(
        task.contains("commit, push"),
        "rules task agents cannot follow are not revision reasons"
    );
    assert!(!prompt_form::review(None, "{}", None).contains("Plan rules the operator recorded"));
    let long = "가".repeat(plan_rules::REVIEW_LIMIT);
    let shown = plan_rules::for_review(&long);
    assert!(
        shown.len() < plan_rules::REVIEW_LIMIT + 100 && shown.contains("plan rules truncated"),
        "{}",
        shown.len()
    );
    assert_eq!(plan_rules::for_review("short"), "short");
}
