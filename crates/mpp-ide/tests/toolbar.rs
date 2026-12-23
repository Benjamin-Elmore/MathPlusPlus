//! EDITFLOW E8 and E8b: the toolbar along the top. Every button is clicked with
//! the pointer and the file text checked, then a word is typed to see that the
//! keyboard went back to the page. Pictures are in `tests/snapshots/` (run with
//! `UPDATE_SNAPSHOTS=1` to write them).

use std::time::Duration;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotOptions};
use mpp_ide::theme::ThemeChoice;
use mpp_ide::toolbar::{Button, BUTTONS};
use mpp_ide::{theme, IdeApp};

type H = Harness<'static, IdeApp>;

const SIZE: Vec2 = Vec2::new(1180.0, 760.0);

fn sized(app: IdeApp, size: Vec2) -> H {
    Harness::builder()
        .with_size(size)
        .with_max_steps(40)
        .with_context_setup(|ctx| {
            theme::install_fonts(ctx);
            ctx.enable_accesskit();
        })
        .build_ui_state(|ui, app: &mut IdeApp| app.ui(ui), app)
}

/// `marked` in a new file: `|` is the caret, `‹…›` a selection.
fn app_with(marked: &str) -> IdeApp {
    let mut app = IdeApp::empty();
    app.new_file();
    let e = &mut app.doc_mut().expect("doc").editor;
    e.set_text(marked.replace(['‹', '›', '|'], ""));
    if let (Some(a), Some(b)) = (marked.find('‹'), marked.find('›')) {
        e.select(a..b - '‹'.len_utf8());
    } else {
        e.move_caret(marked.find('|').expect("a caret"), false);
    }
    app
}

fn open(marked: &str) -> H {
    let mut h = sized(app_with(marked), SIZE);
    h.run_steps(3);
    h
}

fn text(h: &H) -> String {
    h.state().doc().expect("doc").editor.text().to_string()
}

fn click_at(h: &mut H, pos: Pos2) {
    h.event(Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.step();
    }
}

fn click(h: &mut H, name: &str) {
    let pos = h.get_by_label(name).rect().center();
    click_at(h, pos);
}

fn type_text(h: &mut H, s: &str) {
    for c in s.chars() {
        h.event(Event::Text(c.to_string()));
        h.step();
    }
}

fn buttons() -> impl Iterator<Item = &'static Button> {
    BUTTONS.iter().flat_map(|g| g.iter())
}

fn is_on(h: &H, name: &str) -> bool {
    !h.get_by_label(name).accesskit_node().is_disabled()
}

/// Frames only while the app asks for them.
fn idle(h: &mut H) {
    for _ in 0..30 {
        if !h.ctx.has_requested_repaint() {
            break;
        }
        h.step();
    }
}

