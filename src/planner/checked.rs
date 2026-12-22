use super::*;
use crate::{
    phases::{self, PhaseSpec},
    plan::{
        Task,
        dependencies::{self, DependencyError},
    },
    ui::messages,
};

pub(super) enum Invalid {
    Dependency {
        phase: Option<String>,
        task: String,
        dependency: String,
        cycle: bool,
        later_phase: Option<String>,
        valid_ids: String,
    },
    Other(String),
}

impl From<String> for Invalid {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl Invalid {
    pub(super) fn message(&self) -> String {
        match self {
            Self::Dependency {
                phase,
                task,
                dependency,
                cycle,
                later_phase,
                ..
            } => messages::render(
                if *cycle {
                    "native.plan_dependency_cycle"
                } else if later_phase.is_some() {
                    "native.plan_dependency_later"
                } else {
                    "native.plan_dependency_unknown"
                },
                &[
                    (
                        "phase",
                        phase
                            .as_deref()
                            .unwrap_or_else(|| messages::text("native.plan_dependency_single")),
                    ),
                    ("task", task),
                    ("dependency", dependency),
                    ("later", later_phase.as_deref().unwrap_or_default()),
                ],
            ),
            Self::Other(message) => message.clone(),
        }
    }

    pub(super) fn correction(&self, phased: bool) -> Option<String> {
        match self {
            Self::Dependency { phase, task, dependency, cycle, later_phase, valid_ids } => {
                let context = phase.as_deref().unwrap_or("the returned tasks array");
                let reason = if *cycle {
                    "this edge completes a dependency cycle".into()
                } else if let Some(later) = later_phase {
                    format!("the ID belongs to later phase {later}")
                } else {
                    "the ID does not exist in the returned plan".into()
                };
                Some(format!(
                    "In {context}, task {task} references {dependency}: {reason}. Valid dependency IDs in {context}: {valid_ids}. Fix the reference or move the dependent task if the plan is phased and the intended order requires it. Keep the intended work and prerequisites, use only existing IDs in the same task list, and remove all cycles. Return the corrected complete plan."
                ))
            }
            Self::Other(error) if phased && (
                error.contains("unsafe or overlapping scope") ||
                error.contains(crate::plan::EMPTY_PATHS) ||
                error.contains(crate::plan::VACUOUS_CHECK)) => Some(
                "Return a corrected complete plan. Keep each task's intent but give every task, a verification task too, at least one literal repo-relative file or directory path, unique and disjoint within its phase. Do not use category labels such as `score:` as paths. Every test_command must fail when the task's deliverable is missing.".into()
            ),
            _ => None,
        }
    }
}

pub(super) struct Checked {
    pub plan: Plan,
    pub phased: Option<(String, Vec<PhaseSpec>)>,
}

pub(super) fn read(
    profile: &AgentProfile,
    stdout: &Path,
    goal: &str,
    profiles: &[AgentProfile],
    roles: &RoleRules,
    phased: bool,
) -> Result<Checked, Invalid> {
    let document = |key| crate::coordinator::read_profile_document(profile, stdout, key);
    let read_tasks = || -> Result<Vec<Task>, String> {
        serde_json::from_value(document("tasks")?["tasks"].clone()).map_err(|e| e.to_string())
    };
    let validate = |mut tasks: Vec<Task>, phase: Option<&str>, later: &[PhaseSpec]| {
        crate::plan::trim_directory_slashes(&mut tasks);
        crate::roles::apply(roles, &mut tasks)?;
        let plan = Plan {
            goal: goal.into(),
            workspace_mode: WorkspaceMode::Shared,
            agents: profiles.to_vec(),
            tasks,
        };
        if (1..=12).contains(&plan.tasks.len())
            && let Err(error) = dependencies::check(&plan.tasks)
        {
            let (task, dependency, cycle) = match error {
                DependencyError::Unknown { task, dependency } => (task, dependency, false),
                DependencyError::Cycle { task, dependency } => (task, dependency, true),
            };
            let later_phase = later
                .iter()
                .find(|p| p.tasks.iter().any(|t| t.id == dependency))
                .map(|p| p.id.clone());
            return Err(Invalid::Dependency {
                phase: phase.map(str::to_owned),
                task: task.into(),
                dependency: dependency.into(),
                cycle,
                later_phase,
                valid_ids: plan
                    .tasks
                    .iter()
                    .map(|t| t.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            });
        }
        plan.validate()
            .and_then(|()| crate::plan::reject_vacuous_checks(&plan.tasks))
            .map_err(|e| phase.map_or_else(|| e.clone(), |id| format!("phase {id}: {e}")))?;
        Ok(plan)
    };
    if !phased {
        return Ok(Checked {
            plan: validate(read_tasks()?, None, &[])?,
            phased: None,
        });
    }
    // A coordinator that ignores the phase format still yields one reviewable phase.
    let (analysis, mut phases) = if let Ok(doc) = document("phases") {
        (
            doc["analysis"]
                .as_str()
                .unwrap_or("No analysis was returned by the coordinator.")
                .to_owned(),
            serde_json::from_value::<Vec<PhaseSpec>>(doc["phases"].clone())
                .map_err(|e| format!("invalid phases: {e}"))?,
        )
    } else {
        (
            "No analysis was returned by the coordinator; its tasks form a single phase.".into(),
            vec![PhaseSpec {
                id: "01-plan".into(),
                name: "plan".into(),
                tasks: read_tasks()?,
            }],
        )
    };
    phases::drop_satisfied_dependencies(&mut phases);
    let mut first = None;
    for index in 0..phases.len() {
        let (through_current, later) = phases.split_at_mut(index + 1);
        let phase = &mut through_current[index];
        let plan = validate(std::mem::take(&mut phase.tasks), Some(&phase.id), later)?;
        phase.tasks = plan.tasks.clone();
        if first.is_none() {
            first = Some(plan);
        }
    }
    Ok(Checked {
        plan: first.ok_or_else(|| "a phased plan must contain at least one phase".to_owned())?,
        phased: Some((analysis, phases)),
    })
}
