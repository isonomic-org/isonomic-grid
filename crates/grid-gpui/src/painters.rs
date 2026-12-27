// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a column's cells are painted: as text, numbers to the right,
//! boxes, pills for choices, links, dates, progress bars or lines of
//! numbers. Each column gets a painter from its type, and a host may
//! set another. A painter reads the cell's value and the theme's
//! colors and changes nothing; what it paints for a value is the same
//! every frame.

use grid_core::limits::MAX_SPOKEN_CHARS;
use grid_core::{ColumnId, ColumnType, Value};
use ui::{Bounds, Hsla, Pixels, Window, fill, point, px, size};

use crate::state::GridState;

/// The most points of a line of numbers kept for one cell; more are
/// cut down to the lowest and highest of each stretch.
pub const MOST_SPARK_POINTS: usize = 512;

/// How a column's cells are painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Painter {
    /// Text from the left, cut at the cell's edge.
    Text,
    /// Numbers and durations, to the right.
    Number,
    /// Dates and date-times, to the right.
    Date,
    /// A box, checked for yes.
    Check,
    /// Each choice on a pill.
    Pills,
    /// Text in the link color, underlined.
    Link,
    /// A bar filled by a number from 0 to 1.
    Progress,
    /// A line through numbers written in the cell, such as "3, 5, 2".
    Sparkline,
}

impl Painter {
    /// The painter a column of a type gets unless a host sets another.
    pub fn for_type(ty: ColumnType) -> Self {
        match ty {
            ColumnType::Bool => Self::Check,
            ColumnType::Date | ColumnType::DateTime => Self::Date,
            ColumnType::Choice | ColumnType::Choices => Self::Pills,
            ColumnType::Ref => Self::Link,
            ty if ty.is_numeric() => Self::Number,
            _ => Self::Text,
        }
    }
}

/// How a choice's pill is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    /// In the plain pill color.
    Plain,
    /// In its option's color.
    Token(grid_formats::OptionColor),
    /// An option that is gone: an outline only, muted.
    Unknown,
}

/// What a painter draws beside, or instead of, a cell's text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Art {
    /// A bar filled this far, 0 to 1; `None` for not a number.
    Progress(Option<f32>),
    /// Points from 0 (lowest) to 1 (highest), in order.
    Spark(Vec<f32>),
    /// Pills behind each choice: the labels of a choice cell in the
    /// order shown, or `None` for other text, whose parts between
    /// semicolons are its pills; and how each pill with a label is
    /// filled, in order (empty: all plain).
    Pills(Option<Vec<String>>, Vec<Ink>),
    /// A link: whether it would open.
    Link(bool),
    /// A crate's painter, with the cell's value.
    Custom(crate::cell_painter::Custom, Value),
}

impl Art {
    /// Whether the cell shows no text, only the art.
    pub(crate) fn hides_text(&self) -> bool {
        match self {
            Self::Custom(custom, _) => custom.0.hides_text(),
            _ => matches!(self, Self::Progress(_) | Self::Spark(_)),
        }
    }
}

impl GridState {
    /// Paints a column's cells with a painter of the host's choosing,
    /// by column ID; `None` goes back to the one its type gets.
    pub fn set_column_painter(
        &mut self,
        column: ColumnId,
        painter: Option<Painter>,
        cx: &mut ui::Context<Self>,
    ) {
        match painter {
            Some(painter) => drop(self.painters.insert(column, painter)),
            None => drop(self.painters.remove(&column)),
        }
        cx.notify();
    }

    /// How a shown column's cells are painted: as the host set for the
    /// column, else as it set for the column's type
    /// ([`GridState::set_type_painter`]), else as a link for a column
    /// of links, else by its stored type.
    pub fn painter(&self, column: usize) -> Painter {
        let Some(spec) = self.spec(column) else { return Painter::Text };
        match self.painters.get(&spec.id).copied().or_else(|| self.type_painter(spec)) {
            Some(painter) => painter,
            None if self.is_link(column) => Painter::Link,
            None => Painter::for_type(spec.ty),
        }
    }

