# Selection: QA plan

Feature: [selection.md](selection.md). Layers: `H` headless test in `grid-interact`, `V` headless window test in `grid-gpui`, `M` by hand. "Covers" names the requirement.

## Fixtures

- **L-GRID**: 20 rows by 6 columns, row IDs 1 to 20, columns `a` to `f`; `a` is text, `b` an integer equal to `21 - id`.
- **L-GROUPS**: L-GRID grouped by a three-valued column, all groups open.
- **L-PINS**: L-GRID with column `a` pinned at the start and `f` at the end.
- **L-TALL**: one million rows by 6 columns.
- Notation: `(r, c)` is a cell by position; `[(r1, c1)..(r2, c2)]` a range from anchor to head; "active" is the active cell. Command means Control off macOS.

## 1. The model: clicks

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q1 | H | B1 | Click `(3, 2)` | Active `(3, 2)`; one range `[(3, 2)..(3, 2)]` |
| SEL-Q2 | H | B1 | Click `(3, 2)`, click `(5, 4)` | Active `(5, 4)`; one single-cell range |
| SEL-Q3 | H | B2 | Click `(3, 2)`, Shift-click `(6, 4)` | One range `[(3, 2)..(6, 4)]`; active still `(3, 2)` |
| SEL-Q4 | H | B2 | Then Shift-click `(1, 0)` | The range is `[(3, 2)..(1, 0)]`: the anchor did not move; rows 1 to 3, columns 0 to 2 are contained |
| SEL-Q5 | H | B3 | Click `(1, 1)`, Command-click `(4, 4)` | Two ranges; active `(4, 4)` |
| SEL-Q6 | H | B3, B2 | Then Shift-click `(6, 5)` | The second range grows; the first is unchanged |
| SEL-Q7 | H | E8 | On a fresh selection with no range, Shift-click `(2, 2)` | As a plain click |
| SEL-Q8 | H | E11 | Select `[(1, 1)..(4, 4)]`, Command-click `(2, 2)` | Per open question 2: a second one-cell range (today). `contains` is unchanged for every cell |
| SEL-Q9 | H | B1 | `contains` for cells inside, on each edge, at each corner, and just outside a range whose head is above and left of its anchor | True for inside, edges and corners; false outside |
| SEL-Q10 | H | B15 | `cell_count` of a range; of a single cell; of a range one row high | Rows times columns; 1; the column count |
| SEL-Q11 | H | B4 | Click `(2, 1)`, `drag_to` `(5, 3)`, `drag_to` `(1, 0)`, `drag_to` `(2, 1)` | The range follows each time and ends as the single cell |
| SEL-Q12 | H | B4 | Command-click to start a second range, then `drag_to` | Only the last range changes |

## 2. The model: keys

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q13 | H | B5 | From `(3, 2)`: Up, Down, Left, Right | `(2, 2)`, `(3, 2)`, `(3, 1)`, `(3, 2)`; each time one single-cell range |
| SEL-Q14 | H | B5, E9 | Each arrow at the matching edge of the grid | No move; no wrap |
| SEL-Q15 | H | B5 | From `(3, 2)`: Shift-Right twice, Shift-Down | Range `[(3, 2)..(4, 4)]`; active `(3, 2)`; the returned cell to reveal is the head |
| SEL-Q16 | H | B5 | Then Shift-Left three times | Head passes the anchor: `[(3, 2)..(4, 1)]` |
| SEL-Q17 | H | B5 | After a Shift-extended range, press Down with no Shift | Collapses to one cell: pin whether it moves from the active cell or from the head |
| SEL-Q18 | H | B6 | Page Down and Page Up with a page of 10 from row 3; near the end | Row 13; back to 3; clamped at the last and first rows |
| SEL-Q19 | H | B6 | Home, End | First and last column of the same row |
| SEL-Q20 | H | B6 | Command-Up, Command-Down, Command-Home, Command-End | First row, last row of the column; first cell; last cell |
| SEL-Q21 | H | B6 | Each move in Q18 to Q20 with Shift | The head goes there; the anchor stays |
| SEL-Q22 | H | B6 | Tab from `(3, 5)`; Shift-Tab from `(3, 0)` | `(4, 0)`; `(2, 5)` |
| SEL-Q23 | H | E10 | Tab on the last cell; Shift-Tab on the first | Stays, or the documented "leave the grid" result |
| SEL-Q24 | H | B7 | Shift-Space at `(3, 2)` | Range `[(3, 0)..(3, 5)]`; active `(3, 2)` |
| SEL-Q25 | H | B7 | Control-Space at `(3, 2)` | Range `[(0, 2)..(19, 2)]`; active `(3, 2)` |
| SEL-Q26 | H | B7 | Select all | One range over everything; active unchanged |
| SEL-Q27 | H | E5 | Every operation above with 0 rows, with 0 columns, with both | No change; no panic |
| SEL-Q28 | H | B6 | A page size of 0, and larger than the row count | Treated as 1; clamped |
| SEL-Q29 | H | B5 | Property: seeded random sequences of 200 clicks and moves on random grid sizes | The active cell and every range corner are always inside the grid |

