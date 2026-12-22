//! GitHub #1385 / DD-234: review and merge a verified candidate from the messenger. The desktop
//! announces one code per candidate and reads the replies; the decision itself runs through the
//! same `ui-action` commands as the Agent Room, so no approval or merge gate is repeated here.
use super::{Settings, channel::Fetch, channel::Incoming, inbound, talk};
use crate::workflow::{self, Report};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

mod decide;
mod notice;

/// A day covers a night without an answer; an expired code is replaced only when someone uses it.
pub const LIFETIME: u64 = 24 * 3600;
const RETIRED: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Merge,
    Changes(String),
    Reject(String),
}

/// The candidate that the live code stands for.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Offer {
    code: String,
    run: PathBuf,
    candidate: String,
    diff: Option<String>,
    attempt: u32,
    /// Empty when only the desktop may approve this candidate.
    fingerprint: String,
    at: u64,
}

/// Remembered between polls and restarts (`messenger-review.json`).
#[derive(Default, Serialize, Deserialize)]
struct State {
    cursor: String,
    offer: Option<Offer>,
    /// Codes that were used, replaced or expired.
    retired: Vec<String>,
}

impl State {
    fn retire(&mut self) {
        if let Some(offer) = self.offer.take() {
            self.retired.push(offer.code);
            let extra = self.retired.len().saturating_sub(RETIRED);
            self.retired.drain(..extra);
        }
    }
}

pub struct Desk<'a> {
    pub root: &'a Path,
    pub settings: &'a Settings,
    pub name: &'a str,
    pub goal: &'a str,
    pub exe: &'a Path,
}

/// `merge CODE`, `changes CODE <text>` or `reject CODE <reason>`, optionally after mentions. The
/// command must come first and nothing may follow a merge code, so a sentence is never a command.
pub fn parse(message: &str) -> Option<(Command, String)> {
    let mut rest = message.trim();
    while rest.starts_with("<@") || rest.starts_with('@') {
        rest = rest.split_once(char::is_whitespace)?.1.trim_start();
    }
    let bare = |word: &str| {
        word.trim_matches(|c: char| matches!(c, '`' | '*' | '_' | '.' | ',' | ':'))
            .to_lowercase()
    };
    let (verb, rest) = rest.split_once(char::is_whitespace)?;
    let rest = rest.trim_start();
    let (code, words) = rest
        .split_once(char::is_whitespace)
        .map_or((rest, ""), |(code, words)| (code, words.trim()));
    let code = bare(code).to_uppercase();
    if code.len() != 8 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let command = match bare(verb).as_str() {
        "merge" if words.is_empty() => Command::Merge,
        "changes" => Command::Changes(words.into()),
        "reject" => Command::Reject(words.into()),
        _ => return None,
    };
    Some((command, code))
}

fn load(root: &Path) -> State {
    std::fs::read(root.join("messenger-review.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(root: &Path, state: &State) -> Result<(), String> {
    std::fs::write(
        root.join("messenger-review.json"),
        serde_json::to_vec(state).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn matches(offer: &Offer, run: &Path, report: &Report) -> bool {
    report.state == "waiting_approval"
        && offer.run == run
        && report
            .candidate
            .as_ref()
            .is_some_and(|c| c.commit == offer.candidate)
        && offer.diff == report.diff_hash
        && offer.attempt == report.verification_attempt
}

/// One step for the workspace's current run: announce a new candidate, or act on the replies.
pub fn tick(desk: &Desk<'_>, run: &Path, now: u64) -> Result<(), String> {
    let mut state = load(desk.root);
    let report = workflow::load(run)?;
    if report.state != "waiting_approval" {
        // Decided in the app, or the candidate is being remade.
        if state.offer.is_some() {
            state.retire();
            save(desk.root, &state)?;
        }
        return Ok(());
    }
    if crate::leases::Lease::held(&run.join("coordinator.lock"))? {
        return Ok(());
    }
    let channel = desk.settings.kind.channel();
    let (messages, refused) = channel.fetch_messages(&Fetch {
        workspace: desk.root,
        settings: desk.settings,
        cursor: &state.cursor,
    })?;
    for line in refused {
        talk::log(desk.root, &line);
    }
    let before = state.cursor.clone();
    let messages: Vec<Incoming> = messages.into_iter().filter(|m| m.ts > before).collect();
    if !state
        .offer
        .as_ref()
        .is_some_and(|o| matches(o, run, &report))
    {
        // Nothing written before the notice can answer it, so the earlier messages are skipped.
        if let Some(last) = messages.last() {
            state.cursor = last.ts.clone();
        }
        state.retire();
        announce(desk, run, &mut state, now)?;
        return save(desk.root, &state);
    }
    for message in messages {
        state.cursor = message.ts.clone();
        if let Some((command, code)) = parse(&message.text) {
            decide::decide(desk, run, &mut state, &message, command, &code, now)?;
        }
    }
    save(desk.root, &state)
}

fn announce(desk: &Desk<'_>, run: &Path, state: &mut State, now: u64) -> Result<(), String> {
    let (report, ready) = workflow::remote_review(run)?;
    let Some(candidate) = report
        .candidate
        .as_ref()
        .filter(|_| report.state == "waiting_approval")
    else {
        return Ok(());
    };
    // Random, so a code is new for every notice and cannot be derived from the commit.
    let code = inbound::code(&workflow::digest(
        format!(
            "{}|{}",
            candidate.commit,
            crate::native_guard::session_id()?
        )
        .as_bytes(),
    ));
    let blocked = ready.as_ref().err().map(String::as_str);
    let body = notice::notice(desk, run, &report, &code, blocked);
    talk::say(desk.root, desk.settings, desk.name, &body)?;
    state.offer = Some(Offer {
        code,
        run: run.into(),
        candidate: candidate.commit.clone(),
        diff: report.diff_hash.clone(),
        attempt: report.verification_attempt,
        fingerprint: ready.unwrap_or_default(),
        at: now,
    });
    Ok(())
}
