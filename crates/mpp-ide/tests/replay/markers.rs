//! EDITFLOW E8c: Markdown-style typing. In Edit mode the caret's line shows its
//! markers in faint grey; they can be stepped through and deleted, and every
//! other line stays typeset. For each marker: type it, see it, Backspace undoes it.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use mpp_ide::page::ViewMode;
use mpp_ide::theme::ThemeChoice;

use super::runner::{
    app_with, click_at, harness, press, run, snapshot, text_of, type_text, FrameKind, Seen, Step,
    Watch, H,
};

fn open(text: &str, at: usize) -> H {
    let mut app = app_with(text);
    app.doc_mut().expect("doc").editor.move_caret(at, false);
    let mut h = harness(app);
    h.run_steps(3);
    h
}

fn key(h: &mut H, k: Key) {
    press(h, Modifiers::NONE, k);
    check(h);
}

fn caret(h: &H) -> usize {
    h.state().doc().unwrap().editor.caret()
}

/// The markers on screen, in file order.
fn marks(h: &H) -> String {
    let pc = h.state().doc().unwrap().page_cache().unwrap().clone();
    pc.page.marks.iter().map(|m| m.ch).collect()
}

/// What every frame keeps: the markers are the caret line's own, and the caret
/// is drawn where the next character goes.
fn check(h: &H) {
    Watch::new().frame_any(&Step::Pause, FrameKind::Input, &Seen::of(h));
}

/// Types `typed` into an empty file: the file is `file`, the markers `shown`.
/// Backspace at `at` leaves `after`, and one Ctrl+Z brings the marker back.
/// In an empty file, and on a line between two others.
fn round_trip(typed: &str, file: &str, shown: &str, at: usize, after: &str) {
    round_trip_in("", "", typed, file, shown, at, after);
    let (a, b) = ("# Top\n\nabove\n\n", "\n\nbelow");
    round_trip_in(a, b, typed, file, shown, at, after);
}

fn round_trip_in(
    above: &str,
    below: &str,
    typed: &str,
    file: &str,
    shown: &str,
    at: usize,
    after: &str,
) {
    let mut h = open(&format!("{above}{below}"), above.len());
    let (file, after) = (
        format!("{above}{file}{below}"),
        format!("{above}{after}{below}"),
    );
    let at = above.len() + at;
    type_text(&mut h, typed);
    check(&h);
    assert_eq!(text_of(&h), file, "typed {typed:?}");
    assert_eq!(marks(&h), shown, "markers of {file:?}");
    h.state_mut()
        .doc_mut()
        .unwrap()
        .editor
        .move_caret(at, false);
    h.step();
    key(&mut h, Key::Backspace);
    assert_eq!(text_of(&h), after, "Backspace at {at} in {file:?}");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(text_of(&h), file, "one undo step");
}

#[test]
fn headings() {
    round_trip("# Big", "# Big", "#", 2, "Big");
    round_trip("## Big", "## Big", "##", 3, "Big");
    round_trip("### Big", "### Big", "###", 4, "Big");
    // The space the editor writes.
    round_trip("#Big", "# Big", "#", 2, "Big");
}

#[test]
fn lists() {
    round_trip("- milk", "- milk", "-", 2, "milk");
    round_trip("* milk", "* milk", "*", 2, "milk");
    round_trip("1. milk", "1. milk", "1.", 3, "milk");
    round_trip("- ", "- ", "-", 2, "");
}

#[test]
fn bold_italic_and_inline_maths() {
    // After the closing marker, and after the opening one.
    round_trip("**big** x", "**big** x", "****", 7, "big x");
    round_trip("**big** x", "**big** x", "****", 2, "big x");
    round_trip("a *big* x", "a *big* x", "**", 7, "a big x");
    round_trip("a $x$ b", "a $x$ b", "$$", 5, "a x b");
    round_trip("a $x$ b", "a $x$ b", "$$", 3, "a x b");
}

#[test]
fn a_rule() {
    round_trip("---", "---", "---", 3, "");
}

