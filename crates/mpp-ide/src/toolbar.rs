//! The toolbar along the top (EDITFLOW E8, E8b): what a new user needs, one
//! click away. [`BUTTONS`] is the whole list; to add, move or reword a button,
//! change the table. Every button does what a key or a menu does already, on
//! the active file, and gives the keyboard back to the page.

use std::sync::Arc;

use egui::{Color32, Context, Id, Key, Modifiers, Painter, Pos2, Rect, Role, Sense, Stroke, Ui};
use egui::{Vec2, WidgetInfo};
use mpp_render::{Color, FontId, Theme};

use crate::app::IdeApp;
use crate::doc::{Doc, PageCache};
use crate::editor::emphasis::Emphasis;
use crate::editor::mathline::{line_kind, LineKind};
use crate::insert::{self, InsertUi};
use crate::page::Side;
use crate::paint::{c32, paint_display_list, paint_text};
use crate::theme;
use crate::typeset;

/// The keys shown on buttons and in menus.
pub const KEY_MATHS: &str = "Ctrl+M";
pub const KEY_INLINE: &str = "Alt+=";
pub const KEY_TEXT: &str = "Ctrl+0";
pub const KEY_HEADINGS: [&str; 3] = ["Ctrl+1", "Ctrl+2", "Ctrl+3"];

/// What a button does to the active file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Ctrl+M: the caret's line between text and maths.
    Maths,
    /// Alt+=: maths inside a sentence (a menu item, not a button).
    InlineMaths,
    /// Shift+Enter in a maths block.
    NewLine,
    /// Ctrl+1, Ctrl+2, Ctrl+3.
    Heading(u8),
    /// Ctrl+0; a maths block turns back into text too.
    Text,
    /// An item of the Insert catalogue, by its id.
    Insert(&'static str),
    Bold,
    Italic,
    Undo,
    Redo,
}

