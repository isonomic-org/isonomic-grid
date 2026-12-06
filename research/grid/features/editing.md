# Editing

Prefix `EDIT`. QA plan: [editing-qa.md](editing-qa.md). Specification: B8 (editor overlay), B9 (editing, fill handle, clipboard), B20 (edits against a source), rule 1 (no panic), rule 2 (edits held by row ID), rule 8 (all or nothing; undo through the source).

## Summary

Editing changes cell values in place: open a cell, type, commit or cancel. Around that sit validation by the column's type, per-type editors, clearing, toggling, pasting, filling, adding and deleting rows, and undo. Every change goes through the data source as a batch that applies whole or not at all, and every batch is one step on an undo stack that works by sending the inverse batch through the same source.

## Expected behaviour

| ID | Behaviour |
|---|---|
| EDIT-B1 | **Start by typing.** A printable key on the active cell opens the editor with that character replacing the cell's text. |
| EDIT-B2 | **Start by opening.** Enter, F2 or a double click opens the editor with the cell's own text, caret at the end. |
| EDIT-B3 | **Two modes.** In an edit begun by typing, arrow keys commit and move. In a cell opened with its own text, arrow keys, Home and End move the caret. F2 switches the first into the second. |
| EDIT-B4 | **Commit.** Enter commits and moves down; Shift-Enter commits and moves up; Tab commits and moves to the next cell, Shift-Tab to the previous; a press elsewhere commits. |
| EDIT-B5 | **Cancel.** Escape closes the editor and leaves the value as it was. Nothing is written and nothing is added to the undo stack. |
| EDIT-B6 | **Validation.** Text the column's type cannot hold is refused: the editor stays open and marked, with the reason, until the text is fixed or the edit is cancelled. A refused edit never moves the selection. |
| EDIT-B7 | **No-op.** Committing text that parses to the value already there writes nothing and adds no undo step. |
| EDIT-B8 | **Editor overlay.** The editor sits exactly over the cell, the cell beneath is not painted, and the editor moves with the cell when the grid scrolls (B8). |
| EDIT-B9 | **Per-type editors.** Text input for text and numbers; Space toggles a yes-or-no cell without opening an editor; a select for choices; a date picker for dates (B8). |
| EDIT-B10 | **Clear.** Delete sets every editable cell in the selection to null as one step. Backspace opens an empty editor on the active cell. |
| EDIT-B11 | **Read-only.** A column, or a cell by rule, can refuse edits: no editor opens, paste and clear skip it, and the reason is available. |
| EDIT-B12 | **Batches.** Every user action is one batch of edits. A batch applies whole or not at all (rule 8). |
| EDIT-B13 | **Undo and redo.** Command-Z undoes the last batch by applying its inverse through the source; Shift-Command-Z redoes. A new edit clears the redo stack. The stack has a limit. |
| EDIT-B14 | **Paste.** A block maps onto the selection from its top-left cell, parses through each column's type, reports rejects, and is one undo step. One bad field means nothing changes. |
| EDIT-B15 | **Fill.** Dragging the fill handle copies the selection or continues a series (numbers, dates, patterns) over the dragged cells, as one step. |
| EDIT-B16 | **Rows.** Add and delete rows are edits like any other, undoable; a deleted row returns under its own ID (rule 2). |
| EDIT-B17 | **Held by ID.** An open editor belongs to a row ID and a column ID. If the row moves (a sort, a live update), the editor moves with it and commits to it. |
| EDIT-B18 | **Composition.** Input methods compose inside the editor; keys during composition go to the input method, and commit happens only on the composed text. |
| EDIT-B19 | **Against a source.** An edit shows at once and is *pending* until the source answers. A rejection puts the cell in a *failed* state with the source's message and restores the old value on dismissal (B20). |
| EDIT-B20 | **Conflicts.** A live update to a cell with a pending local edit is settled by the source's answer; an open editor is never overwritten (B20). |
| EDIT-B21 | **Events.** Each applied batch emits the changes (row, column, old, new) so an application can persist or react. |