#[test]
fn a_maths_block() {
    let mut h = open("", 0);
    type_text(&mut h, "$$");
    assert_eq!(text_of(&h), "$$  $$");
    assert_eq!(marks(&h), "$$$$");
    key(&mut h, Key::Backspace);
    assert_eq!(text_of(&h).trim(), "", "an empty block goes");
    round_trip("$$x+1", "$$ x+1 $$", "$$$$", 3, "x+1");
    // The rows become lines.
    let mut h = open("$$ x \\\\\ny $$", 3);
    key(&mut h, Key::Backspace);
    assert_eq!(text_of(&h), "x\n\ny");
}

/// Taking a marker away never glues the line to its neighbours.
#[test]
fn a_line_given_back_as_text_stays_a_line_of_its_own() {
    let mut h = open("- a\n- b\n- c", 6);
    key(&mut h, Key::Backspace);
    assert_eq!(text_of(&h), "- a\n\nb\n\n- c");
    type_text(&mut h, "x");
    assert_eq!(text_of(&h), "- a\n\nxb\n\n- c");
}

/// What only looks like a marker is left to the usual Backspace.
#[test]
fn a_lookalike_in_a_comment_or_a_code_block_is_not_a_marker() {
    for (src, at) in [("%{\n- note\n%}\n\nend", 5), ("```\n# note\n```\n\nend", 6)] {
        let mut h = open(src, at);
        assert_eq!(marks(&h), "", "{src:?}");
        press(&mut h, Modifiers::NONE, Key::Backspace);
        let want = format!("{}{}", &src[..at - 1], &src[at..]);
        assert_eq!(text_of(&h), want, "one character of {src:?}");
    }
}

/// A half-typed or stray marker is only text: nothing is lost.
#[test]
fn stray_markers_keep_the_text() {
    for src in [
        "a **big x",
        "a *big",
        "a $x y",
        "#",
        "##x y",
        "a ** b",
        "--",
        "** **",
    ] {
        let mut h = open("", 0);
        type_text(&mut h, src);
        h.run_steps(2);
        let t = text_of(&h);
        for w in ["big", "x", "y", "b"] {
            assert_eq!(t.contains(w), src.contains(w), "{src:?} became {t:?}");
        }
        // Every step back takes at most a character, never a word.
        while !text_of(&h).is_empty() {
            let before = text_of(&h);
            press(&mut h, Modifiers::NONE, Key::Backspace);
            let now = text_of(&h);
            if now == before {
                break;
            }
            let letters = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).count();
            assert!(
                letters(&before) - letters(&now) <= 1,
                "{before:?} -> {now:?}"
            );
        }
    }
}

/// One character of a marker goes when the caret is inside it.
#[test]
fn a_marker_can_be_stepped_through_and_edited() {
    let mut h = open("## Big", 6);
    let mut seen = vec![];
    for _ in 0..6 {
        key(&mut h, Key::ArrowLeft);
        seen.push(caret(&h));
    }
    assert_eq!(seen, [5, 4, 3, 2, 1, 0], "every character is a step");
    for want in 1..=6 {
        key(&mut h, Key::ArrowRight);
        assert_eq!(caret(&h), want);
    }
    for _ in 0..4 {
        key(&mut h, Key::ArrowLeft);
    }
    key(&mut h, Key::Backspace);
    assert_eq!(text_of(&h), "# Big", "a heading one level up");
    let mut h = open("a **b** $x$ c", 0);
    let mut seen = vec![0];
    while caret(&h) < 13 {
        let was = caret(&h);
        key(&mut h, Key::ArrowRight);
        assert!(caret(&h) > was, "stuck at {was}");
        seen.push(caret(&h));
    }
    assert_eq!(seen, (0..=13).collect::<Vec<_>>());
}

#[test]
fn home_goes_to_the_text_then_before_the_marker() {
    let mut h = open("One.\n\n# Big", 11);
    key(&mut h, Key::Home);
    assert_eq!(caret(&h), 8);
    key(&mut h, Key::Home);
    assert_eq!(caret(&h), 6);
}

const PAGE: &str = "# Speed\n\nLet **v** be the $x$ speed.\n\n- one\n- *two*\n- three\n\n1. first\n2. second\n\nplain words\n\n$$ d := 12 $$\n\n---\n\n## End\n\nlast";

