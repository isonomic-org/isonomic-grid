# Collapsible column groups as built

Part of the specification; the index is [`docs/spec.md`](../spec.md). Column groups in general are in [`view.md`](view.md) (B7).

A column group (`ColumnGroup`, set with `GridState::set_column_groups`) opens and closes when it is made with `ColumnGroup::collapsible(open_only, closed_only)`: the `open_only` columns, such as a quarter's months, show only while it is open; the `closed_only` columns, such as the quarter's total, only while it is closed; its other columns always show. Groups start open.

- **Opening and closing.** `GridState::set_column_group_open`, `toggle_column_group` and `column_group_open` work by the group's title; groups with the same title open and close together. The columns a group hides leave the shown columns and keep their widths; opened again, each goes back next to its group's other shown columns, in the group's order. They are not among `hidden_columns`, which lists the columns the user hid.
- **Nesting.** A column is hidden while any group of any level hides it. A closed group left showing nothing, by itself or with the groups inside it, keeps its first column, so its span and toggle stay.
- **The active cell** on a column a group hides moves to the group's first column left, on the same row. The sort and the filter are the query's and still apply to hidden columns.
- **Scroll.** The group's first column keeps its place on screen; when the scrolling columns were scrolled past its start, it comes to their start.
- **Toggle.** The end of each span of a collapsible group holds a button from the component library, with its pointing hand, hover and press washes and focus ring; a group that cannot collapse has none. Assistive technology is given it as a button named "Collapse Q1" or "Expand Q1" with whether the group is expanded, and a toggle is said politely: "Q1 collapsed". From the keys, Alt with Shift and Left closes the innermost collapsible group holding the active column, and Alt with Shift and Right opens it (`CollapseColumnGroup`, `ExpandColumnGroup`).
- **Saved views.** `GridViewState::closed_groups` keeps the closed groups by title; a title no group has loads and does nothing.

Not built: a narrow placeholder column for a closed group with nothing of its own to show (its first column stays instead).
