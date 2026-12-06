# Grid research

Feature research for the grid engine: what each feature must do, how other grids do it, how this repository should build it, and how to test it. This directory is laid out to move unchanged into the `grid/` directory of the research repository; every link inside it is relative.

## Layout

| Path | Holds |
|---|---|
| [`features.md`](features.md) | The inventory: every feature and interaction, its state here, and where its research lives. |
| `features/<feature>.md` | One feature: expected behaviour, edge cases, accessibility, references in other codebases, and the implementation strategy for this engine. |
| `features/<feature>-qa.md` | The QA plan for that feature: numbered cases with steps and expected results. Kept beside the feature file because every file here stays under 20 KB. |
| [`videos.md`](videos.md) | The capture list: for each feature, the public demo to open and what to record. |

Sweep 1 covers six features: [typed columns](features/typed-columns.md), [virtualization](features/virtualization.md), [sort](features/sort.md), [filter](features/filter.md), [selection](features/selection.md) and [editing](features/editing.md). The inventory lists the rest for later sweeps.

## Conventions

- **Feature files** have the same sections in the same order: Summary, Expected behaviour, Edge cases, Accessibility, References, Implementation strategy, Open questions.
- **Requirement IDs** are `<PREFIX>-B<n>` for behaviour and `<PREFIX>-E<n>` for edge cases (`SORT-B3`). QA cases are `<PREFIX>-Q<n>` and name the requirement they cover.
- **References are pinned.** Every source link names a commit, so a line number means the same thing next year. The commits are in the table below; they were the head of each default branch on 6 December 2026.
- **References are for behaviour.** The other codebases were read to learn what a feature does and where its hard parts are. Nothing was copied, and nothing should be: this engine is GPL-3.0-or-later and several references are under licences that do not mix with it (see the table).
- **QA cases** say which layer runs them: `H` headless (a test in a headless crate), `V` view (a headless window test in `grid-gpui`), `M` by hand on a real display. A case is written so that it can become a test name.
- **Specification first.** Section numbers such as B6 and B21 point into `docs/spec/` of the grid repository. Where a reference disagrees with the specification, the specification wins and the difference is listed.

## References and their pinned commits

| Short name | Repository | Commit | Licence | What it is |
|---|---|---|---|---|
| AG Grid | `ag-grid/ag-grid` | `76d2dae3` | Community: MIT. Enterprise: commercial | Row-and-cell elements, the largest feature set. The enterprise package holds cell ranges, the set filter and the fill handle. |
| TanStack Table | `TanStack/table` | `6d48b56f` | MIT | A headless table core: state and row models, no rendering. |
| TanStack Virtual | `TanStack/virtual` | `35112b84` | MIT | The virtualizer usually paired with that core. |
| Glide Data Grid | `glideapps/glide-data-grid` | `0875d78c` | MIT | A grid drawn on a canvas, the closest to how this engine paints. |
| Handsontable | `handsontable/handsontable` | `4be2f8d0` | Proprietary, free for non-commercial use | A spreadsheet-like grid with its own table renderer. |
| MUI X | `mui/mui-x` | `fb54caf3` | Community: MIT. Pro and Premium: commercial | Component grid; cell selection and paste are in the premium package. |
| Perspective | `perspective-dev/perspective` | `27b269b7` | Apache-2.0 | A columnar query engine with a grid plugin over a virtual table. |
| Regular Table | `finos/regular-table` | `cfdb5fbd` | Apache-2.0 | The virtual table that plugin draws with. |
| Component table | `longbridge/gpui-kit` | `9c23699c` | Apache-2.0 | A table component for the same UI framework this engine draws with. |
| Editor's table | `zed-industries/zed` | `ce8287d2` | GPL-3.0-or-later, with Apache-2.0 for the UI framework crate | The framework's uniform and variable lists and a data table built on them. |
| Immediate-mode table | `emilk/egui` | `daf857d1` | MIT or Apache-2.0 | `egui_extras` table: rows skipped by arithmetic. |
| Immediate-mode table, large | `rerun-io/egui_table` | `865eac2a` | MIT or Apache-2.0 | A table with 64-bit row numbers, sticky columns and a prefetch call. |

Two repositories have moved since older notes were written: Perspective was `finos/perspective`, and the component table was `longbridge/gpui-component`. The old names still redirect.