/// Down through a page and back up: only the caret's line shows markers, each
/// Up undoes each Down, and nothing above the caret's line moves.
#[test]
fn moving_between_lines_never_makes_the_page_jump() {
    let mut h = open(PAGE, 5);
    let mut places = vec![(caret(&h), marks(&h))];
    let step = |h: &mut H, k: Key| {
        let before = Seen::of(h);
        key(h, k);
        let after = Seen::of(h);
        assert_eq!(before.text, after.text);
        for ((s, a), (_, b)) in before.tops.iter().zip(&after.tops) {
            assert!((a - b).abs() < 0.5, "{s:?} moved from {a} to {b} on {k:?}");
        }
    };
    while caret(&h) < PAGE.len() - 4 {
        step(&mut h, Key::ArrowDown);
        places.push((caret(&h), marks(&h)));
    }
    let shown: Vec<&str> = places.iter().map(|(_, m)| m.as_str()).collect();
    assert_eq!(
        shown,
        ["#", "****$$", "-", "-**", "-", "1.", "2.", "", "$$$$", "---", "##", ""]
    );
    for want in places.iter().rev().skip(1) {
        step(&mut h, Key::ArrowUp);
        assert_eq!((caret(&h), marks(&h)), *want);
    }
}

/// A line that only wraps while its markers show: the line the caret goes to
/// stays where it was on screen.
#[test]
fn a_line_that_wraps_with_its_markers_keeps_the_caret_line_still() {
    // Bold words until the line is just short of wrapping.
    let mut long = String::new();
    loop {
        let next = format!("{long}**ab** ");
        let h = open(&format!("{next}\n\nend"), next.len() + 4);
        let pc = h.state().doc().unwrap().page_cache().unwrap().clone();
        if pc.page.blocks[0].height > h.state().size * 2.0 {
            break;
        }
        long = next;
    }
    let filler = "word\n\n".repeat(30);
    let src = format!("{filler}{}\n\nbelow\n\n{filler}end", long.trim_end());
    let at = filler.len() + 2;
    let mut h = open(&src, at);
    h.state_mut().doc_mut().unwrap().scroll_to = Some(mpp_syntax::Span::new(at, at));
    h.run_steps(4);
    let below = |h: &H| {
        let s = Seen::of(h);
        let i = s.text.find("below").unwrap();
        s.tops.iter().find(|(sp, _)| sp.start == i).unwrap().1
    };
    let was = below(&h);
    while caret(&h) < src.find("below").unwrap() {
        press(&mut h, Modifiers::NONE, Key::ArrowDown);
    }
    let now = below(&h);
    assert!(
        (was - now).abs() < 0.5,
        "the caret's line moved: {was} -> {now}"
    );
    h.run_steps(3);
    assert!((below(&h) - was).abs() < 0.5, "and it stays there");
}

/// The first click shows the markers and the words move along; the second
/// click of a double click still picks the word that was clicked.
#[test]
fn a_double_click_selects_the_word_under_the_first_click() {
    let src = "**one** **two** three four\n\nend";
    // Frames short enough for the two clicks to be a double click.
    let mut h: H = egui_kittest::Harness::builder()
        .with_size(super::runner::SIZE)
        .with_step_dt(0.02)
        .with_context_setup(mpp_ide::theme::install_fonts)
        .build_ui_state(|ui, app: &mut mpp_ide::IdeApp| app.ui(ui), app_with(src));
    h.run_steps(3);
    let pc = h.state().doc().unwrap().page_cache().unwrap().clone();
    let i = src.find("three").unwrap() + 2;
    let s = pc.page.caret_stop(i).unwrap();
    let pos = h.state().diag.origin + Vec2::new(s.x + 1.0, (s.top + s.bottom) / 2.0);
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false, true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
    h.step();
    let doc = h.state().doc().unwrap();
    assert_eq!(doc.editor.selected_text(), Some("three"));
}

