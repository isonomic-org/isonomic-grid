// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Touch, where the platform delivers it. The framework turns a pan
//! into scrolling with momentum and a tap into a press and release,
//! which the grid takes as it takes the pointer's; a long press opens
//! the menu. Here the grid shows the pressed cell while a finger rests
//! on it, and readies the menu for the cell a long press is on.

use grid_interact::Cell;
use grid_layout::Hit;
use ui::{
    App, Context, DispatchPhase, Hitbox, LongPressEvent, MouseUpEvent, Pixels, Point, ScrollEvent,
    ScrollSource, TouchDragEvent, TouchPhase, Window,
};

use crate::view::GridView;

/// A finger resting on a cell, before it pans, lifts or holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Touch {
    resting: Option<Cell>,
}

/// Whether a point is a real place, not a platform's stray number.
fn real(at: Point<Pixels>) -> bool {
    f32::from(at.x).is_finite() && f32::from(at.y).is_finite()
}

impl GridView {
    /// The cell a finger rests on, washed as pressed.
    pub(crate) fn touched(&self) -> Option<Cell> {
        self.touch.resting
    }

    /// The cell a finger rests on now, by view row and shown column,
    /// before it pans, lifts or holds long enough for the menu.
    pub fn touched_cell(&self) -> Option<(usize, usize)> {
        self.touch.resting.map(|cell| (cell.row, cell.column))
    }

    /// A finger came down, or the touch it began ended: a finger down
    /// on a cell washes it until it pans, lifts or holds.
    fn touch_down(&mut self, event: &TouchDragEvent, cx: &mut Context<Self>) {
        let resting = match (event.phase, self.hit(event.start_position)) {
            (TouchPhase::Started, Hit::Cell { row, column }) if real(event.start_position) => {
                Some(Cell { row, column })
            }
            _ => None,
        };
        self.rest(resting, cx);
    }

    fn rest(&mut self, resting: Option<Cell>, cx: &mut Context<Self>) {
        if self.touch.resting != resting {
            self.touch.resting = resting;
            cx.notify();
        }
    }

    /// How far a scroll moves the view: none for one that is not a
    /// number, and only across for a pan that began on the titles.
    pub(crate) fn scroll_delta(
        &self,
        event: &ScrollEvent,
        window: &Window,
    ) -> Option<Point<Pixels>> {
        let mut delta = event.delta.pixel_delta(window.line_height());
        if !real(delta) {
            return None;
        }
        let on_titles = matches!(self.hit(event.position), Hit::Header { .. });
        if event.source == ScrollSource::Touch && on_titles {
            delta.y = Pixels::ZERO;
        }
        Some(delta)
    }

    fn long_press(&mut self, event: &LongPressEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.phase != TouchPhase::Started || !real(event.start_position) {
            return;
        }
        // The menu the library opens is the one a secondary press opens:
        // for the cell under the finger, which it selects.
        let press = ui::MouseDownEvent {
            button: ui::MouseButton::Right,
            position: event.start_position,
            click_count: 1,
            ..Default::default()
        };
        self.secondary_press(&press, window, cx);
        self.rest(None, cx);
    }
}

/// Listens, for a frame, to fingers that come down on the grid, the
/// pans and releases that end their rest, and long presses.
pub(crate) fn listen(view: &ui::Entity<GridView>, hitbox: &Hitbox, window: &mut Window) {
    let (grid, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(
        move |event: &TouchDragEvent, phase, window: &mut Window, cx: &mut App| {
            if phase == DispatchPhase::Bubble && over.is_hovered(window) {
                grid.update(cx, |grid, cx| grid.touch_down(event, cx));
            }
        },
    );
    let grid = view.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, _: &mut Window, cx: &mut App| {
        if phase == DispatchPhase::Capture && event.source == ScrollSource::Touch {
            grid.update(cx, |grid, cx| grid.rest(None, cx));
        }
    });
    let grid = view.clone();
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _: &mut Window, cx: &mut App| {
        if phase == DispatchPhase::Capture {
            grid.update(cx, |grid, cx| grid.rest(None, cx));
        }
    });
    let (grid, over) = (view.clone(), hitbox.clone());
    window.on_mouse_event(
        move |event: &LongPressEvent, phase, window: &mut Window, cx: &mut App| {
            if phase == DispatchPhase::Bubble && over.is_hovered(window) {
                grid.update(cx, |grid, cx| grid.long_press(event, window, cx));
            }
        },
    );
}
