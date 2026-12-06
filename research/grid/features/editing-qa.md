# Editing: QA plan

Feature: [editing.md](editing.md). Layers: `H` headless test in `grid-interact`, `grid-query` or `grid-formats`, `V` headless window test in `grid-gpui`, `M` by hand. "Covers" names the requirement.

## Fixtures

- **E-GRID**: eight rows, IDs 1 to 8: `name` (text), `qty` (integer), `price` (decimal), `due` (date), `level` (choice: Low, Medium, High), `done` (yes-or-no, row 3 null), `note` (text, read-only).
- **E-SRC**: E-GRID behind a test source that can be told to refuse the next batch, to answer late, or to change a cell on its own.
- **E-BIG**: 100,000 rows by 5 integer columns.
- "Steps" on the undo stack are counted by `can_undo` and by undoing until it is false.

## 1. Batches and the undo log

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| EDIT-Q1 | H | B12 | Apply a batch of three valid `SetCell` edits | All three applied; three `Change::Cell` with old and new values |
| EDIT-Q2 | H | B12 | Apply a batch whose second edit names an unknown row | An error; the first edit is not applied; the table's version is unchanged |
| EDIT-Q3 | H | B12 | The same with a wrong-typed value, an unknown column, and a value over the cell limit | `WrongType`, `UnknownColumn`, `Limit`; nothing applied each time |
| EDIT-Q4 | H | B12 | A batch that sets the same cell twice | The last value wins; the inverse restores the original |
| EDIT-Q5 | H | B12 | An empty batch | Success; no change; no undo step |
| EDIT-Q6 | H | B13 | Apply, undo | The original values; `can_redo` true |
| EDIT-Q7 | H | B13 | Apply, undo, redo | The edited values; `can_undo` true |
| EDIT-Q8 | H | B13 | Apply A, apply B, undo, apply C | `can_redo` false; undo twice gives the state before A |
| EDIT-Q9 | H | B13 | Undo and redo on an empty log | No-ops that say so; no panic |
| EDIT-Q10 | H | E15 | A log with limit 3; apply five batches; undo until empty | Three undos; the two oldest batches stay applied |
| EDIT-Q11 | H | B13 | A log with limit 0 | Treated as 1 |
| EDIT-Q12 | H | B16 | Insert a row; undo; redo | Gone; back, with the same ID as the first insert or a new one as documented, never a reused ID of another row |
| EDIT-Q13 | H | B16 | Delete row 4; undo | Row 4 is back under ID 4 with every value |
| EDIT-Q14 | H | B16 | Delete row 4, insert a row, undo twice | The new row is gone and row 4 is back; no ID was reused |
| EDIT-Q15 | H | E13 | Apply an edit to row 4; the source deletes row 4; undo | The undo fails with `UnknownRow`; the entry is dropped; later undos still work |
| EDIT-Q16 | H | E14 | Apply an edit; the source changes that cell; undo | Per the decision in E14: `Conflict` (recommended) or overwrite. Pinned |
| EDIT-Q17 | H | B13 | Undo against a source told to refuse | The refusal is returned; the log keeps the entry (or drops it): pinned |
| EDIT-Q18 | H | B21 | Read the changes emitted by apply, undo and redo | Each lists row, column, old and new; undo's are the mirror of apply's |
| EDIT-Q19 | H | B12 | Property: seeded random batches, undos and redos against a model that copies the table | States match at every step, 1,000 sequences |

## 2. The line model

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| EDIT-Q20 | H | B1 | New line with text; insert at the caret; backspace; delete | Text and caret as expected at each step |
| EDIT-Q21 | H | E17 | Backspace and delete next to `é` as one code point, as `e` plus a combining mark, an emoji with a skin tone, a flag pair | One user-visible character goes each time; the caret is on a boundary |
| EDIT-Q22 | H | E17 | Move left and right through the same text | The caret never rests inside a character |
| EDIT-Q23 | H | B1 | Backspace at the start; delete at the end; on empty text | No change; reports that nothing was removed |
| EDIT-Q24 | H | B18 | `replace(None, "に", mark = true)`, then `replace(marked, "日本", true)`, then commit | The marked range tracks the composition; after commit there is no mark and the text is the composed text |
| EDIT-Q25 | H | B18 | Start a composition and `unmark` | The composed text stays; no mark |
| EDIT-Q26 | H | B18 | `replace` with a range past the end or with a reversed range | Clamped; no panic |
| EDIT-Q27 | H | B1 | `move_to` with an offset inside a multi-byte character and past the end | Snaps to a boundary; clamps |
| EDIT-Q28 | H | rule 1 | Property: seeded random operations with random strings | The text is always valid; the caret and the mark are always in range and on boundaries |