/// How a button's picture is drawn.
#[derive(Clone, Copy)]
enum Icon {
    /// Typeset with the page's own fonts.
    Latex(&'static str),
    Draw(fn(&Painter, Rect, Color32)),
    /// The ∑ the page draws beside a maths block, in the same colour.
    Marker,
}

/// One button.
pub struct Button {
    icon: Icon,
    /// The short words under the icon.
    pub label: &'static str,
    /// What a screen reader calls it.
    pub name: &'static str,
    /// What it does, for the tooltip.
    pub tip: &'static str,
    /// The key, or what to type, that does the same.
    pub key: &'static str,
    pub action: Action,
}

const fn button(
    icon: Icon,
    label: &'static str,
    name: &'static str,
    tip: &'static str,
    key: &'static str,
    action: Action,
) -> Button {
    Button {
        icon,
        label,
        name,
        tip,
        key,
        action,
    }
}

/// The toolbar, in groups with a line between them.
pub const BUTTONS: &[&[Button]] = &[
    &[
        button(
            Icon::Marker,
            "Maths",
            "Maths block",
            "Turns this line into maths, or back into text. For maths inside a sentence press Alt+=",
            KEY_MATHS,
            Action::Maths,
        ),
        button(
            Icon::Draw(new_line_icon),
            "New line",
            "New equation line",
            "Adds a line to this maths block (works inside a maths block)",
            "Shift+Enter",
            Action::NewLine,
        ),
    ],
    &[
        button(
            Icon::Latex(r"\text{H1}"),
            "Heading 1",
            "Heading 1",
            "Makes this line a big heading",
            KEY_HEADINGS[0],
            Action::Heading(1),
        ),
        button(
            Icon::Latex(r"\text{H2}"),
            "Heading 2",
            "Heading 2",
            "Makes this line a medium heading",
            KEY_HEADINGS[1],
            Action::Heading(2),
        ),
        button(
            Icon::Latex(r"\text{H3}"),
            "Heading 3",
            "Heading 3",
            "Makes this line a small heading",
            KEY_HEADINGS[2],
            Action::Heading(3),
        ),
        button(
            Icon::Latex(r"\text{T}"),
            "Text",
            "Normal text",
            "Turns a heading or a maths block back into normal text",
            KEY_TEXT,
            Action::Text,
        ),
    ],
    &[
        button(
            Icon::Latex(r"\frac{a}{b}"),
            "Fraction",
            "Insert a fraction",
            "Puts in a fraction",
            "/ in maths",
            Action::Insert("frac"),
        ),
        button(
            Icon::Latex("x^n"),
            "Power",
            "Insert a power",
            "Puts in a power",
            "^ in maths",
            Action::Insert("pow"),
        ),
        button(
            Icon::Latex(r"\sqrt{x}"),
            "Root",
            "Insert a square root",
            "Puts in a square root",
            "sqrt( in maths",
            Action::Insert("sqrt"),
        ),
        button(
            Icon::Latex(r"\int"),
            "Integral",
            "Insert an integral",
            "Puts in an integral; leave the bounds empty for one without them",
            "int and a space in maths",
            Action::Insert("int.def"),
        ),
        button(
            Icon::Latex(r"\sum x"),
            "Sum",
            "Insert a sum",
            "Puts in a sum",
            "sum( in maths",
            Action::Insert("sum"),
        ),
    ],
    &[
        button(
            Icon::Latex(r"\mathbf{B}"),
            "Bold",
            "Bold",
            "Makes the selected words bold, or the words you type next",
            "** on each side",
            Action::Bold,
        ),
        button(
            Icon::Latex("I"),
            "Italic",
            "Italic",
            "Makes the selected words italic, or the words you type next",
            "* on each side",
            Action::Italic,
        ),
    ],
    &[
        button(
            Icon::Draw(undo_icon),
            "Undo",
            "Undo",
            "Takes back the last change",
            "Ctrl+Z",
            Action::Undo,
        ),
        button(
            Icon::Draw(redo_icon),
            "Redo",
            "Redo",
            "Puts back what Undo took away",
            "Ctrl+Y",
            Action::Redo,
        ),
    ],
];

const HEIGHT: f32 = 42.0;
const ICON_SIZE: f32 = 17.0;
const LABEL_SIZE: f32 = 12.0;
/// Room for the icon, above the label.
const ICON_ROOM: f32 = 25.0;
/// Between two groups.
const GROUP_GAP: f32 = 11.0;

/// The return arrow of "new line".
fn new_line_icon(p: &Painter, r: Rect, c: Color32) {
    let s = Stroke::new(1.5, c);
    let m = r.center();
    let tip = m + Vec2::new(-7.0, 3.0);
    let corner = m + Vec2::new(7.0, 3.0);
    p.line_segment([corner - Vec2::new(0.0, 8.0), corner], s);
    p.line_segment([corner, tip], s);
    p.line_segment([tip, tip + Vec2::new(4.0, -4.0)], s);
    p.line_segment([tip, tip + Vec2::new(4.0, 4.0)], s);
}

/// An arrow that turns back: to the left for Undo, to the right for Redo.
fn turn_icon(p: &Painter, r: Rect, c: Color32, dir: f32) {
    let s = Stroke::new(1.5, c);
    let at = |x: f32, y: f32| r.center() + Vec2::new(x * dir, y);
    let tip = at(-7.0, -2.0);
    let mut pts = vec![tip, at(2.0, -2.0)];
    // Half a turn, from the top of the bend to its bottom.
    for i in 1..=8 {
        let a = std::f32::consts::PI * (i as f32 / 8.0);
        pts.push(at(2.0 + 4.0 * a.sin(), 2.0 - 4.0 * a.cos()));
    }
    pts.push(at(-2.0, 6.0));
    p.add(egui::Shape::line(pts, s));
    p.line_segment([tip, at(-3.0, -6.0)], s);
    p.line_segment([tip, at(-3.0, 2.0)], s);
}

fn undo_icon(p: &Painter, r: Rect, c: Color32) {
    turn_icon(p, r, c, 1.0);
}

fn redo_icon(p: &Painter, r: Rect, c: Color32) {
    turn_icon(p, r, c, -1.0);
}

/// Where each button goes: its left edge and its row. A group stays together
/// while it fits in `avail`; one wider than that is broken where it must be.
fn arrange(groups: &[Vec<f32>], avail: f32) -> Vec<Vec<(f32, usize)>> {
    let (mut x, mut row) = (0.0_f32, 0);
    let mut out = Vec::new();
    for g in groups {
        let whole: f32 = g.iter().sum();
        if x > 0.0 {
            if x + GROUP_GAP + whole > avail {
                x = 0.0;
                row += 1;
            } else {
                x += GROUP_GAP;
            }
        }
        let mut places = Vec::new();
        for &w in g {
            if x > 0.0 && x + w > avail {
                x = 0.0;
                row += 1;
            }
            places.push((x, row));
            x += w;
        }
        out.push(places);
    }
    out
}

/// The page of the text as it is now (laid out again when it is behind).
fn page_now(doc: &mut Doc) -> Arc<PageCache> {
    match doc.page_cache() {
        Some(pc) if pc.revision() == doc.editor.revision() => pc.clone(),
        _ => doc.page_again(),
    }
}

/// Where the caret is, as far as the buttons care.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    /// In maths of any kind.
    maths: bool,
    /// In a display maths block.
    block: bool,
    /// In a block of code.
    code: bool,
}