    /// What a cell's painter draws besides its text; `None` for a
    /// painter that draws text alone, or a null cell.
    pub(crate) fn art(&mut self, painter: Painter, row: usize, column: usize) -> Option<Art> {
        if let Some(custom) = self.cell_painter(column) {
            let value = self.cell_value(row, column).filter(|value| *value != Value::Null)?;
            return Some(Art::Custom(crate::cell_painter::Custom(custom), value));
        }
        match painter {
            Painter::Link => Some(Art::Link(self.link_opens(row, column))),
            Painter::Pills => Some(match self.choice_labels(row, column) {
                Some((labels, inks)) => Art::Pills(Some(labels), inks),
                None => Art::Pills(None, Vec::new()),
            }),
            Painter::Progress => match self.cell_value(row, column)? {
                Value::Null => None,
                value => Some(Art::Progress(fraction(&value))),
            },
            Painter::Sparkline => match self.cell_value(row, column)? {
                Value::Null => None,
                _ => Some(Art::Spark(spark(&self.plain_text(row, column)))),
            },
            _ => None,
        }
    }

    /// The labels of a cell's choices, in the order shown, and how
    /// each pill with a label is filled; `None` for a value that is
    /// not a choice.
    fn choice_labels(&mut self, row: usize, column: usize) -> Option<(Vec<String>, Vec<Ink>)> {
        let value = self.cell_value(row, column)?;
        let spec = self.spec(column)?;
        let colors = grid_formats::option_colors(spec);
        let indices = match value {
            Value::Choice(index) => vec![index],
            Value::Choices(indices) => indices,
            _ => return None,
        };
        let (mut labels, mut inks) = (Vec::new(), Vec::new());
        for index in indices {
            let at = usize::try_from(index).ok();
            let Some(label) = at.and_then(|at| spec.choices.get(at)) else {
                labels.push(grid_formats::UNKNOWN_OPTION.to_owned());
                inks.push(Ink::Unknown);
                continue;
            };
            if !label.trim().is_empty() {
                let color = at.and_then(|at| colors.get(at).copied().flatten());
                inks.push(color.map_or(Ink::Plain, Ink::Token));
            }
            labels.push(label.clone());
        }
        Some((labels, inks))
    }

    /// What assistive technology is told a cell holds, from its
    /// painter: "60 percent" for a bar, "checked" or "not checked" for
    /// a box, a date with its month named ("3 April 2024", and a
    /// date-time in the view's zone with the zone said), and the text
    /// shown for the rest.
    pub(crate) fn spoken(&mut self, row: usize, column: usize) -> String {
        let write = self.shown_writer(column);
        let text = self.text_as(row, column, &write);
        let value = self.cell_value(row, column);
        if let (Some(custom), Some(value)) = (self.cell_painter(column), &value)
            && *value != Value::Null
        {
            return custom.spoken(value, &text);
        }
        // A built-in date type is heard with its month named.
        let dated = self.spec(column).is_some_and(|spec| {
            grid_formats::builtin_id(spec.ty) == Some(&*self.type_of(column).id)
        });
        match (self.painter(column), value) {
            (_, None | Some(Value::Null)) => text,
            (_, Some(Value::Date(days))) if dated => grid_formats::spoken_date(days),
            (_, Some(Value::DateTime(micros))) if dated => {
                grid_formats::spoken_date_time(micros, self.zone())
            }
            (Painter::Check, Some(Value::Bool(yes))) => {
                (if yes { "checked" } else { "not checked" }).to_owned()
            }
            (Painter::Progress, Some(value)) => match fraction(&value) {
                Some(part) => format!("{} percent", (part * 100.0).round()),
                None => "not a number".to_owned(),
            },
            _ => text,
        }
    }
}

impl GridState {
    /// A cell's value as assistive technology is given it: what its
    /// painter says ([`GridState::spoken`]), whole up to
    /// [`MAX_SPOKEN_CHARS`] and then cut after a whole character with
    /// an ellipsis, however little of it is painted; "empty" for a
    /// null cell.
    pub(crate) fn heard(&mut self, row: usize, column: usize) -> String {
        if self.cell_value(row, column) == Some(Value::Null) {
            return "empty".to_owned();
        }
        let mut text = self.spoken(row, column);
        if let Some(cut) = grid_formats::painted_cut(&text, MAX_SPOKEN_CHARS) {
            text.truncate(cut);
            text.push('…');
        }
        text
    }
}

/// A number read as a share from 0 to 1, clamped; `None` for not a
/// number or a value that is not one.
fn fraction(value: &Value) -> Option<f32> {
    let number = match value {
        Value::Int(n) => *n as f64,
        Value::Float(f) => *f,
        Value::Decimal(d) => d.to_f64(),
        _ => return None,
    };
    (!number.is_nan()).then(|| number.clamp(0.0, 1.0) as f32)
}

