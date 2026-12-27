// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The import preview: delimited text read far enough to show the
//! columns it would make, each with its inferred type in a labeled
//! select the user may change, and the first rows, before the whole
//! text is loaded into a table.

use grid_core::{ColumnType, Limits};
use grid_formats::{ImportPreview, InferOptions, Loaded, preview_delimited_head};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use ui::{
    App, ClickEvent, Context, Entity, EventEmitter, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div,
};

/// The types the preview offers for a column, in menu order.
pub const IMPORT_TYPES: [ColumnType; 9] = [
    ColumnType::Text,
    ColumnType::Int,
    ColumnType::Float,
    ColumnType::Decimal,
    ColumnType::Bool,
    ColumnType::Date,
    ColumnType::DateTime,
    ColumnType::Duration,
    ColumnType::Choice,
];

/// How many of the first rows the preview shows.
pub const PREVIEW_ROWS: usize = 5;

/// What a type is called in the preview's selects.
pub fn import_type_label(ty: ColumnType) -> &'static str {
    match ty {
        ColumnType::Bool => "Yes or no",
        ColumnType::Int => "Whole number",
        ColumnType::Float => "Number",
        ColumnType::Decimal => "Decimal",
        ColumnType::Date => "Date",
        ColumnType::DateTime => "Date and time",
        ColumnType::Duration => "Duration",
        ColumnType::Choice => "Choice",
        _ => "Text",
    }
}

/// What the import preview tells its host.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum ImportEvent {
    /// The text was loaded with the types shown: the table and the
    /// columns a field past the sample did not fit.
    Loaded(Box<Loaded>),
    /// The user turned the import down.
    Cancelled,
}

/// A preview of delimited text before it is loaded: its columns with
/// their types, which the user may change, and its first rows.
pub struct ImportPreviewView {
    preview: ImportPreview,
    text: String,
    delimiter: char,
    limits: Limits,
    /// The first rows, as fields.
    rows: Vec<Vec<String>>,
    /// Why the last load failed.
    failed: Option<String>,
}

impl EventEmitter<ImportEvent> for ImportPreviewView {}

impl ImportPreviewView {
    /// Previews `text`, delimited by `delimiter` with a header line,
    /// its types inferred as `options` says. The text is loaded whole
    /// on [`load`](Self::load).
    pub fn new(text: String, delimiter: char, options: &InferOptions, limits: Limits) -> Self {
        let preview = preview_delimited_head(&text, true, delimiter, options, limits.clone());
        let rows = grid_formats::preview_rows(&text, delimiter, PREVIEW_ROWS);
        Self { preview, text, delimiter, limits, rows, failed: None }
    }

    /// The columns and types as they stand.
    pub fn preview(&self) -> &ImportPreview {
        &self.preview
    }

    /// The first rows' fields, as the preview shows them.
    pub fn first_rows(&self) -> &[Vec<String>] {
        &self.rows
    }

    /// Why the last load failed, if it did.
    pub fn failure(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// Sets a column's type, as its select does.
    pub fn set_type(&mut self, column: usize, ty: ColumnType, cx: &mut Context<Self>) {
        if self.preview.set_type(column, ty) {
            cx.notify();
        }
    }

    /// Loads the whole text with the types shown and says so with
    /// [`ImportEvent::Loaded`]; a load refused, as past the row limit,
    /// is said in the preview, which stays.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        match self.preview.load(&self.text, self.delimiter, self.limits.clone()) {
            Ok(loaded) => {
                self.failed = None;
                cx.emit(ImportEvent::Loaded(Box::new(loaded)));
            }
            Err(error) => self.failed = Some(format!("Could not import: {error}")),
        }
        cx.notify();
    }

    /// Turns the import down.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        cx.emit(ImportEvent::Cancelled);
    }

    /// "Import 1,234 rows", or "Import 1,234 rows or more" from a head.
    pub fn heading(&self) -> String {
        let digits = self.preview.rows.to_string();
        let mut count = String::with_capacity(digits.len() + digits.len() / 3);
        for (at, digit) in digits.chars().enumerate() {
            if at > 0 && (digits.len() - at).is_multiple_of(3) {
                count.push(',');
            }
            count.push(digit);
        }
        let noun = if self.preview.rows == 1 { "row" } else { "rows" };
        match self.preview.rows_known {
            true => format!("Import {count} {noun}"),
            false => format!("Import {count} {noun} or more"),
        }
    }

    fn type_select(&self, column: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let spec = &self.preview.columns[column].spec;
        let name = format!("Type of {}", spec.title);
        let ty = spec.ty;
        let view: Entity<Self> = cx.entity();
        Button::new(("import-type", column))
            .ghost()
            .xsmall()
            .label(import_type_label(ty))
            .accessibility_label(name.clone())
            .tooltip(name)
            .dropdown_caret(true)
            .dropdown_menu(move |mut menu, _, _| {
                for offered in IMPORT_TYPES {
                    let view = view.clone();
                    let item = PopupMenuItem::new(import_type_label(offered))
                        .checked(offered == ty)
                        .on_click(move |_, _, cx: &mut App| {
                            view.update(cx, |this, cx| this.set_type(column, offered, cx))
                        });
                    menu = menu.item(item);
                }
                menu
            })
    }
}

impl Render for ImportPreviewView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selects: Vec<_> =
            (0..self.preview.columns.len()).map(|column| self.type_select(column, cx)).collect();
        let theme = cx.theme();
        let columns =
            self.preview.columns.iter().zip(selects).enumerate().map(|(at, (column, select))| {
                let cells =
                    self.rows.iter().map(move |row| row.get(at).cloned().unwrap_or_default());
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_24()
                    .child(div().font_semibold().child(column.spec.title.clone()))
                    .child(select)
                    .children(
                        cells.map(|cell| div().text_color(theme.muted_foreground).child(cell)),
                    )
            });
        let failure = self.failed.clone();
        let load = Button::new("import-load")
            .primary()
            .small()
            .label("Import")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load(cx)));
        let cancel = Button::new("import-cancel")
            .ghost()
            .small()
            .label("Cancel")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.cancel(cx)));
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .rounded_md()
            .child(div().font_semibold().child(self.heading()))
            .child(div().flex().gap_4().overflow_hidden().children(columns));
        if self.preview.dropped > 0 {
            let dropped = self.preview.dropped;
            panel = panel.child(format!("{dropped} columns past the limit are left out"));
        }
        if let Some(why) = failure {
            panel = panel.child(div().text_color(theme.danger).child(why));
        }
        panel.child(div().flex().justify_end().gap_2().child(cancel).child(load))
    }
}