## 3. Held by ID

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q30 | V | B8 | Active at the row with ID 5; sort by `b` descending | Active is still on ID 5, now at another position |
| SEL-Q31 | V | B8, E1 | Range from ID 3 to ID 6 in column `a` to `c`; sort by `b` descending | A rectangle between where IDs 3 and 6 now are, columns `a` to `c` |
| SEL-Q32 | V | B8 | Clear the sort | The original rectangle |
| SEL-Q33 | V | B8 | Two ranges; sort; read both | Each follows its own corners |
| SEL-Q34 | V | B8 | Range across columns `b` to `d`; move column `c` to the end | The range is between where `b` and `d` now are |
| SEL-Q35 | V | E2 | Range from ID 3 to ID 6; search so that ID 6 is hidden | The far corner clamps to a shown row; no panic |
| SEL-Q36 | V | E2 | Clear the search | The range is back from ID 3 to ID 6 |
| SEL-Q37 | V | E3 | Active on ID 5; delete row 5 | Active on the row now at that position; on the last row if it was last |
| SEL-Q38 | V | E3 | Delete row 5, then undo | The row is back; the active cell is on a valid cell (pin whether it returns to ID 5) |
| SEL-Q39 | V | E4 | Active in column `c`; hide `c` | Active in the nearest shown column, same row |
| SEL-Q40 | V | E4 | Hide every column but one, then that one's neighbour selection | Never an active cell on a hidden column |
| SEL-Q41 | V | B9, E12 | Select all; insert a row; paste rows | The new rows are selected |
| SEL-Q42 | V | E13 | Select all; Shift-Down | A real range from the active cell; the all flag is cleared |
| SEL-Q43 | V | B9 | Select all; sort; filter; clear the filter | Still everything |
| SEL-Q44 | V | E6 | L-GROUPS: range spanning a group row; close the group; open it | The range's corners return to their IDs; the group row is covered by position |
| SEL-Q45 | V | E6 | Copy a range that spans a group row | Per open question 4: data rows only (or the label). Pinned |
| SEL-Q46 | V | B8 | Edit a cell inside a range so that its row moves under an active sort | The range is recomputed from its corners |

## 4. Row selection set

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q47 | H | B10 | `Only`: set, toggle, clear; `contains` and `count(20)` | As a set |
| SEL-Q48 | H | B10 | `select_all`, then unset IDs 3 and 7 | `AllExcept({3, 7})`; `contains(3)` false; `count(20)` is 18 |
| SEL-Q49 | H | B10 | `AllExcept` with every row unset one by one | `count` reaches 0; `is_empty(20)` true |
| SEL-Q50 | H | B10 | `AllExcept({3})` with `count(matched)` for matched 0, 1 and 10^9 | 0 (saturating), 0 or 1 as documented, 10^9 - 1; no overflow |
| SEL-Q51 | H | B10 | `select_all` on a set of 10^9 rows | Constant time and memory |
| SEL-Q52 | H | B10 | Set an ID twice; unset an ID not present | Idempotent |
| SEL-Q53 | H | B17 | Serialize both forms and read back | Equal |

