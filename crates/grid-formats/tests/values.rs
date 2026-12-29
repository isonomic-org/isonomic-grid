// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boundaries of typed cell text: what parses, what is refused, and
//! what survives a trip through text.

use grid_core::*;
use grid_formats::*;

const TYPES: [ColumnType; 14] = [
    ColumnType::Text,
    ColumnType::Json,
    ColumnType::Custom,
    ColumnType::Bool,
    ColumnType::Int,
    ColumnType::Float,
    ColumnType::Decimal,
    ColumnType::Date,
    ColumnType::DateTime,
    ColumnType::Duration,
    ColumnType::Choice,
    ColumnType::Choices,
    ColumnType::Ref,
    ColumnType::Bytes,
];

fn spec(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("c", "C", ty).choices(&["Low", "Médium", "High"])
}

fn parse(ty: ColumnType, text: &str) -> Result<Value, ParseError> {
    parse_value(text, &spec(ty))
}

fn format(ty: ColumnType, value: &Value) -> String {
    format_value(value, &spec(ty))
}

fn decimal(mantissa: i128, scale: u8) -> Value {
    Value::Decimal(Decimal { mantissa, scale })
}

/// Asserts that a value formats to `text` and that `text` reads back
/// as the value.
fn round_trip(ty: ColumnType, value: Value, text: &str) {
    assert_eq!(format(ty, &value), text, "{ty:?}");
    assert_eq!(parse(ty, text), Ok(value), "{ty:?} {text:?}");
}

fn refused(ty: ColumnType, texts: &[&str]) {
    for text in texts {
        let error = parse(ty, text).expect_err(text);
        // A multiple choice names the label it refused, or all of it.
        let named = text.split(';').map(str::trim).find(|label| *label == error.text);
        let named = if ty == ColumnType::Choices { named.unwrap_or(text) } else { text };
        assert_eq!((error.expected, error.text.as_str()), (ty, named));
    }
}

#[test]
fn decimals_keep_their_scale_and_sign() {
    use ColumnType::Decimal as D;
    round_trip(D, decimal(0, 0), "0");
    round_trip(D, decimal(0, 5), "0.00000");
    round_trip(D, decimal(100, 2), "1.00");
    round_trip(D, decimal(-5, 1), "-0.5");
    round_trip(D, decimal(-1, 28), "-0.0000000000000000000000000001");
    round_trip(D, decimal(i128::MAX, 0), "170141183460469231731687303715884105727");
    round_trip(D, decimal(i128::MIN, 0), "-170141183460469231731687303715884105728");
    round_trip(D, decimal(i128::MIN, 28), "-17014118346.0469231731687303715884105728");
    // Looser spellings read as the same numbers.
    assert_eq!(parse(D, ".5"), Ok(decimal(5, 1)));
    assert_eq!(parse(D, "-.5"), Ok(decimal(-5, 1)));
    assert_eq!(parse(D, "+1.5"), Ok(decimal(15, 1)));
    assert_eq!(parse(D, "1."), Ok(decimal(1, 0)));
    assert_eq!(parse(D, " 00012.50 "), Ok(decimal(1250, 2)));
    assert_eq!(parse(D, "-0.0"), Ok(decimal(0, 1)));
}

#[test]
fn decimals_refuse_overflow_and_junk() {
    // Twenty-nine places read (any scale up to 255 does); 256 do not.
    assert_eq!(parse(ColumnType::Decimal, "0.00000000000000000000000000001"), Ok(decimal(1, 29)));
    assert!(parse(ColumnType::Decimal, &format!("0.{}", "0".repeat(256))).is_err());
    refused(
        ColumnType::Decimal,
        &[
            "170141183460469231731687303715884105728",
            "-170141183460469231731687303715884105729",
            "17014118346046923173168730371588410572.8",
            ".",
            "-",
            "+",
            "-.",
            "--1",
            "-+5",
            "1.-5",
            ".+5",
            "1.2.3",
            "1e5",
            "1,5",
            "1 000",
            "0x10",
            "1_000",
            "١٢",
            "１２",
            "NaN",
            "inf",
        ],
    );
}

