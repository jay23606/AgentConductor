//! GitHub #1367: why a coordinator cannot run read-only, and where the operator fixes it.
use crate::{adapters, plan::AgentProfile, protocol::Provider};

/// The refusal shown for coordinator chat, naming changed options for standard Claude and Codex profiles.
pub(super) fn not_read_only(profile: &AgentProfile) -> String {
    let id = profile.id.as_str();
    let mode = profile.permission_mode.as_str();
    let changed = changed_options(profile);
    if changed.is_empty() {
        return crate::ui::messages::render(
            "native.coordinator_not_read_only",
            &[("id", id), ("mode", mode)],
        );
    }
    let mut text = crate::ui::messages::render(
        "native.coordinator_args_changed",
        &[("id", id), ("mode", mode), ("options", &changed.join(", "))],
    );
    if profile.parser == Provider::Claude {
        text.push(' ');
        text.push_str(crate::ui::messages::text(
            "native.coordinator_callback_hint",
        ));
    }
    text
}

/// Option names (never values, which may be secrets) that differ from the nearest standard
/// template of a Claude or Codex profile; empty for any other CLI.
fn changed_options(profile: &AgentProfile) -> Vec<String> {
    let program = crate::executable::program_name(&profile.executable);
    if !matches!(
        (profile.parser, program.as_str()),
        (Provider::Claude, "claude") | (Provider::Codex, "codex")
    ) {
        return vec![];
    }
    let options = |args: &[String]| -> Vec<String> {
        args.iter()
            .filter(|a| a.starts_with('-'))
            .map(|a| a.split('=').next().unwrap_or(a).to_string())
            .collect()
    };
    let mine = options(&profile.args);
    let templates = [
        adapters::full_access_args(profile.parser),
        adapters::invocation(profile.parser, None, "{task_file}")
            .ok()
            .map(|i| i.args),
    ];
    templates
        .into_iter()
        .flatten()
        .map(|template| {
            let theirs = options(&template);
            let mut changed: Vec<String> = mine
                .iter()
                .filter(|o| !theirs.contains(o))
                .cloned()
                .collect();
            changed.extend(theirs.iter().filter(|o| !mine.contains(o)).cloned());
            changed.sort();
            changed.dedup();
            changed
        })
        .min_by_key(Vec::len)
        .unwrap_or_default()
}
