# Workspace role categories

GitHub #1358 groups seven persisted role IDs into six Workspace categories. Analysis and design follow the established role selection and planner validation path. Documentation and knowledge assetization share a heading and retain separate settings. The built-in rule text names all seven roles. Operator-saved rule files and existing role IDs retain their original format.

When the catalog changes, the role editor displays the default for an unavailable pinned model. Saving removes that stale pin from primary and fallback settings while retaining the ordered allowed-agent list. Tests also cover a legacy second entry used as a fallback.

The role labels can wrap and reserve space for an information control at narrow widths. Preview tests compare the same coordinator picker and Codex option explicitly, so changing the display order of role rows does not change the reference item.

Trace: R-47 / SF-40 / DD-55. Evidence: `tests/choice_controls/roles.cjs`, `tests/role_rules/models.rs`, and `tests/workspace_share.rs`.