/// A press that wobbles a pixel or two selects nothing.
#[test]
fn a_click_that_shows_markers_selects_nothing() {
    let src = "**one** **two** three four\n\nend";
    let mut h = open(src, src.len());
    let pc = h.state().doc().unwrap().page_cache().unwrap().clone();
    let s = pc.page.caret_stop(src.find("three").unwrap() + 2).unwrap();
    let pos = h.state().diag.origin + Vec2::new(s.x + 1.0, (s.top + s.bottom) / 2.0);
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(Event::PointerMoved(pos));
    h.event(button(true));
    h.step();
    std::thread::sleep(std::time::Duration::from_millis(900));
    h.event(Event::PointerMoved(pos + Vec2::new(1.0, 1.0)));
    h.step();
    h.event(button(false));
    h.step();
    assert!(h.state().doc().unwrap().editor.selection().is_none());
}

#[test]
fn preview_shows_no_markers_and_keeps_the_same_file() {
    let mut h = open(PAGE, 5);
    assert_eq!(marks(&h), "#");
    let tops = Seen::of(&h).tops;
    press(&mut h, Modifiers::COMMAND, Key::E);
    h.run_steps(2);
    assert_eq!(marks(&h), "");
    assert_eq!(Seen::of(&h).tops, tops, "nothing moves");
    for _ in 0..12 {
        key(&mut h, Key::ArrowDown);
        assert_eq!(marks(&h), "");
    }
    // Backspace at the start of a heading or a list item works here too.
    let mut h = open("# Big", 2);
    h.state_mut().view_mode = ViewMode::Preview;
    h.run_steps(2);
    key(&mut h, Key::Backspace);
    assert_eq!(text_of(&h), "Big");
    // After inline maths, it takes the maths' last character.
    let mut h = open("a $x+y$", 7);
    h.state_mut().view_mode = ViewMode::Preview;
    h.run_steps(2);
    key(&mut h, Key::Backspace);
    assert_eq!(text_of(&h), "a $x+$");
}

/// The markers sit clear of the words, in the margin or beside them.
#[test]
fn line_markers_hang_and_move_nothing() {
    let h = open(PAGE, PAGE.len());
    let place = |h: &H, what: &str| {
        let i = PAGE.find(what).unwrap();
        let pc = h.state().doc().unwrap().page_cache().unwrap().clone();
        pc.page.caret_stop(i).unwrap()
    };
    for what in ["Speed", "one", "three", "first", "End"] {
        let away = place(&h, what);
        let here = open(PAGE, PAGE.find(what).unwrap());
        let on = place(&here, what);
        assert!((away.x - on.x).abs() < 0.5 && (away.top - on.top).abs() < 0.5);
        let pc = here.state().doc().unwrap().page_cache().unwrap().clone();
        let left = here.state().diag.origin.x;
        for m in &pc.page.marks {
            assert!(left + m.at.x > 0.0 && m.at.x < on.x, "{what}: {m:?}");
        }
    }
}

#[test]
fn a_click_on_another_line_moves_the_markers() {
    let mut h = open(PAGE, 5);
    let pc = h.state().doc().unwrap().page_cache().unwrap().clone();
    let s = pc.page.caret_stop(PAGE.find("End").unwrap() + 1).unwrap();
    let at: Pos2 = h.state().diag.origin + Vec2::new(s.x, (s.top + s.bottom) / 2.0);
    click_at(&mut h, at);
    assert_eq!(marks(&h), "##");
    check(&h);
}

#[test]
fn the_caret_line_with_its_markers_looks_right() {
    for (choice, theme) in [(ThemeChoice::Light, "light"), (ThemeChoice::Dark, "dark")] {
        for (what, name) in [
            ("be the", "text"),
            ("Speed", "heading"),
            ("three", "list"),
            ("12", "maths"),
        ] {
            let mut app = app_with(PAGE);
            app.set_theme_choice(choice);
            let at = PAGE.find(what).unwrap();
            app.doc_mut().unwrap().editor.move_caret(at, false);
            app.doc_mut().unwrap().scroll_to = None;
            let mut h = harness(app);
            h.run_steps(3);
            run(&mut h, &[Step::Pause], |_, _, _| {});
            snapshot(&mut h, &format!("markers_{name}_{theme}"));
        }
    }
}
