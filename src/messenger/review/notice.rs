//! The review notice: evidence in a few lines, never the diff or file contents.
use super::Desk;
use crate::ui::messages::{render, text};
use crate::workflow::Report;
use std::path::Path;

/// Untrusted or model-written text in a notice: no secrets, no channel-wide mentions, one length.
pub(super) fn quote(value: &str, limit: usize) -> String {
    let masked = crate::bug_report::logs::mask(value).replace('<', "‹");
    let mut out: String = masked.trim().chars().take(limit).collect();
    if masked.trim().chars().count() > limit {
        out.push('…');
    }
    out
}

pub(super) fn notice(
    desk: &Desk<'_>,
    run: &Path,
    report: &Report,
    code: &str,
    blocked: Option<&str>,
) -> String {
    let korean = crate::ui::language::load() == "ko";
    let mut lines = vec![text("messenger.review.ready").to_owned()];
    if desk.settings.include_goal {
        lines.push(render(
            "messenger.review.goal",
            &[("value1", &quote(desk.goal, 300))],
        ));
    }
    lines.push(crate::messenger::detail::run_detail(
        report,
        crate::messenger::phase_position(run).as_ref(),
        korean,
    ));
    let passed = report
        .tests
        .iter()
        .filter(|t| report.test_passed(t))
        .count();
    lines.push(render(
        "messenger.review.tests",
        &[
            ("value1", &passed.to_string()),
            ("value2", &(report.tests.len() - passed).to_string()),
        ],
    ));
    if let Some(candidate) = &report.candidate {
        let (added, removed) = line_counts(report, &candidate.commit);
        lines.push(render(
            "messenger.review.changes",
            &[
                ("value1", &candidate.changed.len().to_string()),
                ("value2", &added.to_string()),
                ("value3", &removed.to_string()),
                // Seven characters: a short commit can never be read as a code.
                ("value4", &candidate.commit[..7.min(candidate.commit.len())]),
            ],
        ));
    }
    if let Some(review) = &report.latest_review {
        lines.push(render(
            "messenger.review.summary",
            &[("value1", &quote(&review.summary, 600))],
        ));
    }
    lines.push(match blocked {
        None => render("messenger.review.how_merge", &[("code", code)]),
        Some(reason) => render(
            "messenger.review.merge_blocked",
            &[("value1", &quote(reason, 300))],
        ),
    });
    lines.push(render("messenger.review.how_other", &[("code", code)]));
    lines.join("\n")
}

fn line_counts(report: &Report, commit: &str) -> (u64, u64) {
    let stat = crate::git::Repository::open(&report.repo)
        .and_then(|git| git.text(&["diff", "--numstat", &report.base, commit]))
        .unwrap_or_default();
    stat.lines().fold((0, 0), |(added, removed), line| {
        let mut columns = line.split('\t').map(|n| n.parse::<u64>().unwrap_or(0));
        (
            added + columns.next().unwrap_or(0),
            removed + columns.next().unwrap_or(0),
        )
    })
}
