# Filtering UI, as built (continued)

The rest of the filtering UI is in [`interaction.md`](interaction.md).

## A condition and a value list on one column

A column's filter has two sections, a condition and a value list (a checklist), set apart from its menu and each cleared alone (`GridState::try_column_section`, `column_sections`); applying the menu's draft sets the section its kind is for and leaves the other. With both set, the menu shows each under a heading with its own "Clear", and a "Match all" / "Match any" toggle that joins them (`set_column_matches_any`); in the query the two are a group of their own inside the top-level `All`, and the join saves with the view (`GridViewState::column_any`). When they keep no row together the menu says so. `set_column_filter` still sets one condition in place of both; the filter row ([`filter-row.md`](filter-row.md)) sets only the condition. The checklist's counts leave out every condition on its own column.

## Text tests in a column's menu

A text or choice column's menu offers, after its kinds, "Ends with", "Equals, any case" and "Is null", and a "Match case" box on contains, does not contain, starts with and ends with. Such a test is set as a filter given whole (`FilterTree::Filter`) among the top parts of the built filter (an `All` group, made around what the builder had when it was something else), and the builder shows it as the same rule (`GridState::column_text_filter`). It stands for the column's condition section: setting it clears the condition, a condition or Clear clears it, and so does `set_column_filter`. It saves with the view as part of the built filter. Joined to the column's value list it always keeps rows both keep; "Match any" joins only a condition. The checklist's counts leave it out, as they do the column's condition. A test with no value typed clears the section, but "Is null", which takes none.

## Registered filters in the filter builder

The builder offers the filters an app registered by name that apply to the rule's column and take at most two parameters, under their labels after its own kinds, with a field for each parameter read as the parameter's type (or the column's); such a rule is set as `Filter::Named` given whole, a field that does not read is said and nothing is applied, and it reads back as the rule it was.
