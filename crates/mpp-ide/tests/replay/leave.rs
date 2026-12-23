//! EDITFLOW F1: a maths block is never a trap. The arrows, Enter, Esc and a
//! click each get the caret out of it, wherever the block is in the file.

use egui::{Key, Modifiers, Pos2};
use mpp_ide::page::mode;

use super::runner::{app_with, click_at, harness, press, text_of, type_text, H};

/// `text` open with the caret at `at`.
fn open(text: &str, at: usize) -> H {
    let mut app = app_with(text);
    app.doc_mut().expect("doc").editor.move_caret(at, false);
    let mut h = harness(app);
    h.run_steps(3);
    h
}

fn key(h: &mut H, k: Key) {
    press(h, Modifiers::NONE, k);
}

/// The person types a word: it must be prose, in a line of its own.
fn types_prose(h: &mut H, want: &str, how: &str) {
    type_text(h, "hi");
    assert_eq!(text_of(h), want, "after {how}");
    let doc = h.state().doc().expect("doc");
    let page = &doc.page_cache().expect("page").page;
    assert!(!page.in_math(doc.editor.caret()), "in maths after {how}");
}

#[test]
fn down_leaves_the_last_block_of_a_file() {
    let mut h = open("$$ x = 1 $$", 5);
    key(&mut h, Key::ArrowDown);
    types_prose(&mut h, "$$ x = 1 $$\n\nhi", "Down");
}

#[test]
fn up_leaves_the_first_block_of_a_file() {
    let mut h = open("$$ x = 1 $$", 5);
    key(&mut h, Key::ArrowUp);
    types_prose(&mut h, "hi\n\n$$ x = 1 $$", "Up");
}

#[test]
fn up_and_down_go_to_the_lines_around_a_block() {
    let src = "One.\n\n$$ x = 1 $$\n\nTwo.";
    let at = src.find("x = 1").unwrap();
    let mut h = open(src, at);
    key(&mut h, Key::ArrowDown);
    assert!(h.state().doc().unwrap().editor.caret() >= src.find("Two").unwrap());
    let mut h = open(src, at);
    key(&mut h, Key::ArrowUp);
    assert!(h.state().doc().unwrap().editor.caret() <= 4);
    assert_eq!(text_of(&h), src, "nothing is written when there is a line");
}

#[test]
fn down_walks_the_rows_of_a_block_before_leaving_it() {
    let src = "$$ x = 1 \\\\\ny = 2 $$";
    let mut h = open(src, 4);
    key(&mut h, Key::ArrowDown);
    assert_eq!(text_of(&h), src, "still in the block, on its second row");
    key(&mut h, Key::ArrowDown);
    types_prose(&mut h, &format!("{src}\n\nhi"), "Down twice");
}

#[test]
fn down_and_up_again_write_one_line_only() {
    let mut h = open("$$ x = 1 $$", 5);
    for _ in 0..3 {
        key(&mut h, Key::ArrowDown);
        key(&mut h, Key::ArrowUp);
    }
    assert_eq!(text_of(&h), "$$ x = 1 $$\n\n");
}

#[test]
fn enter_leaves_a_block_from_anywhere_in_it() {
    for at in [3, 5, 8] {
        let mut h = open("$$ x = 1 $$", at);
        key(&mut h, Key::Enter);
        types_prose(&mut h, "$$ x = 1 $$\n\nhi", &format!("Enter at {at}"));
    }
    // With text, or another block, under it: a new line between the two.
    for below in ["Two.", "$$ y = 2 $$"] {
        for gap in ["\n\n", "\n\n\n"] {
            let mut h = open(&format!("$$ x = 1 $${gap}{below}"), 5);
            key(&mut h, Key::Enter);
            let want = format!("$$ x = 1 $$\n\nhi\n\n{below}");
            types_prose(&mut h, &want, "Enter with something below");
        }
    }
}

#[test]
fn enter_leaves_from_inside_a_fraction() {
    let mut h = open("$$  $$", 3);
    type_text(&mut h, "a/b");
    key(&mut h, Key::Enter);
    types_prose(&mut h, "$$ \\frac{a}{b} $$\n\nhi", "Enter in a denominator");
}

#[test]
fn shift_enter_starts_a_new_row_of_the_same_block() {
    let mut h = open("$$ x = 1 $$", 8);
    press(&mut h, Modifiers::SHIFT, Key::Enter);
    type_text(&mut h, "y = 2");
    assert_eq!(text_of(&h), "$$ x = 1 \\\\\ny = 2 $$");
    let mut h = open("$$  $$", 3);
    type_text(&mut h, "a/b");
    press(&mut h, Modifiers::SHIFT, Key::Enter);
    type_text(&mut h, "c");
    assert_eq!(text_of(&h), "$$ \\frac{a}{b} \\\\\nc $$");
}

#[test]
fn one_esc_leaves_the_block() {
    let mut h = open("$$ x = 1 $$", 5);
    key(&mut h, Key::Escape);
    types_prose(&mut h, "$$ x = 1 $$\n\nhi", "Esc");
    let mut h = open("$$  $$", 3);
    type_text(&mut h, "a/b");
    key(&mut h, Key::Escape);
    types_prose(&mut h, "$$ \\frac{a}{b} $$\n\nhi", "Esc in a denominator");
}

#[test]
fn right_at_the_end_and_left_at_the_start_leave_the_block() {
    let mut h = open("$$ x = 1 $$", 8);
    key(&mut h, Key::ArrowRight);
    types_prose(&mut h, "$$ x = 1 $$\n\nhi", "Right");
    let mut h = open("$$ x = 1 $$", 3);
    key(&mut h, Key::ArrowLeft);
    types_prose(&mut h, "hi\n\n$$ x = 1 $$", "Left");
}

/// The boxes on screen: (left, top, right, bottom) of each.
fn boxes(h: &H) -> Vec<egui::Rect> {
    let st = h.state();
    let pc = st.doc().unwrap().page_cache().unwrap();
    let off = st.diag.origin.to_vec2();
    mode::bands(&pc.page, st.size)
        .iter()
        .map(|b| b.rect.translate(off))
        .collect()
}

#[test]
fn a_click_under_or_beside_a_block_goes_outside_it() {
    // Under the only block.
    let mut h = open("$$ x = 1 $$", 5);
    let r = boxes(&h)[0];
    click_at(&mut h, Pos2::new(r.center().x, r.bottom() + 60.0));
    types_prose(&mut h, "$$ x = 1 $$\n\nhi", "a click under");
    // Beside it, in the right margin of the page.
    let mut h = open("$$ x = 1 $$", 5);
    let r = boxes(&h)[0];
    click_at(&mut h, Pos2::new(r.right() + 12.0, r.center().y));
    types_prose(&mut h, "$$ x = 1 $$\n\nhi", "a click beside");
    // In the gap between two blocks.
    let mut h = open("$$ x = 1 $$\n\nTwo.", 5);
    let r = boxes(&h)[0];
    click_at(&mut h, Pos2::new(r.center().x, r.bottom() + 2.0));
    types_prose(&mut h, "$$ x = 1 $$\n\nhiTwo.", "a click in the gap");
}

#[test]
fn a_click_in_a_block_stays_in_it() {
    let src = "$$ x = 1 $$";
    let mut h = open(&format!("{src}\n\nTwo."), src.len() + 3);
    let r = boxes(&h)[0];
    click_at(&mut h, r.center());
    let doc = h.state().doc().unwrap();
    assert!(doc.page_cache().unwrap().page.in_math(doc.editor.caret()));
}