## 3. Paste and fill, headless

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| EDIT-Q29 | H | B14 | `paste_edits` of a 2 by 2 block of valid text at `(1, qty)` | Four edits addressed by row ID and column ID |
| EDIT-Q30 | H | B14 | A block with one field the column cannot hold | No edits; the reject names row, column, text and type |
| EDIT-Q31 | H | E11 | Text with a quoted field holding a tab and a new line, CRLF ends, and a trailing new line | One row fewer than naive splitting gives; the quoted field is intact |
| EDIT-Q32 | H | E8 | A block wider or taller than what remains of the grid | Per open question 3: refused with both sizes, or clipped with a count. Pinned |
| EDIT-Q33 | H | E9 | One cell pasted onto a 3 by 2 range | Six edits with the same value |
| EDIT-Q34 | H | E10 | A 1 by 2 block onto a 4 by 2 range; onto a 3 by 3 range | Tiled four times; pasted once from the top-left |
| EDIT-Q35 | H | E12 | A block covering a read-only column | Per the decision in E12; never a silent partial write |
| EDIT-Q36 | H | B14 | Empty fields in a pasted block | Null in those cells |
| EDIT-Q37 | H | B14 | A paste onto rows that include a group row | The group row is skipped and the block continues on the next data row, or the paste is refused: pinned |
| EDIT-Q38 | H | B14 | An empty clipboard; text that is only a new line | No edits; no undo step |
| EDIT-Q39 | H | B15 | Fill from `1, 2, 3` down five cells | `4, 5, 6, 7, 8` |
| EDIT-Q40 | H | B15 | Fill from one number; from `5, 3`; from `1.5, 2.0` | Copies; `1, -1, ...`; `2.5, 3.0, ...` |
| EDIT-Q41 | H | B15 | Fill dates a day apart; a month apart from the 31st; a year apart from 29 February | Daily; month ends clamp (pinned); leap day clamps to the 28th in other years (pinned) |
| EDIT-Q42 | H | B15 | Fill text `Item 1, Item 2`; text with no number; mixed `a, 1` | `Item 3...`; repeats the pattern; repeats the pattern |
| EDIT-Q43 | H | B15 | Fill upward and leftward | The series runs backwards |
| EDIT-Q44 | H | B15 | Fill integers until the series would pass the 64-bit bound | Refused or stopped at the bound; no wrap |
| EDIT-Q45 | H | B15 | Fill across columns of different types | Each column continues its own series; a value a column cannot hold refuses the whole fill |

## 4. Start, commit, cancel in the view

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| EDIT-Q46 | V | B1 | On `name` of row 2, type `x` | The editor is open with text `x`; not in amend mode |
| EDIT-Q47 | V | B2 | Press Enter; press F2; double click | Each opens with the cell's text, caret at the end, in amend mode |
| EDIT-Q48 | V | B3 | After Q46, press Right | Commits `x` and moves right |
| EDIT-Q49 | V | B3 | After Q47, press Left, Home, End | The caret moves; nothing commits |
| EDIT-Q50 | V | B3 | After Q46, press F2, then Left | The caret moves; the editor stays open |
| EDIT-Q51 | V | B4 | Type, Enter | The value is written; the active cell is one row down |
| EDIT-Q52 | V | B4 | Type, Shift-Enter; Tab; Shift-Tab | Written each time; the active cell moves up, next, previous |
| EDIT-Q53 | V | B4 | Type, then press on another cell | Written; the pressed cell is active |
| EDIT-Q54 | V | B4, E20 | Type on the last row, Enter | Written; the active cell stays on the last row |
| EDIT-Q55 | V | B5 | Type, Escape | The old value; the editor is closed; `can_undo` unchanged |
| EDIT-Q56 | V | B7 | Enter, then Enter again without typing | No undo step is added |
| EDIT-Q57 | V | B7 | In `qty` holding 5, type `05` or ` 5 `, Enter | No undo step: the parsed value is the same |
| EDIT-Q58 | V | B6 | In `qty`, type `abc`, Enter | The editor stays open and marked; the reason names the type; the active cell did not move; the value is unchanged |
| EDIT-Q59 | V | B6 | After Q58, type one more character | The mark clears |
| EDIT-Q60 | V | B6 | After Q58, press on another cell; press Tab; open the search bar | None of them leaves the cell |
| EDIT-Q61 | V | B6 | After Q58, Escape | Closed; the old value stays |
| EDIT-Q62 | V | B6 | In `due`, type `2026-02-30`; in `level`, type `Urgent`; in `price`, type `1.2.3` | Each refused with its own reason |
| EDIT-Q63 | V | E6 | Clear the editor's text in `qty` and in `name`, Enter | Null in both (see the pinned decision for text) |
| EDIT-Q64 | V | E1 | Type with the active cell on a group row; with an empty grid | No editor opens |
| EDIT-Q65 | V | E2 | With an editor open, double click the same cell | The editor keeps its text and caret is placed (E18); no second editor |
| EDIT-Q66 | V | B11 | Type, Enter, F2, double click and paste on `note` | No editor; the value is unchanged; the reason is available |
| EDIT-Q67 | V | B8 | Read the editor's bounds against the cell's rectangle | Equal; the cell beneath is not painted |
| EDIT-Q68 | V | B8 | Scroll with the editor open; scroll its row out and back | The editor moves with the cell, is clipped, and keeps its text |
| EDIT-Q69 | V | B8 | Open an editor in a pinned column and scroll horizontally | The editor does not move |
| EDIT-Q70 | V | B17 | Open an editor on row ID 5, then sort so that row 5 moves | The editor is on row 5's new position; committing writes to ID 5 |
| EDIT-Q71 | V | E3, E4 | With an editor open, delete its row through the source; hide its column | The editor closes without writing |
| EDIT-Q72 | V | E5 | Sorted by `qty`; edit a `qty` so the row moves | The active cell is on the same row ID and is revealed |
| EDIT-Q73 | V | B18 | Compose text through the input method, with Enter used to accept a candidate | The first Enter goes to the input method; the cell commits only on the next |
| EDIT-Q74 | V | B18 | Press Escape during a composition | Cancels the composition, not the edit |

