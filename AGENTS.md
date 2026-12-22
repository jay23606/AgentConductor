# AgentConductor

Shared rules for every coding agent. Edit them here; `CLAUDE.md` imports this file.

- Reply to the user in Korean. Write docs, code, commits and pull requests in English; issue bodies and comments are in Korean.
- Each agent edits only in its own worktree. Agents work at the same time, so an edit in another agent's worktree can destroy its uncommitted work.
- Run the tests for what you changed, once. Run the full suite once before a release. CI runs once per release, on the release pull request, because a run takes more than half an hour.
- Local cargo runs use `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`, because debug builds fill the disk.
- `tests/source_layout.rs` rejects files over 300 lines and test bodies under `src/`.
- New requirements are traced through the documents listed in `docs/README.md` before code is written.
- The release procedure is in `skills/agentconductor-release/SKILL.md`.
- The repository is public: keep personal names, home paths and company names out of tracked files, issues and pull requests.
