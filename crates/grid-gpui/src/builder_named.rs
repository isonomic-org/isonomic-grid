// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filters an app registered by name, offered by the filter builder on
//! the columns they test, with a field for each parameter. Such a rule
//! is set as a filter given whole ([`Filter::Named`]), and the builder
//! reads it back as the rule it was. A filter of more parameters than
//! the builder has fields is not offered.

use grid_core::{
    ColumnFilter, ColumnSpec, ColumnType, Condition, Filter, Functions, ParamType, Value,
};
use grid_formats::{display_value, parse_value};
use ui::{Context, Window};

use crate::builder::Draft;
use crate::view::GridView;

/// The most parameters a rule has fields for.
pub(crate) const MOST_PARAMS: usize = 2;

/// The app's filters the builder offers on a column of type `ty`: name
/// and label, by name.
pub(crate) fn offered(functions: &Functions, ty: ColumnType) -> Vec<(String, String)> {
    functions
        .filters()
        .filter(|(_, entry)| entry.test().is_some() && entry.applies(ty))
        .filter(|(_, entry)| entry.params.len() <= MOST_PARAMS)
        .map(|(name, entry)| (name.to_owned(), entry.label.clone()))
        .collect()
}

/// The spec a parameter's text is read as.
fn param_spec(param: ParamType, column: &ColumnSpec) -> Option<ColumnSpec> {
    match param {
        ParamType::Column => Some(column.clone()),
        ParamType::Is(ty) => Some(ColumnSpec::new("param", "Param", ty)),
        _ => None,
    }
}

/// A parameter read from its field, or why it cannot be.
pub(crate) fn read_param(
    param: ParamType,
    text: &str,
    column: &ColumnSpec,
) -> Result<Value, String> {
    match param_spec(param, column) {
        Some(spec) => match parse_value(text, &spec) {
            Ok(value) if !value.is_null() => Ok(value),
            Ok(_) => Err("needs a value".to_owned()),
            Err(error) => Err(error.to_string()),
        },
        None => Ok(Value::text(text)),
    }
}

/// A parameter written in its field.
pub(crate) fn write_param(param: ParamType, value: &Value, column: &ColumnSpec) -> String {
    match (param_spec(param, column), value) {
        (_, Value::Text(text)) => text.to_string(),
        (Some(spec), value) => display_value(value, &spec),
        (None, value) => format!("{value:?}"),
    }
}

/// The filter a rule naming `name` stands for, or why its fields do not
/// read.
pub(crate) fn named_filter(
    functions: &Functions,
    column: &ColumnSpec,
    name: &str,
    fields: [&str; MOST_PARAMS],
) -> Result<Filter, String> {
    let entry = functions.filter(name).ok_or_else(|| format!("no filter named {name}"))?;
    let params = (entry.params.iter().zip(fields))
        .map(|(param, text)| read_param(*param, text, column))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|why| format!("{}: \"{}\" {why}", column.title, entry.label))?;
    Ok(Filter::Named { column: column.id.clone(), name: name.to_owned(), params })
}

impl GridView {
    /// The draft of a named filter given whole that the builder offers,
    /// or `None` for another filter, which is kept as it is.
    pub(crate) fn named_draft(
        &self,
        filter: &Filter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Draft> {
        let Filter::Named { column, name, params } = filter else { return None };
        let table = self.state.read(cx).table();
        let spec = table.specs().iter().find(|spec| spec.id == *column)?.clone();
        let entry = table.functions().filter(name)?;
        if entry.test().is_none() || entry.params.len() != params.len() {
            return None;
        }
        let texts: Vec<String> = (entry.params.iter().zip(params))
            .map(|(param, value)| write_param(*param, value, &spec))
            .collect();
        let placeholder = ColumnFilter { column: column.clone(), condition: Condition::IsEmpty };
        let mut draft = self.rule_draft(Some(&placeholder), window, cx)?;
        for (field, text) in [&draft.first, &draft.second].into_iter().zip(texts) {
            field.update(cx, |input, cx| input.set_value(text, window, cx));
        }
        draft.named = Some(name.clone());
        Some(Draft::Rule(draft))
    }

    /// Sets the condition at `path` to the app's filter registered as
    /// `name`, if it tests the rule's column.
    pub fn builder_set_named(&mut self, path: &[usize], name: &str, cx: &mut Context<Self>) {
        let table = self.state.read(cx).table();
        let specs = table.specs().to_vec();
        let functions = table.functions().clone();
        self.with_draft(path, cx, |draft| {
            if let Draft::Rule(rule) = draft
                && let Some(spec) = specs.iter().find(|spec| spec.id == rule.column)
                && offered(&functions, spec.ty).iter().any(|(offered, _)| offered == name)
            {
                rule.named = Some(name.to_owned());
                rule.text = None;
                rule.kept = None;
                rule.exact = false;
            }
        });
    }

    /// The fields a rule naming `name` draws, and its label.
    pub(crate) fn named_shape(&self, name: &str, cx: &ui::App) -> Option<(usize, String)> {
        let entry = self.state.read(cx).table().functions().filter(name)?;
        Some((entry.params.len(), entry.label.clone()))
    }
}