fn place(doc: &Doc) -> Place {
    let e = &doc.editor;
    let block = e.display_block().is_some();
    let drawn = doc
        .page_cache()
        .filter(|pc| pc.revision() == e.revision())
        .is_some_and(|pc| pc.page.in_math(e.caret()));
    Place {
        maths: block || drawn,
        block,
        code: !block && e.in_code(),
    }
}

/// Whether `action` has something to do in `doc`.
fn enabled(doc: &Doc, at: Place, action: Action) -> bool {
    let e = &doc.editor;
    match action {
        Action::Maths => line_kind(e.text(), e.caret()) != LineKind::Other,
        Action::InlineMaths => !at.maths && line_kind(e.text(), e.caret()) != LineKind::Other,
        Action::NewLine => at.block,
        Action::Heading(_) => !at.maths && !at.code,
        Action::Text => at.block || (!at.maths && !at.code),
        Action::Insert(_) => !at.code,
        Action::Bold => !at.maths && e.can_emphasise(Emphasis::Bold),
        Action::Italic => !at.maths && e.can_emphasise(Emphasis::Italic),
        Action::Undo => e.can_undo(),
        Action::Redo => e.can_redo(),
    }
}

/// Puts a catalogue item at the caret, as the Insert menu does.
fn insert_item(doc: &mut Doc, ui: &mut InsertUi, id: &str) -> bool {
    let Some(t) = insert::find(id) else {
        return false;
    };
    let pc = page_now(doc);
    let cx = ui.settings.build_cx(doc.editor.text(), doc.editor.caret());
    insert::insert(&mut doc.editor, &pc.page, t, t.knobs, &cx);
    ui.settings.touch(id);
    true
}

/// Shift+Enter in a maths block. With the caret drawn at the block's edge but
/// outside its `$$`, the new line still goes in the block, at its end.
fn new_line(doc: &mut Doc) -> bool {
    let Some((open, end)) = doc.editor.display_block() else {
        return false;
    };
    let caret = doc.editor.caret();
    if caret < open + 2 || caret > end - 2 {
        let inside = doc.editor.text()[..end - 2].trim_end_matches(' ').len();
        doc.editor.move_caret(inside.max(open + 2), false);
    }
    doc.editor.enter(true, false);
    true
}

fn run(doc: &mut Doc, ui: &mut InsertUi, action: Action) -> bool {
    let caret = doc.editor.caret();
    match action {
        Action::Maths => doc.editor.flip_maths(&mut doc.maths, caret),
        Action::InlineMaths => {
            if doc.editor.selection().is_some() {
                doc.editor.inline_maths() || doc.editor.make_maths(caret)
            } else {
                doc.editor.empty_inline_maths() || doc.editor.make_maths(caret)
            }
        }
        Action::NewLine => new_line(doc),
        Action::Heading(level) => doc.editor.set_heading(level.into(), false),
        Action::Text if doc.editor.display_block().is_some() => {
            doc.editor.make_prose(&mut doc.maths, caret)
        }
        Action::Text => doc.editor.set_heading(0, false),
        Action::Insert(id) => insert_item(doc, ui, id),
        Action::Bold => doc.editor.emphasise(Emphasis::Bold),
        Action::Italic => doc.editor.emphasise(Emphasis::Italic),
        Action::Undo => doc.editor.undo(),
        Action::Redo => doc.editor.redo(),
    }
}

