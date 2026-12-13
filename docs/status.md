# Status

Newest first.

## 2026-12-13: the row handle in the row numbers

- **The view.** With row numbers shown, the handle that drags the selected rows sits in the active row's number, at its left edge, instead of on the cells' edge; a press on it moves rows as before, and the rest of the number still selects.
- **Tests.** `crates/grid-gpui/tests/row_numbers.rs`: the handle is at the number's left edge and inside it, and dragging it moves the row below row 4.
- **Not built.** Rows have no resize edges; the grid is not laid out right to left.

## 2026-12-13: choices past the edge end in a count

- **The view.** A cell of choices too narrow for its pills draws the pills that fit whole, cuts the text after the last, and adds a pill in the muted color counting the rest ("+6"). The room kept for the count is that of the widest count, so the pills drawn do not move with the count's own width. When not even one pill fits beside the count, the text is cut at the cell's edge as before. Assistive technology still hears every choice.
- **Not built.** The count is not a button (no list of the rest on a press or hover). No screenshots taken; not checked on the Intel Mac.
- **Tests.** `crates/grid-gpui/tests/painters.rs`: nine choices in a narrow cell end in a count of 1 to 8; two that fit and a cell wide enough have none; a narrower cell counts at least as many. Unit test: which pills fit with a count after them.

## 2026-12-13: a group row's box selects the rows it holds

