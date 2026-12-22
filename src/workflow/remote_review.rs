//! GitHub #1385: what a messenger approver may decide about the current candidate.
use super::*;

/// The run and, when it may be approved from outside the desktop, the fingerprint of exactly what
/// would be approved. The inner error says why only the desktop may approve it.
pub fn remote_review(dir: &Path) -> Result<(Report, Result<String, String>), String> {
    let _lock = Lock::acquire(dir)?;
    let report = load(dir)?;
    let ready = if report.state != "waiting_approval" {
        Err("run is not waiting for approval".into())
    } else if dir.join("stop.request").exists() {
        Err("Stop revoked merge approval".into())
    } else if super::auto_merge::delivery_blocked(&report) {
        Err(crate::ui::messages::text("messenger.review.needs_desktop").into())
    } else {
        super::approval::binding(dir, &report)
    };
    Ok((report, ready))
}