/// The numbers written in a text, in order, scaled from 0 (lowest) to
/// 1 (highest); all at the middle when they are equal. More than
/// [`MOST_SPARK_POINTS`] are cut down to the lowest and highest of
/// each stretch, so the line keeps its peaks.
pub(crate) fn spark(text: &str) -> Vec<f32> {
    let numbers: Vec<f64> = (text.split(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c))))
        .filter_map(|word| word.parse::<f64>().ok())
        .filter(|number| number.is_finite())
        .collect();
    let numbers = decimate(numbers, MOST_SPARK_POINTS);
    let low = numbers.iter().copied().fold(f64::INFINITY, f64::min);
    let high = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = high - low;
    numbers.iter().map(|n| if span > 0.0 { ((n - low) / span) as f32 } else { 0.5 }).collect()
}

/// At most `most` numbers: the lowest and highest of each stretch, in
/// the order they come.
fn decimate(numbers: Vec<f64>, most: usize) -> Vec<f64> {
    if numbers.len() <= most || most < 2 {
        return numbers;
    }
    let stretch = numbers.len().div_ceil(most / 2);
    let mut kept = Vec::with_capacity(most);
    for part in numbers.chunks(stretch) {
        let (mut low, mut high) = (0, 0);
        for (at, n) in part.iter().enumerate() {
            if *n < part[low] {
                low = at;
            }
            if *n > part[high] {
                high = at;
            }
        }
        kept.push(part[low.min(high)]);
        kept.push(part[low.max(high)]);
    }
    kept
}

/// Paints a bar or a line of numbers inside a cell's padding, in the
/// middle line's height: the track in `track`, what fills it in `ink`.
pub(crate) fn paint_art(
    art: &Art,
    cell: Bounds<Pixels>,
    (padding, line): (Pixels, Pixels),
    (track, ink, text): (Hsla, Hsla, Hsla),
    window: &mut Window,
) {
    let width = (cell.size.width - padding * 2.).max(px(0.));
    let top = cell.origin.y + ((cell.size.height - line) / 2.).max(px(0.));
    let left = cell.origin.x + padding;
    match art {
        Art::Custom(custom, value) => {
            let area = Bounds::new(point(left, top), size(width, line));
            let colors = crate::PainterColors { track, ink, text };
            window.with_content_mask(Some(ui::ContentMask { bounds: cell }), |window| {
                custom.0.paint(value, area, colors, window)
            });
        }
        Art::Progress(part) => {
            let height = (line / 3.).max(px(1.));
            let y = top + (line - height) / 2.;
            window.paint_quad(fill(Bounds::new(point(left, y), size(width, height)), track));
            if let Some(part) = part {
                let filled = Bounds::new(point(left, y), size(width * *part, height));
                window.paint_quad(fill(filled, ink));
            }
        }
        Art::Spark(points) => {
            let dot = (line / 8.).max(px(1.));
            let place = |at: usize, value: f32| {
                let across = match points.len() {
                    0 | 1 => 0.5,
                    count => at as f32 / (count - 1) as f32,
                };
                point(left + width * across, top + (line - dot) * (1.0 - value))
            };
            let mut path = ui::PathBuilder::stroke(dot);
            for (at, value) in points.iter().enumerate() {
                match at {
                    0 => path.move_to(place(at, *value)),
                    _ => path.line_to(place(at, *value)),
                }
            }
            if points.len() == 1 {
                // One point is a dot.
                let at = place(0, points[0]);
                window.paint_quad(fill(Bounds::new(at, size(dot, dot)), ink));
            } else if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        }
        _ => {}
    }
}

/// Where each choice's pill goes behind a line of choices: from the
/// start to the end of each label, by byte, between the `;` that join
/// them.
pub(crate) fn pill_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = 0;
    for part in text.split(';') {
        let lead = part.len() - part.trim_start().len();
        let label = part.trim();
        if !label.is_empty() {
            spans.push((start + lead, start + lead + label.len()));
        }
        start += part.len() + 1;
    }
    spans
}

/// Where each pill sits in a pill cell's shown text: each choice's
/// label, found in order (as far as the text holds them, so a cut
/// text has fewer), or for other text its parts between semicolons.
pub(crate) fn spans_in(art: &Art, text: &str) -> Vec<(usize, usize)> {
    let Art::Pills(Some(labels), _) = art else { return pill_spans(text) };
    let mut spans = Vec::new();
    let mut at = 0;
    for label in labels.iter().map(|label| label.trim()).filter(|label| !label.is_empty()) {
        let Some(start) = text.get(at..).and_then(|rest| rest.find(label)) else { break };
        let start = at + start;
        spans.push((start, start + label.len()));
        at = start + label.len();
    }
    spans
}

