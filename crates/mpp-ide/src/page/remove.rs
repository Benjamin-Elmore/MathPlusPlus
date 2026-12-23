//! The × at the top-right corner of every maths block (EDITFLOW E6): shown
//! while the pointer is over the block or the caret is in it; a click removes
//! that block only. Several blocks may share one box; each has its own ×.

use std::ops::Range;

use egui::{Id, Painter, Pos2, Rect, Response, Stroke, Ui, Vec2};

use super::{mode, BlockTag, Page, PlacedBlock};
use crate::doc::Doc;
use crate::theme::{c32, Palette};

/// The accessible name of the ×.
pub const LABEL: &str = "Remove this equation";

/// Half the width of the round button, in ems.
const RADIUS: f32 = 0.5;

/// A block's × in page coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoveButton {
    pub rect: Rect,
    /// The block's rows of the box and its ×: the pointer here shows the ×.
    pub area: Rect,
    /// The block in the text.
    pub block: Range<usize>,
}

fn button(page: &Page, b: &PlacedBlock, size: f32) -> RemoveButton {
    let out = size * mode::OUTSET;
    let row = Rect::from_min_max(
        Pos2::new(-out, b.top),
        Pos2::new(page.width + out, b.top + b.height),
    );
    // On the box's right edge, clear of an equation number.
    let r = size * RADIUS;
    let rect = Rect::from_center_size(
        Pos2::new(row.right(), row.top() + r * 0.8),
        Vec2::splat(2.0 * r),
    );
    RemoveButton {
        rect,
        area: row.union(rect),
        block: b.span.start..b.span.end,
    }
}

/// The × of every maths block on the page.
pub fn buttons(page: &Page, size: f32) -> impl Iterator<Item = RemoveButton> + '_ {
    page.blocks
        .iter()
        .filter(|b| b.tag == BlockTag::Math)
        .map(move |b| button(page, b, size))
}

/// The × under a page position.
pub fn button_at(page: &Page, p: Pos2, size: f32) -> Option<RemoveButton> {
    buttons(page, size).find(|b| b.rect.contains(p))
}

/// Handles the pointer on a ×: pressed and let go on the same one, its block
/// goes. True while the pointer is the ×'s, so the page does nothing else with
/// the press (no caret move, no selection, no link).
pub fn pointer(
    ui: &Ui,
    resp: &Response,
    doc: &mut Doc,
    page: &Page,
    origin: Pos2,
    size: f32,
) -> bool {
    let key = resp.id.with("mpp-remove-block");
    let (pos, pressed, down) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
        )
    });
    let over = pos.and_then(|p| button_at(page, p - origin.to_vec2(), size));
    if pressed && resp.hovered() {
        if let Some(b) = over {
            ui.data_mut(|d| d.insert_temp(key, b.block));
            return true;
        }
    }
    let Some(held) = ui.data(|d| d.get_temp::<Range<usize>>(key)) else {
        return false;
    };
    if !down {
        ui.data_mut(|d| d.remove::<Range<usize>>(key));
        if over.is_some_and(|b| b.block == held) {
            remove(doc, held);
        }
    }
    true
}

/// Removes the block at `block` (one undo step).
pub fn remove(doc: &mut Doc, block: Range<usize>) {
    if doc.editor.remove_block(block) {
        doc.touched();
        doc.caret_side = super::Side::Before;
        doc.want_x = None;
    }
}

/// Paints the × of the block under the pointer and of the block with the caret.
pub fn paint(
    painter: &Painter,
    page: &Page,
    origin: Pos2,
    pal: &Palette,
    size: f32,
    caret: Option<usize>,
    pointer: Option<Pos2>,
) {
    let off = origin.to_vec2();
    for b in buttons(page, size) {
        let area = b.area.translate(off);
        if !area.intersects(painter.clip_rect()) {
            continue;
        }
        let here = caret.is_some_and(|c| b.block.start <= c && c <= b.block.end);
        if !here && !pointer.is_some_and(|p| area.contains(p)) {
            continue;
        }
        let rect = b.rect.translate(off);
        let hot = pointer.is_some_and(|p| rect.contains(p));
        let fill = if hot { pal.widget_hover } else { pal.tooltip };
        let c = rect.center();
        painter.circle(
            c,
            rect.width() / 2.0 - 0.5,
            c32(fill),
            Stroke::new(1.0, c32(pal.border)),
        );
        let ink = if hot { pal.theme.error } else { pal.theme.text };
        let arm = size * 0.2;
        for d in [Vec2::new(arm, arm), Vec2::new(arm, -arm)] {
            painter.line_segment([c - d, c + d], Stroke::new(1.6, c32(ink)));
        }
    }
}

/// Where the frame notes the ×s a screen reader pressed.
pub(crate) fn clicks_id() -> Id {
    Id::unique("mpp-access-remove-clicks")
}

/// The blocks whose × a screen reader pressed this frame.
pub fn take_clicks(ctx: &egui::Context) -> Vec<Range<usize>> {
    ctx.data_mut(|d| d.remove_temp::<Vec<Range<usize>>>(clicks_id()))
        .unwrap_or_default()
}
