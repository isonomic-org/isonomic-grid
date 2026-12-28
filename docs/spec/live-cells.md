# Live widgets in cells as built

Part of the specification; the index is [`docs/spec.md`](../spec.md). Cell rendering in general is in [`view.md`](view.md) (B8, B19).

`GridView::set_live_cells` gives a column a live widget (`LiveWidget`): an element the host makes each frame (`LiveWidget::element`), or a view made once for a cell and kept while it stays live (`LiveWidget::view`). Widgets are made only for the cells that need them now, inside the viewport (`LiveWhen`): the active cell and the one under the pointer (`Active`, the default), or every cell in view (`Always`). Every other cell of the column paints as usual underneath, with the arrow pointer; `clear_live_cells` takes the widgets away.

- **Caps.** At most `MOST_LIVE_ELEMENTS` (200) elements and `MOST_LIVE_VIEWS` (50) views are alive at once; past a cap, cells paint statically. Cells are taken in a stable order: the active cell, then the one under the pointer, then always-live cells from the top left. `GridView::live_widget_counts` gives the last frame's counts, for checks in CI.
- **Place.** Each widget sits exactly over its cell and is cut to the part of the grid the cell shows in: a scrolling cell under a pinned row or column is cut by it.
- **Going away.** A widget goes when its cell leaves the viewport or stops being active or hovered; a kept view is dropped then. When the dropped view held the focus, the grid takes it.
- **Failure.** A view that cannot be made (`None`) leaves the cell painted, and is not asked for again until the column's widget is set again.
- **Assistive technology.** Each widget is a group named for its column and row ("Team, row 4"), holding the widget's own elements.

Not measured: frame time with 200 live widgets. Not built: linking a widget's own accessible elements to the cell node by ID.