#[test]
fn every_button_changes_the_file_and_typing_goes_on() {
    // (button, before, after the click, typed, after typing)
    let cases = [
        ("Maths block", "|", "$$  $$", "x", "$$ x $$"),
        ("Maths block", "x + 1|", "$$ x + 1 $$", "2", "$$ x + 12 $$"),
        ("Maths block", "$$ x|y $$", "xy", "z", "xzy"),
        (
            "New equation line",
            "$$ x = 1| $$",
            "$$ x = 1 \\\\\n $$",
            "y",
            "$$ x = 1 \\\\\ny $$",
        ),
        ("Heading 1", "Ti|tle", "# Title", "x", "# Tixtle"),
        ("Heading 2", "# Title|", "## Title", "s", "## Titles"),
        ("Heading 3", "Title|", "### Title", "s", "### Titles"),
        ("Normal text", "## Title|", "Title", "s", "Titles"),
        ("Normal text", "$$ x + 1| $$", "x + 1", "2", "x + 12"),
        (
            "Insert a fraction",
            "$$ | $$",
            "$$ \\frac{}{} $$",
            "a",
            "$$ \\frac{a}{} $$",
        ),
        (
            "Insert a fraction",
            "|",
            "$$ \\frac{}{} $$",
            "a",
            "$$ \\frac{a}{} $$",
        ),
        (
            "Insert a power",
            "$$ | $$",
            "$$ {}^{} $$",
            "a",
            "$$ {a}^{} $$",
        ),
        (
            "Insert a square root",
            "$$ | $$",
            "$$ \\sqrt{} $$",
            "2",
            "$$ \\sqrt{2} $$",
        ),
        (
            "Insert an integral",
            "$$ | $$",
            "$$ \\int_{}^{} {} \\, dx $$",
            "t",
            "$$ \\int_{}^{} {t} \\, dx $$",
        ),
        (
            "Insert a sum",
            "$$ | $$",
            "$$ \\sum_{n={1}}^{\\infty} {} $$",
            "n",
            "$$ \\sum_{n={1}}^{\\infty} {n} $$",
        ),
        ("Bold", "a ‹word› b", "a **word** b", "x", "a **x** b"),
        ("Bold", "a | b", "a **** b", "x", "a **x** b"),
        ("Bold", "|", "****", "xy", "**xy**"),
        ("Italic", "a ‹word› b", "a *word* b", "x", "a *x* b"),
        ("Italic", "a | b", "a ** b", "xy", "a *xy* b"),
        ("Italic", "|", "**", "xy", "*xy*"),
    ];
    for (name, before, after, typed, end) in cases {
        let mut h = open(before);
        click(&mut h, name);
        assert_eq!(text(&h), after, "{name} on {before:?}");
        type_text(&mut h, typed);
        assert_eq!(text(&h), end, "typing after {name} on {before:?}");
    }
    // The table covers every button but Undo and Redo (the next test).
    for b in buttons().filter(|b| !["Undo", "Redo"].contains(&b.name)) {
        assert!(cases.iter().any(|c| c.0 == b.name), "{}", b.name);
    }
}

#[test]
fn undo_and_redo_walk_the_changes() {
    let mut h = open("Title|");
    assert!(!is_on(&h, "Undo") && !is_on(&h, "Redo"));
    click(&mut h, "Heading 1");
    idle(&mut h);
    assert!(is_on(&h, "Undo") && !is_on(&h, "Redo"));
    click(&mut h, "Undo");
    idle(&mut h);
    assert_eq!(text(&h), "Title");
    assert!(!is_on(&h, "Undo") && is_on(&h, "Redo"));
    click(&mut h, "Redo");
    assert_eq!(text(&h), "# Title");
}

#[test]
fn each_button_is_one_undo_step() {
    for (name, before) in [
        ("Maths block", "abc|"),
        ("New equation line", "$$ x = 1| $$"),
        ("Normal text", "$$ x| $$"),
        ("Insert a fraction", "abc|"),
        ("Bold", "abc|"),
        ("Italic", "‹abc›"),
    ] {
        let mut h = open(before);
        type_text(&mut h, "d");
        let was = text(&h);
        click(&mut h, name);
        assert_ne!(text(&h), was, "{name}");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.step();
        assert_eq!(text(&h), was, "{name}");
    }
}

#[test]
fn a_button_with_nothing_to_do_is_off_and_does_nothing() {
    for (names, before) in [
        (&["New equation line"][..], "Words|."),
        (
            &["Heading 1", "Heading 2", "Heading 3", "Bold", "Italic"][..],
            "$$ x| $$",
        ),
        (&["Bold", "New equation line"][..], "So $x|$ is."),
        (&["Maths block"][..], "# Title|"),
        (
            &["Heading 1", "Bold", "Insert a sum", "Maths block"][..],
            "```\ncode|\n```",
        ),
    ] {
        let mut h = open(before);
        let was = text(&h);
        for name in names {
            assert!(!is_on(&h, name), "{name} on {before:?}");
            click(&mut h, name);
            assert_eq!(text(&h), was, "{name} on {before:?}");
        }
    }
}