## Edge cases

| ID | Case | Expected |
|---|---|---|
| EDIT-E1 | Start an edit on a group row, or with no active cell | Nothing happens. |
| EDIT-E2 | A second start while an editor is open | Ignored; the open editor keeps its text. |
| EDIT-E3 | The edited row is deleted or filtered out by someone else | The editor closes without writing and says why. |
| EDIT-E4 | The edited column is hidden or removed | The same. |
| EDIT-E5 | Commit moves the row under an active sort or out of an active filter | The value is written; the active cell follows the row by ID (or the row stays in place until the session ends: see [filter.md](filter.md) open question 3). |
| EDIT-E6 | Empty text committed | Null for every type; for text, see [typed-columns.md](typed-columns.md) open question 1. |
| EDIT-E7 | Text over the cell-byte limit, typed or pasted | Refused with the limit named. |
| EDIT-E8 | Paste larger than the grid from the top-left cell | Refused, or clipped with a notice: pin one. Never a partial write without saying so. |
| EDIT-E9 | Paste of one cell onto a selected range | Fills the range with that value. |
| EDIT-E10 | Paste of a block onto a range that is a whole multiple of the block | Tiles. Not a multiple: paste once from the top-left. |
| EDIT-E11 | Paste text with quoted fields, tabs and new lines inside quotes, CRLF, a trailing new line | Parsed as delimited text; the trailing new line is not an extra row. |
| EDIT-E12 | Paste onto read-only cells | Skipped and reported, or the paste is refused: pin one. |
| EDIT-E13 | Undo after the row was deleted by someone else | The inverse edit fails; the user is told; the stack entry is dropped, not retried. |
| EDIT-E14 | Undo after the cell was changed by someone else | Decide: undo writes the old value over the newer one, or refuses with `Conflict`. Recommended: refuse. |
| EDIT-E15 | Undo stack at its limit | The oldest step is dropped; undo never fails for that reason. |
| EDIT-E16 | Clear over a selection of 100 million cells | On a windowed source, one predicate-based edit if the source can; refused otherwise (B9). In memory, bounded by a limit with a clear refusal. |
| EDIT-E17 | Typing a dead key, an emoji, a surrogate pair, right-to-left text | The line editor keeps whole characters; the caret never lands inside one. |
| EDIT-E18 | A press on the editor itself | Places the caret; does not commit. |
| EDIT-E19 | Focus leaves the window with an editor open | The editor stays open; nothing is committed or lost. |
| EDIT-E20 | Enter on the last row | Commits and stays (or appends a row when a trailing "new row" is on). |
| EDIT-E21 | Space on a yes-or-no cell holding null | Becomes true. |

## Accessibility

- The editor is a real text input from the component library with the column's name as its label; the type's expectation ("a date, such as 2026-03-01") is its description.
- A refusal is announced and tied to the input as its error message; colour is not the only cue.
- Every start, commit and cancel has a key. Focus returns to the grid's active cell when the editor closes.
- Undo and redo announce what they did ("Undid paste of 12 cells").
- Pending and failed cells expose their state; a failed cell's message is reachable from the keyboard.
- Read-only cells say so.

## References

