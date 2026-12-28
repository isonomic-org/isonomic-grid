// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column types declared as data: a base type, a format pattern,
//! options, a validation expression and the name of a view used as the
//! cell's live widget. No code of the declaring party runs here: the
//! validation is compiled by an [`ExpressionEngine`] the host links,
//! and the widget is drawn by an adapter outside this crate.

use std::fmt;
use std::sync::Arc;

use grid_core::Value;
use serde::{Deserialize, Serialize};

use crate::types::{MAX_CHOICE_LABEL_BYTES, TypeError, TypeRegistry};

/// The largest declaration taken, in bytes of its JSON.
pub const MAX_DECLARATION_BYTES: usize = 16 << 10;
/// The most options a declaration lists.
pub const MAX_DECLARED_OPTIONS: usize = 1_000;

/// A column type declared as data.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct TypeDeclaration {
    /// The ID columns name the type by.
    pub id: String,
    /// The ID of the registered type it builds on, "text" or
    /// "currency": its values, painter and editor.
    pub base: String,
    /// A format pattern, handed to the widget as it is.
    pub pattern: Option<String>,
    /// Options, handed to the widget as they are.
    pub options: Vec<String>,
    /// A validation expression, compiled by the host's engine.
    pub validation: Option<String>,
    /// The view drawn as the live widget and editor; `None` for none.
    pub widget: Option<String>,
}

impl TypeDeclaration {
    /// A declaration of `id` built on the registered type `base`.
    pub fn new(id: &str, base: &str) -> Self {
        Self { id: id.to_owned(), base: base.to_owned(), ..Self::default() }
    }

    /// With a format pattern.
    pub fn pattern(mut self, pattern: &str) -> Self {
        self.pattern = Some(pattern.to_owned());
        self
    }

    /// With options.
    pub fn options(mut self, options: &[&str]) -> Self {
        self.options = options.iter().map(|option| (*option).to_owned()).collect();
        self
    }

    /// With a validation expression.
    pub fn validation(mut self, expression: &str) -> Self {
        self.validation = Some(expression.to_owned());
        self
    }

    /// With a view as its live widget.
    pub fn widget(mut self, view: &str) -> Self {
        self.widget = Some(view.to_owned());
        self
    }

    /// Reads a declaration from JSON, refusing one past
    /// [`MAX_DECLARATION_BYTES`] before reading it.
    pub fn from_json(text: &str) -> Result<Self, TypeError> {
        if text.len() > MAX_DECLARATION_BYTES {
            return Err(refused("", "the declaration is too large"));
        }
        serde_json::from_str(text).map_err(|error| refused("", &error.to_string()))
    }

    /// Its size as JSON, in bytes.
    fn size(&self) -> usize {
        serde_json::to_string(self).map_or(usize::MAX, |json| json.len())
    }
}

/// A validation compiled by an [`ExpressionEngine`].
pub trait ValueCheck: Send + Sync {
    /// Why a value is refused, or `Ok` when it is allowed. Null is
    /// handed too.
    fn check(&self, value: &Value) -> Result<(), String>;
}

/// The expression engine a host links to compile declared types'
/// validation. It decides the subset of expressions it allows; it is
/// given only the expression, and the check only the value.
pub trait ExpressionEngine: Send + Sync {
    /// Compiles an expression, or says why it cannot.
    fn compile(&self, expression: &str) -> Result<Arc<dyn ValueCheck>, String>;
}

/// A declared type as registered: its declaration, its compiled
/// check, and a notice when its validation could not be compiled and
/// its columns are read-only.
#[derive(Clone)]
#[non_exhaustive]
pub struct Declared {
    /// The declaration.
    pub declaration: TypeDeclaration,
    /// The compiled validation; `None` for none or one not compiled.
    pub check: Option<Arc<dyn ValueCheck>>,
    /// Why its columns are read-only; `None` when they take edits.
    pub notice: Option<String>,
}

impl fmt::Debug for Declared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Declared")
            .field("declaration", &self.declaration)
            .field("check", &self.check.is_some())
            .field("notice", &self.notice)
            .finish()
    }
}

impl Declared {
    /// Why a value is refused by the type's validation, or `Ok`.
    pub fn check(&self, value: &Value) -> Result<(), String> {
        match &self.check {
            Some(check) => check.check(value),
            None => Ok(()),
        }
    }
}

fn refused(id: &str, why: &str) -> TypeError {
    TypeError::BadConfig(id.chars().take(80).collect(), why.to_owned())
}

impl TypeRegistry {
    /// Registers a type declared as data, built on the registered type
    /// its `base` names: its values, filters, aggregates, painter and
    /// editor are the base's. Refused: a declaration past
    /// [`MAX_DECLARATION_BYTES`], a base not registered, too many or
    /// too long options, or an ID that is taken or not an ID. A
    /// validation the engine cannot compile, or any validation with no
    /// engine, registers the type read-only, with a notice.
    pub fn declare(
        &mut self,
        declaration: &TypeDeclaration,
        engine: Option<&dyn ExpressionEngine>,
    ) -> Result<Declared, TypeError> {
        let id = declaration.id.as_str();
        if declaration.size() > MAX_DECLARATION_BYTES {
            return Err(refused(id, "the declaration is too large"));
        }
        let Some(base) = self.get(&declaration.base) else {
            return Err(refused(id, &format!("no type {:?} to build on", declaration.base)));
        };
        if declaration.options.len() > MAX_DECLARED_OPTIONS {
            return Err(refused(id, "too many options"));
        }
        if declaration.options.iter().any(|option| option.len() > MAX_CHOICE_LABEL_BYTES) {
            return Err(refused(id, "an option is too long"));
        }
        let mut entry = base.clone();
        entry.id = Arc::from(id);
        let (check, notice) = match (&declaration.validation, engine) {
            (None, _) => (None, None),
            (Some(_), None) => (None, Some("no expression engine to check its values".to_owned())),
            (Some(expression), Some(engine)) => match engine.compile(expression) {
                Ok(check) => (Some(check), None),
                Err(error) => (None, Some(format!("its validation does not compile: {error}"))),
            },
        };
        if notice.is_some() {
            entry.editable = false;
        }
        self.register(entry)?;
        Ok(Declared { declaration: declaration.clone(), check, notice })
    }
}