## 5. Toggle, clear, clipboard, undo in the view

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| EDIT-Q75 | V | B9, E21 | Space on `done` holding true, false and null | false, true, true; one undo step each |
| EDIT-Q76 | V | B9 | Space on a text cell; Space while an editor is open | Starts an edit with a space; types a space |
| EDIT-Q77 | V | B10 | Select a 3 by 3 range, Delete | Nine nulls; one undo step restores all nine |
| EDIT-Q78 | V | B10, B11 | Delete over a range that includes `note` | The read-only cells are unchanged; the others are null |
| EDIT-Q79 | V | B10 | Backspace on a cell with no editor open | An empty editor opens |
| EDIT-Q80 | V | B14 | Copy a 2 by 2 range; paste at another cell | The block is written; one undo step |
| EDIT-Q81 | V | B14 | Cut a range; paste elsewhere; undo twice | Source cleared, target written; then both restored in order |
| EDIT-Q82 | V | B14 | Paste a block with a field its column cannot hold | Nothing changes; the refusal event names the field |
| EDIT-Q83 | V | B14 | Copy cells holding tabs, quotes and new lines; paste them back | Identical values |
| EDIT-Q84 | V | B14 | Paste while an editor is open | The text goes into the editor at the caret, not into cells |
| EDIT-Q85 | V | B13 | Type and commit three edits; Command-Z three times; Shift-Command-Z three times | Back to the start; forward to the end |
| EDIT-Q86 | V | B13 | Command-Z while an editor is open | Acts on the editor's text (or is ignored): pinned; never undoes a cell behind the editor |
| EDIT-Q87 | V | B13 | Undo an edit to a row that a filter now hides | The value is restored; the selection stays valid |
| EDIT-Q88 | V | B15 | Drag the fill handle from a two-cell series down four rows | The series continues; one undo step |
| EDIT-Q89 | V | B19 | E-SRC answers late: commit an edit | The new value shows at once with a pending mark; the mark clears on the answer |
| EDIT-Q90 | V | B19 | E-SRC refuses: commit an edit | The cell shows failed with the source's message; dismissing restores the old value |
| EDIT-Q91 | V | B20 | E-SRC changes a cell that has a pending edit; that has an open editor | The source's answer decides; the open editor's text is untouched |
| EDIT-Q92 | V | E16 | Select all on E-BIG, Delete | One step within the limit, or a refusal naming the limit; never a hang |
| EDIT-Q93 | V | perf | Commit one edit; draw | One line shaped; other kept lines reused |

## 6. By hand

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| EDIT-Q94 | M | B8 | Open editors at each density and zoom, in both themes, in the first and last columns | The text does not shift by a pixel between cell and editor; the ring is not clipped |
| EDIT-Q95 | M | B18 | Type with Japanese, Chinese and Korean input methods, and with dead keys | The candidate window sits at the caret; composed text commits once |
| EDIT-Q96 | M | B14 | Copy from and paste into a spreadsheet application, including quoted and multi-line cells | Blocks keep their shape both ways |
| EDIT-Q97 | M | a11y | With a screen reader: open, mistype, fix, commit, undo | The label, the refusal, and the undo are announced; focus returns to the cell |
| EDIT-Q98 | M | E19 | Open an editor, switch windows, come back | The editor is open with its text and caret |

## Exit criteria

- Every `H` and `V` case is a passing test named by its ID; property tests use fixed seeds; late answers use a controlled executor, not real timers (rule 10).
- Pinned cases (Q12, Q16, Q17, Q32, Q35, Q37, Q41, Q86) record the decision, and the feature file's open questions are updated.