/// The Enter or Space that pressed a button is not typed into the page too.
fn swallow_press(ctx: &Context) {
    ctx.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::Enter);
        i.consume_key(Modifiers::NONE, Key::Space);
        i.events
            .retain(|e| !matches!(e, egui::Event::Text(t) if t == " "));
    });
}

impl IdeApp {
    /// Which buttons can be pressed now, one bit each (the window is drawn
    /// again when this changes after the toolbar was drawn).
    pub(crate) fn toolbar_state(&self) -> u32 {
        let Some(doc) = self.doc().filter(|_| self.show_toolbar) else {
            return 0;
        };
        let at = place(doc);
        BUTTONS
            .iter()
            .flat_map(|g| g.iter())
            .enumerate()
            .filter(|(_, b)| enabled(doc, at, b.action))
            .fold(1 << 31, |bits, (i, _)| bits | 1 << i)
    }

    /// Whether `action` has something to do in the active file.
    pub(crate) fn can_do(&self, action: Action) -> bool {
        self.doc().is_some_and(|d| enabled(d, place(d), action))
    }

    /// Does what a toolbar button (or the menu item for it) says, and gives the
    /// page the keyboard.
    pub(crate) fn do_action(&mut self, ctx: &Context, action: Action) {
        if !self.can_do(action) {
            return;
        }
        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        if run(doc, &mut self.insert, action) {
            doc.touched();
            doc.caret_side = Side::Before;
            doc.want_x = None;
            doc.caret_moved = true;
            self.completion = None;
            self.insert.commands.close();
        }
        swallow_press(ctx);
        self.focus_editor(ctx);
    }

    /// The toolbar, in as many rows as the window's width needs.
    pub(crate) fn toolbar_ui(&mut self, ui: &mut Ui) {
        self.access.toolbar_rect = None;
        if !self.show_toolbar {
            return;
        }
        let palette = self.mode.palette();
        let state = self.toolbar_state();
        let mut pressed = None;
        let panel = egui::Panel::top("toolbar")
            .frame(
                egui::Frame::NONE
                    .fill(c32(palette.panel))
                    .inner_margin(egui::Margin::symmetric(6, 2)),
            )
            .show(ui, |ui| pressed = buttons_ui(ui, &palette, state));
        self.access.toolbar_rect = Some(panel.response.rect);
        if let Some(a) = pressed {
            self.do_action(ui.ctx(), a);
        }
    }
}

fn buttons_ui(ui: &mut Ui, palette: &theme::Palette, state: u32) -> Option<Action> {
    let font = theme::sans(LABEL_SIZE);
    let widths: Vec<Vec<f32>> = BUTTONS
        .iter()
        .map(|g| {
            g.iter()
                .map(|b| {
                    let ink = ui.visuals().text_color();
                    let label = ui
                        .painter()
                        .layout_no_wrap(b.label.into(), font.clone(), ink);
                    (label.size().x + 14.0).ceil().max(42.0)
                })
                .collect()
        })
        .collect();
    let avail = ui.available_width();
    let places = arrange(&widths, avail);
    let rows = places.iter().flatten().map(|p| p.1 + 1).max().unwrap_or(1);
    let (area, _) = ui.allocate_exact_size(Vec2::new(avail, HEIGHT * rows as f32), Sense::hover());
    let mut pressed = None;
    let mut index = 0;
    for (g, group) in BUTTONS.iter().enumerate() {
        for (i, b) in group.iter().enumerate() {
            let (x, row) = places[g][i];
            let rect = Rect::from_min_size(
                area.min + Vec2::new(x, HEIGHT * row as f32),
                Vec2::new(widths[g][i], HEIGHT),
            );
            if i == 0 && x > 0.0 {
                let x = rect.left() - GROUP_GAP / 2.0;
                ui.painter().vline(
                    x,
                    rect.top() + 7.0..=rect.bottom() - 7.0,
                    Stroke::new(1.0, c32(palette.border).gamma_multiply(0.5)),
                );
            }
            let on = state & (1 << index) != 0;
            if button_ui(ui, rect, b, on, palette) {
                pressed = Some(b.action);
            }
            index += 1;
        }
    }
    pressed
}