## 5. Pointer in the view

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q54 | V | B1 | Press and release on a cell | That cell is active and selected |
| SEL-Q55 | V | B2, B3 | Shift-click; Command-click | As Q3 and Q5 |
| SEL-Q56 | V | B4 | Press on `(2, 1)`, move to `(5, 3)`, release | The range; the cursor stays the arrow |
| SEL-Q57 | V | B4 | Press on a cell, move below the bottom edge and hold for several frames | The grid scrolls down each frame and the range's head follows the last shown row |
| SEL-Q58 | V | B4 | The same past the top, left and right edges | Scrolls that way; stops at the content's end |
| SEL-Q59 | V | B4 | Move back inside after edge scrolling | Scrolling stops; the head is under the pointer |
| SEL-Q60 | V | E18 | Release the button outside the grid's bounds | The drag ends; later moves do not change the selection |
| SEL-Q61 | V | E14 | Press on a column edge and drag; on a title and drag; on a group row; on the scrollbar | No selection change in any |
| SEL-Q62 | V | B13 | Secondary click on a cell outside the selection | That cell becomes the selection; the menu opens |
| SEL-Q63 | V | B13 | Secondary click on a cell inside a three-cell range | The range stays; the menu opens |
| SEL-Q64 | V | B18 | Click below the last row; click right of the last column | No change |
| SEL-Q65 | V | B1 | Click a cell in a pinned band, then a scrolling cell partly under the pinned band | The pinned cell; never the covered one |
| SEL-Q66 | V | E15 | During a drag, insert rows above the anchor | The anchor stays on its ID |
| SEL-Q67 | V | B1 | Click while an editor is open with valid text; with invalid text | The edit commits and the cell is selected; with invalid text the selection does not move |
| SEL-Q68 | V | B11 | Tick a row's box; Shift-click a box five rows down | Six rows in the set, by the view's current order |
| SEL-Q69 | V | B11 | Header box with none, some and all rows ticked; click it in each state | Shows none, mixed, all; a click selects all from none or mixed, and clears from all |
| SEL-Q70 | V | B11 | Tick rows, sort, filter | The same IDs are ticked |

## 6. Keys in the view

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q71 | V | B5 | Arrow to a cell outside the viewport | It is revealed with the least scroll |
| SEL-Q72 | V | B5 | Shift-arrow past the viewport | The head is revealed; the anchor may scroll away |
| SEL-Q73 | V | B6 | Page Down | Moves by the number of whole rows the body shows |
| SEL-Q74 | V | B6 | Command-Down on L-TALL | The last row is revealed in one step; one frame's work |
| SEL-Q75 | V | B7 | Shift-Space, Control-Space, Command-A | As Q24 to Q26; the scroll position does not change |
| SEL-Q76 | V | B18 | With three ranges, press Escape | One cell: the active one |
| SEL-Q77 | V | B5 | Keys while the search bar has focus | Go to the bar, not the grid |
| SEL-Q78 | V | E19 | Move focus out of the grid and back | The selection is unchanged; drawn muted while unfocused |

## 7. Paint and actions

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q79 | V | B12 | Draw a range; read the cells flagged selected and active | Exactly the range; exactly one active |
| SEL-Q80 | V | B12 | Two overlapping ranges | Overlap cells are flagged once; the wash is not doubled |
| SEL-Q81 | V | B12, E7 | L-PINS: a range across all three bands, scrolled horizontally | The border has no seam at band edges and no edge drawn inside the range |
| SEL-Q82 | V | E16 | Select all on L-TALL; draw | Painted cells equal the visible cells; no allocation that grows with rows |
| SEL-Q83 | V | E17 | Add ranges up to the limit and one more | The last is refused; frame work stays bounded |
| SEL-Q84 | V | B15 | Copy two overlapping ranges; clear them | Each cell copied and cleared once; one undo step |
| SEL-Q85 | V | B16 | Select numbers including a null and text; read the status bar | Count of cells, count of numbers, sum, average, minimum, maximum; null and text are not in the numeric figures |
| SEL-Q86 | V | B16 | Select all on a windowed source | Figures come from the source; no rows are loaded for them |
| SEL-Q87 | V | B17 | Save the view state with a selection, reopen | The same IDs are selected |
| SEL-Q88 | V | a11y | Move the active cell; read the semantic shadow | Cell elements exist for the active row only and follow it; selected rows carry the state |

## 8. By hand

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SEL-Q89 | M | B12 | Look at single, multiple and overlapping ranges in both themes, focused and unfocused | Wash and borders are distinct and meet contrast; the active cell stands out |
| SEL-Q90 | M | B4 | Drag-select with edge scrolling using a mouse and a trackpad | Speed feels proportional to how far past the edge; no runaway |
| SEL-Q91 | M | a11y | With a screen reader, extend a range and select all | The size is announced once per change |
| SEL-Q92 | M | B4 | Drag out of the window and release; switch apps mid-drag | No stuck drag on return |

## Exit criteria

- Every `H` and `V` case is a passing test named by its ID; property tests use fixed seeds.
- The pinned cases (Q8, Q17, Q23, Q38, Q45) record the decision and the feature file's open questions are updated.
