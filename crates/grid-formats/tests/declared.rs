// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column types declared as data: what is refused at load, what a
//! validation that does not compile does, and a declaration read from
//! JSON.

use std::sync::Arc;

use grid_core::{ColumnSpec, ColumnType, Value};
use grid_formats::{
    ExpressionEngine, MAX_DECLARATION_BYTES, MAX_DECLARED_OPTIONS, TypeDeclaration, TypeRegistry,
    ValueCheck,
};

/// An engine of one expression, "positive", and nothing else.
struct Positive;

struct Above;

impl ValueCheck for Above {
    fn check(&self, value: &Value) -> Result<(), String> {
        match value.as_f64() {
            Some(n) if n <= 0.0 => Err("must be positive".to_owned()),
            _ => Ok(()),
        }
    }
}

impl ExpressionEngine for Positive {
    fn compile(&self, expression: &str) -> Result<Arc<dyn ValueCheck>, String> {
        match expression {
            "positive" => Ok(Arc::new(Above)),
            other => Err(format!("unknown expression {other:?}")),
        }
    }
}

#[test]
fn a_declared_type_takes_its_base_types_behavior() {
    let mut types = TypeRegistry::new();
    let declaration =
        TypeDeclaration::new("score", "integer").validation("positive").widget("dial");
    let declared = types.declare(&declaration, Some(&Positive)).unwrap();
    assert!(declared.notice.is_none());
    assert_eq!(declared.check(&Value::Int(3)), Ok(()));
    assert!(declared.check(&Value::Int(0)).is_err());
    let spec = ColumnSpec::new("s", "S", ColumnType::Int).type_name("score");
    let entry = types.resolve(&spec);
    assert_eq!(&*entry.id, "score");
    assert!(entry.editable);
    assert_eq!(entry.conditions, types.get("integer").unwrap().conditions);
    // Taken now.
    assert!(types.declare(&declaration, Some(&Positive)).is_err());
}

#[test]
fn a_bad_declaration_is_refused_and_a_bad_validation_makes_it_read_only() {
    let mut types = TypeRegistry::new();
    assert!(types.declare(&TypeDeclaration::new("x", "no-such-type"), None).is_err());
    assert!(types.declare(&TypeDeclaration::new("", "text"), None).is_err());
    let many: Vec<String> = (0..=MAX_DECLARED_OPTIONS).map(|n| n.to_string()).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert!(types.declare(&TypeDeclaration::new("x", "text").options(&many), None).is_err());
    let huge = "p".repeat(MAX_DECLARATION_BYTES);
    assert!(types.declare(&TypeDeclaration::new("x", "text").pattern(&huge), None).is_err());
    assert!(types.get("x").is_none(), "nothing refused was registered");
    let broken = types
        .declare(&TypeDeclaration::new("odd", "text").validation("1 +"), Some(&Positive))
        .unwrap();
    assert!(broken.notice.as_deref().is_some_and(|notice| notice.contains("does not compile")));
    assert!(!types.get("odd").unwrap().editable);
    let unchecked =
        types.declare(&TypeDeclaration::new("also", "text").validation("positive"), None).unwrap();
    assert!(unchecked.notice.is_some(), "no engine: read-only too");
    assert!(!types.get("also").unwrap().editable);
}

#[test]
fn a_declaration_reads_from_json_and_a_large_one_is_refused_unread() {
    let text =
        r#"{"id":"sku","base":"text","pattern":"AAA-000","options":["a","b"],"widget":"sku-view"}"#;
    let declaration = TypeDeclaration::from_json(text).unwrap();
    assert_eq!(
        declaration,
        TypeDeclaration::new("sku", "text")
            .pattern("AAA-000")
            .options(&["a", "b"])
            .widget("sku-view")
    );
    assert!(TypeDeclaration::from_json(r#"{"id":"x","base":"text","run":"code"}"#).is_err());
    let big =
        format!(r#"{{"id":"x","base":"text","pattern":"{}"}}"#, "p".repeat(MAX_DECLARATION_BYTES));
    assert!(TypeDeclaration::from_json(&big).is_err());
}
