# Changelog

## Unreleased

### Added

- A row added and rows deleted are said politely to assistive technology, "Row added", "2 rows deleted". `GridState::delete_rows_where` deletes every row a filter keeps as one step of undo.
- The progress line showing is said politely to assistive technology, "Loading rows…", and the end of its work, "Rows loaded"; quick work is not said.
- Assistive technology hears a bytes cell by its size in words, "binary, 4 kilobytes", in place of the hex shown (`grid_formats::spoken_bytes`).
- The failed-load banner has a "Copy" button that copies the source's whole reason, not the part shown, and says "Reason copied" (`GridState::copy_load_failure`); from the keys, "Copy load error" in the cell menu does the same (`CopyLoadFailure`). `GridState::last_announcement` gives the last thing said politely to assistive technology.
- A paged source that keeps failing is tried again less often: the retry delay doubles with each failure in a row, up to 32 times and at most a minute (`PagedConfig::retry_delay`, `MAX_RETRY_MS`), and starts over when rows arrive. The banner's Retry button is busy, "Retrying…", until the answer comes (`GridState::is_retrying`).
- JSON typed into a cell must be JSON, nested at most `MAX_JSON_DEPTH` deep (`is_json`), and shows on one line (`compact_json`); bytes show a short hex prefix and their size, "0a1b…, 4 KB" (`display_bytes`, `byte_size`, `SHOWN_BYTES`). Copies keep both whole.
- A text or choice column's filter menu offers "Ends with", "Equals, any case" and "Is null", and a "Match case" box on contains, does not contain, starts with and ends with, set as a part of the built filter in place of the column's condition (`GridState::column_text_filter`).
- The progress line says the query's stage and how much is done, "Sorting, 40%", over a bar filled to that share (`GridView::progress_text`, `GridState::computing_progress`); the executor reports both through its `Cancel` (`Cancel::progress`, `grid_query::Progress`, `grid_query::Stage`). A pivot still shows "Updating rows…".
- The operator chosen for a filter row control is saved with the view and restored with it (`GridViewState::filter_row_operators`, left out of the JSON when none was chosen); a view saved before reads with each control at its first operator. A `GridViewState` written field by field names it or ends in `..Default::default()`.
- A change from elsewhere that reaches the active cell is said politely to assistive technology, "N is now 43" (`GridState::change_announcement`).
- The filter row's controls test by an operator the user picks from a button before each one (`GridView::set_filter_row_operator`, `filter_row_operator`, `filter_row_operators`), a choice column's control is a list of its labels and a date column's a date picker; `GridView::set_filter_row_text` sets what a control holds as if typed or picked. Whether the row shows is saved with the view (`GridViewState::filter_row`), and assistive technology is given it as a second row of the header (`AccessibleRole::Filter`). A `GridViewState` written as a literal without `..Default::default()` needs the new field.
- A paged source says which comparators it sorts by (`PagedSource::sorts_by`, none by default; `PagedRows::sorts_by`): the view offers a sort by a column with such a comparator over it, and a sort by one it does not sort by is refused with `SourceError::UnknownFunction`.
- `Table::try_register_comparator` and `Comparators::try_register` refuse a comparator under a name already taken, keeping the first.
- `MemorySource::set_reset_after`: past that many changes not yet taken, `changes()` gives one `Change::Reset` in their place; `apply` still lists every change.
- A batch from elsewhere that changes more than one cell, or adds or removes rows, away from the active cell is said politely to assistive technology by what it changed, "3 cells changed, 1 row added" (`GridState::change_announcement`).
- A column's filter menu offers the filters an app registered for the column's type, under their labels, with a field per parameter (at most two); such a filter stands for the column's condition, as a text test does (`GridState::column_named_filter`, `GridView::filter_menu_named`).
- Every change of the view's filters is a step of its own to undo and redo, apart from the edits' undo (`GridState::undo_filters`, `redo_filters`, `can_undo_filters`, `can_redo_filters`), so the filter panel's Clear all is one step back; the panel has Undo and Redo buttons beside it.
- Painters and editors registered by column type: `GridState::set_type_painter` (a built-in `Painter`), `set_type_cell_painter` (a crate's `CellPainter`) and `set_type_editor`, by type ID; a column's own painter comes first, and an editor that does not fit the stored type is refused.
- `TypeRegistry::check_filter`: a filter on a column whose type offers no filter conditions is refused, and the grid checks every query with it, so a filter set by hand is refused as the menu would refuse it.
- Type parameters in a column's type name, `currency(code=EUR, negative=parens)` (`grid_formats::type_id`, `type_params`, `type_param`, `type_flag`, `MAX_TYPE_NAME_BYTES`); a type entry may hold more than one stored type (`TypeEntry::also_stored`, `TypeEntry::holds`).
- Number styles by type parameter (`NumberStyle`, `Negative`, `CurrencyShow`, `number_format`, `check_number_style`, `currency_names`): thousands and decimal separators, negatives in parentheses, a currency's symbol before or after the amount, or its code or name in place of the symbol; shown amounts read back in the same style.
- Currency and percent types of their own (`CURRENCY_TYPE`, `PERCENT_TYPE`), held as an integer, a number or a decimal.
- `grid_core::limits::MAX_SPOKEN_CHARS`: assistive technology hears a cell's value whole up to 4,000 characters, past the painted cut, then cut after a whole character with an ellipsis.
- A link's open icon after its text, shown while the pointer is over the link and on the active cell: the pointing hand and the hover wash over it, and a press on it opens the link; muted, with the not-allowed pointer, for a link that would be refused. Assistive technology gets what a link opens as its URL (`AccessibleNode::url`) and how to open it as its description.
- A color token for each option of a choice column, by the type parameter `colors` (`grid_formats::option_colors`, `OptionColor`, `OPTION_COLORS`, `check_option_colors`); its pill takes a wash of the theme's hue.
- `GridState::rename_choice` renames an option keeping its index, as one step of undo.
- The built-in filters `has_all_of`, `has_any_of` and `has_none_of` on a column of several choices (`Functions::CHOICE_FILTERS`).
- Rich display types: `rating` (stars, set by a press on a star), `progress` (a bar, with `label` its percentage beside it), `person` (an avatar with initials and the name), `file` (an icon and the file's name) and `image` (a thumbnail the host loads, and the name), each heard as its text ("4 of 5 stars", "60 percent"); `Painter::Rating`, `Person`, `File`, `Image` and `Painter::for_type_id`; `grid_formats::RATING_TYPE` and the rest with their formatters.
- Images loaded by the host for image cells, only for visible cells and kept within a byte budget: `GridState::set_image_loader`, `set_image`, `set_image_budget`, `image_bytes`, `images_asked`, `image_state`, `ImageState`, `ImageLoader`, `IMAGE_CACHE_BYTES`.
- Relation columns, `relation(table=tasks)` on a reference or JSON column: once the host hands the view the other table (`GridState::set_related_table`), each row is a pill with its name, a row the table lacks reads "Missing row" (`MISSING_ROW`), and past `MOST_NAMED` the rest are counted; `grid_formats::related_ids`, `relation_value`, `relation_table`, `display_relation`, `check_relation`.
- Rollup columns, `rollup(relation=tasks, field=hours, function=sum)`, read-only: worked out when the other table is handed, for only the rows that refer to the rows named in `GridState::related_changed`, and on the next frame for a changed relation cell; `grid_query::rollup`, `grid_formats::rollup_of`, `rollup_value`, `Rollup`, `GridState::related_table`, `rollups_recomputed`.
- Column types declared as data (`TypeDeclaration`, read from JSON with `from_json`; `TypeRegistry::declare`, `Declared`, `MAX_DECLARATION_BYTES`, `MAX_DECLARED_OPTIONS`): built on a registered base type, with validation compiled by the host's `ExpressionEngine` into a `ValueCheck`; a validation that does not compile makes the type read-only with a notice. In the view, `GridState::declare_type` and `declared_type`; edits of a declared column are checked against its validation.
- Live widgets for declared types' views, drawn by an adapter outside the grid: `GridState::request_live_widget`, `release_live_widget`, `live_widgets` (`DeclaredWidget`) and the one host action `widget_write`, an edit like any other; at most `grid_core::limits::MAX_LIVE_WIDGETS` (50) at once.
- `grid_formats::spoken_date`, `spoken_date_time` and `MONTH_NAMES`: assistive technology hears a date with its month named, "8 January 2022", and a date-time in the view's zone with the zone said, "1 March 2024, 01:00 UTC+01:30".
- Rows resized by dragging the bottom edge of their number, held by row ID so a height follows its row through a sort; every selected row resizes together, Escape puts the heights back, a double click fits the row again, and Alt+Shift+Down and Up step the active row's height and say it (`GridState::set_row_height`, `row_height`, `row_heights`, `set_every_row_height`, `every_row_height`, `clear_row_heights`, `MOST_ROW_REMS`, `TallerRow`, `ShorterRow`). Saved with the view (`GridViewState::row_heights`, `row_rems`); a `GridViewState` written as a literal without `..Default::default()` needs the new fields.
- Wrapped text and automatic row heights: a column's text wraps onto as many lines as its width needs (`GridState::set_column_wrap`, `column_wraps`, `wrapped_columns`, "Wrap text" in the column menu, `WrapText`), and with automatic heights on (`set_auto_row_heights`, "Fit rows to their text", `FitRowsToText`) rows are measured when they first show, at most `MOST_MEASURED_A_FRAME` a frame, as tall as their wrapped text or a painter's own height (`CellPainter::height`), keeping the rows in view still while rows above settle (`measured_rows`, `grid_layout::wrap_starts`). Saved with the view (`GridViewState::wrapped`, `auto_row_heights`).
- Style rules and conditional formatting: `grid_core::StyleRule` (with `RuleScope`, `RuleWhen`, `CellStyle`, `StyleToken`, and the presets `above`, `below`, `top`, `bottom`, `bars` and `scale`) style rows and cells by the query's filter, in theme colors and bold, later rules over earlier ones part by part; asked of the rows in view only and kept by row ID per data version (`GridState::set_style_rules`, `style_rules`, `style_rule_problems`, `cell_style`, `MOST_STYLE_RULES`). A rule's name is said with the cells it styles. `grid_query::RowFilter` asks a filter of one row at a time with the executor's semantics. Saved with the view (`GridViewState::style_rules`).
- Collapsible column groups: `ColumnGroup::collapsible(open_only, closed_only)` makes a group that shows its summary columns closed and its detail columns open, from a toggle at the end of its span (a button named "Collapse Q1" or "Expand Q1" with its expanded state) or Alt+Shift+Left and Right on the active column (`CollapseColumnGroup`, `ExpandColumnGroup`); the group's first column keeps its place on screen and the active cell moves off hidden columns (`GridState::set_column_group_open`, `toggle_column_group`, `column_group_open`, `closed_column_groups`, `AccessibleRole::GroupToggle`). Saved with the view (`GridViewState::closed_groups`); a `ColumnGroup` is made with `new`, as before.
- Responsive columns: a column given a priority (`GridState::set_column_priority`, `column_priority`) folds away when the grid is too narrow, lowest priority first and never a pinned one, into a band under each row listing the folded columns as title and value, opened like a detail band; a folded column comes back only with `FOLD_SLACK_REMS` to spare, so a wavering width does not flicker (`folded_columns`, `folded_values`, `grid_layout::folded_columns`). The query is untouched and saved views keep folded columns in place.
- Merged cells: `GridState::set_cell_spans` merges areas (`CellSpan`) into their top-left cell, which lays out, paints, hits and takes the keys as one cell and tells assistive technology its spans (`AccessibleNode::span`); overlapping, one-cell and oversized areas are refused (`MergeRefusal`, `MOST_MERGED`, `MOST_MERGES`, `grid_layout::Merges`), and an area a sort, filter, moved column or pin breaks apart is left out of that view.
- Live widgets in cells: `GridView::set_live_cells` gives a column real elements (`LiveWidget::element`) or kept views (`LiveWidget::view`) for the active and hovered cells, or every cell in view (`LiveWhen`), at most `MOST_LIVE_ELEMENTS` and `MOST_LIVE_VIEWS` at once in a stable order, placed over their cells and cut by pinned bands; a view that cannot be made leaves the cell painted (`clear_live_cells`, `live_widget_counts`, `LiveCell`).
- "Change type…" in the column menu (`ChangeColumnType`) opens a dialog that lists the types, counts at the source how many values would convert and how many would be lost, and confirms with a danger button when values would be lost. Dates and date-times now convert to each other and to and from ISO 8601 text (`convert_value`).
- Touch: a pan that starts on the titles scrolls across only, a long press opens the menu for the cell held and selects it, a finger resting on a cell shows the press wash (`GridView::touched_cell`), and touches or scrolls at positions that are not numbers are ignored; pans, flings and taps already worked through the framework.
- A page size select in the status bar, "Rows per page", offering `PAGE_SIZES` with the size shown checked (`grid_core::page_sizes`); the page and its size are saved with the view (`GridViewState::pages`) and restored held to their bounds.
- A group row's box over a paged source: the group's rows, open or closed, are asked of the source (`PagedRows::gather_group`, `PagedGroup::new`), and a press ticks or clears them all once they are in.
- The rows' order can be held while values change (`GridState::set_hold_order`, `holds_order`): rows stay where they were until the user sorts, filters, searches or groups anew or presses "Sort again" in the status bar (`sort_again`, `is_order_stale`); rows added or newly matching show after the rows held. Flat views only; the default stays live.
- A derived column takes edits when its derivation has a setter and the column is made editable (`DerivedEntry::with_setter`, `DeriveSetFn`, `Table::derived_inputs`): a value set on a derived cell sets its inputs, all or none, and undo puts them back.
- An import preview in the view, `ImportPreviewView`: each column's inferred type in a select named "Type of <title>", the first rows, and Import and Cancel (`ImportEvent`, `IMPORT_TYPES`, `PREVIEW_ROWS`, `import_type_label`). A big file is previewed from its head alone (`preview_delimited_head`, `whole_records`, `preview_rows`, `ImportPreview::rows_known`).
- A paged grid can subscribe to the rows on screen and a margin once scrolling settles, not the whole result (`PagedRows::set_subscription`, `pause_subscription`, `subscribed`, `subscription_due`, `SubscribeConfig`; `GridState::set_subscription`, `pause_subscription`, `subscription_due`, `subscribed_rows`; `SourceRequest::Subscribe`, `SubscribeRequest`, `SourceReply::Subscribed`; `DelayedSource::fail_subscriptions`). A source that cannot push refuses and the rows are fetched as before.
- `BoundRows` and `GridState::bind_rows`: a grid follows rows the app keeps and changes, a turn's changes at once, without a refresh call, and writes its own edits back.
- `HybridSource`: a paged source runs the query stages it declares, and the engine runs the rest over the source's rows, loaded whole up to a limit (`HybridConfig`, `Split`, `EngineStage`, `SortFidelity`, `split`), with a readout of the split.
- A grid from rows of a Rust type: `GridState::from_rows`, `Table::from_rows` and `Table::rows_as` over `grid_core::GridRow`, `CellValue` and `RowError`, with `#[derive(GridRow)]` in the new `grid-derive` crate (field attributes `id`, `title`, `hide`, `width`, `read_only`, `choices`, `multi`).
- The optional `grid-arrow` crate: standard columnar record batches as a table (`table_from_batch`, `table_from_batches`, `table_from_columns`, `column_type`, `ColumnarError`), outside the default build.

### Changed

- Deleting more than one row from the keys or the menu asks first in a dialog, in a window with the component library's root (`GridState::set_delete_confirm_rows`, `delete_confirm_rows`; `None` never asks).
- The new-row line is drawn as the row after the last one while the rows fit in the body; once they fill it, it stays under the body.
- The filter row sets only a column's condition and keeps its value list; before, it replaced both.
- A type name longer than 64 bytes is no longer refused when its ID is at most 64 bytes; the whole name, parameters included, may be up to 1,024 bytes.
- An integer column reads a shown amount with zero decimal places, "$5.00".
- A null cell is heard as "empty"; empty text stays heard as nothing, so the two stay apart.
- A link's text is underlined only while the pointer is over it.
- An option that is gone shows on a muted pill, an outline with no fill.
- The type IDs `rating`, `progress`, `person`, `file`, `image`, `relation` and `rollup` are now built in, so a host's own type registered under one of them is refused.

### Fixed

- A new view zone draws every date-time in view anew at once; before, cells kept their old text until the data or the rows changed.

## 1.0.0, 13 December 2026

The first stable release. Its code is that of 1.0.0-rc.15; from here the crates follow semantic versioning as `README.md` (Stability) says, and saved views written by 1.0.0 read in every later 1.x. Take it by the tag `v1.0.0`. `docs/release-notes-1.0.0.md` says what 1.0 holds, what it promises and what it leaves for later.

## Earlier releases

1.1.0: [`docs/changelog-1.1.0.md`](docs/changelog-1.1.0.md).

1.0.0-rc.14 and 1.0.0-rc.15: [`docs/changelog-1.0.0-rc.15.md`](docs/changelog-1.0.0-rc.15.md).

1.0.0-rc.13: [`docs/changelog-1.0.0-rc.13.md`](docs/changelog-1.0.0-rc.13.md).

1.0.0-rc.9 to 1.0.0-rc.12: [`docs/changelog-1.0.0-rc.12.md`](docs/changelog-1.0.0-rc.12.md).

1.0.0-rc.5 to 1.0.0-rc.8: [`docs/changelog-1.0.0-rc.8.md`](docs/changelog-1.0.0-rc.8.md).

1.0.0-rc.3 and 1.0.0-rc.4: [`docs/changelog-1.0.0-rc.4.md`](docs/changelog-1.0.0-rc.4.md).

1.0.0-rc.2 and before: [`docs/changelog-1.0.0-rc.2.md`](docs/changelog-1.0.0-rc.2.md).
