// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rich display types in a headless window: each gets its painter
//! by type, is heard as its text equivalent, a rating's stars take the
//! pointer and a press, and images are asked of the host only for
//! visible cells and kept within a byte budget.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use common::{open_table, settle};
use grid_core::{ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{AccessibleRole, GridView, ImageState, Painter};
use ui::{
    CursorStyle, Entity, Modifiers, MouseButton, MouseMoveEvent, RenderImage, TestAppContext,
    VisualTestContext, point, px,
};

fn table(rows: usize) -> Table {
    let specs = vec![
        ColumnSpec::new("stars", "Stars", ColumnType::Int).type_name("rating"),
        ColumnSpec::new("done", "Done", ColumnType::Float).type_name("progress"),
        ColumnSpec::new("who", "Who", ColumnType::Text).type_name("person"),
        ColumnSpec::new("doc", "Doc", ColumnType::Text).type_name("file"),
        ColumnSpec::new("pic", "Pic", ColumnType::Text).type_name("image"),
        ColumnSpec::new("bar", "Bar", ColumnType::Float).type_name("progress(label)"),
    ];
    let mut table = Table::new(specs);
    for n in 0..rows {
        let row = [
            Value::Int((n % 6) as i64),
            Value::Float(0.6),
            Value::text("Ada Lovelace <ada@example.org>"),
            Value::text("/home/ada/Report.pdf"),
            Value::text(&format!("https://example.org/{n}.png")),
            Value::Float(1.5),
        ];
        table.push(&row).unwrap();
    }
    table
}

fn heard(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize) -> String {
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let node = nodes
        .iter()
        .find(|n| n.role == AccessibleRole::Cell && n.row == Some(row) && n.column == column);
    node.expect("a cell").value.clone()
}

#[ui::test]
fn each_type_gets_its_painter_and_is_heard_as_its_text(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(5));
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let painters = view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| (0..6).map(|c| state.painter(c)).collect::<Vec<_>>())
    });
    use Painter as P;
    assert_eq!(painters, [P::Rating, P::Progress, P::Person, P::File, P::Image, P::Progress]);
    assert_eq!(heard(&view, cx, 4, 0), "4 of 5 stars");
    assert_eq!(heard(&view, cx, 1, 0), "1 of 5 stars");
    assert_eq!(heard(&view, cx, 0, 1), "60 percent");
    assert_eq!(heard(&view, cx, 0, 2), "Ada Lovelace");
    assert_eq!(heard(&view, cx, 0, 3), "File, Report.pdf");
    assert_eq!(heard(&view, cx, 0, 4), "Image, 0.png");
    // A labelled bar clamps when painted and shows the value kept.
    assert_eq!(heard(&view, cx, 0, 5), "100 percent");
    let shown = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.cell_text(0, 5)));
    assert_eq!(shown, "150%");
}

#[ui::test]
fn a_ratings_stars_take_the_hand_and_a_press_sets_the_rating(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(3));
    settle(cx);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).expect("drawn");
    let cursor = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.pointer_cursor(cx))
    };
    // Walk across the cell: the stars take the hand, past them the arrow.
    let (mut star_x, mut x) = (Vec::new(), 1.0);
    let mut last = CursorStyle::Arrow;
    while px(x) < cell.size.width {
        let at = point(cell.origin.x + px(x), cell.center().y);
        cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
        settle(cx);
        let now = cursor(&view, cx);
        if now == CursorStyle::PointingHand && last != CursorStyle::PointingHand {
            star_x.push(x);
        }
        last = now;
        x += 1.0;
    }
    assert_eq!(star_x.len(), 5, "five stars at {star_x:?}");
    // A press on the third star rates the row 3; again, none.
    let at = point(cell.origin.x + px(star_x[2] + 2.0), cell.center().y);
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    settle(cx);
    let value = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| view.state().update(cx, |s, _| s.table().get(0, 0)))
    };
    assert_eq!(value(&view, cx), Value::Int(3));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    settle(cx);
    assert_eq!(value(&view, cx), Value::Int(0), "the same star again clears it");
    // Undo gives the press back.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.undo(cx)));
    assert_eq!(value(&view, cx), Value::Int(3));
    // A read-only rating keeps the arrow.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let id = state.row_id(0).expect("a row");
            state.set_cell_read_only(id, &grid_core::ColumnId::new("stars"), true);
            cx.notify();
        })
    });
    settle(cx);
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
    assert_eq!(cursor(&view, cx), CursorStyle::Arrow);
}

fn picture(side: u32) -> Arc<RenderImage> {
    let pixels = image::RgbaImage::new(side, side);
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

#[ui::test]
fn images_are_asked_for_visible_cells_once_and_kept_in_a_budget(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(100_000));
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let seen = asked.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| {
        state.set_image_loader(
            Some(Rc::new(move |url: &str| seen.borrow_mut().push(url.into()))),
            cx,
        )
    });
    settle(cx);
    let first = asked.borrow().clone();
    assert!(!first.is_empty() && first.len() < 200, "only visible rows: {}", first.len());
    assert_eq!(first[0], "https://example.org/0.png");
    // Drawn again, nothing is asked twice.
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
    assert_eq!(asked.borrow().len(), first.len());
    state.update(cx, |state, cx| {
        assert_eq!(state.image_state(&first[0]), Some(ImageState::Loading));
        state.set_image(&first[1], ImageState::Failed, cx);
        assert_eq!(state.image_state(&first[1]), Some(ImageState::Failed));
        // 16 by 16 is 1,024 bytes; a budget of 3,000 keeps two.
        state.set_image_budget(3_000, cx);
        for url in &first[2..6] {
            state.set_image(url, ImageState::Ready(picture(16)), cx);
        }
        assert_eq!(state.image_bytes(), 2_048);
        assert!(matches!(state.image_state(&first[5]), Some(ImageState::Ready(_))));
        assert_eq!(state.image_state(&first[2]), None, "the oldest went first");
    });
    settle(cx);
}

#[ui::test]
fn bytes_are_heard_by_their_size_not_their_hex(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![ColumnSpec::new("blob", "Blob", ColumnType::Bytes)]);
    table.push(&[Value::Bytes(Arc::from(vec![7_u8; 4_096]))]).unwrap();
    table.push(&[Value::Bytes(Arc::from(vec![0x0a_u8]))]).unwrap();
    table.push(&[Value::Null]).unwrap();
    let (view, cx) = open_table(cx, table);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let shown = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.cell_text(0, 0)));
    assert_eq!(shown, "0707070707070707…, 4 KB");
    assert_eq!(heard(&view, cx, 0, 0), "binary, 4 kilobytes");
    assert_eq!(heard(&view, cx, 1, 0), "binary, 1 byte");
    assert_eq!(heard(&view, cx, 2, 0), "empty");
}
