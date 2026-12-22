mod checked;
mod prompt;
mod runner;
pub mod schema;
use crate::{
    plan::{AgentProfile, Plan, WorkspaceMode},
    roles::RoleRules,
};
pub use prompt::{PromptInput, plan_prompt};
use std::{fs, path::Path};

pub async fn generate(
    goal: &str,
    profiles: &[AgentProfile],
    coordinator: &str,
    repo: &Path,
    dir: &Path,
) -> Result<Plan, String> {
    generate_with_roles(goal, profiles, coordinator, repo, dir, &RoleRules::new()).await
}

/// DD-55: the operator's role rules are part of the request and checked on the result.
pub async fn generate_with_roles(
    goal: &str,
    profiles: &[AgentProfile],
    coordinator: &str,
    repo: &Path,
    dir: &Path,
    roles: &RoleRules,
) -> Result<Plan, String> {
    let inputs = PlanInputs {
        roles,
        reference: None,
        context: None,
        rules: None,
        phases_root: None,
    };
    generate_from(goal, profiles, coordinator, repo, dir, &inputs).await
}

/// Optional planning inputs from the workspace (DD-55, DD-60, DD-65).
pub struct PlanInputs<'a> {
    pub roles: &'a RoleRules,
    /// Existing plan document; untrusted reference text.
    pub reference: Option<&'a str>,
    /// Human-approved Jira/Confluence evidence; untrusted source content.
    pub context: Option<&'a str>,
    /// Effective plan rules (workspace override or global file).
    pub rules: Option<&'a str>,
    /// DD-62: slug work tree that receives an analysis and ordered phases.
    pub phases_root: Option<&'a Path>,
}

