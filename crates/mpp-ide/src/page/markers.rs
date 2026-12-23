//! The source markers of the caret's line (EDITFLOW E8c): `# `, `**`, `*`, `$`,
//! `$$`, `- `, `1. ` and `---`, drawn in faint grey in Edit mode so they can be
//! seen, stepped through and deleted. Every other line stays typeset.
//!
//! Markers are kept apart from the typeset page ([`super::Page::marks`], not the
//! blocks' display lists), so the page's own text never holds any markup. The
//! markers at the start of a line hang in the margin (or stand in for the
//! bullet), so showing them moves nothing; those inside a line take their room.

use std::ops::Range;

use egui::{Painter, Pos2, Vec2};
use mpp_render::{CaretStop, Color, FontId};
use mpp_syntax::document::{Block, BlockKind, DisplayMath, Document};
use mpp_syntax::Span;

use super::build::PageInput;
use super::{Canvas, Page};
use crate::theme::c32;

/// The two halves of an inline marker: `**` and `**`, `$` and `$`.
pub type Pair = (Span, Span);

/// One marker character drawn on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// The character in the file.
    pub span: Span,
    pub ch: char,
    /// Where its baseline starts, and its size.
    pub at: Pos2,
    pub size: f32,
    pub color: Color,
    /// The marker it belongs to and its partner, inside a line of text.
    pub pair: Option<Pair>,
}

impl Mark {
    /// The mark moved by `d`.
    pub fn moved(self, d: Vec2) -> Mark {
        Mark {
            at: self.at + d,
            ..self
        }
    }
}

/// Paints the markers of the caret's line.
pub fn paint(painter: &Painter, page: &Page, origin: Pos2) {
    for m in &page.marks {
        if let Some((font, glyph, _)) = super::glyph_for(FontId::Text, m.ch) {
            let at = origin + m.at.to_vec2();
            crate::paint::paint_glyph(painter, font, glyph, at, m.size, c32(m.color));
        }
    }
}

/// `(start, end)` of the line holding `at`.
fn line(src: &str, at: usize) -> (usize, usize) {
    let start = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = src[at..].find('\n').map_or(src.len(), |i| at + i);
    (start, end)
}

/// The part of the file whose markers show for a caret at `caret`: its maths
/// block, or its line. `None` where there is no marker to show, so moving over
/// plain lines never lays the page out again.
pub fn revealed(doc: &Document, src: &str, caret: usize) -> Option<Span> {
    let caret = caret.min(src.len());
    let (ls, le) = line(src, caret);
    let b = innermost(&doc.blocks, caret)?;
    // A caret after spaces typed past the block's end is still on its line.
    if b.span.end < ls {
        return None;
    }
    match &b.kind {
        BlockKind::DisplayMath(_) => Some(b.span),
        BlockKind::Heading { .. } | BlockKind::Rule => Some(Span::new(ls, le)),
        BlockKind::Paragraph(_)
        | BlockKind::Let(_)
        | BlockKind::Quote(_)
        | BlockKind::Table(_)
        | BlockKind::FootnoteDef { .. }
        | BlockKind::Using(_)
        | BlockKind::Helper(_)
        | BlockKind::Analyse(_)
        | BlockKind::Solve(_)
        | BlockKind::Assume(_)
        | BlockKind::Data(_) => src[ls..le]
            .contains(['*', '$', '\\'])
            .then_some(Span::new(ls, le)),
        BlockKind::List(_) => Some(Span::new(ls, le)),
        _ => None,
    }
}

/// The last block starting at or before `caret`, inside theorems too.
fn innermost(blocks: &[Block], caret: usize) -> Option<&Block> {
    let i = blocks.partition_point(|b| b.span.start <= caret);
    let b = blocks.get(i.checked_sub(1)?)?;
    match &b.kind {
        BlockKind::Theorem(t) => innermost(&t.body, caret),
        _ => Some(b),
    }
}

/// True when the line at `caret` really is a heading, a list item or a rule
/// (not a title, a comment or a file part that only looks like one).
pub fn has_line_marker(doc: &Document, caret: usize) -> bool {
    innermost(&doc.blocks, caret).is_some_and(|b| {
        matches!(
            b.kind,
            BlockKind::Heading { .. } | BlockKind::List(_) | BlockKind::Rule
        )
    })
}

