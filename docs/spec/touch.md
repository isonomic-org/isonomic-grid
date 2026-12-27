# Touch as built

Part of the specification; the index is [`docs/spec.md`](../spec.md). Pointer input in general is in [`interaction.md`](interaction.md) (B9).

Touch works where the platform delivers it to the window; elsewhere none of it runs. The framework recognizes the gestures: a pan becomes scrolling with its momentum after the finger lifts, and a tap becomes a press and release. The grid takes them as it takes the pointer's.

- **Pan.** One finger scrolls both ways, as far as it moves, with momentum. A pan that starts on the titles scrolls across only, and never sorts or moves a column.
- **Tap.** Makes the cell active, as a click does; on a group row, as a click there does.
- **Long press.** Opens the grid's menu for the cell held, which it selects first, as a secondary click does (the component library opens the menu). While the finger rests on a cell, before it pans, lifts or holds long enough, the cell shows the press wash (`GridView::touched_cell`).
- **Pinch** is not used by the grid and passes to the host.
- **Stray numbers.** A touch or scroll at a position or by an amount that is not a finite number is ignored.

Not built: handles at the selection's corners to extend a range by touch; touch-sized targets for column and row edges and boxes; right-to-left pan direction. Not checked: a touch screen reader moving through the rows; pan and fling through 100,000 rows on a touch device.
