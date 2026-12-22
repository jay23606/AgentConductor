#[path = "support/workflow.rs"]
mod support;

#[tokio::test]
async fn fixes_later_unknown_and_cyclic_links_once_without_writing_invalid_plans() {
    let (root, mut plan) = support::setup("shared");
    let exe = root.join(if cfg!(windows) {
        "planner.exe"
    } else {
        "planner"
    });
    assert!(
        std::process::Command::new("rustc")
            .args(["tests/support/plan_dependency_agent.rs", "-o"])
            .arg(&exe)
            .status()
            .unwrap()
            .success()
    );
    plan.agents[0].executable = exe.to_string_lossy().into_owned();
    plan.agents[0].permission_mode = "read_only".into();
    for (mode, diagnostic) in [
        ("later", "later phase"),
        ("unknown", "does not exist"),
        ("cycle", "cycle"),
        ("still-bad", "does not exist"),
        ("earlier", ""),
        ("single", "does not exist"),
    ] {
        plan.agents[0].args = vec![mode.into()];
        let dir = root.join(mode);
        let tree = root.join(format!("{mode}-tree"));
        let result = agentconductor::planner::generate_from(
            "Plan required work",
            &plan.agents,
            "mock",
            &root.join("repo"),
            &dir,
            &agentconductor::planner::PlanInputs {
                roles: &Default::default(),
                reference: None,
                context: None,
                rules: None,
                phases_root: (mode != "single").then_some(tree.as_path()),
            },
        )
        .await;
        if mode == "still-bad" {
            let error = result.unwrap_err();
            for part in ["01-plan", "design", "missing"] {
                assert!(error.contains(part), "{error}");
            }
            assert!(!dir.join("plan.json").exists());
            assert!(!tree.join("plan/plan.json").exists());
        } else {
            let generated = result.unwrap_or_else(|error| panic!("{mode}: {error}"));
            assert_eq!(generated.tasks.len(), 2);
            if mode == "earlier" {
                let index: serde_json::Value =
                    serde_json::from_slice(&std::fs::read(tree.join("plan/plan.json")).unwrap())
                        .unwrap();
                assert_eq!(
                    index["phases"][1]["specs"][0]["depends_on"],
                    serde_json::json!([])
                );
            }
        }
        let prompt = std::fs::read_to_string(dir.join("prompt.txt")).unwrap();
        assert!(
            prompt.contains(if mode == "single" {
                "IDs in the returned tasks array"
            } else {
                "same phase"
            }),
            "{mode}"
        );
        if mode == "earlier" {
            assert!(!dir.join("process-retry").exists());
        } else {
            assert!(dir.join("process-retry").exists(), "{mode}");
            for detail in [diagnostic, "design", "base"] {
                assert!(prompt.contains(detail), "{mode}: missing {detail}");
            }
        }
    }
    std::fs::remove_dir_all(root).unwrap();
}
