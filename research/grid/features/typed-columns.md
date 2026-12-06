# Typed columns

Prefix `TYPE`. QA plan: [typed-columns-qa.md](typed-columns-qa.md). Specification: B4 (data model), B8 (painters, editor overlay), B12 (formats), B21 (shared semantics).

## Summary

A column has a type, and the type decides everything about its cells: how a value is stored, shown, parsed from typed or pasted text, compared, filtered, aggregated, painted, edited, and how wide and which way aligned the column starts. A grid without types sorts "10" before "9" and lets a date column hold "tomorrow". The feature is the contract that makes sort, filter, editing and the clipboard correct, so it comes first.

## Expected behaviour

| ID | Behaviour |
|---|---|
| TYPE-B1 | Every column declares one type. A cell holds a value of that type or null; nothing else can be stored. |
| TYPE-B2 | Null is a value of its own in every type. It is not zero, not false and not empty text. |
| TYPE-B3 | Built-in types: yes-or-no, integer, float, exact decimal, text, date, date-time, duration, single choice, multiple choice, reference, JSON, bytes, custom. Presentation types built on them: currency, percent, link (B4). |
| TYPE-B4 | **Format.** Each type turns a value into display text. Numbers align to the end, text and dates to the start, yes-or-no to the centre. Null shows as an empty cell. |
| TYPE-B5 | **Parse.** Each type turns text into a value or a refusal that names the type and the text. Parsing what format produced gives the same value back. |
| TYPE-B6 | **Compare.** Each type has one order, used by sort, by range filters and by minimum and maximum. Choices order by option position, not label (B21). |
| TYPE-B7 | **Operators.** A type lists the filter operators and aggregates it supports. "Contains" is offered for text, not for numbers; "sum" for numbers, not for dates. |
| TYPE-B8 | **Paint.** A type paints its cells: text with truncation, a checkbox, a choice pill, a link. |
| TYPE-B9 | **Edit.** A type supplies its editor: a text input, a checkbox toggle, a select, a date picker. |
| TYPE-B10 | **Defaults.** A type gives a default width and alignment, which a column may override. |
| TYPE-B11 | **Inference.** Importing delimited text picks, for each column, the narrowest type every non-empty field fits; a column of only empty fields is text. |
| TYPE-B12 | **Registry.** Types are named entries in a registry. A view query refers to types and functions by name and never holds a closure (rule 5). |
| TYPE-B13 | **Three tiers.** Built-in types live in the engine; an app crate registers native types; a third-party type is declared as data over a base type (B4). |
| TYPE-B14 | **Retype.** Changing a column's type shows how many values convert and how many would be lost, before it runs (B20). |
| TYPE-B15 | A date has no zone. A date-time is stored in UTC and shown in the view's zone (B21). |

## Edge cases

| ID | Case | Expected |
|---|---|---|
| TYPE-E1 | Empty text typed into a text cell | The specification says empty text and null differ (B21). Today `parse_value` turns empty text into null. See open question 1. |
| TYPE-E2 | Whitespace only, in a non-text column | Null. |
| TYPE-E3 | `007`, `00501` in an import | Today inferred as integer, and the zeros are lost. Should stay text: see open question 2. |
| TYPE-E4 | `nan`, `inf`, `infinity`, `1e400` in an import | The float parser accepts the first three, so a column of the word "inf" becomes float. Decide: accept as floats, or refuse words. |
| TYPE-E5 | `1` and `0` only | Integer, not yes-or-no: integer is tried first. |
| TYPE-E6 | Integer past 64 bits | Refused as integer; inferred as float, losing digits, or text. Exact decimal should be tried before float. |
| TYPE-E7 | Float values `-0.0`, not-a-number, infinities | Stored; `-0.0` equals `0.0`; not-a-number sorts after numbers and before nulls. |
| TYPE-E8 | Decimal with scale: `1.10` against `1.1` | Equal in comparison; each keeps its own scale in display. |
| TYPE-E9 | Date out of range, `2026-02-30`, year 0, negative years | Refused; never a panic (rule 1). |
| TYPE-E10 | Date-time with an offset, `2026-03-01T10:00:00+02:00` | Converted to UTC. Without a zone: taken as UTC. |
| TYPE-E11 | Choice label not among the options | Refused. Matching ignores case and accents. |
| TYPE-E12 | Multiple choice with a repeated or empty label, `a;;a` | Refused or de-duplicated; decide and state it. |
| TYPE-E13 | Choice index with no label (option removed) | Shown as the index, never a panic. |
| TYPE-E14 | Text over the cell-byte limit | Refused with the limit named (B19). |
| TYPE-E15 | Integer given to a float column | Accepted and widened (`accepts`). Float given to an integer column: refused. |
| TYPE-E16 | Bytes with odd-length or non-hex text | Refused. |
| TYPE-E17 | Locale: `1,5` and `1.5`, `1 000` | Out of scope until locale formats land; today only `.` is read. State it in the cell's refusal. |

