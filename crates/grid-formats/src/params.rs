// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Type parameters: the settings a column's type takes, written in its
//! type name after the type ID, in parentheses, such as
//! `currency(code=EUR, negative=parens)`. They travel with the column
//! as data, in its [`ColumnSpec::type_name`], and are serialized with
//! it.

use grid_core::ColumnSpec;

/// The longest type name a column takes, parameters included, in
/// bytes.
pub const MAX_TYPE_NAME_BYTES: usize = 1_024;

/// The type ID of a type name: what comes before its parameters.
///
/// ```
/// assert_eq!(grid_formats::type_id("currency(code=EUR)"), "currency");
/// assert_eq!(grid_formats::type_id("link"), "link");
/// ```
pub fn type_id(name: &str) -> &str {
    name.split_once('(').map_or(name, |(id, _)| id).trim()
}

/// The parameters of a type name, in order, as `(key, value)`: each
/// is `key=value`, or a bare value with an empty key; they are
/// separated by commas and trimmed. No parentheses is no parameters.
/// `None` when the parentheses are not closed at the end of the name,
/// or nest.
///
/// ```
/// let params = grid_formats::type_params("rating(max=10, half)").unwrap();
/// assert_eq!(params, [("max", "10"), ("", "half")]);
/// assert_eq!(grid_formats::type_params("rating(max=10"), None);
/// ```
pub fn type_params(name: &str) -> Option<Vec<(&str, &str)>> {
    let Some((_, rest)) = name.split_once('(') else { return Some(Vec::new()) };
    let inner = rest.trim_end().strip_suffix(')')?;
    if inner.contains(['(', ')']) {
        return None;
    }
    Some(
        inner
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| match part.split_once('=') {
                Some((key, value)) => (key.trim(), value.trim()),
                None => ("", part),
            })
            .collect(),
    )
}

/// The value of a column's type parameter, the first given under the
/// key; `None` when the column has no such parameter.
pub fn type_param<'a>(spec: &'a ColumnSpec, key: &str) -> Option<&'a str> {
    let name = spec.type_name.as_deref()?;
    type_params(name)?.into_iter().find(|(k, _)| *k == key).map(|(_, value)| value)
}

/// Whether a column's type takes a bare parameter, such as `half`.
pub fn type_flag(spec: &ColumnSpec, flag: &str) -> bool {
    let Some(name) = spec.type_name.as_deref() else { return false };
    type_params(name).is_some_and(|params| params.iter().any(|(k, v)| k.is_empty() && *v == flag))
}