/// The toolbar is drawn before the page takes the keys: it is drawn again, with
/// no other input, when a key changed what the buttons can do.
#[test]
fn the_buttons_follow_the_caret_without_another_input() {
    let mut h = open("|");
    idle(&mut h);
    assert!(!is_on(&h, "New equation line") && is_on(&h, "Bold"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::M);
    h.step();
    idle(&mut h);
    assert!(is_on(&h, "New equation line") && !is_on(&h, "Bold"));
}

/// The block's end, where the caret can be just outside the closing `$$`.
#[test]
fn a_new_line_from_the_edge_of_a_block_goes_in_the_block() {
    let mut h = open("$$ x = 1 $$|");
    click(&mut h, "New equation line");
    type_text(&mut h, "y");
    assert_eq!(text(&h), "$$ x = 1 \\\\\ny $$");
}

/// Space and Enter after a click are typed: the button has let go of the
/// keyboard.
#[test]
fn space_and_enter_after_a_click_are_for_the_page() {
    let mut h = open("Title|");
    click(&mut h, "Heading 1");
    h.key_press(Key::Space);
    h.event(Event::Text(" ".into()));
    h.step();
    type_text(&mut h, "x");
    assert_eq!(text(&h), "# Title x");
    h.key_press(Key::Enter);
    h.step();
    assert_eq!(text(&h), "# Title x\n\n");
}

#[test]
fn the_keyboard_reaches_the_toolbar_and_presses_a_button_once() {
    let mut h = open("Word|");
    h.key_press(Key::F6);
    h.run_steps(2);
    assert_eq!(h.state().access.polite(), "Toolbar");
    let focused = |h: &H, name: &str| h.get_by_label(name).accesskit_node().is_focused();
    assert!(focused(&h, "Maths block"));
    // "New equation line" is off here, so Tab goes past it.
    h.key_press(Key::Tab);
    h.run_steps(2);
    assert!(focused(&h, "Heading 1"));
    // The window sends the key and the character it types in one frame.
    h.input_mut().events.extend([
        Event::Key {
            key: Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text(" ".into()),
    ]);
    h.run_steps(2);
    assert_eq!(text(&h), "# Word", "the Space is not typed too");
    type_text(&mut h, "s");
    assert_eq!(text(&h), "# Words");
    // Esc goes back to the page.
    h.key_press(Key::F6);
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(buttons().all(|b| !focused(&h, b.name)));
    h.key_press(Key::Enter);
    h.step();
    assert_eq!(text(&h), "# Words\n\n");
}

#[test]
fn tooltips_say_the_keys() {
    let mut h = open("|");
    for (name, keys) in [
        ("Maths block", &["Ctrl+M", "Alt+="][..]),
        ("New equation line", &["Shift+Enter"][..]),
        ("Heading 1", &["Ctrl+1"][..]),
        ("Heading 2", &["Ctrl+2"][..]),
        ("Heading 3", &["Ctrl+3"][..]),
        ("Normal text", &["Ctrl+0"][..]),
        ("Undo", &["Ctrl+Z"][..]),
        ("Redo", &["Ctrl+Y"][..]),
    ] {
        let n = h.get_by_label(name);
        let said = n.accesskit_node().data().description().map(str::to_string);
        let pos = n.rect().center();
        h.event(Event::PointerMoved(pos));
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(5));
            h.run_steps(20);
        }
        for key in keys {
            assert!(
                said.as_ref().is_some_and(|s| s.contains(key)),
                "{name}: {said:?}"
            );
            assert!(
                h.query_all_by_label_contains(key).next().is_some(),
                "{name}: no tooltip says {key}"
            );
        }
        h.event(Event::PointerMoved(Pos2::new(700.0, 500.0)));
        h.run_steps(3);
    }
}

/// The Edit menu offers the same, with the keys, and does the same.
#[test]
fn the_edit_menu_shows_the_keys() {
    for (item, key, after) in [
        ("Maths block", "Ctrl+M", "$$ one $$"),
        ("Maths in a sentence", "Alt+=", "one${}$"),
        ("Heading 1", "Ctrl+1", "# one"),
        ("Heading 2", "Ctrl+2", "## one"),
        ("Heading 3", "Ctrl+3", "### one"),
        ("Normal text", "Ctrl+0", "one"),
    ] {
        let mut h = open("one|");
        click(&mut h, "Edit");
        h.run_steps(3);
        let wanted = format!("{item} {key}");
        assert!(
            h.query_by_label(&wanted).is_some(),
            "{wanted:?} in {:?}",
            h.query_all_by_label_contains("")
                .filter_map(|n| n.accesskit_node().label())
                .collect::<Vec<_>>()
        );
        click(&mut h, &wanted);
        h.run_steps(2);
        assert_eq!(text(&h), after, "{item}");
        type_text(&mut h, "x");
        assert!(text(&h).contains('x'), "{item}: typing goes on");
    }
}

