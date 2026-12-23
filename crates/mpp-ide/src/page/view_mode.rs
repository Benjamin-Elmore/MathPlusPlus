//! Edit or Preview (EDITFLOW E9). Edit shows what helps while writing: maths
//! boxes with their ∑ markers, `H1 H2 H3` labels beside the headings and the
//! faint markers of the caret's line. Preview is the clean paper look, and
//! still takes typing. Whatever is drawn only to help editing asks
//! [`ViewMode::is_edit`] first.

use egui::{Color32, Painter, Pos2, Rect, Ui, Vec2};
use mpp_render::{FontId, Theme};
use mpp_syntax::document::{BlockKind, Document};
use serde::{Deserialize, Serialize};

use super::Page;
use crate::theme::c32;

/// How the page is shown. Remembered between runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    #[default]
    Edit,
    Preview,
}

impl ViewMode {
    /// True when the page shows its editing aids.
    pub fn is_edit(self) -> bool {
        self == ViewMode::Edit
    }

    /// The other mode.
    pub fn other(self) -> ViewMode {
        match self {
            ViewMode::Edit => ViewMode::Preview,
            ViewMode::Preview => ViewMode::Edit,
        }
    }

    /// Its name on the switch ("Edit" alone is the name of the Edit menu).
    pub fn label(self) -> &'static str {
        match self {
            ViewMode::Edit => "Editing",
            ViewMode::Preview => "Preview",
        }
    }
}

/// The Edit / Preview switch, laid out from the right edge. The mode picked by
/// a click, if any.
pub fn switch(ui: &mut Ui, now: ViewMode) -> Option<ViewMode> {
    let mut picked = None;
    // In a narrow window one button that says the mode and changes it; with
    // no room for that either, the View menu and Ctrl+E are left.
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = |m: ViewMode| {
        let text = m.label().to_string();
        let w = ui.fonts_mut(|f| {
            f.layout_no_wrap(text, font.clone(), Color32::WHITE)
                .size()
                .x
        });
        w + 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x
    };
    let room = ui.available_width();
    if width(ViewMode::Edit) + width(ViewMode::Preview) > room {
        if width(now) <= room {
            let r = ui
                .selectable_label(true, now.label())
                .on_hover_text("Switches between Editing and Preview. Ctrl+E");
            if r.clicked() {
                picked = Some(now.other());
            }
        }
        return picked;
    }
    for (mode, tip) in [
        (
            ViewMode::Preview,
            "The clean page, without boxes and markers. You can still type. Ctrl+E",
        ),
        (
            ViewMode::Edit,
            "Shows maths boxes, heading labels and the markers of the line you are on. Ctrl+E",
        ),
    ] {
        let r = ui
            .selectable_label(now == mode, mode.label())
            .on_hover_text(tip);
        if r.clicked() {
            picked = Some(mode);
        }
    }
    picked
}

/// The size of a heading label, in ems.
const LABEL_SIZE: f32 = 0.68;
/// The gap between a heading label and its heading, in ems.
const LABEL_GAP: f32 = 0.35;

/// A heading's `H1`, `H2`… label in the left margin.
#[derive(Debug, Clone, PartialEq)]
pub struct HeadingLabel {
    pub text: String,
    /// The box round the label, its bottom on the heading's baseline (page
    /// coordinates).
    pub rect: Rect,
}

/// The labels of the headings laid out between `top` and `bottom` on the page.
pub fn heading_labels(
    page: &Page,
    doc: &Document,
    size: f32,
    top: f32,
    bottom: f32,
) -> Vec<HeadingLabel> {
    let mut out = Vec::new();
    for b in &page.blocks {
        if b.top > bottom || b.top + b.height < top {
            continue;
        }
        let Ok(i) = doc
            .blocks
            .binary_search_by_key(&b.span.start, |d| d.span.start)
        else {
            continue;
        };
        let BlockKind::Heading { level, .. } = doc.blocks[i].kind else {
            continue;
        };
        // The caret's heading shows its hashes there instead.
        if page.marks.iter().any(|m| m.span.start == b.span.start) {
            continue;
        }
        let from = page.stops.partition_point(|s| s.offset < b.span.start);
        let Some(first) = page.stops[from..]
            .iter()
            .take_while(|s| s.offset <= b.span.end)
            .min_by(|p, q| p.top.total_cmp(&q.top))
        else {
            continue;
        };
        // A caret stop reaches from 0.82 above the baseline to 0.28 below it.
        let baseline = first.bottom - (first.bottom - first.top) * 0.28 / 1.1;
        let text = format!("H{level}");
        let em = size * LABEL_SIZE;
        let w = super::text_width(FontId::TextBold, &text) * em;
        out.push(HeadingLabel {
            text,
            rect: Rect::from_min_size(
                Pos2::new(-size * LABEL_GAP - w, baseline - em * 0.7),
                Vec2::new(w, em * 0.7),
            ),
        });
    }
    out
}

/// Paints the heading labels on screen, in Edit mode.
pub fn paint_heading_labels(
    painter: &Painter,
    page: &Page,
    doc: &Document,
    origin: Pos2,
    theme: &Theme,
    size: f32,
    view: ViewMode,
) {
    if !view.is_edit() {
        return;
    }
    let clip = painter.clip_rect();
    for l in heading_labels(
        page,
        doc,
        size,
        clip.top() - origin.y,
        clip.bottom() - origin.y,
    ) {
        crate::paint::paint_text(
            painter,
            &l.text,
            origin + l.rect.left_bottom().to_vec2(),
            size * LABEL_SIZE,
            FontId::TextBold,
            c32(theme.placeholder_label),
        );
    }
}
