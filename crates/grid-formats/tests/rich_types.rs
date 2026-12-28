// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rich display types' text: ratings, progress, people, files and
//! images, as cells show them, as they are read and as assistive
//! technology hears them.

use grid_core::{ColumnSpec, ColumnType, Decimal, Value};
use grid_formats::{
    TypeRegistry, display_value, file_extension, file_name, format_value, initials, parse_value,
    person_name, rating_max, spoken_rating, stars,
};

fn rating(name: &str) -> ColumnSpec {
    ColumnSpec::new("r", "Rating", ColumnType::Int).type_name(name)
}

#[test]
fn a_rating_rounds_to_whole_stars_and_keeps_its_value() {
    let five = rating("rating");
    assert_eq!(rating_max(&five), 5);
    assert_eq!(rating_max(&rating("rating(max=10)")), 10);
    assert_eq!(rating_max(&rating("rating(max=99)")), 10, "at most ten");
    let float = ColumnSpec::new("r", "R", ColumnType::Float).type_name("rating");
    // Half a star rounds away from zero; past the most clamps.
    assert_eq!(stars(&Value::Float(3.5), &float), Some(4));
    assert_eq!(stars(&Value::Float(3.49), &float), Some(3));
    assert_eq!(stars(&Value::Float(7.0), &float), Some(5));
    assert_eq!(stars(&Value::Float(-1.0), &float), Some(0));
    assert_eq!(stars(&Value::Float(f64::NAN), &float), None);
    let decimal = ColumnSpec::new("r", "R", ColumnType::Decimal).type_name("rating");
    assert_eq!(stars(&Value::Decimal(Decimal { mantissa: 25, scale: 1 }), &decimal), Some(3));
    // The stored value is kept; copy and export carry it.
    assert_eq!(format_value(&Value::Float(3.5), &float), "3.5");
    let types = TypeRegistry::new();
    let shown = |value: Value, spec: &ColumnSpec| (types.resolve(spec).display)(&value, spec);
    assert_eq!(shown(Value::Int(4), &five), "4 of 5");
    assert_eq!(spoken_rating(&Value::Int(4), &five), "4 of 5 stars");
    assert_eq!(spoken_rating(&Value::Int(1), &five), "1 of 5 stars");
}

#[test]
fn a_rating_reads_a_number_in_range_or_its_shown_form() {
    let types = TypeRegistry::new();
    let five = rating("rating");
    let parse = |text: &str| (types.resolve(&five).parse)(text, &five);
    assert_eq!(parse("4"), Ok(Value::Int(4)));
    assert_eq!(parse("0"), Ok(Value::Int(0)));
    assert_eq!(parse("3 of 5"), Ok(Value::Int(3)));
    assert_eq!(parse(""), Ok(Value::Null));
    assert!(parse("6").is_err(), "past the most");
    assert!(parse("-1").is_err());
    assert!(parse("lots").is_err());
}

#[test]
fn progress_shows_and_reads_a_percentage() {
    let spec = ColumnSpec::new("p", "Done", ColumnType::Float).type_name("progress");
    assert!(TypeRegistry::new().knows(&spec));
    assert_eq!(display_value(&Value::Float(0.6), &spec), "60%");
    assert_eq!(parse_value("60%", &spec), Ok(Value::Float(0.6)));
    // Past the ends the value is kept as stored.
    assert_eq!(display_value(&Value::Float(1.5), &spec), "150%");
}

#[test]
fn people_files_and_images_show_their_names() {
    assert_eq!(person_name("Ada Lovelace <ada@example.org>"), "Ada Lovelace");
    assert_eq!(initials("Ada King Lovelace"), "AL");
    assert_eq!(initials("ada"), "A");
    assert_eq!(initials("  "), "");
    assert_eq!(initials("Émile Zola"), "ÉZ");
    assert_eq!(file_name("/home/ada/Report.PDF"), "Report.PDF");
    assert_eq!(file_name("C:\\work\\notes.txt"), "notes.txt");
    assert_eq!(file_name("https://example.org/a/cat.png?size=2#x"), "cat.png");
    assert_eq!(file_name("https://example.org/"), "https://example.org/");
    assert_eq!(file_extension("Report.PDF"), "pdf");
    assert_eq!(file_extension(".profile"), "");
    let types = TypeRegistry::new();
    for (name, text, shown) in [
        ("person", "Ada Lovelace <ada@example.org>", "Ada Lovelace"),
        ("file", "/tmp/a/b.csv", "b.csv"),
        ("image", "https://example.org/cat.png", "cat.png"),
    ] {
        let spec = ColumnSpec::new("c", "C", ColumnType::Text).type_name(name);
        let entry = types.resolve(&spec);
        assert_eq!(&*entry.id, name);
        assert_eq!((entry.display)(&Value::text(text), &spec), shown);
        assert_eq!((entry.format)(&Value::text(text), &spec), text, "copied whole");
    }
}