fn rects(h: &H) -> Vec<Rect> {
    buttons().map(|b| h.get_by_label(b.name).rect()).collect()
}

#[test]
fn the_toolbar_is_one_row_and_wraps_in_a_narrow_window() {
    let h = open("|");
    let all = rects(&h);
    assert!(all.iter().all(|r| r.top() == all[0].top()), "one row");
    for width in [300.0, 420.0, 640.0, 900.0] {
        let size = Vec2::new(width, 700.0);
        let mut h = sized(app_with("Words|"), size);
        h.run_steps(3);
        let all = rects(&h);
        for (i, r) in all.iter().enumerate() {
            assert!(
                r.left() >= 0.0 && r.right() <= width,
                "{r:?} in a {width} window"
            );
            for o in &all[..i] {
                assert!(!r.shrink(0.5).intersects(o.shrink(0.5)), "{r:?} on {o:?}");
            }
        }
        // The last row works too.
        click(&mut h, "Bold");
        type_text(&mut h, "x");
        assert_eq!(text(&h), "Words**x**");
    }
}

#[test]
fn the_view_menu_hides_the_toolbar_and_that_is_remembered() {
    let d = std::env::temp_dir().join(format!("mpp-toolbar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut app = app_with("one|");
    app.start_up(&d, None);
    let mut h = sized(app, SIZE);
    h.run_steps(3);
    assert!(h.query_by_label("Maths block").is_some(), "on by default");
    click(&mut h, "View");
    h.run_steps(3);
    click(&mut h, "Toolbar");
    h.run_steps(3);
    assert!(h.query_by_label("Maths block").is_none(), "hidden");
    drop(h);
    let mut again = IdeApp::empty();
    again.start_up(&d, None);
    let mut h = sized(again, SIZE);
    h.run_steps(3);
    assert!(h.query_by_label("Maths block").is_none(), "still hidden");
    let _ = std::fs::remove_dir_all(&d);
}

/// Rendering is done one test at a time (the GPU device is shared).
static RENDER: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_toolbar_looks_the_same_in_light_and_dark() {
    let _one = RENDER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for (choice, width, before, name) in [
        (ThemeChoice::Light, 1180.0, "Words|", "toolbar_light"),
        (ThemeChoice::Dark, 1180.0, "Words|", "toolbar_dark"),
        (ThemeChoice::Light, 1180.0, "$$ x| $$", "toolbar_maths"),
        (ThemeChoice::Light, 420.0, "Words|", "toolbar_narrow"),
    ] {
        let mut app = app_with(before);
        app.set_theme_choice(choice);
        let mut h = sized(app, Vec2::new(width, 760.0));
        h.run_steps(4);
        let bar = rects(&h)
            .into_iter()
            .reduce(Rect::union)
            .expect("buttons")
            .expand(4.0);
        let ppp = h.ctx.pixels_per_point();
        let img = h.render().expect("render");
        let w = ((bar.right() * ppp) as u32).min(img.width());
        // From the top of the window, so the menu bar shows with it.
        let crop = image::imageops::crop_imm(&img, 0, 0, w, (bar.bottom() * ppp) as u32);
        let opts = SnapshotOptions::new().threshold(2.0).max_failed_pixels(60);
        egui_kittest::try_image_snapshot_options(&crop.to_image(), name, &opts)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// The Edit / Preview switch never lies over the menus in a narrow window.
#[test]
fn the_mode_switch_fits_beside_the_menus() {
    for width in [300.0, 360.0, 420.0, 480.0, 640.0, 1180.0] {
        let mut h = sized(app_with("Words|"), Vec2::new(width, 700.0));
        h.run_steps(3);
        let insert = h.get_by_label("Insert").rect();
        for label in ["Editing", "Preview"] {
            for n in h.query_all_by_label(label) {
                let r = n.rect();
                assert!(
                    r.right() <= width + 0.5 && r.left() >= insert.right() - 0.5,
                    "{label} at {r:?} with Insert at {insert:?} in a {width} window"
                );
            }
        }
    }
}