#[test]
fn whole_numbers_stop_at_their_bounds() {
    round_trip(ColumnType::Int, Value::Int(i64::MAX), "9223372036854775807");
    round_trip(ColumnType::Int, Value::Int(i64::MIN), "-9223372036854775808");
    round_trip(ColumnType::Ref, Value::Ref(u64::MAX), "18446744073709551615");
    round_trip(ColumnType::Ref, Value::Ref(0), "0");
    assert_eq!(parse(ColumnType::Int, " +7 "), Ok(Value::Int(7)));
    refused(
        ColumnType::Int,
        &["9223372036854775808", "-9223372036854775809", "1.0", "1e3", "1_000", "0x10", "--5", "٣"],
    );
    refused(ColumnType::Ref, &["18446744073709551616", "-1", "1.0", "row"]);
}

#[test]
fn floats_keep_every_bit_through_text() {
    let ty = ColumnType::Float;
    for value in [
        0.0,
        -0.0,
        0.1 + 0.2,
        1e21,
        -1e-7,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        5e-324,
        f64::EPSILON,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        let text = format(ty, &Value::Float(value));
        match parse(ty, &text) {
            Ok(Value::Float(back)) => assert_eq!(back.to_bits(), value.to_bits(), "{text}"),
            other => panic!("{text} read as {other:?}"),
        }
    }
    let text = format(ty, &Value::Float(f64::NAN));
    assert!(matches!(parse(ty, &text), Ok(Value::Float(back)) if back.is_nan()));
    refused(ty, &["1,5", "0x10", "1e", "e1", "1_0", "1.2.3", "--1"]);
}

#[test]
fn booleans_read_three_spellings_in_any_case() {
    for text in ["true", "TRUE", "Yes", "1", " yes ", "ÝES"] {
        assert_eq!(parse(ColumnType::Bool, text), Ok(Value::Bool(true)), "{text}");
    }
    for text in ["false", "False", "NO", "0"] {
        assert_eq!(parse(ColumnType::Bool, text), Ok(Value::Bool(false)), "{text}");
    }
    round_trip(ColumnType::Bool, Value::Bool(false), "false");
    refused(ColumnType::Bool, &["on", "off", "t", "y", "01", "truee", "2", "-1"]);
}

#[test]
fn durations_round_to_microseconds() {
    let ty = ColumnType::Duration;
    round_trip(ty, Value::Duration(0), "0");
    round_trip(ty, Value::Duration(1), "0.000001");
    round_trip(ty, Value::Duration(-1), "-0.000001");
    round_trip(ty, Value::Duration(-999_999), "-0.999999");
    round_trip(ty, Value::Duration(-90_500_000), "-90.5");
    round_trip(ty, Value::Duration(86_400_000_000), "86400");
    assert_eq!(parse(ty, "0.0000005"), Ok(Value::Duration(1)));
    assert_eq!(parse(ty, "-0.0000005"), Ok(Value::Duration(-1)));
    assert_eq!(parse(ty, "0.0000004"), Ok(Value::Duration(0)));
    assert_eq!(parse(ty, "-0"), Ok(Value::Duration(0)));
    assert_eq!(parse(ty, "1e3"), Ok(Value::Duration(1_000_000_000)));
    refused(
        ty,
        &["nan", "NaN", "inf", "-inf", "infinity", "1:3", "1:30:5", "90s", "1_0", "0x1p3", "1,5"],
    );
    refused(ty, &["1e300", "-1e300", "9223372036854.775808", "-9223372036854.775809"]);
    round_trip(ty, Value::Duration(i64::MIN), "-9223372036854.775808");
    round_trip(ty, Value::Duration(i64::MAX), "9223372036854.775807");
    round_trip(ty, Value::Duration(9_007_199_254_740_993), "9007199254.740993");
    assert_eq!(parse(ty, "9007199254740993e-6"), Ok(Value::Duration(9_007_199_254_740_993)));
    assert_eq!(parse(ty, "-5e-7"), Ok(Value::Duration(-1)));
    assert_eq!(parse(ty, "1e-300"), Ok(Value::Duration(0)));
    let mut micros: i64 = 1;
    while micros < 1 << 52 {
        for value in [micros, -micros, micros - 1, micros + 999_999] {
            let text = format(ty, &Value::Duration(value));
            assert_eq!(parse(ty, &text), Ok(Value::Duration(value)), "{text}");
        }
        micros = micros * 7 + 3;
    }
}