## Accessibility

- A cell's label in the semantic shadow (B15) is the type's formatted text, so a checkbox reads "yes" or "no", a choice reads its label and null reads "empty".
- Alignment is not the only cue for a type: the header's description names the type ("Amount, number column").
- A refusal names what was expected ("not a date") and is announced, not shown by colour alone.
- Formats follow the locale for numbers, dates and currency once locale formats exist.

## References

**AG Grid.** A column has a `cellDataType`; one service turns it into the column's formatter, parser, comparator, filter and editor, and infers it from the first row when not given.
- The base types: [`entities/dataType.ts` L44](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/entities/dataType.ts#L44) (`BaseCellDataType` and one definition interface per type).
- Inference from row data: [`columns/dataTypeService.ts` L369](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/columns/dataTypeService.ts#L369) (`inferCellDataType`), guarded by [`canInferCellDataType` L349](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/columns/dataTypeService.ts#L349).
- What each base type sets on a column: [`setColDefPropertiesForBaseDataType` L741](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/columns/dataTypeService.ts#L741); the built-in definitions: [`getDefaultDataTypes` L800](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/columns/dataTypeService.ts#L800).
- A value checked against its type: [`checkType` L573](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/columns/dataTypeService.ts#L573).
- Lesson: inference waits for row data and can change a column after it is shown ([`initWaitForRowData` L415](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/columns/dataTypeService.ts#L415)); this engine infers once at import instead.

**TanStack Table.** No column types. The core guesses a sort function from the values of a sample of rows: [`row-sorting/rowSortingFeature.utils.ts` L110](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/rowSortingFeature.utils.ts#L110) (`column_getAutoSortFn`). Everything else is the application's. Lesson: a headless core without types pushes every type decision to every caller.

**Glide Data Grid.** A cell, not a column, has a kind, and a renderer per kind supplies draw, measure, editor and paste.
- The kinds: [`internal/data-grid/data-grid-types.ts` L79](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/data-grid-types.ts#L79) (`GridCellKind`).
- The renderer contract (`draw`, `measure`, `provideEditor`, `onPaste`): [`cells/cell-types.ts` L58](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/cells/cell-types.ts#L58).
- A complete type in one file: [`cells/number-cell.tsx`](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/cells/number-cell.tsx).
- Lesson: this is the shape of the `CellPainter` trait in B8: paint, optional measure, optional editor, paste coercion, all per kind.

**Handsontable.** A cell type is a bundle of editor, renderer and validator, looked up by name.
- The registry: [`cellTypes/registry.ts` L43](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/cellTypes/registry.ts#L43).
- The numeric bundle: [`cellTypes/numericType/numericType.ts`](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/cellTypes/numericType/numericType.ts).
- Validation that allows empty: [`validators/numericValidator/numericValidator.ts` L13](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/validators/numericValidator/numericValidator.ts#L13).
- Lesson: validation is separate from parsing there, so an invalid value can be stored and flagged. This engine refuses instead (TYPE-B1).

**MUI X.** A column `type` selects a definition object with comparator, parser, formatter and filter operators.
- Number: [`x-data-grid/src/colDef/gridNumericColDef.ts`](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridNumericColDef.ts). Text, the base of the others: [`gridStringColDef.ts`](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridStringColDef.ts).
- Dates must already be date objects: [`gridDateColDef.ts` L58](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridDateColDef.ts#L58).
- Single choice: [`gridSingleSelectColDef.tsx`](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridSingleSelectColDef.tsx). Yes-or-no: [`gridBooleanColDef.tsx`](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridBooleanColDef.tsx).
- Lesson: one definition per type that spreads a base definition is small and easy to read; `TypeDef` below follows it.

**Perspective.** Types belong to the engine's schema, and the grid plugin only formats.
- The storage types: [`include/perspective/base.h` L33](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-server/cpp/perspective/src/include/perspective/base.h#L33) (`t_dtype`).
- Formatting by type in the plugin: [`data_listener/format_cell.ts` L49](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/packages/viewer-datagrid/src/ts/data_listener/format_cell.ts#L49).
- Lesson: the same split as here: types in the headless core, presentation in the view.

**Rust and the same UI framework.**
- Component table: a column is a key, a name, a width and flags; there are no value types, and the delegate renders each cell: [`component/src/table/column.rs` L10](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/column.rs#L10), [`delegate.rs` L159](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/delegate.rs#L159) (`render_td`), and plain text for copying at [`delegate.rs` L309](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/delegate.rs#L309) (`cell_text`).
- Editor's table: cells are elements given per row: [`ui/src/components/data_table.rs` L356](https://github.com/zed-industries/zed/blob/ce8287d2db6a529656c58b26161187b499652caf/crates/ui/src/components/data_table.rs#L356).
- Immediate-mode tables: a cell is a closure: [`egui_extras/src/table.rs` L1458](https://github.com/emilk/egui/blob/daf857d151953189a1c52cbd805d76ebce7da761/crates/egui_extras/src/table.rs#L1458) (`col`), [`egui_table/src/table.rs` L190](https://github.com/rerun-io/egui_table/blob/865eac2a5a8750785923f45d3bda83e4183c9554/egui_table/src/table.rs#L190) (`TableDelegate`).
- Lesson: none of the native tables has typed columns. This part is new ground for the framework, and the web grids are the references to follow.

## Implementation strategy

**What exists.** `grid-core` has a closed `ColumnType` enum of fourteen types, `Value`, `ColumnSpec { id, title, ty, choices, editable }`, typed column storage with validity, and `ColumnType::accepts`. `grid-formats` has `parse_value`, `format_value` and `infer_type`, each one `match` over the enum. The view paints every cell as text and aligns numbers to the end.

**Where it should go.**

1. **Split storage type from column type.** Keep `ColumnType` as the *storage* type (what a `Column` vector holds). Add `TypeId` (a name) and `TypeDef`, plain data: storage type, format pattern, operators, aggregates, default width, alignment, options. `ColumnSpec` gains `type_id` and `config`; `ty` stays as the storage type the definition resolves to. Currency, percent and link become definitions over decimal, float and text with no new storage.
2. **A registry in `grid-core`.** `TypeRegistry` maps `TypeId` to `TypeDef` and is built with the built-ins. It is data, serializable, and holds no closures, so rule 5 holds and a third-party type is one more entry.
3. **Behaviour stays where it is linked.** Format and parse for built-ins stay in `grid-formats`, driven by the definition (pattern, scale, symbol). A native type registers `format` and `parse` functions by name in a function table beside the registry. Painters and editors register in `grid-gpui`, keyed by `TypeId`, behind the `CellPainter` shape in B8. Headless crates never see a painter (rule 3).
4. **Operators and aggregates by type.** `TypeDef` lists them; the query executor refuses an operator the type does not list with `SourceError::Unsupported` instead of the comparison silently failing. Filter menus (sweep 1, [filter.md](filter.md)) read the same list.
5. **Inference.** Keep `infer_type`, and fix its order and guards: try integer, then decimal, then float; refuse to infer a number when any field has a leading zero followed by a digit, or is a word such as `inf`; sample at most a fixed number of rows and then verify on the rest, falling back to text.
6. **Painters.** Add checkbox, choice pill and link painters in `grid-gpui`, using tokens only (rule 12). Text stays the default so a type without a painter still shows.
7. **Retype** (later, with schema operations): a dry run that parses each formatted value with the target type and counts the refusals.

**Order of work.** (a) `TypeId`, `TypeDef`, the registry and built-ins, with `ColumnSpec` reading through it and no behaviour change. (b) Operators checked against the type. (c) Format patterns: decimals, thousands, percent, currency, date patterns. (d) Painters. (e) Inference guards. Each is one pull request with tests from the QA plan.

**Costs to watch.** Formatting is on the paint path. The shaped-line cache already keys a data cell by row ID and column for one data version, so format runs once per cell per version; a registry lookup must not be added per cell per frame: resolve each column's definition once when the columns change.

## Open questions

1. **Empty text against null in a text column.** B21 says they differ; `parse_value` makes typed empty text null. Either the parser keeps empty text (and Delete writes null), or the specification says a text cell cannot hold empty text from the keyboard. Recommended: keep the code, and say so in B21, because a user cannot see the difference in a cell.
2. **Leading zeros.** Recommended: text. Identifiers are far more common than numbers written with padding.
3. **Is a cell's type ever different from its column's?** Glide allows it per cell. Recommended: no; a "custom" column with a per-cell painter covers it.
4. **Where does locale live?** Recommended: in the view state, passed to format and parse, never in the stored value.
