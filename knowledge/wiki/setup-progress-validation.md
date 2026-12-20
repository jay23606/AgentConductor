# Required fields during setup

GitHub #1357 guards operator-driven forward navigation in Workspace and Agent roles. The field registry in `src/ui/required_steps.js` gives the same fields a visible required marker, accessible description, and localized validation. Use the guarded user transition for tabs and forward buttons. The renderer's internal step changes remain available to reopened and completed Goals.

Workspace drafts can be saved before all inputs are complete. Empty role assignments are valid. A role that names a retired agent requires correction before moving forward. Plan-edit saves check required task fields before the native request, while Rust still validates the full plan.

Evidence: `tests/required_steps_runtime.cjs` exercises the assembled desktop HTML through its bridge simulator. `workspace-required-marker` compares the corresponding preview element.
