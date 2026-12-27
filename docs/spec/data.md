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

- **Column types** are a registry. A type provides: `format`, `parse`, `compare`, the filter operators it supports, the aggregations it supports, a painter, an editor, and a default width and alignment. Built in: text, number, currency, percent, checkbox, date, date-time, single choice, multi choice, link. Later: person, file, relation, rollup, rating, progress, sparkline, computed.
- **The registry as built** (`grid_formats::TypeRegistry`, `TypeEntry`). An entry is found by a stable type ID: a column's `type_name` when it has one, otherwise the ID of its stored type (`checkbox`, `integer`, `number`, `decimal`, `text`, `date`, `date-time`, `duration`, `choice`, `choices`, `reference`, `json`, `bytes`, `custom`). An entry gives the plain text a value is edited and copied as (`format`), the text a cell shows (`display`), `parse`, the filter conditions it offers in menu order, the aggregates it offers, a starting width in rems, an alignment, and whether its cells take edits. `TypeRegistry::new` holds the built-in types; among them JSON is read only when it is one JSON value nested at most `MAX_JSON_DEPTH` (512) deep, checked in one pass without recursion, and shows on one line (`compact_json`), and bytes show their first `SHOWN_BYTES` (8) in hex and their size (`0a1b…, 4 KB`, `display_bytes`); both keep their whole text as their plain form, which copies and reads back; a host registers its own at start-up, and a second registration under one ID is refused with the first kept. A column whose type ID is not registered, or is registered over another stored type, resolves to text and is read-only; registering the type later makes it resolve. Lookup is one hash probe. A condition the type does not offer is refused by `TypeRegistry::to_filter`, and the column's filter menu offers only the type's conditions (none: the menu does not open). `TypeRegistry::check` refuses a column whose currency symbol is longer than 16 bytes, whose type name is longer than 64, or whose choice labels repeat (ignoring case and accents) or run past 1,024 bytes. The grid takes a registry with `GridState::set_types`, which sets each shown column's starting width. Not built: compare is not per type (every type compares by the shared semantics, B21, so every executor sorts alike); painters and editors are chosen by the stored type, not registered; the executor itself does not consult the registry, so a `Filter` built by hand on a column whose type offers no conditions is still run; third-party types declared as data are not built.
- **Links (as built).** A text column whose `type_name` is `link` (`grid_formats::LINK_TYPE`) holds URLs or e-mail addresses as text, a built-in type edited and filtered as text. Its cells paint with the link painter (`Painter::Link`, the library's link color, underlined), unless the host sets another, and are a link to assistive technology. A press with the platform's command key, or Command (Control) with Alt and Enter on the active cell, asks the host to open the link with `GridEvent::OpenLink`; a plain press only selects and Enter edits. Only `http` and `https` links with a host and `mailto` addresses open, and a bare address opens as `mailto:` (`grid_formats::link_target`); any other scheme, text with spaces, and text over 8 KiB is shown and refused with `GridEvent::Refused`. Typed or pasted text that would not open is refused (`parse_link`; empty is null); values a host loads show as they are. Hosts' `xn--` labels show decoded (`display_link`); the text edited, copied and opened stays as written. Not built: an underline only on hover (it is always drawn), the small open icon with its hover, press and focus states, not-allowed over a refused link, and the link given to assistive technology as a description apart from its value.
- **Three tiers of author.** Built-in types live here. First-party app crates register native types (Rust painter and editor). A third-party type is declared as data: a base type, a format pattern, options, a validation expression, and optionally an Isonomic View used as the cell's live widget and editor. The view reads the cell's value as host data and writes it by calling one host action; it never paints, and it lives only in live cells (B19 caps how many). This repository does not depend on the views engine; the adapter is registered where both are linked (B18).
- **Storage.** The in-memory store holds one typed vector per column with a validity bitmap. As built: validity is a flag per cell and decimals and multiple choices are kept value by value (both change the public `Column` enum: 2.0); removals are not tombstoned; in ID order a row is found by binary search, with no ID map. An optional `grid-arrow` adapter crate maps standard columnar record batches; no default build includes it. As built: `table_from_batch`, `table_from_batches` and `table_from_columns` copy the values once into the store, whose layout is its own (taking the batches' buffers as they are would mean the store adopting their layout: 2.0). Each cell's validity is read from the batch's bitmap. Types map one to one where the store has the type (`column_type`); lists, structs, maps, unions, 256-bit decimals, times of day and intervals are refused, naming the column, rather than turned into text. Timestamps become UTC microseconds, with a zone or not. A dictionary of text makes each distinct text once, though the store's text dictionary interns it again. Columns of different lengths, batches with other columns, and more rows than the limit (checked before anything is mapped) are refused. A value the store cannot hold names its column and row (`ColumnarError`).
- **Every text column has a dictionary,** built the first time the column is sorted, filtered or grouped: distinct values once, a code per row. Grouping, set filters, search and sorting all run over codes.
- **Collation.** Text sorts by locale-aware collation, with a natural-order option ("item 2" before "item 10"). The collator ranks the dictionary's distinct values once; rows then sort by rank as integers. The rank is cached until the column's data changes. As built, there is one collation, the default order: by folded form (lower case, common Latin accents set aside, `fold`), then by bytes, so distinct strings never tie and the empty string comes first. `ColumnSpec::natural_order` turns on natural order for a column (`natural_cmp`): runs of decimal digits (ASCII and those of other scripts, such as Arabic-Indic, Devanagari, Thai and full-width) compare as the numbers they write, of any length and without overflow, the rest as in the default order; strings that tie that way ("a01" and "a1") follow the default order ("a01" first). Natural ranks are kept apart from the default ones, each until a new string arrives. Sorting, groups, facets and order tests on the column all follow its order. Named locale collations, the view's locale, and a source declaring the collation it sorts text by are not built.
- **Column IDs are unique within a table.** A table built with a column ID an earlier column already has (`Table::new`, `Table::with_limits`) gives the later column the first free ID of `<id> 2`, `<id> 3` and so on, keeping its name and type, so every column can be sorted, filtered, edited and selected by ID. Columns past the table's column limit are dropped before IDs are made unique by `Table::new` and `Table::with_limits`; `Table::try_new`, `Table::try_with_limits` and import refuse them with an error, as rows past the row limit are refused.
- **Rows.** `RowId` is a 64-bit ID assigned by the source. Views are index vectors over rows, never copies.
- **Transactions.** `add`, `update`, `remove` in batches, each producing a change set the pipeline and the view consume incrementally. As built: at most `MAX_BATCH_EDITS` edits a batch; a failed take-back is `Failed`. A `MemorySource` given a limit (`set_reset_after`) says one `Change::Reset` from `changes()` in place of more waiting changes than that, and in place of any that follow until they are taken; what `apply` returns, from which undo is built, still lists every change. With no limit, as a new source has, every change is listed. Not built: re-testing only the changed row against the filter and re-placing it in the order (an edit re-runs the stages that read its column, over every row).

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

**Bound rows (as built).** `BoundRows` (grid-core) holds rows the app owns and changes: `push`, `set`, `remove`, `replace` and `set_schema`. Each change is noted as an edit; the grid holds only a weak `Binding`, so it never reads rows the app has dropped. `GridState::bind_rows` takes the rows whole, then follows them: the app's changes wake the grid, and all the changes made before the app yields are coalesced into one batch, taken like changes from elsewhere (they flash, are not steps of undo, and an open editor keeps its text). Before its own edits the grid takes what waits, so rows the app added are known. The grid's own changes, undo and redo included, are written back to the app's rows and not handed back. A `replace` keeps the IDs it is given, so the selection stays on rows that survive; a `replace` or `set_schema` is taken whole, the shown columns found again by ID and new ones shown after them, the undo history cleared. Changes naming a row the grid lacks (or adding one it has) are passed over and counted (`bound_skipped`); the rows count their own (`skipped`). When the app drops the rows, the grid keeps what it last had and stops following. Not over a paged source.

**Paged rows (as built)** are in [`paged.md`](paged.md): the window over a `PagedSource`, its cache, counts, groups, edits, lookups and paging by key.

**Hybrid sources (as built).** `HybridSource` (grid-query) wraps a `PagedSource` and declares every query stage. `split` decides once per query, and again when the source's capabilities change, what the source runs and what the engine runs (`Split`, `EngineStage`, with `readout` for a debug line such as "source: filter; engine: sort"). The source runs the whole query when it can. Otherwise it runs only the filter and search it declares, and the engine loads every row that part leaves, in blocks (`HybridConfig::block`), then runs the rest (sort, grouping, aggregates, tree, facets, find and pivot) as the in-memory source does, under the same semantics. A stage never runs over only part of the rows: requests wait until all rows are in, and a part that leaves more than `HybridConfig::max_rows` (100,000 by default) is refused with a `Limit` reason. This also covers a source that declares nothing. `SortFidelity` says whether the source orders text as the view does and puts nulls last both ways; when it does not, a text sort or a descending sort goes to the engine. Edits and the lookups the source answers go to the source. A set cell is applied to the loaded rows in place, unless the source filtered or searched them; any other change makes them load again. The engine runs on the thread that polls, so the limit keeps that work small.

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
- **Text tests** (`Compare`, as built): contains, starts with and ends with, and equal (`EqIgnoringCase`), each ignoring case and accents; `ContainsExact`, `StartsWithExact` and `EndsWithExact`, where they count; `Eq` and `Ne` are exact equality. "Does not contain" is `Not` over contains, and keeps nulls. "Is empty" is null or empty text, "is null" only null. The text looked for is used as given, never trimmed; one longer than `MAX_FILTER_TEXT_BYTES` (64 KiB) is refused. Each test is decided once per distinct string of the column's dictionary, or per label of a choice column, and rows by their code. A column's filter menu offers contains, does not contain, starts with, equals (exact), does not equal, is empty and is not empty as conditions, and ends with, equals in any case, is null and match case as text tests set as filters given whole (`Condition` stays as it is in 1.x, so a host's match on it holds); a host sets any of them as a filter (`set_filter_tree`, `set_query`).
- **Facets:** distinct values with counts and numeric ranges per column, computed against the other columns' filters, to feed filter menus.
- **Functions** (filters, comparators, aggregations) are named entries in registries, so a query never contains a closure. Filters and aggregations by name (as built) are in [`functions.md`](functions.md).
- **Comparators and sorting by another value (as built)** are in [`sorting.md`](sorting.md).
- **Executor notes (memory mode).** Filters produce bitmaps and combine with bitwise operations. Sorting orders (key, row) pairs, with keys taken from numbers directly and from text through the collated rank. Grouping aggregates over dictionary codes where it can and hashes otherwise. Every stage works on a snapshot, is cancelable by generation, and reports progress when it runs longer than 200 ms; the previous order stays on screen until the new one is ready. Whether to split a sort across threads is decided by measurement on the target machine.
- **Column rules.** The common rules are plain data on a column (`Rule`: required, at least, at most, at most so many characters), checked on every value a user writes: an edit, a paste, a fill, a clear. A new row starts empty, so its empty cells are not held to "required"; undo puts back what was there and is not checked. Rules written in the expression language join them when the expression engine is linked.
- **One expression language.** Validation rules, computed columns, conditional formatting and third-party type manifests use the same expression language as Isonomic Views, through the `ExprEngine` trait (B13).

## B20. Edits against a source, and schema operations

In [`edits.md`](edits.md).

## B21. Semantics shared by every executor

In [`semantics.md`](semantics.md).
