use super::*;

#[test]
fn slow_quota_leaves_the_run_action_and_snapshot_available() {
    let dir = std::env::temp_dir().join(format!(
        "ac-room-quota-{}",
        crate::native_guard::session_id().unwrap()
    ));
    fs::create_dir(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let executable = dir.join("quota-fixture");
    assert!(
        std::process::Command::new("rustc")
            .args(["tests/support/quota_agent.rs", "-o"])
            .arg(&executable)
            .status()
            .unwrap()
            .success()
    );
    let release = dir.join("release");
    let repo = dir.join("repo");
    fs::create_dir(&repo).unwrap();
    assert!(
        std::process::Command::new("git")
            .args(["init", "-q"])
            .arg(&repo)
            .status()
            .unwrap()
            .success()
    );
    let mut value = json!(report("failed"));
    value["repo"] = json!(repo);
    value["verification_cwd"] = json!(repo);
    value["plan"]["agents"][0]["parser"] = "codex".into();
    value["plan"]["agents"][0]["executable"] = json!(executable);
    value["plan"]["agents"][0]["environment"] = json!({"QUOTA_TEST_RELEASE":release});
    let mut store = Store::open(dir.join("state.sqlite")).unwrap();
    store.record_workflow(&value, "fixture").unwrap();
    drop(store);
    let controller = Controller {
        dir: dir.clone(),
        exe: "/usr/bin/true".into(),
        job: Default::default(),
        quota_job: Default::default(),
    };
    let revision = workflow::revision(&workflow::load(&dir).unwrap()).unwrap();
    let result = controller
        .action(ActionRequest {
            revision: revision.clone(),
            action: Action::Quota {
                agent: "one".into(),
            },
        })
        .unwrap();
    assert_eq!(result["accepted"], true);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !release.with_extension("waiting").exists() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let snapshot = controller.snapshot(false, &Default::default());
    let resume = controller.action(ActionRequest {
        revision,
        action: Action::Resume {},
    });
    fs::write(&release, "done").unwrap();
    let snapshot = snapshot.unwrap();
    assert_eq!(snapshot["quota_job"]["state"], "running");
    assert!(snapshot["job"].is_null());
    assert_eq!(snapshot["coordinator_busy"], false);
    assert_eq!(resume.unwrap()["accepted"], true);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while controller.snapshot(false, &Default::default()).unwrap()["quota_job"]["state"]
        == "running"
    {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn callback_completion_only_resumes_a_blocked_run_after_success() {
    use std::os::unix::fs::PermissionsExt;
    for (exit, stopped, expected) in [(0, false, true), (1, false, false), (0, true, false)] {
        let dir = std::env::temp_dir().join(format!(
            "ac-room-callback-{}",
            crate::native_guard::session_id().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let executable = dir.join("action-fixture");
        fs::write(
            &executable,
            "#!/bin/sh\nif [ \"$1\" = switch ]; then exit \"$2\"; fi\nexit 0\n",
        )
        .unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        let mut value = json!(report("blocked"));
        value["tasks"] =
            json!([{"id":"a","status":"pending","cwd":dir,"base":"base","artifacts":dir}]);
        let mut store = Store::open(dir.join("state.sqlite")).unwrap();
        store.record_workflow(&value, "fixture").unwrap();
        if stopped {
            fs::write(dir.join("stop.request"), "{}").unwrap();
        }
        let controller = Controller {
            dir: dir.clone(),
            exe: executable,
            job: Default::default(),
            quota_job: Default::default(),
        };
        controller
            .launch_locked(
                "native_callback",
                &["switch".into(), exit.to_string()],
                "test",
                &mut controller.lock_job().unwrap(),
            )
            .unwrap();
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut seen_resume = false;
        loop {
            let job = controller.poll().unwrap();
            seen_resume |= job["kind"] == "resume";
            if job["state"] != "running" {
                break;
            }
            assert!(std::time::Instant::now() < end);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            seen_resume, expected,
            "callback exit {exit}, Stop requested {stopped}"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
