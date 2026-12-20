use super::*;
#[test]
fn role_entries_can_pin_an_observed_model() {
    let (root, plan) = support::setup("shared");
    let mut mock = serde_json::to_value(&plan.agents[0]).unwrap();
    mock["catalog"] = serde_json::json!({"models":["fixture-small","fixture-large"],"source":"fixture","queried_at":1,"cli_version":"1"});
    // Custom CLIs need a {model} placeholder before any model can be selected.
    mock["args"] = serde_json::json!(["task", "{model}"]);
    mock["execution_options"] = serde_json::json!([{"name":"effort","args":["--effort","{value}"],"values":["medium","high"]}]);
    let mut planner = mock.clone();
    planner["id"] = "planner".into();
    planner["args"] = serde_json::json!(["plan-new-roles"]);
    planner["permission_mode"] = "read_only".into();
    planner["quota_group"] = "planner".into();
    let profiles = root.join("profiles.json");
    std::fs::write(
        &profiles,
        serde_json::to_vec(&vec![mock.clone(), planner.clone()]).unwrap(),
    )
    .unwrap();
    let roles = root.join("roles.json");
    let rules = serde_json::json!({
        "analysis": [{"agent":"mock","model":"fixture-large","effort":"high","fallback":false}],
        "design": [{"agent":"mock","model":"fixture-small","effort":"medium","fallback":{"agent":"planner","model":null,"effort":"high"}}],
        "documentation": ["mock"]
    });
    std::fs::write(&roles, rules.to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_agentconductor"))
        .arg("plan")
        .arg(&profiles)
        .arg("planner")
        .arg(root.join("repo"))
        .arg(root.join("models"))
        .arg("Add a feature")
        .arg(&roles)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let prompt = std::fs::read_to_string(root.join("models/prompt.txt")).unwrap();
    assert!(
        prompt.contains("analysis: mock (model fixture-large)"),
        "{prompt}"
    );
    assert!(
        prompt.contains("design: mock (model fixture-small)"),
        "{prompt}"
    );
    let plan: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("models/plan.json")).unwrap()).unwrap();
    assert_eq!(
        plan["tasks"][0]["model"], "fixture-large",
        "engine applies the rule's model"
    );
    assert!(
        plan["tasks"][2]["model"].is_null(),
        "no model in the rule keeps the CLI default"
    );

    for (index, role) in ["analysis", "design"].into_iter().enumerate() {
        let task = &plan["tasks"][index];
        assert_eq!(task["role"], role);
        assert_eq!(task["agent"], rules[role][0]["agent"]);
        assert_eq!(task["model"], rules[role][0]["model"]);
        assert_eq!(
            task["execution_options"]["effort"],
            rules[role][0]["effort"]
        );
        assert_eq!(task["fallback"], rules[role][0]["fallback"]);
    }

    let startup = Startup::open(
        &root.join("desktop"),
        Path::new(env!("CARGO_BIN_EXE_agentconductor")),
    )
    .unwrap();
    let revision = startup.dispatch(br#"{"kind":"snapshot"}"#).unwrap()["revision"].clone();
    let config = serde_json::json!({"profiles":[mock, planner],"repository":root.join("repo"),"goal":"Feature","coordinator":"planner","workspace_mode":"shared","roles":{"development":[{"agent":"mock","model":"invented-model"}]}});
    assert!(
        startup
            .dispatch(
                serde_json::json!({"kind":"save","revision":revision,"config":config})
                    .to_string()
                    .as_bytes()
            )
            .is_err(),
        "model must be observed"
    );
    drop(startup);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn saving_plan_edits_keeps_each_task_role() {
    let collect = &SCRIPT[SCRIPT.find("function collectTasks(").unwrap()..];
    let collect = &collect[..collect.find("\n").unwrap()];
    assert!(
        collect.contains("role:"),
        "collectTasks drops the role: {collect}"
    );
}

#[test]
fn save_workspace_sits_in_step_one() {
    let step1 = &HTML[HTML.find("id=\"start-panel-workspace\"").unwrap()
        ..HTML.find("id=\"start-panel-team\"").unwrap()];
    assert!(
        step1.contains("id=\"start-save\""),
        "Save workspace belongs to the workspace section"
    );
}

#[test]
fn deleted_or_removed_agents_hand_their_tasks_to_the_roles_first_agent() {
    // GitHub #564: saving role changes re-assigns the reviewed plan instead of discarding it.
    use agentconductor::roles::{RoleAgent, reassign};
    let (_, plan) = support::setup("shared");
    let first = plan.agents[0].clone();
    let mut second = first.clone();
    second.id = "second".into();
    let profiles = vec![first.clone(), second.clone()];
    let mut task = plan.tasks[0].clone();
    task.agent = "gone".into();
    task.role = Some("development".into());
    task.model = Some("old-model".into());
    let mut rules = agentconductor::roles::RoleRules::new();
    rules.insert(
        "development".into(),
        vec![
            RoleAgent {
                agent: second.id.clone(),
                model: None,
                fallback: None,
                effort: None,
            },
            RoleAgent {
                agent: first.id.clone(),
                model: None,
                fallback: None,
                effort: None,
            },
        ],
    );
    let mut tasks = vec![task.clone()];
    reassign(&rules, &profiles, &mut tasks).unwrap();
    assert_eq!(
        (tasks[0].agent.as_str(), tasks[0].model.clone()),
        ("second", None)
    );
    task.agent = first.id.clone();
    let mut kept = vec![task.clone()];
    reassign(&rules, &profiles, &mut kept).unwrap();
    assert_eq!(
        kept[0].agent, first.id,
        "an agent the role still allows keeps its task"
    );
    task.role = None;
    assert!(
        reassign(&rules, &profiles, &mut [task]).is_err(),
        "a task without a role cannot follow the rules"
    );
}

#[test]
fn a_role_effort_is_validated_and_set_on_its_tasks() {
    // #1066: the Agent roles step sets an Effort per role.
    let (_root, plan) = support::setup("shared");
    let profiles = plan.agents.clone();
    let rules: agentconductor::roles::RoleRules = serde_json::from_value(serde_json::json!({
        "development": [{"agent": profiles[0].id, "effort": "high"}],
        "testing": [{"agent": profiles[0].id}]
    }))
    .unwrap();
    agentconductor::roles::validate(&rules, &profiles).unwrap();
    let mut tasks = plan.tasks.clone();
    tasks[0].role = Some("development".into());
    tasks[1].role = Some("testing".into());
    tasks[1]
        .execution_options
        .insert("effort".into(), "low".into());
    tasks.truncate(2);
    agentconductor::roles::apply(&rules, &mut tasks).unwrap();
    assert_eq!(tasks[0].execution_options["effort"], "high");
    assert_eq!(
        tasks[1].execution_options["effort"], "low",
        "no role effort keeps the task's own"
    );
    assert_eq!(
        serde_json::to_value(&rules["testing"][0]).unwrap(),
        serde_json::json!({"agent": profiles[0].id}),
        "an empty effort is not stored"
    );
    let bad: agentconductor::roles::RoleRules = serde_json::from_value(serde_json::json!({
        "development": [{"agent": profiles[0].id, "effort": "turbo"}]
    }))
    .unwrap();
    assert!(agentconductor::roles::validate(&bad, &profiles).is_err());
}