#[test]
fn choices_match_by_folded_label_each_once_in_option_order() {
    use ColumnType::{Choice, Choices};
    for text in ["Médium", "medium", "MEDIUM", "Mèdium", "  médium\t"] {
        assert_eq!(parse(Choice, text), Ok(Value::Choice(1)), "{text}");
        assert_eq!(parse(Choices, text), Ok(Value::Choices(vec![1])), "{text}");
    }
    assert_eq!(parse(Choices, "high; low ;Medium"), Ok(Value::Choices(vec![0, 1, 2])));
    // An option named twice is kept once.
    assert_eq!(parse(Choices, "High;High;Low"), Ok(Value::Choices(vec![0, 2])));
    round_trip(Choices, Value::Choices(vec![0, 2]), "Low;High");
    round_trip(Choices, Value::Choices(vec![1]), "Médium");
    refused(Choices, &["low;", ";low", "low;;high", ";", "Low;Huge", "Low,High", "0", "2"]);
    // A single choice is one label, never a list, and never an index.
    refused(Choice, &["low;high", "Lo", "Lows", "1", "Low\0", "L ow"]);
    // An index the column does not define is shown as its number.
    assert_eq!(format(Choice, &Value::Choice(3)), "3");
    assert_eq!(format(Choice, &Value::Choice(u32::MAX)), "4294967295");
    assert_eq!(format(Choices, &Value::Choices(vec![0, 9])), "Low;9");
    // A column with no choices accepts nothing but blank.
    let bare = ColumnSpec::new("c", "C", Choice);
    assert!(parse_value("Low", &bare).is_err());
    assert_eq!(parse_value(" ", &bare), Ok(Value::Null));
    // The first of two labels that fold alike wins.
    let twins = ColumnSpec::new("c", "C", Choice).choices(&["résumé", "Resume"]);
    assert_eq!(parse_value("RESUME", &twins), Ok(Value::Choice(0)));
}

#[test]
fn bytes_are_pairs_of_hex_digits() {
    let ty = ColumnType::Bytes;
    let all: Vec<u8> = (0..=255).collect();
    let text = format(ty, &Value::Bytes(all.as_slice().into()));
    assert_eq!(text.len(), 512);
    assert_eq!(parse(ty, &text), Ok(Value::Bytes(all.as_slice().into())));
    assert_eq!(parse(ty, &text.to_uppercase()), Ok(Value::Bytes(all.as_slice().into())));
    assert_eq!(parse(ty, " fF "), Ok(Value::Bytes([255u8].as_slice().into())));
    refused(ty, &["+f", "+a+b", "00+f"]);
    refused(ty, &["f", "abc", "0g", "f f", "0x", "0xff", "-1", "éé", "é", "ｆｆ", "ff,00"]);
}

#[test]
fn blank_text_is_null_and_only_plain_text_keeps_its_spaces() {
    for ty in TYPES {
        assert_eq!(parse(ty, ""), Ok(Value::Null), "{ty:?}");
        assert_eq!(format(ty, &Value::Null), "", "{ty:?}");
        let blank = parse(ty, " \t\r\n ");
        if ty == ColumnType::Text {
            assert_eq!(blank, Ok(Value::text(" \t\r\n ")));
        } else {
            assert_eq!(blank, Ok(Value::Null), "{ty:?}");
        }
    }
    assert_eq!(parse(ColumnType::Json, "  {\"a\": 1}\n"), Ok(Value::Json("{\"a\": 1}".into())));
    assert_eq!(parse(ColumnType::Custom, "  x y  "), Ok(Value::Custom("x y".into())));
    round_trip(ColumnType::Text, Value::text("\u{feff}é\0\n;,\""), "\u{feff}é\0\n;,\"");
}

#[test]
fn an_error_names_the_type_and_the_text_as_typed() {
    let error = parse(ColumnType::Int, "  twelve ").unwrap_err();
    assert_eq!(error, ParseError { expected: ColumnType::Int, text: "  twelve ".to_owned() });
    assert_eq!(error.to_string(), "\"  twelve \" is not a valid Int");
    let error = parse(ColumnType::Date, "a\"b\n").unwrap_err();
    assert_eq!(error.to_string(), "\"a\\\"b\\n\" is not a valid Date");
}

