#![cfg(unix)]
//! GitHub #1385 / DD-234 / QAS-217: a listed review approver merges, asks for changes or rejects
//! exactly the announced candidate from the messenger; nobody and nothing else can.
use agentconductor::{
    messenger::{
        self, Settings, conversation,
        review::{Command, LIFETIME, parse},
    },
    ui::setup::Startup,
    workflow::{self, decisions},
};
use review_case::{Case, EXE};
use serde_json::{Value, json};
use std::path::Path;
#[path = "support/review_case.rs"]
mod review_case;
#[path = "support/workflow.rs"]
mod support;
#[path = "support/env.rs"]
mod test_env;

#[test]
fn only_an_exact_command_is_a_command() {
    let code = || "3FA9C21B".to_owned();
    assert_eq!(parse("merge 3fa9c21b"), Some((Command::Merge, code())));
    assert_eq!(
        parse("<@U9> `Merge 3FA9C21B`"),
        Some((Command::Merge, code()))
    );
    assert_eq!(
        parse("changes 3FA9C21B rename the flag\nand test it"),
        Some((
            Command::Changes("rename the flag\nand test it".into()),
            code()
        ))
    );
    assert_eq!(
        parse("reject 3FA9C21B wrong approach"),
        Some((Command::Reject("wrong approach".into()), code()))
    );
    for text in [
        "don't merge 3FA9C21B",
        "do not merge 3FA9C21B",
        "merge 3FA9C21B later, not now",
        "merge",
        "merge everything",
        "merge 3FA9C21",
        "please merge 3FA9C21B",
        "approve 3FA9C21B",
        "@merge 3FA9C21B",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn a_review_command_never_reaches_the_coordinator_conversation() {
    let settings = Settings {
        enabled: true,
        conversation: true,
        talkers: vec!["UMERGE".into()],
        ..Default::default()
    };
    let message = messenger::Incoming {
        id: "1".into(),
        sender: "UMERGE".into(),
        ts: "1".into(),
        thread: None,
        text: "changes 3FA9C21B do it again".into(),
    };
    assert_eq!(
        conversation::accept(&settings, &mut Default::default(), &message, 1),
        conversation::Verdict::Action
    );
}

#[test]
fn a_listed_approver_merges_the_announced_candidate_once() {
    let mut case = Case::new(None);
    // The channel's history cannot answer a notice that did not exist yet.
    case.inbox(&[("UMERGE", "merge 00000000".into(), 100)]);
    case.tick();
    let (code, posts) = (case.code(), case.posts());
    assert_eq!(posts.len(), 1, "{posts:?}");
    let commit = workflow::load(&case.run).unwrap().candidate.unwrap().commit;
    assert!(posts[0].contains(&format!("merge {code}")) && posts[0].contains(&commit[..7]));
    assert!(
        !posts[0].contains(&commit[..8]),
        "a short commit is no code"
    );
    assert!(!posts[0].contains("secret goal text") && !posts[0].contains("@@"));
    case.tick();
    assert_eq!(case.posts().len(), 1, "one notice per candidate");

    // A tool approver has no merge right, a stranger's guess gets no answer, a sentence is ignored.
    let told = case.reply("UTOOL", format!("merge {code}"));
    assert!(told.len() == 1 && told[0].contains("UTOOL"), "{told:?}");
    assert!(case.reply("U7", "merge 12345678".into()).is_empty());
    assert!(
        case.reply("UMERGE", format!("don't merge {code}"))
            .is_empty()
    );
    assert_eq!(case.reply("UMERGE", "merge 12345678".into()).len(), 1);
    assert!(
        case.reply("UMERGE", "reject 12345678 no".into()).is_empty(),
        "that code may belong to a tool request"
    );
    assert_eq!(case.state(), "waiting_approval");

    // Two people answer at once: the first one decides and the second is told.
    let before = case.posts().len();
    case.settings.mergers.push("USECOND".into());
    case.inbox(&[
        ("UMERGE", format!("merge {code}"), 200),
        ("USECOND", format!("reject {code} too late"), 201),
    ]);
    case.tick();
    assert_eq!(case.state(), "completed");
    let told = case.posts().split_off(before);
    assert!(told.len() == 2 && told[0].contains("UMERGE"), "{told:?}");
    assert!(case.root.join("repo/one.txt").exists());
    let rows = case.rows();
    assert!(
        rows.iter()
            .any(|(result, detail)| result == "merged" && detail.contains("UMERGE")),
        "{rows:?}"
    );
    assert_eq!(rows.last().unwrap().0, "refused");
    assert!(case.desk.join("messenger-audit.sqlite").exists());

    let fetches = std::fs::read_to_string(case.root.join("curl/fetches")).unwrap();
    case.tick();
    assert_eq!(
        std::fs::read_to_string(case.root.join("curl/fetches")).unwrap(),
        fetches,
        "nothing is read when no candidate waits"
    );
    case.close();
}

#[test]
fn an_expired_or_overtaken_code_is_refused_and_a_new_one_follows() {
    let mut case = Case::new(None);
    case.tick();
    let first = case.code();
    case.now += LIFETIME;
    assert_eq!(case.reply("UMERGE", format!("merge {first}")).len(), 1);
    assert_eq!(case.state(), "waiting_approval");
    case.tick();
    let second = case.code();
    assert_ne!(first, second);
    assert_eq!(case.reply("UMERGE", format!("merge {first}")).len(), 1);
    assert_eq!(
        case.code(),
        second,
        "an old code does not spend the live one"
    );

    // The evidence no longer matches what was announced: nothing is approved.
    let run = case.run.clone();
    let diff = std::fs::read(run.join("diff.patch")).unwrap();
    std::fs::write(run.join("diff.patch"), "tampered").unwrap();
    assert_eq!(case.reply("UMERGE", format!("merge {second}")).len(), 1);
    assert_eq!(case.state(), "waiting_approval");
    std::fs::write(run.join("diff.patch"), diff).unwrap();

    // Stop holds the merge back too.
    std::fs::write(run.join("stop.request"), "{}").unwrap();
    assert_eq!(case.reply("UMERGE", format!("merge {second}")).len(), 1);
    assert_eq!(case.state(), "waiting_approval");
    std::fs::remove_file(run.join("stop.request")).unwrap();

    // A rejection needs a reason, then ends the review.
    case.reply("UMERGE", format!("reject {second}"));
    assert_eq!(case.state(), "waiting_approval");
    case.reply("UMERGE", format!("reject {second} not what I asked for"));
    let report = workflow::load(&case.run).unwrap();
    assert_eq!(report.state, "rejected");
    assert_eq!(report.error.as_deref(), Some("not what I asked for"));
    assert!(!case.root.join("repo/one.txt").exists());
    case.close();
}

#[test]
fn a_change_request_reaches_the_coordinator_as_feedback_and_a_new_code_follows() {
    let mut case = Case::new(Some("answer"));
    case.tick();
    let first = case.code();
    let long = "가".repeat(2001);
    assert_eq!(
        case.reply("UMERGE", format!("changes {first} {long}"))
            .len(),
        1
    );
    assert_eq!(case.code(), first, "a refused request keeps the code");
    let told = case.reply(
        "UMERGE",
        format!("changes {first} please reconcile the flag"),
    );
    assert_eq!(told.len(), 1, "{told:?}");
    let requests: Vec<Value> = decisions::list(&case.run)
        .unwrap()
        .into_iter()
        .filter(|r| r["kind"] == "request")
        .collect();
    let detail = requests[0]["detail"].as_str().unwrap();
    assert!(
        detail.contains("sender UMERGE") && detail.contains("please reconcile the flag"),
        "{detail}"
    );
    assert_eq!(requests.last().unwrap()["judgment"], "completed");
    // The answered request spent the code; the reviewed candidate gets a new one and still merges.
    case.tick();
    let second = case.code();
    assert_ne!(second, first);
    case.reply("UMERGE", format!("merge {second}"));
    assert_eq!(case.state(), "completed");
    case.close();
}

#[test]
fn a_failed_request_is_reported_without_local_paths() {
    let mut case = Case::new(Some("fail"));
    case.tick();
    let code = case.code();
    let told = case.reply("UMERGE", format!("changes {code} please reconcile"));
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(!told[1].contains(&*case.root.to_string_lossy()), "{told:?}");
    assert!(case.rows().iter().any(|(result, _)| result == "failed"));
    assert_eq!(case.state(), "waiting_approval");
    case.close();
}

#[test]
fn the_desktop_announces_only_when_reviews_are_on() {
    let case = Case::new(None);
    let desk = case.desk.clone();
    let startup = Startup::open(&desk, Path::new(EXE)).unwrap();
    drop(startup);
    let file = desk.join("startup.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let mut settings = case.settings.clone();
    settings.reviews = false;
    saved["last_run"] = json!(case.run.canonicalize().unwrap());
    let open = |saved: &Value| {
        std::fs::write(&file, saved.to_string()).unwrap();
        Startup::open(&desk, Path::new(EXE)).unwrap()
    };
    let look = |startup: &Startup, posts: usize| {
        for _ in 0..60 {
            startup.dispatch(br#"{"kind":"snapshot"}"#).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
            if case.posts().len() > posts {
                return true;
            }
        }
        false
    };
    // Tool decisions alone never offer a merge.
    saved["config"]["messenger"] = json!(settings);
    let startup = open(&saved);
    assert!(!look(&startup, 0));
    drop(startup);
    settings.reviews = true;
    saved["config"]["messenger"] = json!(settings);
    let startup = open(&saved);
    let log = || std::fs::read_to_string(desk.join("messenger.log")).unwrap_or_default();
    assert!(look(&startup, 0), "{}", log());
    drop(startup);
    case.close();
}
