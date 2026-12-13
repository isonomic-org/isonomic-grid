// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a panel opened from a part of the grid goes, so that it stays
//! inside the window: below the part, or above it when there is more
//! room there, and at most as large as the room it has.

use ui::{
    Anchor, AnyElement, Bounds, IntoElement, ParentElement as _, Pixels, Point, Size, anchored,
    deferred, point, px,
};

/// Where a panel goes and how large it may be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placement {
    /// The point the panel hangs from, in the window.
    pub(crate) at: Point<Pixels>,
    /// The corner of the panel at that point.
    pub(crate) anchor: Anchor,
    pub(crate) max_width: Pixels,
    pub(crate) max_height: Pixels,
    /// The gap kept between the panel and each edge of the window.
    pub(crate) margin: Pixels,
}

/// Places a panel against `target`, in a window of `window`'s size,
/// `gap` away from the target and at least `margin` from every edge.
///
/// The panel opens below the target unless there is more room above.
/// It is never wider or taller than the room it has, which is zero, not
/// less, in a window too small to hold any of it.
pub(crate) fn place(
    target: Bounds<Pixels>,
    window: Size<Pixels>,
    gap: Pixels,
    margin: Pixels,
) -> Placement {
    let room = |length: Pixels| if length > px(0.) { length } else { px(0.) };
    let below = room(window.height - margin - (target.bottom() + gap));
    let above = room(target.top() - gap - margin);
    let (at, anchor, max_height) = if above > below {
        (point(target.left(), target.top() - gap), Anchor::BottomLeft, above)
    } else {
        (point(target.left(), target.bottom() + gap), Anchor::TopLeft, below)
    };
    Placement { at, anchor, max_width: room(window.width - margin * 2.), max_height, margin }
}

impl Placement {
    /// The panel, hung from its point and shifted back inside the window
    /// where it would pass an edge. It is drawn after the rest of the
    /// view, so the status bar and the bars above the cells, drawn
    /// later in the tree, neither cover it nor take its presses.
    pub(crate) fn hang(&self, panel: impl IntoElement) -> AnyElement {
        deferred(
            anchored()
                .position(self.at)
                .anchor(self.anchor)
                .snap_to_window_with_margin(self.margin)
                .child(panel),
        )
        .with_priority(1)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::size;

    fn header(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(100.), px(30.)))
    }

    #[test]
    fn a_panel_opens_below_with_the_room_left_there() {
        let placed = place(header(50., 0.), size(px(400.), px(300.)), px(4.), px(8.));
        assert_eq!(placed.anchor, Anchor::TopLeft);
        assert_eq!(placed.at, point(px(50.), px(34.)));
        assert_eq!(placed.max_height, px(300. - 8. - 34.));
        assert_eq!(placed.max_width, px(400. - 16.));
    }

    #[test]
    fn a_panel_opens_above_when_there_is_more_room_there() {
        let placed = place(header(50., 200.), size(px(400.), px(300.)), px(4.), px(8.));
        assert_eq!(placed.anchor, Anchor::BottomLeft);
        assert_eq!(placed.at, point(px(50.), px(196.)));
        assert_eq!(placed.max_height, px(188.));
    }

    #[test]
    fn no_room_is_zero_not_less() {
        for window in [size(px(0.), px(0.)), size(px(10.), px(10.)), size(px(-5.), px(-5.))] {
            let placed = place(header(50., 0.), window, px(4.), px(8.));
            assert_eq!(placed.max_width, px(0.));
            assert_eq!(placed.max_height, px(0.));
        }
    }
}
