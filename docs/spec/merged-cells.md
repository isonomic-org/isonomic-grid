# Merged cells as built

Part of the specification; the index is [`docs/spec.md`](../spec.md). Layout in general is in [`view.md`](view.md) (B7).

`GridState::set_cell_spans` takes areas (`CellSpan`: a top-left row and column by ID, and how many rows of the table and columns after it they cover) and merges each into its top-left cell. An area is refused, with its place and why (`MergeRefusal`), when it covers one cell, more than `MOST_MERGED` (10,000) rows or columns, runs past the table's last row or column or names one it lacks, or overlaps an area before it; at most `MOST_MERGES` (10,000) are held. The layout keeps them headless as `grid_layout::Merges`, found by any cell they cover.

- **In the view.** An area shows while its rows are next to each other in the table's order, its columns are shown next to each other in the table's order, and it lies inside one band of pinned or scrolling rows and columns. A sort, a filter or a moved column that breaks it apart, or pins that cut through it, leave it out of that view; it comes back when the view puts its cells together again. Over a paged source no area shows.
- **Paint.** The area paints once, from its top-left cell with that cell's text, over its whole extent; the cells it covers are not painted, and the lines under rows and beside columns stop at its edges. An area whose top-left cell is scrolled out of view is drawn from its first cell in view, still with the top-left's text.
- **Pointer and keys.** A press anywhere in the area hits its top-left cell. A step right or down from inside it leaves past its far edge; a step that lands inside it lands on the top-left. A range extended by the keys goes cell by cell.
- **Assistive technology.** The top-left cell says the area's row and column spans; the cells it covers are left out.

Not built: spans read from imported sheets; copying a merged area as its top-left value only (a copy carries each cell's own value).
