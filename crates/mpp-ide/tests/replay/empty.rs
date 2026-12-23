//! EDITFLOW E7b: a new maths block starts truly empty: no `=` in the file and
//! nothing drawn in it but the caret, whichever way it is made.

use egui::{Key, Modifiers};

use super::runner::{fresh, press, run, Seen, Step, H};

fn go(h: &mut H, steps: &[Step]) {
    run(h, steps, |_, _, _| {});
}

/// The new block is the last one: empty in the file and on the page.
fn assert_empty(h: &H, how: &str) {
    let s = Seen::of(h);
    let doc = h.state().doc().expect("doc");
    assert!(s.text.ends_with("$$  $$"), "{how}: {:?}", s.text);
    assert_eq!(s.caret, s.text.len() - 3, "{how}: the caret is in it");
    let page = &doc.page_cache().expect("page").page;
    let last = page.blocks.last().expect("a block");
    let shown = last.dl.text();
    assert!(
        shown.trim().chars().all(|c| c == '□'),
        "{how}: the empty block shows {shown:?}"
    );
    let here = page
        .links
        .iter()
        .filter(|l| l.rect.top() >= last.top - 1.0)
        .count();
    assert_eq!(here, 0, "{how}: an answer is shown in the empty block");
}

const FIRST: &[&[Step]] = &[
    &[],
    &[Step::Type("2+2="), Step::Pause, Step::Key(Key::Enter)],
    &[Step::Type("2+2="), Step::Key(Key::Enter), Step::Pause],
    &[Step::Type("x := 5"), Step::Key(Key::Enter), Step::Pause],
    &[Step::Type("$$2+2="), Step::Pause, Step::Key(Key::Enter)],
    &[Step::Type("$$2+2="), Step::Pause, Step::Key(Key::ArrowDown)],
    &[Step::Type("$$2+2="), Step::Pause, Step::Key(Key::Escape)],
];

fn check(way: &str) {
    for (i, first) in FIRST.iter().enumerate() {
        let mut h = fresh();
        go(&mut h, first);
        match way {
            "ctrl+m" => press(&mut h, Modifiers::COMMAND, Key::M),
            "alt+=" => press(&mut h, Modifiers::ALT, Key::Equals),
            "$" => go(&mut h, &[Step::Type("$")]),
            "$$" => go(&mut h, &[Step::Type("$$")]),
            _ => go(&mut h, &[Step::Type("=")]),
        }
        assert_empty(&h, &format!("{way} after {i}"));
        go(&mut h, &[Step::Pause]);
        assert_empty(&h, &format!("{way} after {i}, a pause later"));
    }
}

#[test]
fn ctrl_m_makes_an_empty_block() {
    check("ctrl+m");
}

#[test]
fn alt_equals_makes_an_empty_block() {
    check("alt+=");
}

#[test]
fn a_dollar_makes_an_empty_block() {
    check("$");
}

#[test]
fn two_dollars_make_an_empty_block() {
    check("$$");
}

#[test]
fn an_equals_sign_makes_an_empty_block() {
    check("=");
}
