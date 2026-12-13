# Status

Newest first.

## 2026-12-13: a banner and a retry when rows fail to load

- **Headless.** `PagedRows::retry_now` asks again at once for wanted rows whose fetch failed, instead of after `retry_ms`; rows held stay.
- **The view.** While a paged source fails to load rows, one banner shows over the top of the body, however many blocks failed: "Rows could not be loaded: <reason>", with "(N tries)" after a second failure, an alert for assistive technology, and a "Retry" button (named "Retry loading rows") that calls `GridState::retry_loading`. The view, its scroll and selection and the rows already shown stay; the banner goes when rows arrive. A reason is cut to 200 characters (`SHOWN_REASON_CHARS`); `GridState::load_failure` gives it whole with the count of tries.
- **Tests.** `grid-query/tests/paged.rs` (a retry asks at once, fails again keeping the rows held, then loads); `grid-gpui/tests/load_errors.rs` (2): one banner for a failure over several blocks, a pressed retry asks at once and counts tries, then loads with the selection kept and the banner gone; a 1 MiB reason is cut for the banner and kept whole.
- **Not built.** A growing backoff between automatic tries (the delay stays fixed), a busy or disabled retry while it is in flight, skeleton bars that move (placeholders stay still bars), copying the whole reason from the banner. Not checked by hand on Linux or the Intel Mac.

## 2026-12-13: painters' boxes and links under the pointer, and fitting by painter

## 2026-12-13: a progress line during long background work

- **The view.** When a big table's rows are worked out in the background for longer than `PROGRESS_DELAY` (200 ms, `GridView::set_progress_delay`), a line shows over the top of the body under the header: "Updating rows…" with the component library's indeterminate bar (still under reduced motion), a status for assistive technology. The old rows stay on screen and usable: the line takes no presses. Work done within the delay never shows it; a run started again meanwhile keeps one line; it goes when the work ends. `GridView::progress_shown` says whether it shows.
- **Tests.** `crates/grid-gpui/tests/progress.rs` (2): not shown right after the work starts; with no delay, shown while it runs, over the body, with the rows kept, and gone when it ends; work that ends before the delay shows nothing.
- **Not built.** The stage and a fraction done (the executor reports neither), a cancel control that keeps the old result, and placing the line to avoid pinned columns. The delay's timer path is checked only for work that ends first (the test scheduler runs the work as it moves the clock). Not checked by hand on Linux or the Intel Mac.

## 2026-12-13: rows found by ID without a map while in ID order

- **Headless** (`grid-core/src/table.rs`, `rows.rs`). While a table's rows run in ID order, as they do until a row is put back out of order or moved, `Table::row_of` finds a row by binary search over the row IDs and the table keeps no map from ID to position: a removal renumbers nothing and a table of 1,000,000 rows holds no map of 1,000,000 entries. Once rows are out of ID order the map is built and kept as before; a batch that leaves them in order again drops it.
- **Tests.** `crates/grid-core/tests/row_positions.rs` (3): 1,000 rows with every other one removed one at a time read back their values by ID; rows put back at the end, removed, pushed and moved are found at their positions throughout, and an unknown ID is not; 20,000 single removals from 200,000 rows.
- **Measured** (`cargo run --release -p grid-query --example bench`, Linux, 1,000,000 rows, shared machine): deleting 1,000 rows one batch each takes 1.23 s here and 1.21 s on main: each removal still moves the later cells of every column down one, which is most of its cost. Other lines unchanged within noise.
- **Not built.** Tombstoned or deferred removal, so that many single deletes do not each move every later cell; a validity bitmap in place of a flag per cell, and typed storage for decimals and multiple choices (both change the public `Column` enum, so they wait for 2.0); a measurement of the memory of 1,000,000 rows by 20 columns.

## 2026-12-13: a new-row line

- **The view.** `GridView::set_new_row_line(true)` shows a line under the body, above the status bar: a quiet "New row" button as wide as the grid, with the pointing hand and the library's hover and press washes. A press commits an edit in progress, adds an empty row at the end of the table as one step of undo (`GridState::add_row_at_end`), makes it active and scrolls to it, so what is typed next goes in it. On a read-only table the line is disabled and the state refuses with the reason. Off by default. Over a paged source the row is sent and shows once the source confirms it.
- **Tests.** `crates/grid-gpui/tests/new_row.rs` (3): off until asked; a press adds a row at the end, active, takes typing, and undo and redo take it away and back; a sorted view shows it where the sort puts it; a read-only table adds nothing from the line or the state.
- **Not built.** The line is a strip under the body, not a row drawn after the last row; a new row is not created only on commit of its first value (a press creates it), and in a sorted or filtered view it is placed by the query at once rather than held in view with a notice; adds and deletes are not announced with counts; deleting many rows has no confirmation. Not checked by hand on Linux or the Intel Mac.