/// The id of a button, the same in every frame and window width.
fn button_id(action: Action) -> Id {
    Id::unique("mpp-toolbar").with(format!("{action:?}"))
}

fn button_ui(ui: &Ui, rect: Rect, b: &Button, on: bool, palette: &theme::Palette) -> bool {
    let sense = if on { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, button_id(b.action), sense);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, on, b.name));
    let tip = format!("{} ({})", b.tip, b.key);
    ui.ctx().accesskit_node_builder(resp.id, |n| {
        n.set_description(tip.clone());
        n.set_keyboard_shortcut(b.key);
    });
    let theme = &palette.theme;
    let ink = if on {
        theme.text
    } else {
        Color {
            a: 130,
            ..theme.muted
        }
    };
    if on && resp.hovered() {
        let fill = if resp.is_pointer_button_down_on() {
            palette.widget_active
        } else {
            palette.widget_hover
        };
        ui.painter().rect_filled(rect.shrink(1.0), 4.0, c32(fill));
    }
    let p = ui.painter_at(rect);
    let room = Rect::from_min_size(rect.min, Vec2::new(rect.width(), ICON_ROOM));
    match b.icon {
        Icon::Draw(draw) => draw(&p, room.translate(Vec2::new(0.0, 1.0)), c32(ink)),
        Icon::Marker => {
            let size = 20.0;
            let ink = if on { palette.maths_marker } else { ink };
            let w = crate::page::text_width(FontId::Math, "∑") * size;
            let at = room.center() + Vec2::new(-w / 2.0, 1.0 + size * 0.25);
            paint_text(&p, "∑", at, size, FontId::Math, c32(ink));
        }
        Icon::Latex(latex) => {
            let theme = Theme {
                text: ink,
                ..*theme
            };
            let full = typeset::layout(latex, ICON_SIZE, theme);
            // A tall picture (a fraction) is drawn smaller, to fit.
            let fit = (ICON_ROOM - 4.0) / full.total_height();
            let dl = if fit < 1.0 {
                typeset::layout(latex, ICON_SIZE * fit, theme)
            } else {
                full
            };
            let at = Pos2::new(
                room.center().x - dl.width / 2.0,
                room.center().y + 1.0 - dl.total_height() / 2.0,
            );
            paint_display_list(&p, &dl, at);
        }
    }
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 3.0),
        egui::Align2::CENTER_BOTTOM,
        b.label,
        theme::sans(LABEL_SIZE),
        c32(ink),
    );
    let resp = resp.on_hover_text(tip);
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_stay_together_and_nothing_is_wider_than_the_window() {
        let groups = vec![vec![40.0, 40.0], vec![40.0, 40.0, 40.0], vec![40.0]];
        let one = arrange(&groups, 1000.0);
        assert!(one.iter().flatten().all(|p| p.1 == 0));
        let two = arrange(&groups, 200.0);
        assert_eq!(two[1], vec![(0.0, 1), (40.0, 1), (80.0, 1)]);
        for avail in [45.0, 90.0, 130.0, 300.0] {
            for (g, places) in groups.iter().zip(arrange(&groups, avail)) {
                for (w, (x, _)) in g.iter().zip(places) {
                    assert!(x + w <= avail, "{x} + {w} in {avail}");
                }
            }
        }
    }

    #[test]
    fn every_button_is_named_once_and_its_item_exists() {
        let all: Vec<&Button> = BUTTONS.iter().flat_map(|g| g.iter()).collect();
        assert!(all.len() < 31, "one bit each in `toolbar_state`");
        for (i, b) in all.iter().enumerate() {
            assert!(!b.key.is_empty() && !b.tip.is_empty(), "{}", b.name);
            assert!(all[..i].iter().all(|o| o.name != b.name), "{}", b.name);
            if let Action::Insert(id) = b.action {
                assert!(insert::find(id).is_some(), "{id}");
            }
        }
    }
}
