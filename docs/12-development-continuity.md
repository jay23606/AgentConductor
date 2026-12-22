# Development continuity

Use shared agentmemory project `AgentConductor` for Codex–Claude development handoffs.
Keep engineering records in English and brief the operator in Korean. Do not place
internal handoffs or implementation plans in the public README.

## Checkpoint procedure

Save a durable checkpoint after each verified work unit and before yielding for an
account limit. Record intermediate decisions when a unit is too large to finish.
Frequent checkpoints preserve continuity even if interruption occurs without warning.

Each handoff must contain:

1. Repository URL, local checkout path, branch, exact HEAD and remote HEAD.
2. Dirty files, their purpose and the location of any preserved patch or Git stash.
3. Requirement/use-case/design references and Plan → Task → Verify → Complete status.
4. Test command, platform, source revision, passed/failed/ignored counts and evidence.
5. CI run IDs with observed terminal status; never label an old running run current.
6. Remaining work in execution order, unresolved findings and the next concrete check.
7. Owned process/session IDs, cleanup status, pending approvals and sensitive-data limits.

The receiving agent recalls shared memory, checks actual Git history and CI, and
preserves local changes before updating the checkout. A different checkout path is
not evidence that work is missing. Do not blindly replay an older patch if the
remote history already includes it. Revalidate source fingerprints after integration.
