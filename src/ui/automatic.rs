//! DD-128: native opening may recover/resume only an unchanged, quiescent run.
use super::*;
impl Controller {
    /// Continue the confirmed callback switch before another action can take the slot.
    pub(super) fn resume_after_callback(
        &self,
        slot: &mut Option<Job>,
    ) -> Result<Option<serde_json::Value>, String> {
        let report = workflow::load(&self.dir)?;
        if report.state != "blocked" || self.dir.join("stop.request").exists() {
            return Ok(None);
        }
        let revision = workflow::revision(&report)?;
        let mut args = vec![
            "ui-action".into(),
            self.dir.to_string_lossy().into_owned(),
            revision.clone(),
        ];
        args.extend(Action::Resume {}.args(&report, &self.dir)?);
        let mut next = self.launch_locked("resume", &args, &revision, slot)?;
        next["state"] = "running".into();
        Ok(Some(next))
    }

    pub(super) fn automatic(&self, enabled: bool) -> Result<(), String> {
        let _ = workflow::ensure_availability_watcher(&self.dir, &self.exe);
        let recovery = workflow::automatic_recover(&self.dir, enabled)?;
        if !recovery.resume {
            return Ok(());
        }
        let result = (|| {
            let report = workflow::load(&self.dir)?;
            let revision = workflow::revision(&report)?;
            let mut args = vec![
                "ui-action".into(),
                self.dir.to_string_lossy().into_owned(),
                revision.clone(),
            ];
            args.extend(Action::Resume {}.args(&report, &self.dir)?);
            let mut job = self.lock_job()?;
            self.launch_locked("auto_resume", &args, &revision, &mut job)
        })();
        match result {
            Ok(_) => workflow::automatic_resume_result(&self.dir, true, None),
            Err(error) => workflow::automatic_resume_result(&self.dir, false, Some(&error)),
        }
    }
}