/// True when `span` touches the revealed part of the file.
pub(super) fn shows(reveal: Option<Span>, span: Span) -> bool {
    reveal.is_some_and(|r| span.start <= r.end && r.start <= span.end)
}

/// The size of hashes hanging in the margin, in ems, and their gap to the text.
const HANG: f32 = 0.85;
const HANG_GAP: f32 = 0.12;
/// The room there is for them (see [`super::build::MARGIN`]).
const HANG_ROOM: f32 = 1.55;

/// The width of a string of marker characters at `size`.
fn width(text: &str, size: f32) -> f32 {
    super::text_width(FontId::Text, text) * size
}

/// Draws the characters `src[range]` from `x` on `baseline`, with a caret stop
/// before each (and one after the last when `last`), as tall as `like`.
#[allow(clippy::too_many_arguments)]
fn hang(
    input: &PageInput<'_>,
    range: Range<usize>,
    mut x: f32,
    baseline: f32,
    size: f32,
    like: CaretStop,
    last: bool,
    c: &mut Canvas,
) {
    let stop = |x: f32, offset: usize| CaretStop { x, offset, ..like };
    for (i, ch) in input.src[range.clone()].char_indices() {
        let start = range.start + i;
        let span = Span::new(start, start + ch.len_utf8());
        c.stops.push(stop(x, start));
        c.chars.push(span);
        c.marks.push(Mark {
            span,
            ch,
            at: Pos2::new(x, baseline),
            size,
            color: input.theme.placeholder_label,
            pair: None,
        });
        x += width(ch.encode_utf8(&mut [0; 4]), size);
    }
    if last {
        c.stops.push(stop(x, range.end));
    }
}

/// The stop on a block's first line that is nearest its left edge.
fn first_stop(stops: &[CaretStop]) -> Option<CaretStop> {
    let top = stops.iter().map(|s| s.top).fold(f32::MAX, f32::min);
    stops
        .iter()
        .filter(|s| (s.top - top).abs() < 1.0)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .copied()
}

/// The baseline under a text stop (0.82 above it to 0.28 below).
pub(super) fn baseline_of(s: &CaretStop) -> f32 {
    s.bottom - (s.bottom - s.top) * 0.28 / 1.1
}

/// The hashes of the heading `b`, hanging in the margin left of `x0`.
pub(super) fn heading(input: &PageInput<'_>, b: &Block, x0: f32, c: &mut Canvas) {
    if !shows(input.show.reveal, b.span) {
        return;
    }
    let start = b.span.start;
    let hashes = input.src[start..]
        .bytes()
        .take_while(|&h| h == b'#')
        .count();
    let Some(first) = first_stop(&c.stops).filter(|_| hashes > 0) else {
        return;
    };
    let text = &input.src[start..start + hashes];
    // Deep levels are drawn smaller, to stay in the margin.
    let size = input.size * HANG.min(HANG_ROOM / width(text, 1.0));
    // An empty heading's own stop is the end of its hashes.
    let end = start + hashes;
    let empty = c.stops.iter().all(|s| s.offset <= end);
    // A section number in front of the words sits at the heading's start.
    if !empty {
        c.stops.retain(|s| s.offset > end);
    }
    let x = x0 - input.size * HANG_GAP - width(text, size);
    hang(
        input,
        start..end,
        x,
        baseline_of(&first),
        size,
        first,
        !empty,
        c,
    );
}

/// The source marker of the list item at `span` (`-`, `*`, `12.`), when its
/// line is the revealed one.
pub(super) fn item_marker(input: &PageInput<'_>, span: Span) -> Option<Range<usize>> {
    let (ls, le) = line(input.src, span.start);
    let r = input.show.reveal?;
    if r.start != ls {
        return None;
    }
    let t = input.src[ls..le].trim_start_matches([' ', '\t']);
    let start = le - t.len();
    let len = t.find([' ', '\t'])?;
    Some(start..start + len)
}