#[test]
fn junk_is_refused_or_read_but_never_panics() {
    let long_digits = "9".repeat(5_000);
    let long_dashes = "-".repeat(5_000);
    let long_colons = format!("2026-01-01T{}", ":".repeat(5_000));
    let fixed = [
        "\0",
        "\u{feff}",
        "é",
        "ééé",
        "日本語",
        "🙂",
        "-é",
        "é-éé-éé",
        "éééé-éé-éé",
        "2026-éé-01",
        "2026-01-01Té",
        "2026-01-01T00:00:é",
        "2026-01-01T00:00:00.é",
        "2026-01-01T00:00+é",
        "2026-01-01T00:00+é:é",
        "2026-01-01T00:00-",
        "2026-01-01T00:00Zé",
        "2026-01-01T-",
        "2026-01-01 ",
        "T",
        " T ",
        "+",
        "-",
        ".",
        "..",
        ":",
        ";",
        ";;;",
        "e",
        "1e999999999",
        "-1e999999999",
        "0.é",
        "é.0",
        "fé",
        "éf",
        "a\u{301}",
        "\u{202e}12",
        long_digits.as_str(),
        long_dashes.as_str(),
        long_colons.as_str(),
    ];
    for ty in TYPES {
        for text in fixed {
            if let Ok(value) = parse(ty, text) {
                let _ = format(ty, &value);
            }
        }
    }
    // Short strings over the characters the parsers look for, from a
    // fixed seed.
    let alphabet: Vec<char> = "0123456789-+:.TZz ;eEé\u{0}fFnaN".chars().collect();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = move || {
        state =
            state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize
    };
    for _ in 0..4_000 {
        let length = next() % 16;
        let text: String = (0..length).map(|_| alphabet[next() % alphabet.len()]).collect();
        for ty in TYPES {
            match parse(ty, &text) {
                Ok(value) => {
                    let _ = format(ty, &value);
                }
                // A multiple choice names the label it refused.
                Err(error) if ty == ColumnType::Choices => {
                    assert!(text.contains(error.text.as_str()), "{text:?} {error:?}");
                }
                Err(error) => assert_eq!((error.expected, &error.text), (ty, &text)),
            }
        }
    }
}

#[test]
fn formatting_a_value_under_another_type_does_not_panic() {
    let values = [
        Value::Null,
        Value::Bool(true),
        Value::Int(i64::MIN),
        Value::Float(f64::NAN),
        decimal(i128::MIN, 255),
        decimal(1, 255),
        Value::text("text"),
        Value::Date(i32::MIN),
        Value::DateTime(i64::MIN),
        Value::Duration(i64::MIN),
        Value::Choice(u32::MAX),
        Value::Choices(vec![]),
        Value::Choices(vec![u32::MAX, 0]),
        Value::Ref(u64::MAX),
        Value::Json("{".into()),
        Value::Bytes([].as_slice().into()),
        Value::Custom("?".into()),
    ];
    for ty in TYPES {
        for value in &values {
            let text = format(ty, value);
            let _ = parse(ty, &text);
        }
    }
    assert_eq!(format(ColumnType::Decimal, &decimal(1, 255)).len(), 257);
}

#[test]
fn text_settles_after_one_trip() {
    // Whatever parses, its text form parses to the same value again.
    let samples = [
        (ColumnType::Bool, "YES"),
        (ColumnType::Int, "+0012"),
        (ColumnType::Float, "1e3"),
        (ColumnType::Float, "-.5"),
        (ColumnType::Decimal, "+00.50"),
        (ColumnType::Date, "2024-02-29"),
        (ColumnType::DateTime, "2024-02-29 23:59:59.9999999+14:00"),
        (ColumnType::DateTime, "1969-12-31T23:59-12:00"),
        (ColumnType::Duration, "1e-3"),
        (ColumnType::Choice, " HIGH "),
        (ColumnType::Choices, "high ; LOW"),
        (ColumnType::Ref, "+42"),
        (ColumnType::Bytes, "DEADbeef"),
        (ColumnType::Json, " [1, 2] "),
        (ColumnType::Text, " as typed "),
    ];
    for (ty, text) in samples {
        let value = parse(ty, text).expect(text);
        let once = format(ty, &value);
        let again = parse(ty, &once).expect(&once);
        assert_eq!(again, value, "{text}");
        assert_eq!(format(ty, &again), once, "{text}");
    }
}