- **The view.** In the column of row boxes, a group row has a box that stands for every data row the group holds, open or closed: a press selects them all, or clears them when all are, and the box shows checked, mixed or empty (`GridState::group_row_ids`, `group_check_state`, `toggle_group_selected`). The rows of a closed group are found by running the query once with every group open, kept until the view changes. Rows selected in closed groups now count toward the header's box.
- **Not built.** Group boxes over a paged source (its groups' rows are not all known); rows a rule makes unselectable; the box's press and focus states.
- **Tests.** `crates/grid-gpui/tests/row_checks.rs` (2 more, 9): an open group's box selects its three rows, shows mixed when one is unticked, then selects all and clears; a closed group's box selects the three rows it hides, leaves the other groups empty, and the header shows mixed.

## 2026-12-13: natural order for text

- **Headless.** `ColumnSpec::natural_order` (off by default, left out of the JSON when off) sorts a text column in natural order (`grid_core::natural_cmp`): runs of ASCII digits compare as the numbers they write, of any length (leading zeros set aside, then the longer run, then digit by digit, so a 100-digit run never overflows), and the rest as the default order does, by folded form. Strings that tie that way ("a01" and "a1") follow the default order, folded form then bytes, so distinct strings never tie; "a01" comes first. The empty string comes first and nulls last in both directions, as before. Sorting, groups, facets and order tests ("less than" and the rest, `text_order.rs`) follow the column's order, all from ranks: `TextColumn::natural_ranks` folds and keys each distinct string once, sorts the keys, and is kept apart from the default ranks, each until a new string arrives.
- **Numbers** (`cargo run --release -p grid-query --example bench`, a 4-core Linux machine shared with other builds, 1,000,000 rows, about 906,000 distinct names): first sort in natural order 1.04 s, the next 125 ms; the default text sort 621 ms first and 117 ms again in the same run; sort by integer 114 ms, by two keys 170 ms. The first natural sort folds and keys each string once; comparing with a fold per comparison took 10 s.
- **Tests.** `crates/grid-query/tests/natural_order.rs` (6): digit runs as numbers with nulls last both ways; a column without the option keeps the default order; order tests in natural order, in the dictionary and not; groups in natural order; natural ranks kept apart from the default ones and worked out again once after a new word; a 100-digit run and replacement characters sort without panic. `grid-core` `natural.rs` (5): digit runs, leading zeros, 100 digits, where a run goes among other characters, empty text and accents.
- **Not built.** Named locale collations and a locale for the view (only the default order and natural order exist), digits other than ASCII in natural order, and a source declaring the collation it sorts text by; the view has no control for the option yet (a host sets it on the column). The 250,000-value budget was not timed on the Intel Mac.
- **Code and specification.** `docs/spec/data.md` (B4) and `docs/spec/semantics.md` (B21) say what is built of collation.

## 2026-12-13: cell tooltips that keys, scrolling and changes put away, and a host's rule

- **The view.** A tooltip goes on a key (before the key's action), a scroll and any change to the rows or data, so it never shows another row's text or a value no longer held. A cut cell's tooltip is capped at the painted 2,000 characters with an ellipsis; a cell partly under a pinned band or past the edge counts as cut; a cell being edited shows none. `GridView::set_tooltip_rule` gives `CellTip::Auto`, `Off` or `Text` by row ID (`None` for a title) and column ID; a rule's text shows on a cell even with cell tooltips off.
- **Not built or not checked.** Cell tooltips stay off by default (`set_cell_tooltips(true)`); right-to-left text checked by eye; screenshots; the Intel Mac pass over twenty cells; the frame time with a 1 MiB value (the text is shaped once, when the delay ends).
- **Tests.** `crates/grid-gpui/tests/cell_tips.rs` (6): a 300-character cell in a 10 rem column shows its text after the delay, `abc` and a null cell none; a cut title; a key, a press and a scroll take it away; a 1 MiB value shows at most 2,001 characters ending in an ellipsis; deleting the hovered row closes it; a host's rule gives a title its own text and turns a row's off. The title tooltip tests still pass, the keyboard's included.
- **Changelog.** 1.0.0-rc.9 to 1.0.0-rc.12 moved to `docs/changelog-1.0.0-rc.12.md`, keeping `CHANGELOG.md` under the size limit.

## 2026-12-13: painters per column type

- **The view.** Each column is painted by a `Painter` from its type: text, numbers and dates to the right, a box for yes or no, a pill (the theme's secondary color) behind each choice, references as links in the link color, underlined. A host sets another by column ID with `GridState::set_column_painter`, including a progress bar (a number from 0 to 1, clamped; not a number draws the empty track) and a sparkline through the numbers written in a cell (over `MOST_SPARK_POINTS` cut to each stretch's lowest and highest; one point a dot). Bars and sparklines draw no text. Assistive technology hears a bar as "60 percent" or "not a number" and a box as "checked" or "not checked".
- **Not built.** A painter trait for other crates, a painter's own measure for fit and automatic heights, pills cut with a count, sparkline points kept between frames (a cell of a million numbers is read again every frame), and the timing of 2,500 pills or a frame of sparklines on the Intel Mac. No screenshots taken.
- **Tests.** `crates/grid-gpui/tests/painters.rs` (3): painters by type and the host's, and back; every painter draws null, good and bad values (not a number, the smallest integer, nine choices in a narrow cell, text with no numbers) without panicking; values in words for assistive technology, a null cell saying nothing. Unit tests (4): the painter for each type, fractions clamped and not a number, a sparkline from text with peaks kept over a million points, and the pills' spans.

## 2026-12-13: text filter tests

- **Headless.** `Compare` gains `EndsWith` and `EqIgnoringCase` (ignoring case and accents, as `Contains` and `StartsWith` do) and `ContainsExact`, `StartsWithExact` and `EndsWithExact`, where case and accents count. Each is decided once per distinct string of a text column's dictionary, or per label of a choice column, and rows then by code (`grid-query/src/text_test.rs`). `Eq` stays exact. The text looked for is never trimmed; one longer than `MAX_FILTER_TEXT_BYTES` (64 KiB, `grid_core::limits`) is refused with `SourceError::Limit` before any row is read; equality by `Eq` takes any length.
- **Shared cases.** Five more: ends with and equal ignoring case and accents, exact contains, exact starts and ends with, ends with on choice labels. A source that does not know the new comparisons refuses them, as for any comparison it does not know.
- **Tests.** `crates/grid-query/tests/text_filters.rs` (6): every test over one column, nulls and empty text included, and "does not contain" keeping nulls; is empty against is null on `["", null, "a"]` (two rows, one); text tests on choice labels; a needle past the limit refused without panic, at the limit run; a 1 MiB cell searched to its end; the shared cases. `text_test.rs` (3).
- **Not built.** A column's filter menu does not offer ends with, is null or the exact forms: `Condition` is an exhaustive enum of the 1.0 API, so a new condition waits for a version that may break it; a host sets them as a filter. Equality from the menu stays exact. Accents outside `fold`'s list (for example "ł") are not folded. Contains over 1,000,000 rows was not timed on the Intel Mac; the bench's "text contains" line is unchanged in method.
- **Code and specification.** `docs/spec/data.md` (B6) lists the text tests as built; `docs/spec/semantics.md` (B21) names the exact option.

## 2026-12-13: a drag down the row numbers scrolls

- **The view.** A drag down the row numbers held past the top or bottom of the grid scrolls that way, faster the further out, and keeps extending the run of rows, as a drag over the cells does; letting go stops it.
- **Tests.** `crates/grid-gpui/tests/row_numbers.rs`: held below the grid, it scrolls and the run reaches past the first row drawn, anchored at the row pressed; let go, it scrolls no further.

## 2026-12-13: currency and percent amounts read as they show

- **Headless** (`grid-formats/src/amount.rs`). `parse_value` on a number column also reads its shown form: a currency column takes its own symbol, before or after the amount, thousands separators and a negative amount in parentheses, "(1,234.50)"; a percent column takes a trailing percent sign, "25%" read as 0.25 (exactly, in a decimal column); a grouped number column takes thousands separators. Another currency's symbol and misplaced separators are refused. Typing, pasting, importing and a filter's value fields all read through it.
- **Tests.** `grid-formats/tests/amounts.rs` (6): percents read and show, below zero and above one hundred included; amounts with symbol, separators and parentheses, another symbol refused; a currency of no minor units; null shows nothing; 1,000 cents sum to exactly 10.00 and average $0.01; a filter between 10% and 20% keeps both ends. Unit tests in `amount.rs` (2). `grid-gpui/tests/amounts.rs`: typing "12.5%" stores 0.125 and shows "12.5%"; "(1,234.50)" stores -1234.50.
- **Not built.** A currency code or name in place of the symbol, the locale's symbol position and separators, a configurable negative style, and currency and percent as types of their own: they stay formats of a number column. Not checked by hand on Linux or the Intel Mac.
- **Code and specification.** `docs/spec/integration.md` (B12) says what is read and what is not built.

## 2026-12-13: starting widths by column type

- **Headless.** `grid_core::type_width` gives each column type a starting width in rems: yes-or-no 5; integers, floats, decimals, dates and durations 8; date-times and lists of choices 12; structured values 14; text and the rest 10. `ColumnSpec::start_width` is the column's own width, else its type's, within its bounds (`ColumnSizing::start_or`).
- **The view.** Columns start at `start_width` when the grid opens, when a hidden column is shown again, and when a saved view leaves a column's width out or gives one that is not a number.
- **Tests.** `crates/grid-core/tests/view_state.rs`: widths by type, a declared width and bounds first, a default that is not a number. `crates/grid-gpui/tests/sizing.rs`: a table of yes-or-no, integer, text, date-time and declared columns starts at 5, 8, 10, 12 and 9 rems; a column shown again after a saved view starts at its type's width. `crates/grid-gpui/tests/view_state.rs`: a saved width that is not a number gives the integer column 8.
- **Note.** Columns of non-text types that declare no width now start narrower or wider than the 10 rems they had.

## 2026-12-13: renaming a column from its header

- **Headless.** `Edit::RenameColumn` and `Change::Renamed`, a schema edit whose inverse renames back; `Capabilities::rename_columns`; `Table::rename_column` trims the title and refuses an empty one or one over `MAX_TITLE_CHARS` (256). The in-memory source takes it, all or nothing with the rest of its batch.
- **The view** (`rename.rs`). Off until `GridState::set_column_renaming(true)`; then the column menu's "Rename column…" (`RenameColumn`) opens a field named "Column name" over the title, holding it selected. Enter renames (`GridState::rename_column`): shown at once, one step of undo, said as a notice, handed to the host with the other changes and pending (`is_title_pending`) until it answers; a refusal puts the old title back. Escape lets the field go. A refused title keeps the field open with the reason under it until the text changes. The same title changes nothing. A read-only, paged or pivot grid, or a source without renames, has the entry disabled.
- **Tests.** `crates/grid-query/tests/edits.rs` (2): the rename, its inverse and undo; an empty, a too-long or an unknown column's rename refuses the whole batch. `crates/grid-gpui/tests/rename.rs` (9): Enter renames and says so; Escape keeps the title; an empty title is refused in the field; the same title; undo and redo; a refusal from the host; off by default; read-only; the field is drawn.
- **Not built.** A double click on a title does not rename (a click sorts); the menu and the action do. Paged sources do not rename. Not looked at by hand; no screenshots.

## 2026-12-13: seeded properties

- **Tests.** Five seeded rules run over random cases (`docs/qa/properties.md`): undo restores and redo replays (`grid-interact`), save then load keeps every value (`grid-formats`), sort and filter match a plain model of the shared semantics (`grid-query`), and an axis matches prefix sums through resizes (`grid-layout`). A shared harness (`qa/props/harness.rs`) gives each case its own seed and prints the line that replays a failure. `cargo test` runs a few hundred cases per rule on a fixed seed; the new Properties workflow runs 10,000 per rule nightly from a new base each night.
- **Fixed.** An axis gave its last item for a span starting past its end (`Axis::range`); found by the layout rule, kept as a plain test.
## 2026-12-13: the body says when there are no rows

- **The view.** With no rows to show, the body under the header says "No rows", or "No rows match the filter" with a "Clear filters" button when the filter or search keeps none (`GridState::clear_filters_and_search`). `GridView::set_empty_text(no_rows, no_matches, add_row)` replaces the text and, with `add_row`, offers an "Add row" button on a table that is not read-only. The message is centered in the muted color, wraps, and is a status region named by its text. `GridState::empty()` gives `Empty::NoRows` or `Empty::NoMatches`, and `None` while rows are worked out in the background, while a paged source has not said its end is reached, and in a grouped view with every group closed. `GridView::empty_message` gives the text shown.
- **Not checked.** That a screen reader announces the message once when it appears (the region has the status role, which platforms read politely; not heard on a device); the buttons' states beyond the library's own; screenshots at three densities; the Intel Mac.
- **Tests.** `crates/grid-gpui/tests/empty_state.rs` (6): no rows says so under a header that still sorts, and keys are harmless; a search with no matches offers to clear, and clearing brings the rows back; the host's text and its add-row button add a row; a read-only table offers none; a grid with no columns shows the message; closed groups are not empty.

Earlier entries: [`status-2026-12-13-2.md`](status-2026-12-13-2.md), [`status-2026-12-13.md`](status-2026-12-13.md), [`status-2026-12-10.md`](status-2026-12-10.md), [`status-2026-12-09-10.md`](status-2026-12-09-10.md), [`status-2026-12-09-9.md`](status-2026-12-09-9.md), [`status-2026-12-09-8.md`](status-2026-12-09-8.md), [`status-2026-12-09-7.md`](status-2026-12-09-7.md), [`status-2026-12-09-6.md`](status-2026-12-09-6.md), [`status-2026-12-09-5.md`](status-2026-12-09-5.md), [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).