/// Draws a list item's marker where its bullet or number goes, ending at
/// `right`. `stops` are the item's own stops, laid out already.
pub(super) fn list_item(
    input: &PageInput<'_>,
    marker: Range<usize>,
    right: f32,
    from: usize,
    c: &mut Canvas,
) {
    let Some(first) = first_stop(&c.stops[from..]) else {
        return;
    };
    let size = input.size;
    // An item starting with tall maths has a tall first stop: the marker keeps
    // the line's bottom and a text line's height.
    let like = CaretStop {
        top: first.top.max(first.bottom - size * 1.1),
        ..first
    };
    let x = right - width(&input.src[marker.clone()], size);
    let base = baseline_of(&like);
    hang(input, marker, x, base, size, like, true, c);
}

/// The `---` of a rule, at its left end; the rule starts after it.
pub(super) fn rule(input: &PageInput<'_>, b: &Block, x0: f32, c: &mut Canvas) -> f32 {
    if !shows(input.show.reveal, b.span) {
        return 0.0;
    }
    let size = input.size;
    let text = input.src[b.span.start..b.span.end].trim_end();
    let like = CaretStop {
        x: x0,
        top: 0.0,
        bottom: size,
        offset: 0,
    };
    let end = b.span.start + text.len();
    c.stops.clear();
    hang(
        input,
        b.span.start..end,
        x0,
        size * 0.65,
        size,
        like,
        true,
        c,
    );
    width(text, size) + size * 0.4
}

/// The `$$` on each side of a maths block, at the two ends of its box. They
/// have no caret stops: the arrows leave the block in one step (EDITFLOW F1),
/// and Backspace at the start of the maths takes both away.
/// `(top, bottom)` are the baselines of the first and last rows; `right` is
/// how far the block's own ink reaches.
pub(super) fn display(
    input: &PageInput<'_>,
    b: &Block,
    m: &DisplayMath,
    (x0, w): (f32, f32),
    (top, bottom): (f32, f32),
    right: f32,
    c: &mut Canvas,
) {
    if !shows(input.show.reveal, b.span) {
        return;
    }
    let src = input.src;
    let size = input.size;
    let open = src
        .get(b.span.start..m.raw.start)
        .and_then(|s| s.find("$$"))
        .map(|i| b.span.start + i);
    let close = src
        .get(m.raw.end..b.span.end)
        .and_then(|s| s.find("$$"))
        .map(|i| m.raw.end + i);
    let mark = width("$", size);
    // Clear of the equation number, and of the box's top-right corner.
    let room = if m.number.is_some() { 4.0 } else { 1.6 };
    let far = (x0 + w - room * size - 2.0 * mark).max(right + size * 0.3);
    for (at, x, y) in [(open, x0, top), (close, far, bottom)] {
        let Some(at) = at else { continue };
        for i in 0..2 {
            c.marks.push(Mark {
                span: Span::new(at + i, at + i + 1),
                ch: '$',
                at: Pos2::new(x + mark * i as f32, y),
                size,
                color: input.theme.placeholder_label,
                pair: None,
            });
        }
    }
}

impl Page {
    /// The end of the marker that opens the caret's line (`# `, `- `): where
    /// the line's own text starts, when the marker is shown.
    fn text_start(&self) -> Option<usize> {
        let first = self.marks.first().filter(|m| m.pair.is_none())?;
        let mut end = first.span.start;
        for m in self.marks.iter().take_while(|m| m.pair.is_none()) {
            if m.span.start == end {
                end = m.span.end;
            }
        }
        // The first place after the marker's own last stop.
        let i = self.stops.partition_point(|s| s.offset <= end);
        self.stops.get(i).map(|s| s.offset)
    }

    /// Where Home (or Up on the first line) goes, on a line starting at `lo`:
    /// to its text first, then before its marker.
    pub fn home(&self, lo: usize, caret: usize) -> usize {
        match (self.marks.first(), self.text_start()) {
            (Some(m), Some(t)) if m.span.start == lo && caret > t => t,
            _ => lo,
        }
    }

    /// The inline marker right before the caret (right after it with `fwd`)
    /// and its partner, when they are shown.
    pub fn pair_at(&self, caret: usize, fwd: bool) -> Option<Pair> {
        self.marks.iter().find_map(|m| {
            let (open, close) = m.pair?;
            let touches = |s: Span| {
                if fwd {
                    s.start == caret
                } else {
                    s.end == caret
                }
            };
            (touches(open) || touches(close)).then_some((open, close))
        })
    }
}