pub async fn generate_from(
    goal: &str,
    profiles: &[AgentProfile],
    coordinator: &str,
    repo: &Path,
    dir: &Path,
    inputs: &PlanInputs<'_>,
) -> Result<Plan, String> {
    let (roles, reference) = (inputs.roles, inputs.reference);
    crate::roles::validate(roles, profiles)?;
    if goal.trim().is_empty() {
        return Err("goal must be nonempty".into());
    }
    let profile = profiles
        .iter()
        .find(|p| p.id == coordinator)
        .ok_or("coordinator is not registered")?;
    let parent = dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut coordinators = crate::coordinator::fallback::Chain::workspace(
        parent,
        profiles,
        profile,
        crate::coordinator::fallback::Purpose::Planning,
    )?;
    coordinators.select()?;
    let git = crate::folder::repository(repo, &parent.join("folder-history"))?;
    let _repository_lease = crate::leases::WorkspaceLease::acquire(&git.root, dir)?;
    git.clean()?;
    let base = git.head()?;
    let ignored = git.command(&[
        "status",
        "--porcelain",
        "--ignored",
        "--untracked-files=all",
    ])?;
    fs::create_dir(dir).map_err(|e| e.to_string())?;
    let dir = dir.canonicalize().map_err(|e| e.to_string())?;
    if dir.starts_with(&git.root) {
        return Err("planning artifacts must be outside repository".into());
    }
    let contract = schema::for_plan(
        &profiles.iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
        &roles.keys().cloned().collect::<Vec<_>>(),
        inputs.phases_root.is_some(),
    );
    let schema_path = dir.join("output-schema.json");
    fs::write(
        &schema_path,
        serde_json::to_vec_pretty(&contract).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let ids: Vec<_> = profiles.iter().map(|p| &p.id).collect();
    let capabilities: Vec<_> = profiles.iter().map(|profile| serde_json::json!({
        "agent":profile.id,
        "models":profile.catalog.as_ref().map(|catalog| catalog.models.clone()).unwrap_or_default(),
        "options":profile.execution_options.iter().map(|option| serde_json::json!({
            "name":option.name,"values":option.values,"default":option.default,
            "model_values":option.model_values
        })).collect::<Vec<_>>(),
        "task_defaults":crate::agent_settings::settings_for(profile.parser, profile.agent_settings.as_ref())
            .ok().flatten().map(|s| s.capabilities["task_defaults"].clone()).unwrap_or_default()
    })).collect();
    let prompt = prompt::plan_prompt(prompt::PromptInput {
        goal,
        agent_ids: &serde_json::to_string(&ids).map_err(|e| e.to_string())?,
        capabilities: &serde_json::to_string(&capabilities).map_err(|e| e.to_string())?,
        roles,
        rules: inputs.rules,
        phased: inputs.phases_root.is_some(),
        reference,
        context: inputs.context,
    });
    if let Some(doc) = inputs.context {
        fs::write(dir.join("source-context.md"), doc).map_err(|e| e.to_string())?;
    }
    if let Some(doc) = reference {
        fs::write(dir.join("source-plan.md"), doc).map_err(|e| e.to_string())?;
    }
    // The plan decides how tasks are tested, so the coordinator is told whether git is there.
    let prompt = prompt
        + if repo.join(".git").exists() {
            "\nProject version control: the project folder is a Git repository; test_command may use git.\n"
        } else {
            "\nProject version control: the project folder is not a Git repository (AgentConductor keeps its history outside it). Do not use git in any test_command (for example `git diff --check`); check the owned files directly instead, with the project's own test runner or a node or python command.\n"
        };
    let prompt = prompt + &crate::cooperative::prompt::context(parent);
    let prompt = prompt
        + &format!(
            "\nRequired response JSON Schema (phases and tasks are arrays, never ID-keyed objects; return no additional fields):\n{}\n",
            serde_json::to_string(&contract).map_err(|e| e.to_string())?
        );
    let prompt = format!(
        "{prompt}\n\nRead-only planning execution context: the CLI runs inside a disposable exported snapshot, not the original project. Use current-directory relative paths for Glob, Grep and Read. Original absolute project paths in the goal are labels: translate them to snapshot-relative paths. Do not access the original directory or request broader permissions; inspect only snapshot files. Original project label: {}\n",
        repo.display()
    );
    let task_file = dir.join("prompt.txt");
    fs::write(&task_file, &prompt).map_err(|e| e.to_string())?;
    let invocation = runner::PlanningRun {
        git: &git,
        base: &base,
        dir: &dir,
        contract: &contract,
    };
    let phased = inputs.phases_root.is_some();
    let mut next_prompt = prompt;
    let mut retried = false;
    let (selected, output, accepted) = loop {
        let (selected, process) = invocation
            .call(
                &mut coordinators,
                &next_prompt,
                if retried { "process-retry" } else { "process" },
            )
            .await?;
        if git.head()? != base
            || git.clean().is_err()
            || git.command(&[
                "status",
                "--porcelain",
                "--ignored",
                "--untracked-files=all",
            ])? != ignored
        {
            return Err("coordinator violated read-only repository contract".into());
        }
        match checked::read(
            &selected.profile,
            &process.stdout,
            goal,
            profiles,
            roles,
            phased,
        ) {
            Ok(accepted) => break (selected, process.stdout, accepted),
            Err(error) => {
                let Some(correction) = (!retried).then(|| error.correction(phased)).flatten()
                else {
                    return Err(error.message());
                };
                next_prompt += &format!(
                    "\n\nThe previous plan failed validation: {}. {correction}",
                    error.message()
                );
                fs::write(&task_file, &next_prompt).map_err(|e| e.to_string())?;
                retried = true;
            }
        }
    };
    if let (Some(root), Some((analysis, phases))) = (inputs.phases_root, accepted.phased) {
        crate::phases::write(root, &analysis, &phases)?;
    }
    let plan = accepted.plan;
    fs::write(
        dir.join("plan.json"),
        serde_json::to_vec_pretty(&plan).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    // DD-92: an English slug proposed by the coordinator; ignored unless valid.
    if let Some(slug) =
        crate::coordinator::read_profile_document(&selected.profile, &output, "slug")
            .ok()
            .and_then(|d| d["slug"].as_str().map(str::to_owned))
            .filter(|s| crate::slugs::validate_base(s).is_ok())
    {
        fs::write(dir.join("slug.txt"), slug).map_err(|e| e.to_string())?;
    }
    if let Some(switch) = &selected.switch {
        fs::write(
            dir.join("coordinator-fallback.json"),
            serde_json::to_vec(switch).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(plan)
}