## 2026-12-13: rows that cannot be selected, and the row box's press and focus

## 2026-12-13: change flashes fade, and stay still with less motion

- **The view.** A cell changed elsewhere (`GridState::receive`) is washed in the flash color, which now fades from full to nothing over the flash time (`set_flash_ms`, 1,000 ms by default) on the host's clock: each `tick` draws it again. With less motion asked for (the application's reduced-motion flag, which the component library reads from the system), the flash does not fade: the cell keeps a still, whole wash for the same time and is drawn again only when it goes. `GridState::cell_flash(row, column, cx)` says how strongly a cell's flash is drawn now. Flashes stay held by row and column ID, so they follow a row through sorting; a new change restarts one mid-flash; local edits do not flash.
- **Headless.** `CellMarks::flash_left` gives the fraction of a cell's (or its row's) flash still to run.
- **Tests.** `grid-interact/tests/marks.rs` (the fraction left, a restart, a row's flash and a cell's, a shorter flash time later); `grid-gpui/tests/live.rs` (a flash fades by the clock; with less motion it stays whole until the same time and then goes).
- **Not built.** Flashes by direction (up and down colors); the active cell's new value is not announced. No screenshots; not checked by hand on Linux or the Intel Mac.

## 2026-12-13: natural order reads the digits of other scripts

- **Headless** (`grid-core/src/natural.rs`). Natural order reads runs of decimal digits in Arabic-Indic, Extended Arabic-Indic, N'Ko, the scripts of India, Thai, Lao, Tibetan, Myanmar, Khmer, Mongolian and full-width forms as numbers, as it reads ASCII digits: "n ١٠" (ten) comes after "n ٢" (two). A run may mix scripts. The same number written in two scripts ties on the number and then follows the default order, so distinct strings still never tie. Superscripts and other characters that are numeric but not decimal digits stay text.
- **Tests.** `natural.rs` unit tests: Arabic-Indic, Devanagari and full-width runs ordered by their numbers among ASCII ones; one number in two scripts does not tie; digit values of Thai nine, a superscript and a letter.
- **Measured** (`cargo run --release -p grid-query --example bench`, Linux, 1,000,000 rows, shared machine): first natural sort 1.77 s (main 1.46 s beside it; runs vary by about a third here), again 202 ms (163 ms).
- **Not built.** Named locale collations and a view locale, ranks worked out again when the locale changes, a source declaring the collation it sorts by, and progress during a long first sort.

## 2026-12-13: text tests in the filter builder

- **The view.** A builder condition on a text or choice column offers, after the menus' kinds, "Ends with", "Equals, any case" and "Is null" (`TextTest`, `GridView::builder_set_text_test`). Contains, does not contain, starts with and ends with show a "Match case" box (`builder_set_match_case`): checked, case and accents count. Such a rule is set as a filter given whole (`FilterTree::Filter`, through the engine's `EndsWith`, `EqIgnoringCase`, `IsNull` and exact comparisons), and the builder reads it back as the rule it was; a menu kind chosen after puts the text test away, and a kind that cannot match case drops the box.
- **Tests.** `crates/grid-gpui/tests/builder_text.rs` (3): ends with and equals in any case filter and read back; one with no value is refused with its name; is null keeps a null and not empty text, which is empty keeps; match case pressed as a person would, then on does not contain, starts with and ends with; equals keeps no match-case.
- **Not built.** The column menus do not offer these tests: their `Condition` enum is exhaustive in 1.x, so a new kind there waits for 2.0. Plain "Equals" stays exact. Not checked by hand on Linux or the Intel Mac.

Earlier entries: [`status-2026-12-13-C2f.md`](status-2026-12-13-C2f.md), [`status-2026-12-13-B2.md`](status-2026-12-13-B2.md), [`status-2026-12-13-D2.md`](status-2026-12-13-D2.md), [`status-2026-12-13-A.md`](status-2026-12-13-A.md), [`status-2026-12-13-3.md`](status-2026-12-13-3.md), [`status-2026-12-13-2.md`](status-2026-12-13-2.md), [`status-2026-12-13.md`](status-2026-12-13.md), [`status-2026-12-10.md`](status-2026-12-10.md), [`status-2026-12-09-10.md`](status-2026-12-09-10.md), [`status-2026-12-09-9.md`](status-2026-12-09-9.md), [`status-2026-12-09-8.md`](status-2026-12-09-8.md), [`status-2026-12-09-7.md`](status-2026-12-09-7.md), [`status-2026-12-09-6.md`](status-2026-12-09-6.md), [`status-2026-12-09-5.md`](status-2026-12-09-5.md), [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).

