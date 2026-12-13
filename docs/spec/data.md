# Isonomic Grid: Data model, sources and the view query

## B4. Data model

```rust
pub enum Value {
    Null, Bool(bool), Int(i64), Float(f64), Decimal(Decimal), Text(Arc<str>),
    Date(Date), DateTime(DateTime), Duration(Duration),
    Choice(ChoiceId), Choices(SmallVec<ChoiceId>),
    Ref(RowRef), Json(Arc<JsonValue>), Bytes(Arc<[u8]>), Custom(CustomValue),
}
pub struct Column { pub id: ColumnId, pub name: SharedText, pub ty: TypeId, pub config: TypeConfig }
```

- **Column types** are a registry. A type provides: `format`, `parse`, `compare`, the filter operators it supports, the aggregations it supports, a painter, an editor, and a default width and alignment. Built in at M1: text, number, currency, percent, checkbox, date, date-time, single choice, multi choice, link. Later: person, file, relation, rollup, rating, progress, sparkline, computed.
- **The registry as built** (`grid_formats::TypeRegistry`, `TypeEntry`). An entry is found by a stable type ID: a column's `type_name` when it has one, otherwise the ID of its stored type (`checkbox`, `integer`, `number`, `decimal`, `text`, `date`, `date-time`, `duration`, `choice`, `choices`, `reference`, `json`, `bytes`, `custom`). An entry gives the plain text a value is edited and copied as (`format`), the text a cell shows (`display`), `parse`, the filter conditions it offers in menu order, the aggregates it offers, a starting width in rems, an alignment, and whether its cells take edits. `TypeRegistry::new` holds the built-in types; a host registers its own at start-up, and a second registration under one ID is refused with the first kept. A column whose type ID is not registered, or is registered over another stored type, resolves to text and is read-only; registering the type later makes it resolve. Lookup is one hash probe. A condition the type does not offer is refused by `TypeRegistry::to_filter`, and the column's filter menu offers only the type's conditions (none: the menu does not open). `TypeRegistry::check` refuses a column whose currency symbol is longer than 16 bytes, whose type name is longer than 64, or whose choice labels repeat (ignoring case and accents) or run past 1,024 bytes. The grid takes a registry with `GridState::set_types`, which sets each shown column's starting width. Not built: compare is not per type (every type compares by the shared semantics, B21, so every executor sorts alike); painters and editors are chosen by the stored type, not registered; the executor itself does not consult the registry, so a `Filter` built by hand on a column whose type offers no conditions is still run; third-party types declared as data are not built.
- **Links (as built).** A text column whose `type_name` is `link` (`grid_formats::LINK_TYPE`, also `grid_gpui::LINK_TYPE`) holds URLs or e-mail addresses as text; the registry holds `link` as a built-in type over text, so the column is edited and filtered as text. Its cells paint with the link painter (`Painter::Link`, the library's link color, underlined), unless the host sets another, and are a link to assistive technology. A press with the platform's command key, or Command (Control) with Alt and Enter on the active cell, asks the host to open the link with `GridEvent::OpenLink`; a plain press only selects and Enter edits. Only `http` and `https` links with a host and `mailto` addresses open, and a bare address opens as `mailto:` (`grid_formats::link_target`); any other scheme, text with spaces, and text over 8 KiB is shown and refused with `GridEvent::Refused`. What the host does with the link is its own; the grid does nothing more. Not built: an underline only on hover (it is always drawn), the small open icon and its states, the pointing hand over a link, validation on entry, and showing internationalized domains decoded from their ASCII form.
- **Three tiers of author.** Built-in types live here. First-party app crates register native types (Rust painter and editor). A third-party type is declared as data: a base type, a format pattern, options, a validation expression, and optionally an Isonomic View used as the cell's live widget and editor. The view reads the cell's value as host data and writes it by calling one host action; it never paints, and it lives only in live cells (B19 caps how many). This repository does not depend on the views engine; the adapter is registered where both are linked (B18).
- **Storage.** The in-memory store holds one typed vector per column with a validity bitmap. An optional `grid-arrow` adapter crate maps standard columnar record batches without copying; it is a feature, so the default build stays light.
- **Every text column has a dictionary,** built the first time the column is sorted, filtered or grouped: distinct values once, a code per row. Grouping, set filters, search and sorting all run over codes.
- **Collation.** Text sorts by locale-aware collation, with a natural-order option ("item 2" before "item 10"). The collator ranks the dictionary's distinct values once; rows then sort by rank as integers. The rank is cached until the column's data changes. As built, there is one collation, the default order: by folded form (lower case, common Latin accents set aside, `fold`), then by bytes, so distinct strings never tie and the empty string comes first. `ColumnSpec::natural_order` turns on natural order for a column (`natural_cmp`): runs of ASCII digits compare as the numbers they write, of any length and without overflow, the rest as in the default order; strings that tie that way ("a01" and "a1") follow the default order ("a01" first). Natural ranks are kept apart from the default ones, each until a new string arrives. Sorting, groups, facets and order tests on the column all follow its order. Named locale collations, the view's locale, and a source declaring the collation it sorts text by are not built.
- **Column IDs are unique within a table.** A table built with a column ID an earlier column already has (`Table::new`, `Table::with_limits`) gives the later column the first free ID of `<id> 2`, `<id> 3` and so on, keeping its name and type, so every column can be sorted, filtered, edited and selected by ID. Columns past the table's column limit are dropped before IDs are made unique by `Table::new` and `Table::with_limits`; `Table::try_new`, `Table::try_with_limits` and import refuse them with an error, as rows past the row limit are refused.
- **Rows.** `RowId` is a 64-bit ID assigned by the source. Views are index vectors over rows, never copies.
- **Transactions.** `add`, `update`, `remove` in batches, each producing a change set the pipeline and the view consume incrementally. As built: at most `MAX_BATCH_EDITS` edits a batch; a failed take-back is `Failed`.

## B5. Data sources

```rust
pub trait DataSource: Send + Sync + 'static {
    fn schema(&self) -> Arc<Schema>;
    fn capabilities(&self) -> Capabilities;   // which query stages it runs itself
    fn fetch(&self, request: FetchRequest) -> BoxFuture<'static, Result<Page>>;
    fn apply(&self, edits: Vec<Edit>) -> BoxFuture<'static, Result<Applied>>;
    fn changes(&self) -> ChangeStream;
}

pub struct FetchRequest {
    pub query: Arc<ViewQuery>,
    pub group_path: Vec<Value>,   // empty: top level; otherwise the keys of the group being opened
    pub page: PageRequest,        // Range(start..end) | After(RowKey, n) | Before(RowKey, n)
}
pub struct Page { pub rows: Rows, pub count: RowCount, pub totals: Vec<Value>, pub tree: Vec<TreePlace> }   // built with Page::new; the level's aggregates; a tree's places
```

The code states this contract twice over the same request and answer types. `DataSource` is the synchronous form (the in-memory source): the same methods, returning their results directly. `PagedSource` is the form for rows that live elsewhere, and it has no futures, so the headless crates need no executor:

```rust
pub trait PagedSource {
    fn schema(&self) -> &[ColumnSpec];
    fn capabilities(&self) -> Capabilities;
    fn start(&mut self, id: RequestId, request: SourceRequest);  // Fetch | Apply(Vec<Edit>) | Facet | Find; returns at once
    fn cancel(&mut self, id: RequestId);                         // the answer is no longer wanted
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)>;         // Page | Applied | Facet(Result<Facet>) | Found(Result<FindReply>)
    fn changes(&mut self) -> Vec<Change>;                        // other parties' changes
}
```

The host does the work between `start` and `poll`, on whatever it runs, and tells the grid to poll when an answer is in. `Immediate` makes any `DataSource` a `PagedSource` that answers on the next poll.

Two requests answer over the whole result, loaded or not, and are asked only of a source whose `Capabilities` say `facet` or `find` (both off by default; a source asked anyway answers `Unsupported`). `DataSource` has them as methods with that default, so `Immediate` passes them on; the in-memory source answers both.

- **Facet** (`FacetRequest`: a query whose filter and search say which rows are counted, a column, a needle and a limit). The answer is a `Facet`: the column's distinct values in its ascending sort order, not-a-number after the numbers, each with its row count, nulls counted apart, at most the limit and at most `MAX_FACET_VALUES`, with a flag when values were left out. A needle keeps the text and choice values whose label holds it, ignoring case and accents. A filter menu sends the view's filter with its own column's condition taken out.
- **Find** (`FindRequest`: the query, the columns looked in, the needle, a cell to move from and a step, next, previous or here). The answer is a `FindReply`: the cell, in reading order through the query's result and across the columns within a row, that holds the needle as search matches it (text and choice labels, ignoring case and accents), wrapping at either end; with its place among the matches and how many there are, when the source counts.

The shared cases in `grid_query::semantics::lookup_cases` state both; `check_lookups` runs a source's answers through them.

**Paged rows (as built)** are in [`paged.md`](paged.md): the window over a `PagedSource`, its cache, counts, groups, edits, lookups and paging by key.

| Mode | Who runs the query | Use |
|---|---|---|
| **Memory** | The engine, on background threads, over the columnar store. | Up to tens of millions of cells loaded locally; artifacts; pasted and imported data. |
| **Windowed** | The source. The grid sends the `ViewQuery` and asks for pages, group levels and aggregates on demand. | Capsule tables through the SDK's SQL interface; any remote or very large data. |
| **Hybrid** | The source for what it declares in `capabilities`, the engine for the rest over the loaded pages. | Sources that sort and filter but cannot pivot. |

- **Group path.** With grouping on, the top level returns group rows; opening a group fetches its children by its path of keys. Flat data always uses an empty path.
- **Seek paging.** `After` and `Before` ask for rows next to a known row key in the current sort order. SQL sources answer these from an index at any depth; offset ranges remain for jumps and for sources that prefer them.
- **Inexact counts.** A source may not know its total. The scrollbar works with an exact count, a lower bound that grows as pages arrive, or no count at all.
- **Cache.** Pages are cached in blocks with an eviction budget; rows not yet loaded paint a skeleton.
- **Wire limits.** SDK frames are capped at 1 MiB, so pages are sized by bytes as well as rows. The SDK's live queries push the whole new result, so the grid subscribes only to the visible window and re-subscribes when scrolling settles.

## B6. The view query

```rust
pub struct ViewQuery {
    pub columns: Vec<ColumnId>,         // projection and order
    pub filter: Option<FilterExpr>,     // AND / OR tree of typed predicates
    pub search: Option<SearchSpec>,     // quick filter across columns
    pub sort: Vec<SortKey>,             // multi-column
    pub group_by: Vec<ColumnId>,
    pub aggregates: Vec<Aggregate>,     // per column, several allowed
    pub pivot: Option<PivotSpec>,
    pub expanded: Expansion,            // which groups are open
    pub tree: Option<TreeSpec>,         // rows under a parent column of references
}
```

- It is plain data: serializable, comparable, and safe to hand to an agent or a SQL adapter.
- **Pipeline (memory mode):** filter, then sort, then group, then aggregate, then flatten by expansion. Each stage caches its output and recomputes only what a change set touches. A changed sort does not re-run the filter. As built (`MemorySource`): the filter's rows and their order are cached apart and kept until their part of the query, a cell they read, or the rows change; `stage_runs` counts runs, `clear_caches` drops all. Not built: per-row updates, aggregates by difference, tree caches.
- **Text tests** (`Compare`, as built): contains, starts with and ends with, and equal (`EqIgnoringCase`), each ignoring case and accents; `ContainsExact`, `StartsWithExact` and `EndsWithExact`, where they count; `Eq` and `Ne` are exact equality. "Does not contain" is `Not` over contains, and keeps nulls. "Is empty" is null or empty text, "is null" only null. The text looked for is used as given, never trimmed; one longer than `MAX_FILTER_TEXT_BYTES` (64 KiB) is refused. Each test is decided once per distinct string of the column's dictionary, or per label of a choice column, and rows by their code. A column's filter menu offers contains, does not contain, starts with, equals (exact), does not equal, is empty and is not empty; ends with, is null and the exact forms are not in its conditions yet (adding them to `Condition` would break a host's match on it), so a host sets them as a filter (`set_filter_tree`, `set_query`).
- **Facets:** distinct values with counts and numeric ranges per column, computed against the other columns' filters, to feed filter menus.
- **Functions** (filters, comparators, aggregations) are named entries in registries, so a query never contains a closure.
- **Comparators and sorting by another value (as built).** A table registers comparators by name (`Table::register_comparator`): pure functions of two values. A column names one (`ColumnSpec::comparator`) to sort by it in place of its type's order, and may sort by another column's values instead of its own (`ColumnSpec::sort_by`, followed one step, never further), such as a status sorted by a hidden weight. The engine turns a comparator into keys: it compares the column's distinct texts, or each row's value for other types, once with a stable merge sort that never panics, numbers them, and sorts the rows by those numbers like any other key. Nulls, not-a-number and ties by row ID follow B21 whatever the comparator says; a comparator that is not a total order still gives the same order for the same rows. A sort on a column naming a comparator the table does not know is refused, and a saved view drops that key with a notice (`Skipped::SortKey`); its title does not sort. Grouping uses the column's own values. Not built: declaring which comparators a paged source runs itself (a paged source runs none, so such columns do not sort there), a check that reports an inconsistent comparator, and progress while a large comparison sort runs (it runs off the window's thread with the rest of a big table's query).
- **Executor notes (memory mode).** Filters produce bitmaps and combine with bitwise operations. Sorting orders (key, row) pairs, with keys taken from numbers directly and from text through the collated rank. Grouping aggregates over dictionary codes where it can and hashes otherwise. Every stage works on a snapshot, is cancelable by generation, and reports progress when it runs longer than 200 ms; the previous order stays on screen until the new one is ready. Whether to split a sort across threads is decided by measurement on the target machine.
- **Column rules.** The common rules are plain data on a column (`Rule`: required, at least, at most, at most so many characters), checked on every value a user writes: an edit, a paste, a fill, a clear. A new row starts empty, so its empty cells are not held to "required"; undo puts back what was there and is not checked. Rules written in the expression language join them when the expression engine is linked.
- **One expression language.** Validation rules, computed columns, conditional formatting and third-party type manifests use the same expression language as Isonomic Views, through the `ExprEngine` trait (B13).

## B20. Edits against a source, and schema operations

- **Optimistic edits.** An edit shows at once and is sent to the source. The cell is *pending* until the source answers. A rejection puts the cell in a *failed* state with the source's message and restores the old value on dismissal. Over a paged source a refused cell keeps the value refused, marked failed, until it is dismissed (it then shows what it showed before the refused batch, and nothing is sent), typed again (sent again, its undo going back to what the source holds), given a value by the source or by someone else, or its row is deleted; it keeps its value when its rows are fetched again. The refused batch is not a step of undo; the steps after it that set the same cell go back to what the source holds. Rows a refused batch would have added, deleted or moved were never shown, so nothing is put back.
  Built for a host that saves the in-memory rows elsewhere: the grid hands its changes over under a ticket and the host answers each ticket. A refusal marks the cells the batch set; the rows it added, deleted or moved have no cell to carry the mark and are put back at once, which clears undo and redo. A cell a later batch also set is not marked failed by the earlier refusal; dismissal always puts back the value the store holds, which is the value of the newest saved batch over the cell, or the value from before the first one if none was saved, in whatever order the answers come. A failure dismissed while earlier batches over the cell are still unanswered puts back that value at once and leaves the cell pending; when one of those batches is saved, the cell takes its value, so the grid ends showing what the store holds, unless the user has changed the cell since: an edit made here and not sent yet is newer than every batch, so it clears the cell's failure, no later save overwrites it, earlier refusals do not mark it, and when it is sent and refused, dismissing puts back what the store holds. Changes a host takes with `take_changes` instead of sending them are the host's to save, and their cells' marks go. A value that can no longer be put back is reported. Putting a value or row back is neither a step of undo nor handed to the host again. A value from elsewhere is what the store holds for its cell: it replaces a failure or a pending edit there, the answers to batches sent before it no longer mark the cell or change it, and a later dismissal puts it back.
- **Conflicts.** If a live update changes a cell that has a pending local edit, the value from elsewhere stands: it is what the store holds, the answer to the pending edit no longer marks or changes the cell, and the cell flashes. An open editor is never overwritten: the user sees the change on commit and chooses.
- **Undo** against a source sends the inverse edit; it can fail like any edit and says so.
- **Schema operations** (the Tables app needs them): add, rename, reorder, retype and delete a column; add and delete rows; all through `DataSource`, each with a preview. Retyping shows how many values convert and how many would be lost before it runs.
  As built, renaming only: `Edit::RenameColumn` gives a column a new title, trimmed, not empty and at most 256 characters, its ID unchanged, as `Change::Renamed` whose inverse renames back. A source that takes it says so in `Capabilities::rename_columns`; the in-memory source does. In the view it is optimistic like a cell edit: shown at once, pending until the host answers, its old title back on refusal, one step of undo.

## B21. Semantics shared by every executor

In [`semantics.md`](semantics.md).
