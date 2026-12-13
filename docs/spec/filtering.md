# Filtering UI, as built (continued)

The rest of the filtering UI is in [`interaction.md`](interaction.md).

## A condition and a value list on one column

A column's filter has two sections, a condition and a value list (a checklist), set apart from its menu and each cleared alone (`GridState::try_column_section`, `column_sections`); applying the menu's draft sets the section its kind is for and leaves the other. With both set, the menu shows each under a heading with its own "Clear", and a "Match all" / "Match any" toggle that joins them (`set_column_matches_any`); in the query the two are a group of their own inside the top-level `All`, and the join saves with the view (`GridViewState::column_any`). When they keep no row together the menu says so. `set_column_filter` still sets one condition in place of both. The checklist's counts leave out every condition on its own column.

## Registered filters in the filter builder

The builder offers the filters an app registered by name that apply to the rule's column and take at most two parameters, under their labels after its own kinds, with a field for each parameter read as the parameter's type (or the column's); such a rule is set as `Filter::Named` given whole, a field that does not read is said and nothing is applied, and it reads back as the rule it was.