## 2026-12-13: the row handle in the row numbers

- **The view.** With row numbers shown, the handle that drags the selected rows sits in the active row's number, at its left edge, instead of on the cells' edge; a press on it moves rows as before, and the rest of the number still selects.
- **Tests.** `crates/grid-gpui/tests/row_numbers.rs`: the handle is at the number's left edge and inside it, and dragging it moves the row below row 4.
- **Not built.** Rows have no resize edges; the grid is not laid out right to left.

## 2026-12-13: a registry of column types

- **Headless** (`grid-formats/src/types.rs`). `TypeRegistry` holds column types by a stable ID; `TypeEntry` gives a type's plain text and shown text, its parsing, the filter conditions and aggregates it offers, its starting width, its alignment and whether it takes edits. The built-in types are registered by `TypeRegistry::new`; a second registration under one ID is refused (`TypeError::Taken`) and the first stays. A column finds its type by `type_name`, else by its stored type; a type ID not registered, or registered over another stored type, falls back to text that is read-only. `to_filter` refuses a condition the type does not offer; `check` refuses an over-long currency symbol, type name or choice label, and repeated choice labels.
- **The view.** `GridState::set_types` and `types`. Alignment, starting width, a cell's text, the editor's and a copy's plain text, typed edits and the filter menu's conditions come from the column's type; a column whose type is not registered is read-only. A `type_name` that is set and not registered now makes its column read-only, where before it was only kept.
- **Tests.** `grid-formats/tests/types.rs` (8): a second registration is refused and the first kept; every built-in type resolves to itself; an unknown ID falls back to read-only text; a type registered after the schema resolves; 2,000 distinct types each resolve to their own and 2,000 unknown ones fall back; a condition the type does not offer is refused; a 10,000-byte currency symbol, a long type name and repeated labels are refused; every built-in type reads back what it writes for 1,000 seeded values each. `grid-gpui/tests/types.rs` (3): a registered type's width, alignment, shown and plain text and parsing; an unknown type shows text and refuses edits; 2,000 columns of unknown types load and show text.
- **Not built.** A per-type compare (every type compares by the shared semantics), registered painters and editors, the executor refusing a hand-built filter on a type without conditions, and third-party types declared as data. Not checked by hand on Linux or the Intel Mac.
- **Code and specification.** `docs/spec/data.md` (B4) says what the registry is as built and what is not.

## 2026-12-13: choices past the edge end in a count

- **The view.** A cell of choices too narrow for its pills draws the pills that fit whole, cuts the text after the last, and adds a pill in the muted color counting the rest ("+6"). The room kept for the count is that of the widest count, so the pills drawn do not move with the count's own width. When not even one pill fits beside the count, the text is cut at the cell's edge as before. Assistive technology still hears every choice.
- **Not built.** The count is not a button (no list of the rest on a press or hover). No screenshots taken; not checked on the Intel Mac.
- **Tests.** `crates/grid-gpui/tests/painters.rs`: nine choices in a narrow cell end in a count of 1 to 8; two that fit and a cell wide enough have none; a narrower cell counts at least as many. Unit test: which pills fit with a count after them.

Earlier entries: [`status-2026-12-13-D2.md`](status-2026-12-13-D2.md), [`status-2026-12-13-A.md`](status-2026-12-13-A.md), [`status-2026-12-13-3.md`](status-2026-12-13-3.md), [`status-2026-12-13-2.md`](status-2026-12-13-2.md), [`status-2026-12-13.md`](status-2026-12-13.md), [`status-2026-12-10.md`](status-2026-12-10.md), [`status-2026-12-09-10.md`](status-2026-12-09-10.md), [`status-2026-12-09-9.md`](status-2026-12-09-9.md), [`status-2026-12-09-8.md`](status-2026-12-09-8.md), [`status-2026-12-09-7.md`](status-2026-12-09-7.md), [`status-2026-12-09-6.md`](status-2026-12-09-6.md), [`status-2026-12-09-5.md`](status-2026-12-09-5.md), [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).