/// How many of a line's pills to draw in `room` when the rest are
/// counted after them: `ends` are where each pill ends, `count` how
/// wide the count is. Every pill when the last ends inside the room.
pub(crate) fn pills_that_fit(ends: &[f32], room: f32, count: f32) -> usize {
    if ends.last().is_none_or(|&end| end <= room) {
        return ends.len();
    }
    ends.iter().take_while(|&&end| end + count <= room).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pill_takes_its_options_color_and_a_gone_option_is_muted() {
        use grid_core::{ColumnSpec, Table};
        use ui::AppContext as _;
        let spec = ColumnSpec::new("s", "S", ColumnType::Choices)
            .choices(&["a", "b", ""])
            .type_name("choices(colors=red|-)");
        let mut table = Table::new(vec![spec]);
        table.push(&[Value::Choices(vec![0, 1, 2, 7])]).unwrap();
        let mut cx = ui::TestAppContext::single();
        let state = cx.new(|cx| GridState::new(table, cx));
        state.update(&mut cx, |state, _| {
            let art = state.art(Painter::Pills, 0, 0);
            let Some(Art::Pills(Some(labels), inks)) = art else { panic!("pills: {art:?}") };
            assert_eq!(labels, ["a", "b", "", grid_formats::UNKNOWN_OPTION]);
            let red = Ink::Token(grid_formats::OptionColor::Red);
            assert_eq!(inks, [red, Ink::Plain, Ink::Unknown], "an empty label has no pill");
        });
    }

    #[test]
    fn a_type_picks_its_painter() {
        assert_eq!(Painter::for_type(ColumnType::Bool), Painter::Check);
        assert_eq!(Painter::for_type(ColumnType::Int), Painter::Number);
        assert_eq!(Painter::for_type(ColumnType::Duration), Painter::Number);
        assert_eq!(Painter::for_type(ColumnType::Date), Painter::Date);
        assert_eq!(Painter::for_type(ColumnType::Choices), Painter::Pills);
        assert_eq!(Painter::for_type(ColumnType::Ref), Painter::Link);
        assert_eq!(Painter::for_type(ColumnType::Text), Painter::Text);
        assert_eq!(Painter::for_type(ColumnType::Json), Painter::Text);
    }

    #[test]
    fn fractions_clamp_and_not_a_number_has_none() {
        assert_eq!(fraction(&Value::Float(0.6)), Some(0.6));
        assert_eq!(fraction(&Value::Float(7.0)), Some(1.0));
        assert_eq!(fraction(&Value::Int(-3)), Some(0.0));
        assert_eq!(fraction(&Value::Float(f64::NAN)), None);
        assert_eq!(fraction(&Value::text("x")), None);
    }

    #[test]
    fn a_spark_reads_numbers_and_keeps_peaks() {
        assert_eq!(spark("1, 3, 2"), vec![0.0, 1.0, 0.5]);
        assert_eq!(spark("[4]"), vec![0.5]);
        assert!(spark("").is_empty());
        assert!(spark("no numbers").is_empty());
        let many: Vec<String> = (0..1_000_000).map(|n| (n % 1000).to_string()).collect();
        let points = spark(&many.join(","));
        assert!(points.len() <= MOST_SPARK_POINTS);
        assert!(points.contains(&0.0) && points.contains(&1.0));
    }

    #[test]
    fn pills_cover_each_label() {
        assert_eq!(pill_spans("red;green; blue"), vec![(0, 3), (4, 9), (11, 15)]);
        assert!(pill_spans("").is_empty());
        // A choice cell's pills are its labels, commas inside them too.
        let labels =
            Art::Pills(Some(vec!["Red, dark".into(), "Blue".into(), "Green".into()]), Vec::new());
        assert_eq!(spans_in(&labels, "Red, dark, Blue, Gr…"), vec![(0, 9), (11, 15)]);
        assert_eq!(spans_in(&Art::Pills(None, Vec::new()), "a;b"), vec![(0, 1), (2, 3)]);
    }

    #[test]
    fn pills_past_the_edge_are_counted() {
        let ends = [30.0, 70.0, 110.0, 150.0];
        assert_eq!(pills_that_fit(&ends, 200.0, 20.0), 4);
        assert_eq!(pills_that_fit(&ends, 150.0, 20.0), 4);
        assert_eq!(pills_that_fit(&ends, 120.0, 20.0), 2);
        assert_eq!(pills_that_fit(&ends, 40.0, 20.0), 0);
        assert_eq!(pills_that_fit(&[], 10.0, 20.0), 0);
    }
}