**AG Grid.**
- The service: [`edit/editService.ts` L393](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/editService.ts#L393) (`startEditing`), [L444](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/editService.ts#L444) (`stopEditing`), [L1147](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/editService.ts#L1147) (`isCellEditable`), invalid values that block commit at [L1283](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/editService.ts#L1283).
- Pending edits kept in a map beside the data until committed, which makes batch editing possible: [`edit/editModelService.ts` L182](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/editModelService.ts#L182) (`setEdit`), batch mode at [`editService.ts` L236](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/editService.ts#L236).
- One cell against a whole row as strategies: [`edit/strategy/singleCellEditStrategy.ts` L65](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/strategy/singleCellEditStrategy.ts#L65), [`fullRowEditStrategy.ts`](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/edit/strategy/fullRowEditStrategy.ts).
- Parsing typed text: [`valueService/valueService.ts` L486](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/valueService/valueService.ts#L486) (`parseValue`).
- Undo and redo of cell edits: [`undoRedo/undoRedoService.ts` L112](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/undoRedo/undoRedoService.ts#L112).
- Fill handle (enterprise): [`rangeSelection/agFillHandle.ts` L103](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/rangeSelection/agFillHandle.ts#L103).
- Lessons: the pending-edit map is the shape B20's pending and failed states need; undo there replays stored values and is cleared by sort and filter, which rule 8 avoids by going through the source.

**TanStack Table.** No editing. The core has no editor, validation or undo; an application renders its own input in a cell and writes to its own data. Lesson: everything in this file is the engine's job.

**Glide Data Grid.**
- The editing callbacks: [`data-editor/data-editor.tsx` L213](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor.tsx#L213) (`onCellEdited`), [L217](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor.tsx#L217) (`onCellsEdited`, for batches), [L277](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor.tsx#L277) (`validateCell`), [L637](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor.tsx#L637) (`onPaste`), and a trailing row for appending at [L291](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor.tsx#L291).
- The overlay editor, which finishes with a value and a movement, and tracks validity: [`internal/data-grid-overlay-editor/data-grid-overlay-editor.tsx` L36](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid-overlay-editor/data-grid-overlay-editor.tsx#L36), [L82](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid-overlay-editor/data-grid-overlay-editor.tsx#L82).
- Keys that open a cell: [`data-editor/data-editor-keybindings.ts` L133](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor-keybindings.ts#L133).
- Clipboard text and HTML decoding: [`data-editor/copy-paste.ts` L239](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/copy-paste.ts#L239).
- Lessons: "finish with a value and a movement" is exactly commit-and-move (EDIT-B4); a canvas grid needs a real input mounted over the cell, as B8 says.

**Handsontable.**
- The manager that opens, closes and moves after Enter: [`editorManager.ts` L475](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/editorManager.ts#L475) (`openEditor`), [L547](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/editorManager.ts#L547), [L613](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/editorManager.ts#L613) (`moveSelectionAfterEnter`).
- The editor's states (virgin, editing, waiting, finished) and its life cycle: [`editors/baseEditor/baseEditor.ts` L89](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/editors/baseEditor/baseEditor.ts#L89), [L529](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/editors/baseEditor/baseEditor.ts#L529) (`beginEditing`), [L592](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/editors/baseEditor/baseEditor.ts#L592) (`finishEditing`), and the "full edit mode" in which navigation keys stay in the editor: [L1319](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/editors/baseEditor/baseEditor.ts#L1319).
- Undo and redo as recorded actions: [`plugins/undoRedo/undoRedo.ts` L567](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/undoRedo/undoRedo.ts#L567) (`done`).
- Autofill: [`plugins/autofill/autofill.ts` L435](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/autofill/autofill.ts#L435) (`fillIn`). Copy and cut: [`plugins/copyPaste/copyPaste.ts` L549](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/copyPaste/copyPaste.ts#L549).
- Lessons: its "full edit mode" is the amend flag here (EDIT-B3); the *waiting* state, between commit and the validator's answer, is the pending state of B20.

**MUI X.**
- Why an edit starts and stops, as named reasons: [`editing/useGridCellEditing.ts` L143](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/editing/useGridCellEditing.ts#L143) (a printable key, paste and Delete start with the value removed: L222 to L234), [L364](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/editing/useGridCellEditing.ts#L364) (`startCellEditMode`), [L438](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/editing/useGridCellEditing.ts#L438) (stop, then an asynchronous row update that can reject).
- Row editing: [`editing/useGridRowEditing.ts`](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/editing/useGridRowEditing.ts).
- Paste into cells (premium), one row update per pasted row: [`clipboard/useGridClipboardImport.ts` L140](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid-premium/src/hooks/features/clipboard/useGridClipboardImport.ts#L140).
- Lessons: named start and stop reasons make the key table testable; an asynchronous update that can fail after the editor closed is B20's failed cell. There is no undo.

**Perspective.** The grid plugin edits in place when the table has an index; keys while editing: [`event_handlers/keydown/edit_keydown.ts` L141](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/packages/viewer-datagrid/src/ts/event_handlers/keydown/edit_keydown.ts#L141), clicks: [`event_handlers/click/edit_click.ts`](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/packages/viewer-datagrid/src/ts/event_handlers/click/edit_click.ts), which cells are editable: [`style_handlers/editable.ts`](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/packages/viewer-datagrid/src/ts/style_handlers/editable.ts). An edit is a partial update to the engine's table by its key. Lesson: an edit as "update this key" is `Edit::SetCell` by row ID; rows without a stable key cannot be edited, which is rule 2.

**Rust and the same UI framework.** The component table, the editor's table and the immediate-mode tables have no cell editing; a caller places an input element in a cell ([`component/src/table/delegate.rs` L159](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/delegate.rs#L159)). Lesson: the editor overlay, commit rules and undo here have no native precedent to lean on; the line editor in `grid-interact` and the library's input are the two parts to build from.

## Implementation strategy

**What exists.** `grid-core` has `Edit::{SetCell, InsertRow, DeleteRow, RestoreRow}`, `Change`, and `DataSource::apply` that is all or nothing. `grid-interact` has `EditLog` (apply a batch and remember its inverse; undo and redo through the source; a limit) and `LineEdit` (a one-line text model with composition marks). `grid-formats` has `parse_value` and `paste_edits`. `grid-gpui` has the in-cell editor with the amend flag, refusal that keeps the editor open, commit before any move or press elsewhere, Space to toggle, Delete to clear, cut, copy and paste as tab-separated text, undo and redo, and `ColumnSpec::editable`. The open editor follows the active cell, which is held by ID.

**What is missing, in order.**

1. **No-op commits** (EDIT-B7): compare the parsed value with the stored one before applying, so Enter on an untouched cell adds no undo step.
2. **Per-type editors** (EDIT-B9): a trait in `grid-gpui` keyed by type ID ([typed-columns.md](typed-columns.md), step 3) returning a library element (select, date picker) and a commit callback. The text editor stays the default.
3. **Read-only by rule** (EDIT-B11): a predicate per column over the row, named in a registry so the query stays plain data; paste and clear consult it and report what they skipped.
4. **Fill handle** (EDIT-B15): series detection is headless (`grid-interact`): constant, arithmetic step, dates by day, month or year, text with a trailing number. The hit zone is in layout (B7 already lists it).
5. **Rows** (EDIT-B16): gestures for add and delete; the edits and their inverses exist.
6. **Pending and failed states** (EDIT-B19, B20): the asynchronous form of `apply`. Keep an overlay map from (row ID, column ID) to pending value and state, drawn over the source's value; resolve on the source's answer. Undo of a pending edit waits for the answer.
7. **Undo conflicts** (EDIT-E13, E14): an inverse edit carries the value it expects to replace, and the source answers `Conflict` when it differs.
8. **Paste shapes** (EDIT-E8 to E12): the fill and tile rules, and a typed payload beside the text ([features.md](../features.md), area 12).
9. **Announcements and input labels**, with the semantic shadow.

**Where things live.** Batches, inverses, series and the line model are headless. Editors are view code. Nothing in the view writes to a table except through `EditLog::apply`, so rule 8 has one door.

## Open questions

1. **Enter on an untouched cell opened with F2:** commit (and move down) or just move? Recommended: move, with no write (EDIT-B7 makes them the same).
2. **Does a press elsewhere commit or cancel?** Today it commits. Recommended: keep; every spreadsheet does.
3. **Paste larger than the grid:** refuse or clip? Recommended: refuse with the sizes named; appending rows on paste is a separate, explicit option.
4. **Undo scope:** one stack per view (today) or per source shared by its views? Recommended: per view, until two views of one source are a real case.
