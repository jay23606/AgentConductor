//! A quota probe never holds the Room action slot or a bridge thread.
use super::*;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};

pub(in crate::ui) type Slot = Mutex<Option<Probe>>;

pub(in crate::ui) struct Probe {
    status: serde_json::Value,
    result: Option<Receiver<Result<(), String>>>,
}

impl Controller {
    pub(super) fn start_quota(&self, agent: String) -> Result<serde_json::Value, String> {
        let mut slot = self
            .quota_job
            .try_lock()
            .map_err(|_| "quota refresh is busy")?;
        if let Some(probe) = slot.as_mut() {
            probe.collect();
            if probe.result.is_some() {
                return Ok(
                    serde_json::json!({"accepted":true,"kind":"quota","id":probe.status["id"]}),
                );
            }
        }
        let id = crate::native_guard::session_id()?;
        let dir = self.dir.clone();
        let target = agent.clone();
        let (sender, result) = sync_channel(1);
        std::thread::Builder::new()
            .name("room-quota".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())
                    .and_then(|runtime| runtime.block_on(workflow::refresh_quota(&dir, &target)));
                let _ = sender.send(result);
            })
            .map_err(|e| e.to_string())?;
        let started_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as u64);
        *slot = Some(Probe {
            status: serde_json::json!({"id":id,"agent":agent,"kind":"quota","state":"running","started_ms":started_ms}),
            result: Some(result),
        });
        Ok(serde_json::json!({"accepted":true,"kind":"quota","id":id}))
    }

    pub(super) fn quota_status(&self) -> Option<serde_json::Value> {
        let mut slot = self.quota_job.try_lock().ok()?;
        Some(
            slot.as_mut()
                .map(|probe| {
                    probe.collect();
                    probe.status.clone()
                })
                .unwrap_or_default(),
        )
    }
}

impl Probe {
    fn collect(&mut self) {
        let Some(result) = self.result.as_ref() else {
            return;
        };
        let outcome = match result.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("quota worker ended unexpectedly".into()),
        };
        self.result = None;
        match outcome {
            Ok(()) => self.status["state"] = "completed".into(),
            Err(error) => {
                self.status["state"] = "failed".into();
                self.status["error"] = error.into();
            }
        }
    }
}
