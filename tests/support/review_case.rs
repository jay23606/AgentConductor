//! GitHub #1385: a verified candidate waiting for approval, with a stand-in Slack behind the fake curl.
use crate::{support, test_env};
use agentconductor::{
    messenger::{
        self, Settings,
        review::{Desk, tick},
    },
    plan::Plan,
    workflow::{self, decisions},
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

pub const EXE: &str = env!("CARGO_BIN_EXE_agentconductor");

pub struct Case {
    env: test_env::Env,
    pub root: PathBuf,
    pub desk: PathBuf,
    pub run: PathBuf,
    pub settings: Settings,
    pub now: u64,
    pub stamp: u32,
}

impl Case {
    /// A verified candidate that waits for approval, with a fake Slack behind the fake curl.
    pub fn new(coordinator: Option<&str>) -> Self {
        let mut env = test_env::lock();
        let (root, plan) = support::setup("shared");
        env.set("HOME", root.join("home"));
        env.set("AGENTCONDUCTOR_MESSENGER_POLL_SECONDS", "0");
        let (desk, curl) = (root.join("desktop"), root.join("curl"));
        std::fs::create_dir_all(curl.join("post")).unwrap();
        std::fs::create_dir_all(&desk).unwrap();
        let script = root.join("fake-curl");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nd={0}\ncat > $d/last.stdin\nif grep -q conversations.history $d/last.stdin; then echo x >> $d/fetches; cat $d/response.json; else n=$(ls $d/post | wc -l | tr -d ' '); cp $d/last.stdin $d/post/$(printf %03d $n).stdin; fi\n",
                curl.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        env.set("AGENTCONDUCTOR_MESSENGER_CURL", &script);
        messenger::save_secret(&desk, Some("https://hooks.example.test/x")).unwrap();
        messenger::save_secret_value(&desk, Some("token"), Some("xoxb-test-token")).unwrap();
        let run = desk.join("run-1");
        if let Some(mode) = coordinator {
            let mut profile = plan.agents[0].clone();
            profile.id = "coordinator".into();
            profile.permission_mode = "read_only".into();
            profile.executable = support::amend_fixture().to_string_lossy().into_owned();
            profile.args = vec![mode.into()];
            std::fs::write(
                agentconductor::native_guard::orchestrator_path(&run),
                serde_json::to_vec(&profile).unwrap(),
            )
            .unwrap();
        }
        execute(plan, &root, &run);
        let case = Self {
            env,
            root,
            desk,
            run,
            settings: Settings {
                enabled: true,
                reviews: true,
                mergers: vec!["UMERGE".into()],
                decisions: true,
                approvers: vec!["UTOOL".into()],
                slack_channel: Some("C1".into()),
                ..Default::default()
            },
            now: 1_000_000,
            stamp: 100,
        };
        case.inbox(&[]);
        case
    }
    pub fn inbox(&self, messages: &[(&str, String, u32)]) {
        let messages: Vec<Value> = messages
            .iter()
            .map(|(user, text, ts)| json!({"user":user,"text":text,"ts":format!("{ts}.0")}))
            .collect();
        std::fs::write(
            self.root.join("curl/response.json"),
            json!({"ok":true,"messages":messages}).to_string(),
        )
        .unwrap();
    }
    pub fn tick(&self) {
        let desk = Desk {
            root: &self.desk,
            settings: &self.settings,
            name: "Team",
            goal: "secret goal text",
            exe: Path::new(EXE),
        };
        tick(&desk, &self.run, self.now).unwrap();
    }
    /// One reply, then one poll. Returns what the channel received because of it.
    pub fn reply(&mut self, user: &str, text: String) -> Vec<String> {
        let before = self.posts().len();
        self.stamp += 1;
        self.inbox(&[(user, text, self.stamp)]);
        self.tick();
        self.posts().split_off(before)
    }
    pub fn posts(&self) -> Vec<String> {
        let mut files: Vec<_> = std::fs::read_dir(self.root.join("curl/post"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        files
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap())
            .collect()
    }
    pub fn code(&self) -> String {
        let state: Value = serde_json::from_slice(
            &std::fs::read(self.desk.join("messenger-review.json")).unwrap(),
        )
        .unwrap();
        state["offer"]["code"].as_str().unwrap().into()
    }
    pub fn state(&self) -> String {
        workflow::load(&self.run).unwrap().state
    }
    pub fn rows(&self) -> Vec<(String, String)> {
        decisions::list(&self.run)
            .unwrap()
            .iter()
            .filter(|r| r["kind"] == "messenger")
            .map(|r| {
                (
                    r["judgment"].as_str().unwrap().into(),
                    r["detail"].as_str().unwrap().into(),
                )
            })
            .collect()
    }
    pub fn close(self) {
        drop(self.env);
        let _ = std::fs::remove_dir_all(self.root);
    }
}

fn execute(plan: Plan, root: &Path, run: &Path) {
    let report = tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(workflow::run(plan, &root.join("repo"), run, 20))
        .unwrap();
    assert_eq!(report.state, "waiting_approval", "{:?}", report.error);
}
