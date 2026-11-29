# ADR 0013 — Widget names and edge layout presets

Status: Proposed; targeted acceptance pending.

## Names

A widget has an optional settings-only custom name, independent of its stable ID and kind. Empty or cleared names use the localized kind and ID. Display both custom name and kind in the settings list, overview and editor, and include the name in search. Duplicate names are permitted; duplication preserves the name and creates a new ID. Native validation accepts trimmed names up to 64 UTF-16 code units without control characters. The UI trims on save. Store the optional field in the existing schema-1 layout and omit it when empty. Legacy files load unchanged; older binaries with deny_unknown_fields reject files containing custom names, so back up before downgrading.

Names are not injected into widget WebViews, exported as diagnostic text, or used in rendering, grouping or identity. Reconciliation clears name metadata from render plans so a name-only change does not recreate a healthy surface. The saved-layout fingerprint may change on rename. Desktop visuals retain their existing labels and kind-specific behavior.

## Presets

Provide left, right, top and bottom arrangements for one selected connected screen or all connected screens independently. Pack in ascending ID order along the chosen edge, wrapping inward into columns or rows. Prefer 12 physical pixels of margin/gap; retry without spacing if needed. Preserve the current widget dimensions, modes, settings, enabled flags and saved screen assignments. Include disabled configured widgets, regardless of list filters. If the bounded shelf algorithm cannot fit a layout without overlap, report failure and leave the entire draft unchanged; do not resize or silently stack. It is a deterministic heuristic, not an exhaustive packing solver. If a saved screen is missing and widgets currently fall back to a targeted display, require explicit reassignment before arranging it.

Presets update only the settings draft and the existing multi-monitor overview; Save and apply remains the explicit commit. Undo restores the prior draft immediately after a successful preset, until another draft modification or save/reload. No continuous alignment constraint, automatic reflow, new IPC, renderer change or OS mutation. Existing auto-placement of newly added widgets remains unchanged.

## Validation

Unit coverage for legacy/default names, validation, round trip, clearing, localized labels, four edges, variable sizes, disabled widgets, screen scope, overflow and missing displays. Verify rename persistence and unchanged native surface label/history, search, undo, saved coordinates and visual placement on Windows. Re-run focus/click-through and multi-display checks for changed geometry.
