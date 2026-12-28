// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A color token for each option of a choice column, by type
//! parameter, and what is refused at load.

use grid_core::{ColumnSpec, ColumnType};
use grid_formats::{OptionColor, TypeError, TypeRegistry, option_colors};

fn spec(name: &str) -> ColumnSpec {
    ColumnSpec::new("s", "Status", ColumnType::Choice)
        .choices(&["Done", "Doing", "Stuck", "Later"])
        .type_name(name)
}

#[test]
fn each_option_takes_its_token_in_option_order() {
    let colors = option_colors(&spec("choice(colors=green|yellow|red)"));
    use OptionColor as C;
    assert_eq!(colors, [Some(C::Green), Some(C::Yellow), Some(C::Red), None]);
    let gaps = option_colors(&spec("choice(colors=-|blue)"));
    assert_eq!(gaps, [None, Some(C::Blue), None, None]);
    assert_eq!(option_colors(&ColumnSpec::new("t", "T", ColumnType::Text)), []);
    let many = ColumnSpec::new("m", "M", ColumnType::Choices)
        .choices(&["a", "b"])
        .type_name("choices(colors=cyan|magenta)");
    assert_eq!(option_colors(&many), [Some(C::Cyan), Some(C::Magenta)]);
    // The registry finds the built-in type under its parameters.
    let types = TypeRegistry::new();
    assert!(types.knows(&spec("choice(colors=green)")));
    assert_eq!(types.check(&spec("choice(colors=green|-|gray)")), Ok(()));
}

#[test]
fn an_unknown_token_or_too_many_are_refused_at_load() {
    let types = TypeRegistry::new();
    for name in ["choice(colors=green|teal)", "choice(colors=red|red|red|red|red)"] {
        assert!(matches!(types.check(&spec(name)), Err(TypeError::BadConfig(..))), "{name}");
    }
}
